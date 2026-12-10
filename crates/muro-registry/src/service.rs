use crate::{ai, fleet, holds, instructions, native, projects, sources, storage::*, sync_status};
use anyhow::{Context, Result, bail, ensure};
use fs2::FileExt;
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};
use std::{fs, path::Path};

/// How a request that met another writer starts its error: the text a client looks for to try
/// again. The refusal comes before the request did anything, so trying again is safe.
pub const BUSY: &str = "Registry is busy";

/// All attempted changes were left out. The desktop uses the summary for its notice.
#[derive(Debug)]
pub struct ApplyFailure {
    pub summary: String,
    detail: String,
}

impl std::fmt::Display for ApplyFailure {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.detail)
    }
}

impl std::error::Error for ApplyFailure {}

/// The events of the activity log that are kept: the oldest go first.
const ACTIVITY_LIMIT: usize = 500;
const DISPLAY_SNAPSHOT: &str = "display-snapshot.json";

pub fn request(data_dir: &Path, action: &str, payload: Value) -> Result<Value> {
    request_with_progress(data_dir, action, payload, None, None)
}

fn ensure_registry_folder(data_dir: &Path) -> Result<()> {
    fs::create_dir_all(data_dir)?;
    ensure!(!data_dir.is_symlink(), "Registry directory must not be a symbolic link");
    Ok(())
}

fn locked_registry(data_dir: &Path) -> Result<(fs::File, Value)> {
    ensure_registry_folder(data_dir)?;
    let lock = fs::OpenOptions::new()
        .create(true)
        .truncate(false)
        .read(true)
        .write(true)
        .open(data_dir.join("writer.lock"))?;
    lock.try_lock_exclusive()
        .context(format!("{BUSY}; wait for the running operation"))?;
    Ok((lock, load_registry(data_dir)?))
}

/// The registry as it is now, read without the writer lock: `registry.json` is only ever replaced
/// whole (`storage::write`), so a reader sees one revision or the next, never half of one. For a
/// caller that only reads it (the projects of the desktop window, each of which then waits for a
/// Python process): a check or a save that holds the lock for minutes does not hold it back.
pub fn read_registry(data_dir: &Path) -> Result<Value> {
    ensure_registry_folder(data_dir)?;
    load_registry(data_dir)
}

/// Run a cache operation while the registry and the set of builds it refers to are stable.
pub fn with_registry<T>(data_dir: &Path, read: impl FnOnce(&Value) -> Result<T>) -> Result<T> {
    let (_lock, registry) = locked_registry(data_dir)?;
    read(&registry)
}

/// The runtime supplies its bundled factory to read and verify archives; ordinary sources
/// use only the registry. The same resolution runs for a single plugin and a full check.
pub fn request_with_projects(
    data_dir: &Path,
    action: &str,
    payload: Value,
    read_project: &projects::ProjectReader<'_>,
) -> Result<Value> {
    request_with_progress(data_dir, action, payload, Some(read_project), None)
}

/// An observer receives check milestones on the request worker, before it starts each phase.
pub fn request_with_progress(
    data_dir: &Path, action: &str, payload: Value, reader: Option<&projects::ProjectReader<'_>>,
    progress: Option<&dyn Fn(Value)>,
) -> Result<Value> {
    request_with_project_versions(data_dir, action, payload, reader, None, progress)
}

/// The desktop supplies a manifest-only reader for already installed stable releases.
pub fn request_with_project_versions(
    data_dir: &Path,
    action: &str,
    payload: Value,
    reader: Option<&projects::ProjectReader<'_>>,
    read_version: Option<&projects::ProjectVersionReader<'_>>,
    progress: Option<&dyn Fn(Value)>,
) -> Result<Value> {
    // Display reads can use the last complete observation while a writer is active.
    if action == "status" {
        ensure_registry_folder(data_dir)?;
        return status(data_dir);
    }
    if action == "snapshot" {
        return display_snapshot(data_dir);
    }
    let (_lock, mut registry) = locked_registry(data_dir)?;
    let mut receipts = optional(&data_dir.join("receipts.json"))?;
    match action {
        "registry" => Ok(registry),
        "scan" => {
            sync_status::invalidate_plan(data_dir, true)?;
            snapshot(data_dir, &registry, &receipts, true)
        }
        "inspect_plugin_source" => {
            // Only the source and its revision policy determine what the source offers.
            // A manual build or a target in the unfinished form is not a variant of the source.
            let draft = &payload["plugin"];
            let input = json!({"id":draft["id"], "name":"Source preview", "source":draft["source"],
                "policy":draft["policy"], "pinned_version":draft["pinned_version"],
                "targets":[], "distributions":[]});
            validate_plugin(&input, &registry)?;
            let found = resolve_plugin(data_dir, &registry, &input, reader)?;
            let harnesses: Vec<_> = found["distributions"].as_array().into_iter().flatten()
                .filter_map(|variant| variant["harness"].as_str()).collect();
            Ok(json!({"harnesses":harnesses, "project_version":found["resolved_project"]["version"]}))
        }
        "custom_instructions" => {
            let key = str_field(&payload, "id")?;
            let plugin = registry["plugins"].as_array().context("plugins")?.iter()
                .find(|p| p["id"] == key).context("Plugin not found")?;
            instructions::info(data_dir, plugin, payload["create"] == true)
        }
        "take_over" => {
            revision(&registry, &payload)?;
            let before = receipts.clone();
            if !take_over(data_dir, &mut registry, &mut receipts, &payload)? {
                return snapshot(data_dir, &registry, &receipts, false);
            }
            write(&data_dir.join("receipts.json"), &receipts)?;
            if let Err(error) = save_registry(data_dir, &mut registry) {
                // The registry was not saved: the copy stays whose it was.
                let _ = write(&data_dir.join("receipts.json"), &before);
                return Err(error);
            }
            log(data_dir, action, "complete", "Muro now manages the copy that was already installed.")?;
            snapshot(data_dir, &registry, &receipts, false)
        }
        "save_plugin" | "select_plugin_target" | "remove_plugin" | "save_target" | "remove_target" | "settings" | "set_removal_policy"
        | "save_projects" | "relocate_project" | "remove_project" => {
            revision(&registry, &payload)?;
            // The receipt written for an adopted installation, until the registry is saved.
            let mut adopted = None;
            let mut removed_target = None;
            let mut cleared_receipts = false;
            match action {
                "save_plugin" => {
                    let mut p = payload["plugin"].clone();
                    validate_plugin(&p, &registry)?;
                    // Only a successful resolution establishes which archive a Sync row may export.
                    for key in ["resolved_project", "project_source_error"] {
                        p.as_object_mut().context("Expected a plugin")?.remove(key);
                    }
                    instructions::directory(data_dir, &p)?;
                    if let Some(expected) = payload.get("expected_custom_instructions_digest") {
                        instructions_unchanged(data_dir, &p, expected)?;
                    }
                    if let Some(old) = registry["plugins"]
                        .as_array()
                        .and_then(|all| all.iter().find(|old| old["id"] == p["id"]))
                    {
                        if old["source"] != p["source"] {
                            ensure!(
                                p["distributions"].as_array().is_some_and(|d| d.is_empty()),
                                "Changing source requires clearing previous distributions"
                            );
                            ensure!(
                                [
                                    "resolved_source",
                                    "upstream_revision",
                                    "upstream_version",
                                    "last_checked"
                                ]
                                .iter()
                                .all(|key| p.get(*key).is_none_or(Value::is_null)),
                                "Changing source requires clearing resolved upstream metadata"
                            );
                        } else {
                            for key in ["resolved_project", "project_source_error"] {
                                if let Some(value) = old.get(key) {
                                    p[key] = value.clone();
                                }
                            }
                            let selection_changed = old["policy"] != p["policy"]
                                || (p["policy"] == "pinned" && old["pinned_version"] != p["pinned_version"]);
                            if old["resolved_project"].is_object() && selection_changed {
                                p["project_source_error"] = json!("Update policy changed. Check for updates to use the selected revision.");
                            }
                        }
                    }
                    if let Some(adopt) = payload.get("adopt").filter(|a| !a.is_null()) {
                        adopted = Some(adopt_installation(
                            data_dir,
                            &registry,
                            &mut receipts,
                            &p,
                            adopt,
                        )?);
                    }
                    upsert(&mut registry["plugins"], p)?;
                }
                "select_plugin_target" => {
                    let pid = str_field(&payload, "id")?;
                    let tid = str_field(&payload, "target_id")?;
                    let harness = str_field(enabled_target(&registry, tid)?, "harness")?;
                    let index = registry["plugins"].as_array().context("plugins")?.iter()
                        .position(|p| p["id"] == pid).context("Plugin not found")?;
                    let plugin = &registry["plugins"][index];
                    if plugin["targets"].as_array().context("plugin targets")?.iter().any(|id| id == tid) {
                        return snapshot(data_dir, &registry, &receipts, false);
                    }
                    ensure!(plugin["distributions"].as_array().context("distributions")?.iter()
                        .any(|d| d["harness"] == harness), "{}", sources::missing(plugin, harness));
                    registry["plugins"][index]["targets"].as_array_mut().context("plugin targets")?.push(json!(tid));
                }
                "save_target" => {
                    let t = payload["target"].clone();
                    validate_target(&t, &registry)?;
                    upsert(&mut registry["targets"], t)?;
                }
                "remove_plugin" => {
                    let key = str_field(&payload, "id")?;
                    id(key)?;
                    registry["plugins"]
                        .as_array_mut()
                        .context("plugins")?
                        .retain(|p| p["id"] != key);
                    // Its receipts go with it: left behind they keep its copies managed, out of
                    // "Installed, not in your list" and out of reach of an adoption.
                    if let Some(all) = receipts.as_object_mut() {
                        let before = all.len();
                        all.retain(|_, r| r["plugin_id"] != key);
                        cleared_receipts = all.len() != before;
                    }
                }
                "remove_target" => {
                    let key = str_field(&payload, "id")?;
                    id(key)?;
                    ensure!(
                        !registry["plugins"]
                            .as_array()
                            .context("plugins")?
                            .iter()
                            .any(|p| p["targets"]
                                .as_array()
                                .is_some_and(|a| a.contains(&json!(key)))),
                        "Remove this target from its plugins first"
                    );
                    registry["targets"]
                        .as_array_mut()
                        .context("targets")?
                        .retain(|t| t["id"] != key);
                    removed_target = Some(key);
                }
                "settings" => {
                    let mut s = payload["settings"].clone();
                    ensure!(s["auto_sync"].is_boolean(), "auto_sync must be boolean");
                    ensure!(
                        s["close_to_tray"].is_boolean(),
                        "close_to_tray must be boolean"
                    );
                    ensure!(
                        s["interval_minutes"].as_u64().is_some_and(|v| v >= 1),
                        "interval_minutes must be at least 1"
                    );
                    for k in ["agent", "python", "factory_path"] {
                        str_field(&s, k)?;
                    }
                    for (k, default) in [
                        ("auto_install_update", true),
                        ("auto_restore", true),
                        ("auto_remove_unlisted", false),
                    ] {
                        match s.get(k) {
                            None | Some(Value::Null) => {
                                let kept = registry["settings"][k].as_bool().unwrap_or(default);
                                s[k] = json!(kept);
                            }
                            Some(v) => ensure!(v.is_boolean(), "{k} must be boolean"),
                        }
                    }
                    ai::apply(&mut s, &registry["settings"])?;
                    registry["settings"] = s;
                }
                "set_removal_policy" => {
                    let (exclusive, immediate) = match str_field(&payload, "mode")? {
                        "keep" => (false, false),
                        "remove" => (true, false),
                        "immediate" => (true, true),
                        _ => bail!("Unknown removal policy"),
                    };
                    for target in registry["targets"].as_array_mut().context("targets")? {
                        target["exclusive"] = json!(exclusive);
                    }
                    registry["settings"]["auto_remove_unlisted"] = json!(immediate);
                    if immediate {
                        registry["settings"]["auto_sync"] = json!(true);
                    }
                }
                "save_projects" => {
                    registry["projects"] = projects::validate_list(&payload["projects"])?;
                }
                "relocate_project" => {
                    let key = str_field(&payload, "id")?;
                    let path = str_field(&payload, "path")?;
                    let digest = str_field(&payload, "digest")?;
                    projects::relocate(&mut registry, key, path, digest)?;
                }
                "remove_project" => {
                    let key = str_field(&payload, "id")?;
                    id(key)?;
                    registry["projects"] = projects::remove(&registry["projects"], key)?;
                }
                _ => unreachable!(),
            }
            let from = registry["revision"].as_u64().context("revision")?;
            if let Err(error) = save_registry(data_dir, &mut registry) {
                // The plugin was not saved: the installation is not its own.
                if let Some(key) = adopted {
                    if let Some(all) = receipts.as_object_mut() {
                        all.remove(&key);
                    }
                    let _ = write(&data_dir.join("receipts.json"), &receipts);
                }
                return Err(error);
            }
            if cleared_receipts {
                write(&data_dir.join("receipts.json"), &receipts)?;
            }
            if let Some(key) = removed_target {
                sync_status::forget_target(data_dir, key)?;
                forget_inventories(data_dir, [key])?;
            }
            if action == "settings" {
                // Settings do not change what a sync would do: the last plan stays current, so a
                // switch does not cost a new inventory scan and the shell does not read "not checked".
                let to = registry["revision"].as_u64().context("revision")?;
                sync_status::carry_revision(data_dir, from, to)?;
            }
            log(data_dir, action, "complete", "The change is saved.")?;
            snapshot(data_dir, &registry, &receipts, false)
        }
        "plan" => check_plan(
            data_dir,
            &registry,
            &receipts,
            (
                only_target(&payload)?,
                payload.get("plugin_id").filter(|id| !id.is_null())
                    .map(|id| id.as_str().context("plugin_id must be a string")).transpose()?,
                payload["reinstall"].as_str(),
            ),
            None,
            None,
            reader,
        ),
        "check" => {
            let only = only_target(&payload)?;
            // Refuse an unknown or disabled target before resolving anything.
            planned_targets(&registry, only)?;
            let selected = checked_plugin_ids(&registry, &payload)?;
            let before = registry["plugins"].clone();
            let mut errors = vec![];
            let plugins: Vec<_> = before.as_array().context("plugins")?.iter().enumerate()
                .filter(|(_, plugin)| only.is_none_or(|target| plugin["targets"].as_array()
                    .is_some_and(|targets| targets.iter().any(|id| id == target)))
                    && selected.as_ref().is_none_or(|ids| plugin["id"].as_str()
                        .is_some_and(|id| ids.contains(id))))
                .collect();
            let observed = if read_version.is_some() && plugins.iter().any(|(_, plugin)| stable_archive(plugin)) {
                let targets = planned_targets(&registry, only)?;
                Some(scan_inventories(data_dir, &targets, &receipts)?)
            } else {
                None
            };
            let total = plugins.len();
            for (position, (index, plugin)) in plugins.into_iter().enumerate() {
                if let Some(report) = progress {
                    report(json!({"phase":"source","index":position + 1,"total":total,"name":plugin["name"]}));
                }
                let probe = read_version.filter(|_| stable_archive(plugin)).map(|version| {
                    let installed = observed.as_ref().is_some_and(|seen| {
                        targets_have_archive_version(data_dir, &registry, plugin, &receipts, seen, only)
                    });
                    (version, installed)
                });
                match resolve_plugin_with_version(data_dir, &registry, plugin, reader, probe) {
                    Ok(resolved) => registry["plugins"][index] = resolved,
                    Err(e) => {
                        remember_archive_error(&mut registry["plugins"][index], &e);
                        errors.push(json!({"plugin_id":plugin["id"],"message":format!("{e:#}")}))
                    }
                }
            }
            // A check that found nothing new keeps the revision, or every interval of the
            // background worker would make open forms and held plans stale.
            if without_check_times(&registry["plugins"]) == without_check_times(&before) {
                registry["plugins"] = before;
            } else {
                save_registry(data_dir, &mut registry)?;
            }
            if let Some(report) = progress {
                report(json!({"phase":"plan"}));
            }
            // A project file that needs attention is the plugin's `project_source_error`, which the page
            // counts on its own: the recorded count is of the sources that did not answer.
            let unanswered: Vec<_> = errors.iter().filter(|e| {
                registry["plugins"].as_array().into_iter().flatten()
                    .find(|p| p["id"] == e["plugin_id"])
                    .is_none_or(|p| !p["project_source_error"].is_string())
            }).filter_map(|error| error["plugin_id"].as_str().map(str::to_owned)).collect();
            let plan = check_plan(data_dir, &registry, &receipts, (only, None, None),
                Some((selected.as_ref(), &unanswered)), observed, reader)?;
            if errors.is_empty() {
                log(
                    data_dir,
                    "check",
                    "complete",
                    "Every source answered. Your list was compared with what is installed.",
                )?;
            } else {
                // The names a person reads, as Activity shows them; an id only for a plugin gone from the list.
                let failed: Vec<_> = errors
                    .iter()
                    .filter_map(|e| e["plugin_id"].as_str())
                    .map(|id| {
                        registry["plugins"].as_array().into_iter().flatten()
                            .find(|p| p["id"] == id)
                            .and_then(|p| p["name"].as_str())
                            .unwrap_or(id)
                    })
                    .collect();
                log(
                    data_dir,
                    "check",
                    "failed",
                    &format!(
                        "No answer from the source of {}. The rest of your list was compared with what is installed.",
                        failed.join(", ")
                    ),
                )?;
            }
            Ok(
                json!({"snapshot":snapshot(data_dir, &registry, &receipts, false)?,"plan":plan,"errors":errors}),
            )
        }
        "apply" => apply(data_dir, &registry, &mut receipts, &payload, reader),
        "recover_sync" => recover_sync(data_dir, &registry, &mut receipts),
        "resolve" => {
            let key = str_field(&payload, "id")?;
            id(key)?;
            let index = registry["plugins"]
                .as_array()
                .context("plugins")?
                .iter()
                .position(|p| p["id"] == key)
                .context("Plugin not found")?;
            let plugin = registry["plugins"][index].clone();
            let probe = if let Some(version) = read_version.filter(|_| stable_archive(&plugin)) {
                let observed = inventories(data_dir, &registry, &receipts, false)?;
                targets_have_archive_version(data_dir, &registry, &plugin, &receipts, &observed, None)
                    .then_some((version, true))
            } else {
                None
            };
            let resolved = match resolve_plugin_with_version(data_dir, &registry, &plugin, reader, probe) {
                Ok(resolved) => resolved,
                Err(error) => {
                    if remember_archive_error(&mut registry["plugins"][index], &error) {
                        save_registry(data_dir, &mut registry)?;
                    }
                    return Err(error);
                }
            };
            if plugin != resolved {
                registry["plugins"][index] = resolved;
                save_registry(data_dir, &mut registry)?;
            }
            log(
                data_dir,
                "resolve",
                "complete",
                "The source answered and Muro checked its available versions.",
            )?;
            snapshot(data_dir, &registry, &receipts, false)
        }
        // The result of an AI adaptation is merged into the plugin as it is now, so a registry
        // that changed while the job ran (a setting, a rename) does not discard the run. The
        // caller carries no revision: only the plugin's source and revision must still be the ones
        // the job started from.
        "register_distributions" => {
            let key = str_field(&payload, "id")?;
            id(key)?;
            let index = registry["plugins"]
                .as_array()
                .context("plugins")?
                .iter()
                .position(|p| p["id"] == key)
                .context("Plugin not found")?;
            let plugin = registry["plugins"][index].clone();
            ensure!(
                plugin["source"] == payload["source"]
                    && plugin["upstream_revision"] == payload["upstream_revision"],
                "The plugin's source changed during adaptation; adapt again"
            );
            instructions_unchanged(
                data_dir,
                &plugin,
                &payload["expected_custom_instructions_digest"],
            )?;
            let digest = str_field(&payload, "expected_custom_instructions_digest")?;
            let asked = str_field(&payload, "asked")?;
            let version = str_field(&payload, "version")?;
            let adapters = payload["adapters"]
                .as_array()
                .context("adapters must be an array")?;
            let current = plugin["distributions"]
                .as_array()
                .context("distributions")?;
            let merged = merged_distributions(
                current,
                adapters,
                asked,
                version,
                &plugin["upstream_revision"],
                digest,
            );
            let mut updated = plugin;
            updated["distributions"] = json!(merged);
            validate_plugin(&updated, &registry)?;
            registry["plugins"][index] = updated;
            save_registry(data_dir, &mut registry)?;
            log(
                data_dir,
                action,
                "complete",
                "The adapted build is saved with the plugin.",
            )?;
            snapshot(data_dir, &registry, &receipts, false)
        }
        "maintenance" => maintenance(data_dir, &registry, &receipts, &payload),
        _ => bail!("Unknown registry action: {action}"),
    }
}

fn resolve_plugin(
    data: &Path, registry: &Value, plugin: &Value, reader: Option<&projects::ProjectReader<'_>>,
) -> Result<Value> {
    resolve_plugin_with_version(data, registry, plugin, reader, None)
}

fn resolve_plugin_with_version(
    data: &Path,
    registry: &Value,
    plugin: &Value,
    reader: Option<&projects::ProjectReader<'_>>,
    version_check: Option<(&projects::ProjectVersionReader<'_>, bool)>,
) -> Result<Value> {
    // Older project rows pointed at an unpack folder, sometimes without any recorded build.
    // Their listed archive is authoritative, regardless of which targets were selected.
    let mut rebound;
    let input = if let Some(id) = plugin["project"].as_str().filter(|_| reader.is_some()) {
        let path = projects::listed_path(registry, id).context("The project is no longer in your list")
            .context(sources::ProjectSource)?;
        projects::validate_path(path).context(sources::ProjectSource)?;
        if !Path::new(path).is_file() {
            return Err(anyhow::anyhow!("The project file is missing: {path}")).context(sources::ProjectSource);
        }
        rebound = plugin.clone();
        rebound["source"] = json!(path);
        &rebound
    } else {
        plugin
    };
    let reader = reader.unwrap_or(&projects::no_factory);
    if version_check.is_some() {
        sources::resolve_with_project_versions(data, input, &registry["settings"], reader, version_check)
    } else {
        sources::resolve_with_projects(data, input, &registry["settings"], reader)
    }
}

/// Publish the verified archive and the user's target selection in one registry revision.
/// Every embedded variant is discoverable, including those without a selected target.
pub fn save_project_install(
    data: &Path, id: &str, name: &str, file: &Path, build: &projects::VerifiedBuild,
    selected: &[(&str, &str)],
) -> Result<Value> {
    let (_lock, mut registry) = locked_registry(data)?;
    ensure!(projects::listed_path(&registry, id).map(Path::new) == Some(file),
        "The listed project changed. Open the project again.");
    ensure!(projects::file_digest(file)? == build.digest,
        "The project file changed. Open the project again.");
    let old = registry["plugins"].as_array().context("plugins")?.iter().find(|p| p["id"] == id);
    ensure!(old.is_none_or(|plugin| plugin["project"] == id),
        "A plugin named {id} is already in your list and is not this project's; remove it first");
    let draft = old.cloned().unwrap_or_else(|| json!({
        "id":id,"project":id,"name":name,"source":file,"policy":"head","pinned_version":"",
        "targets":[],"distributions":[]
    }));
    let mut plugin = resolve_plugin(data, &registry, &draft, Some(&|_, _| Ok(build.clone())))?;
    let offered = plugin["resolved_project"]["harnesses"].as_array().context("Missing archive variants")?;
    let managed = registry["targets"].as_array().context("targets")?;
    let mut targets = vec![];
    for &(target, harness) in selected {
        ensure!(managed.iter().any(|t| t["id"] == target && t["harness"] == harness && t["enabled"] == true),
            "The selected harness {target} changed. Open the project again.");
        ensure!(offered.iter().any(|h| h == harness), "This project's build has no adapter for {harness}");
        targets.push(json!(target));
    }
    for held in draft["targets"].as_array().into_iter().flatten() {
        if managed.iter().any(|t| t["id"] == *held && t["enabled"] != true) {
            targets.push(held.clone());
        }
    }
    plugin["targets"] = json!(targets);
    validate_plugin(&plugin, &registry)?;
    upsert(&mut registry["plugins"], plugin.clone())?;
    save_registry(data, &mut registry)?;
    log(data, "save_plugin", "complete", "The project's builds and the harnesses it installs on are saved.")?;
    Ok(plugin)
}

/// Keep previously installed copies while preventing an unverified archive update from applying
/// an old cached variant. A successful check (or a change of source) clears this refusal.
fn remember_archive_error(plugin: &mut Value, error: &anyhow::Error) -> bool {
    if error.downcast_ref::<sources::ProjectSource>().is_none()
        && !plugin["resolved_project"].is_object() && !plugin["project_source_error"].is_string()
    {
        return false;
    }
    let reason = format!("{error:#}");
    if plugin["project_source_error"].as_str() == Some(reason.as_str()) {
        return false;
    }
    plugin["project_source_error"] = json!(reason);
    true
}

fn load_registry(root: &Path) -> Result<Value> {
    let path = root.join("registry.json");
    let mut v = if path.exists() {
        let v = read(&path)?;
        ensure!(
            v["schema"] == 1
                && v["revision"].is_u64()
                && v["plugins"].is_array()
                && v["targets"].is_array()
                && v["settings"].is_object(),
            "Unsupported or corrupt registry schema"
        );
        v
    } else {
        json!({"schema":1,"revision":0,"plugins":[],"targets":[],"projects":[],"settings":{"auto_sync":false,"interval_minutes":60,"agent":"claude-code","python":"python","factory_path":""}})
    };
    // A setting added after registries were first written starts at its default.
    for (key, default) in [
        ("close_to_tray", true),
        ("auto_install_update", true),
        ("auto_restore", true),
        ("auto_remove_unlisted", false),
    ] {
        if v["settings"].get(key).is_none() {
            v["settings"][key] = json!(default);
        }
    }
    // The AI engine: an older registry has only `agent`, which becomes its harness. The list of
    // projects starts empty. Neither is written until the next save.
    ai::migrate(&mut v["settings"]);
    if !v["projects"].is_array() {
        v["projects"] = json!([]);
    }
    Ok(v)
}
fn checked_plugin_ids(registry: &Value, payload: &Value) -> Result<Option<BTreeSet<String>>> {
    let Some(value) = payload.get("plugin_ids") else { return Ok(None) };
    let plugins = registry["plugins"].as_array().context("plugins")?;
    let mut selected = BTreeSet::new();
    for wanted in value.as_array().context("plugin_ids must be an array")? {
        let wanted = wanted.as_str().context("A plugin id must be a string")?;
        id(wanted)?;
        ensure!(plugins.iter().any(|plugin| plugin["id"] == wanted), "Plugin not found: {wanted}");
        selected.insert(wanted.to_owned());
    }
    Ok(Some(selected))
}

fn revision(reg: &Value, payload: &Value) -> Result<()> {
    ensure!(
        payload["revision"].as_u64() == reg["revision"].as_u64(),
        "Registry revision changed; refresh before saving"
    );
    Ok(())
}
fn receipt_key(target_id: &str, plugin_id: &str) -> String {
    serde_json::to_string(&[target_id, plugin_id]).expect("Two IDs serialize to JSON")
}
fn receipt_for<'a>(receipts: &'a Value, target_id: &str, plugin_id: &str, component: Option<&str>) -> Option<&'a Value> {
    receipts
        .as_object()?
        .values()
        .find(|r| r["target_id"] == target_id && r["plugin_id"] == plugin_id && r["component"].as_str() == component)
}
/// The digest of the copy a person already has: its folder, hashed as Muro hashes the build it
/// installs. An entry with no folder (a Codex copy outside the cache Muro reads) gives none, and the
/// plan then takes the copy for an older one and updates it.
fn installed_digest(entry: &Value) -> String {
    entry["path"]
        .as_str()
        .map(Path::new)
        .filter(|path| path.is_dir())
        .and_then(|path| tree_hash(path).ok())
        .unwrap_or_default()
}
/// The installation a new plugin of the list takes over (`adopt`: `target_id` and `native_id`):
/// the receipt that binds the plugin to it, written as an install by Muro leaves it, with the
/// version and digest of the copy that is there. The next plan then finds the plugin installed:
/// nothing to do when the copy is the build, an update when it is not, never a second copy.
/// Refused when the target is not in the registry or cannot be read, when nothing with that id
/// is installed there, when it belongs to a plugin of the list already, when the harness records
/// it without its files, or when the plugin is not a new one that lists the target. Returns the
/// receipt's key; the caller saves the plugin.
fn adopt_installation(
    root: &Path,
    registry: &Value,
    receipts: &mut Value,
    plugin: &Value,
    adopt: &Value,
) -> Result<String> {
    ensure!(
        adopt.is_object(),
        "adopt must be an object with target_id and native_id"
    );
    let target_id = str_field(adopt, "target_id")?;
    let native_id = str_field(adopt, "native_id")?;
    let plugin_id = str_field(plugin, "id")?;
    ensure!(
        !registry["plugins"]
            .as_array()
            .context("plugins")?
            .iter()
            .any(|p| p["id"] == plugin["id"]),
        "An installation is adopted by a plugin that is being added; {plugin_id} is in the list already"
    );
    let target = registry["targets"]
        .as_array()
        .context("targets")?
        .iter()
        .find(|t| t["id"] == target_id)
        .context("Target not found")?;
    let name = text(&target["name"]);
    ensure!(
        plugin["targets"]
            .as_array()
            .context("targets")?
            .contains(&json!(target_id)),
        "The plugin must list {name} to adopt an installation there"
    );
    let scanned = scan_inventories(root, &[target], receipts)?;
    let inventory = &scanned[0];
    ensure!(
        inventory["complete"] == true,
        "{name} could not be read: {}",
        text(&inventory["error"])
    );
    let entry = inventory["plugins"]
        .as_array()
        .context("inventory plugins")?
        .iter()
        .find(|i| i["id"] == native_id)
        .with_context(|| format!("{native_id} is not installed on {name}"))?;
    ensure!(
        entry["managed"] != true,
        "{native_id} already belongs to {} on {name}",
        text(&entry["registry_id"])
    );
    // A harness that records a copy whose files are gone cannot hand it to the list: the receipt
    // would describe a folder that is not there.
    ensure!(
        entry["present"] != false,
        "{native_id} has no files on {name}; reinstall it there or remove it"
    );
    let receipt = adopted_receipt(root, target_id, plugin, entry)?;
    let key = receipt_key(target_id, plugin_id);
    let all = receipts.as_object_mut().context("receipts")?;
    // A legacy delimiter key for this pair goes, as at an install.
    all.retain(|_, r| r["target_id"] != target_id || r["plugin_id"] != plugin_id || !r["component"].is_null());
    all.insert(key.clone(), receipt);
    write(&root.join("receipts.json"), receipts)?;
    Ok(key)
}
/// The receipt that binds `plugin` to `entry`, a copy on `target_id` that Muro did not install for
/// it: written as an install by Muro leaves it, with the version and digest of the copy that is there,
/// and marked adopted (a copy the person switched off is not switched on again).
fn adopted_receipt(root: &Path, target_id: &str, plugin: &Value, entry: &Value) -> Result<Value> {
    Ok(json!({"target_id":target_id,"plugin_id":plugin["id"],"native_id":entry["id"],
        "version":entry["version"],"digest":installed_digest(entry),"path":entry["path"],
        "custom_instructions_digest":instructions::read(root, plugin)?.digest(),
        "adopted":true}))
}
/// `take_over {plugin_id, target_id, name}`: the copy installed on the target under the native name
/// `name` (`plugin_name` of its inventory entry) becomes the plugin's, so the next plan replaces it with
/// the plugin's build (an update) instead of installing a second copy of the same plugin beside it. The
/// copy may be one the person installed, or one another plugin of the list holds: that plugin then lets
/// the target go, since one copy has one owner. The plugin must list the target. Nothing changes, and
/// `false` is returned, when the harness cannot be read, the plugin has a copy of its own there or no
/// copy of that name is there with its files. The caller saves the registry and the receipts.
fn take_over(root: &Path, registry: &mut Value, receipts: &mut Value, payload: &Value) -> Result<bool> {
    let plugin_id = str_field(payload, "plugin_id")?;
    let target_id = str_field(payload, "target_id")?;
    let name = str_field(payload, "name")?;
    let target = registry["targets"]
        .as_array()
        .context("targets")?
        .iter()
        .find(|t| t["id"] == target_id)
        .cloned()
        .context("Target not found")?;
    let scanned = scan_inventories(root, &[&target], receipts)?;
    let inventory = &scanned[0];
    // A harness that cannot be read has its blocker in the next plan; once it reads, installing the
    // project there again takes the copy over.
    if inventory["complete"] != true {
        return Ok(false);
    }
    let entries = inventory["plugins"].as_array().context("inventory plugins")?;
    claim(root, registry, receipts, plugin_id, target_id, name, entries)
}
/// What `take_over` does with the entries of the target's inventory, as `native::inventory` gives them.
fn claim(
    root: &Path,
    registry: &mut Value,
    receipts: &mut Value,
    plugin_id: &str,
    target_id: &str,
    name: &str,
    entries: &[Value],
) -> Result<bool> {
    let plugin = registry["plugins"]
        .as_array()
        .context("plugins")?
        .iter()
        .find(|p| p["id"] == plugin_id)
        .cloned()
        .with_context(|| format!("{plugin_id} is not in your list"))?;
    let label = registry["targets"]
        .as_array()
        .context("targets")?
        .iter()
        .find(|t| t["id"] == target_id)
        .map(|t| text(&t["name"]))
        .context("Target not found")?;
    ensure!(
        plugin["targets"].as_array().context("targets")?.contains(&json!(target_id)),
        "{} must list {label} to take over the copy there",
        text(&plugin["name"])
    );
    if entries.iter().any(|e| e["registry_id"] == plugin_id && e["component"].is_null()) {
        return Ok(false);
    }
    let Some(entry) = entries
        .iter()
        .find(|e| e["plugin_name"] == name && e["present"] != false)
    else {
        return Ok(false);
    };
    if let Some(owner) = entry["registry_id"].as_str() {
        for other in registry["plugins"].as_array_mut().context("plugins")? {
            if other["id"] == owner {
                if let Some(targets) = other["targets"].as_array_mut() {
                    targets.retain(|t| t.as_str() != Some(target_id));
                }
            }
        }
    }
    let receipt = adopted_receipt(root, target_id, &plugin, entry)?;
    let all = receipts.as_object_mut().context("receipts")?;
    // The old owner's receipt for the copy goes, and so does any older one of the plugin there.
    all.retain(|_, r| {
        r["target_id"] != target_id || (r["native_id"] != entry["id"] && (r["plugin_id"] != plugin_id || !r["component"].is_null()))
    });
    all.insert(receipt_key(target_id, plugin_id), receipt);
    Ok(true)
}
/// A job that read a plugin's custom instructions before it ran records its result only while
/// the folder still holds what it read: `expected` is the digest it took.
fn instructions_unchanged(root: &Path, plugin: &Value, expected: &Value) -> Result<()> {
    ensure!(
        expected.as_str() == Some(instructions::read(root, plugin)?.digest().as_str()),
        "custom-instructions changed during adaptation; regenerate before recording"
    );
    Ok(())
}
/// The distributions of a plugin once an adaptation for the harness `asked` has built `adapters`
/// (`harness`, `path`), in the order given. A harness takes the adapter when it is the one asked
/// for, when the plugin has no distribution for it, or when its distribution is an earlier
/// adaptation (`origin` `muro`); any other distribution, one found in the source or entered by a
/// person, is left as it is. The adapter replaces a distribution in its place and is added at the
/// end otherwise. `revision` is the upstream revision the adaptation was made from and `digest` the
/// custom instructions it read.
pub fn merged_distributions(
    current: &[Value],
    adapters: &[Value],
    asked: &str,
    version: &str,
    revision: &Value,
    digest: &str,
) -> Vec<Value> {
    let mut all = current.to_vec();
    for adapter in adapters {
        let harness = &adapter["harness"];
        let existing = all.iter().position(|d| d["harness"] == *harness);
        let takes = harness.as_str() == Some(asked)
            || existing.is_none_or(|at| all[at]["origin"] == "muro");
        if !takes {
            continue;
        }
        let built = json!({"harness":harness,"path":adapter["path"],"version":version,"origin":"muro",
            "source_revision":revision,"custom_instructions_digest":digest});
        match existing {
            Some(at) => all[at] = built,
            None => all.push(built),
        }
    }
    all
}
/// Plugin entries as a check compares them: the time of the check itself is not a change.
fn without_check_times(plugins: &Value) -> Value {
    let mut plugins = plugins.clone();
    for plugin in plugins.as_array_mut().into_iter().flatten() {
        if let Some(entry) = plugin.as_object_mut() {
            entry.remove("last_checked");
        }
    }
    plugins
}
fn save_registry(root: &Path, reg: &mut Value) -> Result<()> {
    reg["revision"] = json!(reg["revision"].as_u64().context("revision")? + 1);
    write(&root.join("registry.json"), reg)
}
fn upsert(list: &mut Value, item: Value) -> Result<()> {
    let list = list.as_array_mut().context("Expected array")?;
    if let Some(i) = list.iter().position(|v| v["id"] == item["id"]) {
        list[i] = item
    } else {
        list.push(item)
    }
    Ok(())
}
fn validate_plugin(p: &Value, reg: &Value) -> Result<()> {
    id(str_field(p, "id")?)?;
    for k in ["name", "source", "pinned_version"] {
        str_field(p, k)?;
    }
    ensure!(
        !str_field(p, "name")?.trim().is_empty(),
        "Plugin name is required"
    );
    ensure!(
        !str_field(p, "source")?.trim().is_empty(),
        "Source is required"
    );
    ensure!(
        matches!(str_field(p, "policy")?, "pinned" | "stable" | "head"),
        "Invalid update policy"
    );
    if p["policy"] == "pinned" {
        ensure!(
            !str_field(p, "pinned_version")?.is_empty(),
            "Pinned version is required"
        );
    }
    let targets = p["targets"]
        .as_array()
        .context("targets must be an array")?;
    for t in targets {
        ensure!(
            reg["targets"]
                .as_array()
                .context("targets")?
                .iter()
                .any(|r| r["id"] == *t),
            "Unknown target {t}"
        );
    }
    let ds = p["distributions"]
        .as_array()
        .context("distributions must be an array")?;
    let mut seen = std::collections::HashSet::new();
    for d in ds {
        let h = str_field(d, "harness")?;
        ensure!(seen.insert(h), "Duplicate distribution for {h}");
        str_field(d, "version")?;
        let path = Path::new(str_field(d, "path")?);
        ensure!(path.is_absolute(), "Distribution path must be absolute");
    }
    Ok(())
}
fn validate_target(t: &Value, reg: &Value) -> Result<()> {
    id(str_field(t, "id")?)?;
    for k in ["name", "harness", "executable"] {
        str_field(t, k)?;
    }
    let harness = str_field(t, "harness")?;
    ensure!(native::supported(harness), "Unknown harness");
    ensure!(
        t["exclusive"].is_boolean() && t["enabled"].is_boolean(),
        "Target enabled/exclusive must be booleans"
    );
    let root = Path::new(str_field(t, "root")?);
    ensure!(
        root.is_absolute() && root.is_dir(),
        "Choose an existing absolute configuration directory"
    );
    ensure!(
        !root.is_symlink(),
        "Linked configuration roots are not supported"
    );
    if harness == "antigravity" {
        native::antigravity_home(root)?;
    }
    let canonical = root.canonicalize()?;
    for other in reg["targets"].as_array().context("targets")? {
        if other["id"] == t["id"] {
            continue;
        }
        let p = Path::new(str_field(other, "root")?).canonicalize()?;
        ensure!(
            !(canonical.starts_with(&p) || p.starts_with(&canonical)),
            "Target configuration directories overlap"
        );
    }
    Ok(())
}
/// Native commands read different profiles. Keep the number of child processes bounded
/// and the result in registry order, since the plan fingerprints this array.
fn scan_inventories(root: &Path, targets: &[&Value], receipts: &Value) -> Result<Value> {
    const PARALLEL_TARGETS: usize = 4;
    let mut inventories = Vec::with_capacity(targets.len());
    for batch in targets.chunks(PARALLEL_TARGETS) {
        if let [target] = batch {
            inventories.push(native::inventory(target, receipts));
            continue;
        }
        std::thread::scope(|scope| -> Result<()> {
            let workers: Vec<_> = batch
                .iter()
                .map(|&target| scope.spawn(move || native::inventory(target, receipts)))
                .collect();
            for worker in workers {
                let observed = worker.join().map_err(|_| anyhow::anyhow!("Inventory worker stopped"))?;
                inventories.push(observed);
            }
            Ok(())
        })?;
    }
    cache_inventories(root, targets.iter().copied().zip(&inventories))?;
    Ok(Value::Array(inventories))
}

fn cache_inventories<'a>(
    root: &Path,
    inventories: impl IntoIterator<Item = (&'a Value, &'a Value)>,
) -> Result<()> {
    let mut inventories = inventories.into_iter().peekable();
    if inventories.peek().is_none() {
        return Ok(());
    }
    let mut cache = inventory_cache(root);
    let entries = cache.as_object_mut().context("inventory cache")?;
    for (target, inventory) in inventories {
        let mut entry = inventory.clone();
        entry["target_hash"] = json!(hash(target));
        entries.insert(str_field(target, "id")?.to_owned(), entry);
    }
    write(&root.join("inventory.json"), &cache)
}

// Observations are rebuildable. A damaged cache is an unscanned inventory, not a corrupt
// harness configuration. The next fresh scan rewrites it under the registry writer lock.
fn inventory_cache(root: &Path) -> Value {
    optional(&root.join("inventory.json"))
        .ok()
        .filter(Value::is_object)
        .unwrap_or_else(|| json!({}))
}

/// Until an apply is verified, a snapshot must not claim that the pre-apply state
/// still exists. The registry writer lock serializes every inventory cache update.
fn forget_inventories<'a>(root: &Path, ids: impl IntoIterator<Item = &'a str>) -> Result<()> {
    let path = root.join("inventory.json");
    let mut cache = inventory_cache(root);
    let entries = cache.as_object_mut().context("inventory cache")?;
    let before = entries.len();
    for id in ids {
        entries.remove(id);
    }
    if entries.len() < before {
        write(&path, &cache)?;
    }
    Ok(())
}

fn inventories(root: &Path, reg: &Value, receipts: &Value, fresh: bool) -> Result<Value> {
    let targets = reg["targets"].as_array().context("targets")?;
    if fresh {
        return scan_inventories(root, &targets.iter().collect::<Vec<_>>(), receipts);
    }
    let cache = inventory_cache(root);
    let mut results = Vec::with_capacity(targets.len());
    for target in targets {
        let tid = str_field(target, "id")?;
        let inventory = if matches!(target["harness"].as_str(), Some("claude-code" | "codex" | "hermes" | "antigravity" | "deepseek")) {
            match cache.get(tid).filter(|v| v["target_hash"] == hash(target)) {
                Some(cached) => {
                    let mut inventory = cached.clone();
                    native::bind_receipts(&mut inventory, tid, receipts);
                    inventory
                }
                None => json!({"target_id":tid,"complete":false,"supported":true,"unscanned":true,
                    "error":format!("Check now to inspect plugins on {}", text(&target["name"])),
                    "plugins":[],"fingerprint":""}),
            }
        } else {
            // OpenCode and Pi read the local configuration, including external edits, without a subprocess.
            native::inventory(target, receipts)
        };
        results.push(inventory);
    }
    Ok(Value::Array(results))
}
fn display_snapshot(root: &Path) -> Result<Value> {
    match locked_registry(root) {
        Ok((_lock, registry)) => {
            let receipts = optional(&root.join("receipts.json"))?;
            snapshot(root, &registry, &receipts, false)
        }
        Err(error) if error.downcast_ref::<std::io::Error>().is_some_and(|cause| {
            cause.raw_os_error() == fs2::lock_contended_error().raw_os_error()
        }) => {
            let location = root.canonicalize()?;
            if let Ok(cache) = read(&root.join(DISPLAY_SNAPSHOT))
                && cache["location"] == json!(location)
                && cache["snapshot"]["registry"]["revision"].is_u64()
            {
                return Ok(cache["snapshot"].clone());
            }
            // A new data directory can open while its first check is already running.
            // Its registry is atomic on its own. Ownership and the plan wait for a complete read.
            Ok(json!({"registry":read_registry(root)?,"inventory":[],"activity":[],
                "custom_instructions":[],"sync":sync_status::unrecorded()}))
        }
        Err(error) => Err(error),
    }
}

/// Assemble and publish the display state while the registry writer lock is held.
fn snapshot(root: &Path, reg: &Value, receipts: &Value, fresh: bool) -> Result<Value> {
    let path = root.join("activity.json");
    let activity = if path.exists() {
        read(&path)?
    } else {
        json!([])
    };
    let inventory = inventories(root, reg, receipts, fresh)?;
    let mut sync = sync_status::load(root)?;
    let published = sync_status::current_plan(root, &sync, &reg["revision"]);
    let plan = if let Some(plan) = published {
        let inventory_hash = hash(&enabled_observations(reg, &inventory)?);
        if plan["inventory_hash"] == inventory_hash {
            plan
        } else {
            sync["observation"] = json!(format!("{}:{inventory_hash}", text(&sync["observation"])));
            sync["pending"] = Value::Null;
            sync["blockers"] = Value::Null;
            Value::Null
        }
    } else {
        Value::Null
    };
    sync["plan"] = plan;
    let result = json!({"registry":reg,"inventory":inventory,"activity":activity,
               "custom_instructions":instructions::states(root,reg),"sync":sync});
    let cache_path = root.join(DISPLAY_SNAPSHOT);
    if let Err(error) = (|| -> Result<()> {
        let cached = json!({"location":root.canonicalize()?,"snapshot":&result});
        if read(&cache_path).ok().as_ref() != Some(&cached) {
            write(&cache_path, &cached)?;
        }
        Ok(())
    })() {
        eprintln!("Could not cache the registry display snapshot: {error:#}");
    }
    Ok(result)
}

fn enabled_observations(reg: &Value, inventory: &Value) -> Result<Value> {
    let enabled = planned_targets(reg, None)?;
    let observed: Vec<Value> = inventory.as_array().context("inventory")?.iter()
        .filter(|entry| enabled.iter().any(|target| target["id"] == entry["target_id"]))
        .map(|entry| {
            let mut entry = entry.clone();
            if let Some(fields) = entry.as_object_mut() { fields.remove("target_hash"); }
            entry
        }).collect();
    Ok(json!(observed))
}
/// The revision, the settings and the sync state: what the tray and the worker need to know, and
/// nothing a full `snapshot` scans for.
fn status(root: &Path) -> Result<Value> {
    let registry = load_registry(root)?;
    Ok(
        json!({"revision":registry["revision"],"settings":registry["settings"],"sync":sync_status::load(root)?}),
    )
}
fn log(root: &Path, action: &str, status: &str, message: &str) -> Result<()> {
    let path = root.join("activity.json");
    let mut events = if path.exists() {
        read(&path)?
    } else {
        json!([])
    };
    let list = events.as_array_mut().context("Invalid activity log")?;
    list.push(event(action, status, message));
    if list.len() > ACTIVITY_LIMIT {
        list.drain(..list.len() - ACTIVITY_LIMIT);
    }
    write(&path, &events)
}
fn prepare(root: &Path, plugin: &Value, h: &str) -> Result<Value> {
    let ds = plugin["distributions"]
        .as_array()
        .context("distributions")?;
    let d = ds
        .iter()
        .find(|d| d["harness"] == h)
        .with_context(|| sources::missing(plugin, h))?;
    let custom_digest = instructions::ensure_distribution(root, plugin, d)?;
    let source = Path::new(str_field(d, "path")?);
    let expected = d["project_digest"].as_str().map(|_| {
        d["project_artifact_digest"].as_str().context("Check for updates to verify the project adapter again")
    }).transpose()?;
    if !source.is_dir() {
        ensure!(expected.is_none(), ProjectAdapterChanged);
        bail!("Distribution not found: {}", source.display());
    }
    let canonical_source = source.canonicalize()?;
    ensure!(
        !root.canonicalize()?.starts_with(&canonical_source),
        "Distribution cannot contain the registry data directory"
    );
    let project_digest = expected.map(|digest| checked_adapter_digest(source, digest)).transpose()?;
    let (name, version) = native::distribution_identity(h, source, d)?;
    if plugin["policy"] == "pinned" {
        if plugin["upstream_revision"].is_string() && plugin["upstream_version"] != "local" {
            ensure!(
                plugin["upstream_version"] == plugin["pinned_version"],
                "Resolved upstream does not match its pin"
            );
            ensure!(
                d["source_revision"] == plugin["upstream_revision"],
                "Distribution belongs to a different upstream revision; resolve or adapt again"
            );
        } else {
            ensure!(
                plugin["pinned_version"] == version,
                "Local distribution does not match pinned version"
            );
        }
    }
    if d["origin"] == "muro" {
        ensure!(
            d["source_revision"] == plugin["upstream_revision"],
            "AI adaptation is stale; regenerate for the current source revision"
        );
    }
    let digest = match project_digest {
        Some(digest) => digest,
        None => tree_hash(source)?,
    };
    cache_artifact(root, source, h, str_field(plugin, "id")?, &name, &version, &custom_digest, &digest)
}

#[derive(Debug)]
struct ProjectAdapterChanged;

impl std::fmt::Display for ProjectAdapterChanged {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Project adapter differs from its verified archive. Check for updates before applying")
    }
}

impl std::error::Error for ProjectAdapterChanged {}

fn checked_adapter_digest(source: &Path, expected: &str) -> Result<String> {
    let digest = tree_hash(source).context(ProjectAdapterChanged)?;
    ensure!(digest == expected, ProjectAdapterChanged);
    Ok(digest)
}

fn cache_artifact(root: &Path, source: &Path, h: &str, plugin_id: &str, name: &str, version: &str, custom_digest: &str, digest: &str) -> Result<Value> {
    let artifact = root.join("artifacts").join(digest).join("plugin");
    if artifact.exists() {
        ensure!(
            tree_hash(&artifact)? == digest,
            "Cached artifact is corrupt: {}",
            artifact.display()
        );
    } else {
        let parent = artifact.parent().context("artifact parent")?;
        fs::create_dir_all(parent)?;
        let tmp = tempfile::tempdir_in(parent)?;
        copy_tree(source, tmp.path())?;
        ensure!(
            tree_hash(tmp.path())? == digest,
            "Source changed during preparation"
        );
        fs::rename(tmp.path(), &artifact)?;
    }
    let native_id = native::native_id(h, plugin_id, name, &artifact)?;
    Ok(
        json!({"source":source,"source_path":artifact,"source_digest":digest,"path":artifact,"digest":digest,"name":name,"version":version,"native_id":native_id,
               "custom_instructions_digest":custom_digest}),
    )
}

/// A verified Hermes project can install two native plugins. Prepare both before proposing
/// either, and retain separate artifacts so a repair restores the exact packages installed.
fn install_artifacts(root: &Path, plugin: &Value, h: &str, receipts: &Value, tid: &str, reinstall: bool) -> Result<Vec<Value>> {
    let pid = str_field(plugin, "id")?;
    if let Some(main) = receipt_for(receipts, tid, pid, None)
        .filter(|r| reinstall && r["adopted"] != true && r["unverified"] != true)
    {
        let server = receipt_for(receipts, tid, pid, Some(native::HERMES_MCP));
        return std::iter::once(main).chain(server).map(|record| {
            instructions::ensure_distribution(root, plugin, record)?;
            let mut artifact = retained_artifact(root, record, h)?;
            if let Some(component) = record.get("component") {
                artifact["component"] = component.clone();
            }
            Ok(artifact)
        }).collect();
    }
    let main = prepare(root, plugin, h)?;
    let mut artifacts = vec![main];
    if h == "hermes" && let Some(distribution) = plugin["distributions"].as_array().into_iter().flatten()
        .find(|d| d["harness"] == h && d["project_digest"].is_string())
    {
        let main = &artifacts[0];
        let source = Path::new(str_field(main, "source")?).parent().context("Hermes adapter parent")?.join(native::HERMES_MCP);
        let expected = distribution["project_companion_digest"].as_str();
        ensure!(source.try_exists()? == expected.is_some(), ProjectAdapterChanged);
        if let Some(expected) = expected {
            let digest = checked_adapter_digest(&source, expected)?;
            let version = str_field(main, "version")?;
            let record = json!({"component":native::HERMES_MCP,"version":version});
            let (name, _) = native::distribution_identity(h, &source, &record)?;
            ensure!(name == format!("{}-mcp", str_field(main, "name")?), "The Hermes MCP package belongs to another plugin");
            let mut server = cache_artifact(root, &source, h, pid, &name, version, str_field(main, "custom_instructions_digest")?, &digest)?;
            server["component"] = json!(native::HERMES_MCP);
            artifacts.push(server);
        }
    }
    Ok(artifacts)
}

fn stable_archive(plugin: &Value) -> bool {
    plugin["policy"] == "stable"
        && plugin["resolved_project"]["version"].is_string()
        && plugin["project_source_error"].is_null()
}

fn targets_have_archive_version(
    root: &Path, registry: &Value, plugin: &Value, receipts: &Value, observed: &Value, only: Option<&str>,
) -> bool {
    stable_archive(plugin) && registry["targets"].as_array().into_iter().flatten()
        .filter(|target| target["enabled"] == true
            && only.is_none_or(|id| target["id"] == id)
            && plugin["targets"].as_array().is_some_and(|ids| ids.contains(&target["id"])))
        .all(|target| observed.as_array().into_iter().flatten()
            .find(|inventory| inventory["target_id"] == target["id"])
            .and_then(|inventory| installed_stable_artifact(root, target, plugin, inventory, receipts))
            .is_some())
}

/// A current stable installation already has a verified receipt. Only reuse its metadata when
/// the same native identity and version need no operation. An operation always prepares its bytes.
fn installed_stable_artifact(
    root: &Path, target: &Value, plugin: &Value, inventory: &Value, receipts: &Value,
) -> Option<Value> {
    if plugin["policy"] != "stable" || !plugin["project_source_error"].is_null() || inventory["complete"] != true {
        return None;
    }
    let (harness, tid, pid) = (target["harness"].as_str()?, target["id"].as_str()?, plugin["id"].as_str()?);
    let build = plugin["distributions"].as_array()?.iter().find(|d| d["harness"] == harness)?;
    if build["origin"] != "native" || (harness == "hermes" && (build["project_companion_digest"].is_string()
        || receipt_for(receipts, tid, pid, Some(native::HERMES_MCP)).is_some()))
    {
        return None;
    }
    let receipt = receipt_for(receipts, tid, pid, None)?;
    if receipt["adopted"] == true || receipt["unverified"] == true || receipt["version"] != build["version"] {
        return None;
    }
    let previous = inventory["plugins"].as_array()?.iter().find(|row| row["registry_id"] == pid
        && row["component"].is_null() && row["id"] == receipt["native_id"])?;
    if previous["version"] != build["version"] || previous["path"].as_str()
        .is_some_and(|path| !path.is_empty() && !Path::new(path).is_dir())
    {
        return None;
    }
    let digest = receipt["digest"].as_str()?;
    let path = Path::new(receipt["path"].as_str()?);
    let source = Path::new(build["path"].as_str()?);
    if !path.is_dir() || !path.canonicalize().ok()?.starts_with(root.join("artifacts").canonicalize().ok()?) {
        return None;
    }
    let (name, version) = native::distribution_identity(harness, source, build).ok()?;
    let native_id = native::native_id(harness, pid, &name, path).ok()?;
    let custom = instructions::ensure_distribution(root, plugin, build).ok()?;
    if receipt["name"] != name || receipt["native_id"] != native_id || receipt["custom_instructions_digest"] != custom {
        return None;
    }
    let owned_artifacts = root.join("artifacts").canonicalize().ok()?;
    let (source_path, source_digest) =
        if receipt.get("source_path").is_none() && receipt.get("source_digest").is_none() {
            (path, digest)
        } else {
            let sp = Path::new(receipt["source_path"].as_str()?);
            let sd = receipt["source_digest"].as_str()?;
            if !sp.is_dir()
                || !sp
                    .canonicalize()
                    .ok()
                    .is_some_and(|c| c.starts_with(&owned_artifacts))
            {
                return None;
            }
            (sp, sd)
        };
    let artifact = json!({
        "source": source,
        "source_path": source_path,
        "source_digest": source_digest,
        "path": path,
        "version": version,
        "name": name,
        "digest": digest,
        "native_id": native_id,
        "custom_instructions_digest": custom,
    });
    install_operation(target, plugin, inventory, &artifact, Some(previous), receipt, false)
        .is_none().then_some(artifact)
}

/// The installation must contain the planned bytes. The tree hash excludes Git's bookkeeping.
fn installed_files_match(entry: &Value, artifact: &Value) -> bool {
    let Some(path) = entry["path"].as_str().filter(|p| !p.is_empty()) else { return false };
    tree_hash(Path::new(path)).is_ok_and(|digest| artifact["digest"] == digest)
}
fn retained_artifact(root: &Path, receipt: &Value, harness: &str) -> Result<Value> {
    let path = Path::new(str_field(receipt, "path")?);
    let owned = root.join("artifacts").canonicalize()?;
    ensure!(
        path.canonicalize()?.starts_with(&owned),
        "Recorded artifact is outside the registry cache"
    );
    let digest = str_field(receipt, "digest")?;
    ensure!(
        tree_hash(path)? == digest,
        "Recorded artifact is missing or changed"
    );
    // A receipt written before receipts kept the name has a plugin whose manifest names it.
    let (name, version) = native::distribution_identity(harness, path, receipt)
        .context("Recorded artifact version changed")?;
    let (source_path, source_digest) =
        if receipt.get("source_path").is_none() && receipt.get("source_digest").is_none() {
            (path, digest)
        } else {
            let sp = Path::new(str_field(receipt, "source_path")?);
            let sd = str_field(receipt, "source_digest")?;
            ensure!(
                sp.is_dir()
                    && sp
                        .canonicalize()
                        .ok()
                        .is_some_and(|c| c.starts_with(&owned))
                    && tree_hash(sp)? == sd,
                "Recorded base artifact is missing or changed"
            );
            (sp, sd)
        };
    Ok(
        json!({"source":source_path,"source_path":source_path,"source_digest":source_digest,"path":path,"digest":digest,"name":name,"version":version,"native_id":str_field(receipt,"native_id")?,"retained":true,
               "custom_instructions_digest":receipt["custom_instructions_digest"]}),
    )
}
/// The optional `target_id` of a `plan` or `check` payload.
fn only_target(payload: &Value) -> Result<Option<&str>> {
    match &payload["target_id"] {
        Value::Null => Ok(None),
        v => Ok(Some(v.as_str().context("target_id must be a string")?)),
    }
}
/// The targets a plan compares: every enabled target, or only the one named.
fn planned_targets<'a>(reg: &'a Value, only: Option<&str>) -> Result<Vec<&'a Value>> {
    if let Some(tid) = only { return Ok(vec![enabled_target(reg, tid)?]); }
    Ok(reg["targets"].as_array().context("targets")?.iter().filter(|t| t["enabled"] == true).collect())
}
fn enabled_target<'a>(reg: &'a Value, tid: &str) -> Result<&'a Value> {
    let target = reg["targets"].as_array().context("targets")?.iter()
        .find(|t| t["id"] == tid)
        .context("Target not found")?;
    ensure!(target["enabled"] == true, "Target is disabled");
    Ok(target)
}
/// Calculates a plan, stores it for `apply` and records the check. `errors` is the number of
/// sources the `check` behind it could not resolve; a plan alone has none to report.
fn check_plan(
    root: &Path,
    reg: &Value,
    receipts: &Value,
    (only, plugin_id, reinstall): (Option<&str>, Option<&str>, Option<&str>),
    sources: Option<(Option<&BTreeSet<String>>, &[String])>,
    observed: Option<Value>,
    reader: Option<&projects::ProjectReader<'_>>,
) -> Result<Value> {
    if let Some(pid) = plugin_id {
        // A reinstall of one plugin may name no harness: it covers every harness the plugin is on.
        let tid = match only {
            Some(tid) => Some(tid),
            None if reinstall == Some(pid) => None,
            None => anyhow::bail!("A plugin install needs a target_id"),
        };
        let plugin = reg["plugins"].as_array().context("plugins")?.iter()
            .find(|p| p["id"] == pid).context("Plugin not found")?;
        if let Some(tid) = tid {
            ensure!(plugin["targets"].as_array().context("plugin targets")?.iter().any(|id| id == tid),
                    "Select this harness for the plugin before installing it");
        }
        ensure!(reinstall.is_none_or(|requested| requested == pid), "Reinstall must name the selected plugin");
    }
    // Compare all desired native identities on this harness before narrowing the saved operations.
    // Otherwise two plugins that claim the same installation could both pass the scoped check.
    let mut plan = plan(root, reg, receipts, (only, plugin_id, reinstall), observed, reader)?;
    if let Some(pid) = plugin_id {
        plan["operations"].as_array_mut().context("operations")?.retain(|op|
            (op["plugin_id"] == pid || op["fleet_reconcile"] == true)
                && matches!(op["kind"].as_str(), Some("install" | "activate" | "update" | "reinstall")));
        plan["plugin_id"] = json!(pid);
    }
    persist_plan(root, reg, &plan, (only, plugin_id, reinstall), sources)?;
    Ok(plan)
}

fn persist_plan(
    root: &Path, reg: &Value, plan: &Value,
    (only, plugin_id, reinstall): (Option<&str>, Option<&str>, Option<&str>),
    sources: Option<(Option<&BTreeSet<String>>, &[String])>,
) -> Result<()> {
    write(
        &root
            .join("plans")
            .join(format!("{}.json", str_field(&plan, "id")?)),
        &plan,
    )?;
    if plugin_id.is_none() {
        let checked = planned_targets(reg, only)?
            .into_iter()
            .map(|t| str_field(t, "id"))
            .collect::<Result<Vec<_>>>()?;
        sync_status::record_check(root, &plan, &checked, only.is_none() && reinstall.is_none(), sources)?;
    }
    prune_saved_plans(root, str_field(&plan, "id")?);
    Ok(())
}

const PLAN_HISTORY_LIMIT: usize = 128;

fn prune_saved_plans(root: &Path, newest: &str) {
    let current = sync_status::load(root).unwrap_or_default();
    let published = current["plan_id"].as_str().unwrap_or("");
    let Ok(entries) = fs::read_dir(root.join("plans")) else { return };
    let mut prior = Vec::new();
    for entry in entries.flatten() {
        let path = entry.path();
        let Some(stem) = path.file_stem().and_then(|stem| stem.to_str()) else { continue };
        if path.extension().and_then(|ext| ext.to_str()) != Some("json")
            || uuid::Uuid::parse_str(stem).is_err() || !entry.file_type().is_ok_and(|ty| ty.is_file())
            || stem == newest || stem == published
        {
            continue;
        }
        let modified = entry.metadata().and_then(|meta| meta.modified())
            .unwrap_or(std::time::UNIX_EPOCH);
        prior.push((modified, path));
    }
    let protected = if newest == published || published.is_empty() { 1 } else { 2 };
    let excess = prior.len().saturating_sub(PLAN_HISTORY_LIMIT - protected);
    if excess == 0 { return; }
    prior.sort_unstable();
    for (_, path) in prior.into_iter().take(excess) {
        let _ = fs::remove_file(path);
    }
}
/// A value as a person reads it in a message: a string without its JSON quotes.
fn text(value: &Value) -> String {
    value.as_str().map_or_else(|| value.to_string(), str::to_owned)
}

/// Soft skill-exposure budget per harness: a sync that raises a harness's count above it emits a non-blocking surface warning.
/// Grounded in empirical skill dilution findings (6 -> 25 skills drops compliance by 11.7 pp).
const SKILL_SURFACE_WARNING_THRESHOLD: usize = 15;

/// Names as a sentence holds them: "A", "A and B", "A, B and C".
fn name_list<S: AsRef<str>>(names: &[S]) -> String {
    let names: Vec<&str> = names.iter().map(|name| name.as_ref()).collect();
    match names.split_last() {
        Some((last, rest)) if !rest.is_empty() => format!("{} and {last}", rest.join(", ")),
        Some((only, _)) => (*only).to_owned(),
        None => String::new(),
    }
}

/// What a plan does to the skills one harness exposes: its name, the count now and after, and which plugins add how many.
struct SurfaceLine {
    target_name: String,
    installed: usize,
    total: usize,
    adds: String,
}

/// The surface warnings in words, one for the harnesses that go from the same count to the same count through the
/// same plugins (a list synced to three harnesses is one fact, not three), in the order the harnesses were read:
/// the change, which plugins bring it (the ones to decide about, not the whole list), what it costs and what lowers it.
fn surface_messages(lines: &[SurfaceLine]) -> Vec<String> {
    let mut groups: Vec<(usize, usize, &str, Vec<&str>)> = vec![];
    for line in lines {
        match groups.iter_mut().find(|(installed, total, adds, _)| {
            *installed == line.installed && *total == line.total && *adds == line.adds.as_str()
        }) {
            Some((_, _, _, names)) => names.push(line.target_name.as_str()),
            None => groups.push((line.installed, line.total, line.adds.as_str(), vec![line.target_name.as_str()])),
        }
    }
    groups
        .into_iter()
        .map(|(installed, total, adds, names)| {
            let who = if names.len() > 1 { format!("{} each go", name_list(&names)) } else { format!("{} goes", name_list(&names)) };
            let adds = if adds.is_empty() { String::new() } else { format!(": {adds}") };
            format!(
                "{who} from {installed} to {total} skills{adds}. Above {SKILL_SURFACE_WARNING_THRESHOLD} a host picks the right skill less often. Sync fewer plugins to a harness, or harmonize a package into fewer, wider entries."
            )
        })
        .collect()
}

fn is_regular_file(path: &Path) -> bool {
    fs::symlink_metadata(path).is_ok_and(|meta| meta.file_type().is_file())
}

fn is_real_dir(path: &Path) -> bool {
    fs::symlink_metadata(path).is_ok_and(|meta| meta.file_type().is_dir())
}

fn read_replaces_file(path: &Path, out: &mut BTreeSet<String>) {
    if !is_regular_file(path) {
        return;
    }
    let Ok(bytes) = fs::read(path) else { return };
    let Ok(doc) = serde_json::from_slice::<Value>(&bytes) else { return };
    for entry in doc["plugin"]["replaces"].as_array().into_iter().flatten() {
        if let Some(name) = entry.as_str().map(str::trim).filter(|s| !s.is_empty()) {
            out.insert(name.to_ascii_lowercase());
        }
    }
}

fn artifact_replaces(artifact_dir: &Path) -> BTreeSet<String> {
    let mut found = BTreeSet::new();
    read_replaces_file(&artifact_dir.join("sources.json"), &mut found);
    let skills_dir = artifact_dir.join("skills");
    if is_real_dir(&skills_dir)
        && let Ok(entries) = fs::read_dir(&skills_dir)
    {
        for entry in entries.flatten() {
            if entry.file_type().is_ok_and(|kind| kind.is_dir()) {
                read_replaces_file(&entry.path().join("sources.json"), &mut found);
            }
        }
    }
    found
}

fn skill_frontmatter(dir: &Path) -> Option<serde_yaml::Value> {
    let text = fs::read_to_string(dir.join("SKILL.md")).ok()?;
    let mut lines = text.lines();
    if lines.next()? != "---" {
        return None;
    }
    let mut yaml = String::new();
    for line in lines {
        if line.trim_end() == "---" {
            return serde_yaml::from_str(&yaml).ok();
        }
        yaml.push_str(line);
        yaml.push('\n');
    }
    None
}

/// A skill the selected harness keeps out of the model's choices is outside its skill budget (ADR-0044).
fn user_only_skill(harness: &str, dir: &Path) -> bool {
    match harness {
        "codex" => fs::read(dir.join("agents").join("openai.yaml"))
            .ok()
            .and_then(|yaml| serde_yaml::from_slice::<serde_yaml::Value>(&yaml).ok())
            .is_some_and(|policy| policy["policy"]["allow_implicit_invocation"].as_bool() == Some(false)),
        "claude-code" | "vscode-copilot" | "pi" | "antigravity" => skill_frontmatter(dir).is_some_and(|front| {
            let flag = &front["disable-model-invocation"];
            flag.as_bool() == Some(true)
                || (harness == "claude-code"
                    && (flag.as_u64() == Some(1)
                        || flag.as_str().is_some_and(|value| {
                            matches!(value.to_ascii_lowercase().as_str(), "true" | "yes" | "on" | "1")
                        })))
        }),
        _ => false,
    }
}

fn artifact_skills(harness: &str, artifact_dir: &Path) -> Option<BTreeSet<String>> {
    let mut found = BTreeSet::new();
    let skills_dir = artifact_dir.join("skills");
    if !is_real_dir(&skills_dir) {
        return None;
    }
    let entries = fs::read_dir(&skills_dir).ok()?;
    for entry in entries.flatten() {
        if entry.file_type().is_ok_and(|kind| kind.is_dir())
            && is_regular_file(&entry.path().join("SKILL.md"))
            && !user_only_skill(harness, &entry.path())
            && let Some(name) = entry.file_name().to_str()
        {
            found.insert(name.to_ascii_lowercase());
        }
    }
    Some(found)
}

fn installed_candidates(h: &str, old: &Value) -> BTreeSet<String> {
    let mut out: BTreeSet<String> = [old["name"].as_str(), old["plugin_name"].as_str()]
        .into_iter()
        .flatten()
        .map(|s| s.trim().to_ascii_lowercase())
        .filter(|s| !s.is_empty())
        .collect();
    if h == "pi" || h == "opencode" {
        if let Some(raw) = old["name"].as_str().map(str::trim).filter(|s| !s.is_empty()) {
            let stripped = raw.strip_prefix("file://").unwrap_or(raw).trim_end_matches(['/', '\\']);
            if let Some(leaf) = stripped.rsplit(['/', '\\']).next().filter(|s| !s.is_empty()) {
                out.insert(leaf.to_ascii_lowercase());
            }
        }
        if let Some(pkg_dir) = old["path"].as_str().filter(|s| !s.is_empty()) {
            let pkg_json = Path::new(pkg_dir).join("package.json");
            if is_regular_file(&pkg_json)
                && let Ok(bytes) = fs::read(&pkg_json)
                && let Ok(doc) = serde_json::from_slice::<Value>(&bytes)
                && let Some(name) = doc["name"].as_str().map(str::trim).filter(|s| !s.is_empty())
            {
                let lower = name.to_ascii_lowercase();
                if let Some((_, short)) = lower.split_once('/')
                    && !short.is_empty()
                {
                    out.insert(short.to_owned());
                }
                out.insert(lower);
            }
        }
    }
    out
}

#[allow(clippy::too_many_arguments)]
fn record_target_surface(
    target: &Value,
    tid: &str,
    h: &str,
    selected_plugin: Option<&str>,
    skills_by_plugin: &BTreeMap<&str, (String, BTreeSet<String>)>,
    blocked_plugins: &BTreeSet<&str>,
    installed: &[Value],
    desired_native: &[Value],
    removed_native: &BTreeSet<&str>,
    surface_lines: &mut Vec<SurfaceLine>,
    surface_warnings: &mut Vec<Value>,
) {
    if selected_plugin.is_some_and(|sel| blocked_plugins.contains(sel) || !skills_by_plugin.contains_key(sel)) {
        return;
    }
    let active: Vec<(&str, &str, usize)> = skills_by_plugin
        .iter()
        .filter(|(pid, (_, skills))| !blocked_plugins.contains(**pid) && !skills.is_empty())
        .map(|(pid, (name, skills))| (*pid, name.as_str(), skills.len()))
        .collect();
    // What the harness exposes now (`installed_skills`) beside what it will after this plan (`total`): a count
    // the person already synced is a fact of their list, and only a plan that raises it is a warning.
    let shown = |old: &Value| old["present"] != false && old["enabled"] != false;
    let mut installed_skills = 0usize;
    let mut unmanaged_skills = 0usize;
    let desired_keys: BTreeSet<String> = desired_native
        .iter()
        .filter_map(Value::as_str)
        .map(|id| native::id_key(h, id))
        .collect();
    let removed_keys: BTreeSet<String> = removed_native
        .iter()
        .map(|id| native::id_key(h, id))
        .collect();
    for old in installed.iter().filter(|old| shown(*old)) {
        let Some(oid) = old["id"].as_str() else { continue };
        let key = native::id_key(h, oid);
        let removed = removed_keys.contains(&key);
        // An exclusive harness keeps nothing outside the list, so what this plan does not remove there is not counted on either side.
        if desired_keys.contains(&key) || (target["exclusive"] == true && !removed) {
            continue;
        }
        if let Some(pkg_dir) = old["path"].as_str().filter(|s| !s.is_empty()) {
            let skills = artifact_skills(h, Path::new(pkg_dir)).map_or(0, |found| found.len());
            installed_skills += skills;
            if !removed {
                unmanaged_skills += skills;
            }
        }
    }
    // What each listed plugin exposes there now, in the order of `active`: nothing while it is not installed or is switched off.
    let installed_of: Vec<usize> = active
        .iter()
        .map(|(pid, _, count)| {
            let mut copies = installed.iter().filter(|old| old["registry_id"] == *pid && shown(*old)).peekable();
            if copies.peek().is_none() {
                return 0;
            }
            let mut inventories = copies
                .filter_map(|old| old["path"].as_str().filter(|s| !s.is_empty()))
                .filter_map(|dir| artifact_skills(h, Path::new(dir)));
            // Fall back only if the installed skills cannot be read. A readable folder can expose zero skills.
            let Some(mut found) = inventories.next() else { return *count };
            for inventory in inventories {
                found.extend(inventory);
            }
            found.len()
        })
        .collect();
    installed_skills += installed_of.iter().sum::<usize>();
    let active_total: usize = active.iter().map(|(_, _, count)| *count).sum();
    let total = active_total + unmanaged_skills;
    if total <= SKILL_SURFACE_WARNING_THRESHOLD || total <= installed_skills {
        return;
    }
    let target_name = text(&target["name"]);
    let adds: Vec<String> = active
        .iter()
        .zip(&installed_of)
        .filter(|((_, _, count), before)| count > *before)
        .map(|((_, name, count), before)| format!("{name} adds {}", count - before))
        .collect();
    let by_plugin: Vec<Value> = active
        .iter()
        .zip(&installed_of)
        .map(|((pid, name, count), before)| json!({"plugin_id": pid, "name": name, "installed_skills": before, "skills": count}))
        .collect();
    surface_lines.push(SurfaceLine { target_name, installed: installed_skills, total, adds: name_list(&adds) });
    let mut entry = json!({
        "target_id": tid,
        "installed_skills": installed_skills,
        "exposed_skills": total,
        "threshold": SKILL_SURFACE_WARNING_THRESHOLD,
        "by_plugin": by_plugin,
    });
    if unmanaged_skills > 0 {
        entry["unmanaged_skills"] = json!(unmanaged_skills);
    }
    surface_warnings.push(entry);
}

#[allow(clippy::too_many_arguments)]
fn record_target_overlaps(
    target: &Value,
    tid: &str,
    h: &str,
    selected_plugin: Option<&str>,
    replaces_by_plugin: &BTreeMap<&str, (String, BTreeSet<String>)>,
    blocked_plugins: &BTreeSet<&str>,
    installed: &[Value],
    desired_native: &[Value],
    removed_native: &BTreeSet<&str>,
    warnings: &mut Vec<String>,
    overlaps: &mut Vec<Value>,
) {
    let mut claimers: BTreeMap<String, Vec<(&str, &str)>> = BTreeMap::new();
    for (&pid, (pname, names)) in replaces_by_plugin {
        if !blocked_plugins.contains(pid) {
            for name in names {
                claimers.entry(name.clone()).or_default().push((pid, pname.as_str()));
            }
        }
    }
    let target_name = text(&target["name"]);
    for (replaced, owners) in &claimers {
        if owners.len() > 1 && selected_plugin.is_none_or(|sel| owners.iter().any(|(pid, _)| *pid == sel)) {
            let ids: Vec<&str> = owners.iter().map(|(pid, _)| *pid).collect();
            let names: Vec<&str> = owners.iter().map(|(_, name)| *name).collect();
            let all = if names.len() == 2 { "both" } else { "all" };
            warnings.push(format!(
                "{target_name}: {} {all} replace {replaced}, so a host has more than one answer for the same request. Keep one of them on this harness.",
                name_list(&names)
            ));
            overlaps.push(json!({"target_id":tid,"replaced":replaced,"plugin_ids":ids,"kind":"shared_replacement"}));
        }
    }
    let desired_keys: BTreeSet<String> = desired_native
        .iter()
        .filter_map(Value::as_str)
        .map(|id| native::id_key(h, id))
        .collect();
    let removed_keys: BTreeSet<String> = removed_native
        .iter()
        .map(|id| native::id_key(h, id))
        .collect();
    for old in installed {
        let old_key = old["id"].as_str().map(|id| native::id_key(h, id));
        if old["present"] == false
            || old["enabled"] == false
            || old_key.as_ref().is_some_and(|key| desired_keys.contains(key) || removed_keys.contains(key))
        {
            continue;
        }
        for candidate in installed_candidates(h, old) {
            if let Some(owners) = claimers.get(&candidate) {
                if selected_plugin.is_some_and(|sel| !owners.iter().any(|(pid, _)| *pid == sel)) {
                    continue;
                }
                let ids: Vec<&str> = owners.iter().map(|(pid, _)| *pid).collect();
                let names: Vec<&str> = owners.iter().map(|(_, name)| *name).collect();
                let verb = if names.len() == 1 { "replaces" } else { "replace" };
                warnings.push(format!(
                    "{target_name}: {candidate} is still installed beside {}, which {verb} it, so a host has more than one answer for the same request. Uninstall {candidate} there, or switch it off.",
                    name_list(&names)
                ));
                overlaps.push(json!({"target_id":tid,"replaced":candidate,"plugin_ids":ids,"installed_id":old["id"],"kind":"installed_original"}));
            }
        }
    }
}

/// A single unowned Antigravity copy may be replaced after review. Keep other
/// owners, protected copies and ambiguous native names out of this path.
fn antigravity_replacement<'a>(installed: &'a [Value], native_id: &str, key: &str) -> Option<&'a Value> {
    let mut matching = installed.iter().filter(|entry| {
        entry["id"].as_str().is_some_and(|id| native::id_key("antigravity", id) == key)
    });
    let copy = matching.next()?;
    (matching.next().is_none()
        && (cfg!(windows) || copy["id"] == native_id)
        && copy["registry_id"].is_null()
        && copy["managed"] != true
        && copy["removal_protected"] != true
        && copy["present"] != false)
        .then_some(copy)
}

struct PreparedCandidate<'a> {
    plugin: &'a Value,
    pid: &'a str,
    repairing: bool,
    version_is_current: bool,
    artifacts: Vec<Value>,
    muro_meta: Option<fleet::MuroPackageMeta>,
}

fn count_unmanaged_skills(
    target: &Value,
    h: &str,
    installed: &[Value],
    desired_native: &[Value],
    removed_native: &BTreeSet<&str>,
) -> usize {
    let shown = |old: &Value| old["present"] != false && old["enabled"] != false;
    let desired_keys: BTreeSet<String> = desired_native
        .iter()
        .filter_map(Value::as_str)
        .map(|id| native::id_key(h, id))
        .collect();
    let removed_keys: BTreeSet<String> = removed_native
        .iter()
        .map(|id| native::id_key(h, id))
        .collect();
    let mut unmanaged = 0usize;
    for old in installed.iter().filter(|old| shown(*old)) {
        let Some(oid) = old["id"].as_str() else { continue };
        let key = native::id_key(h, oid);
        let removed = removed_keys.contains(&key);
        if desired_keys.contains(&key) || (target["exclusive"] == true && !removed) || removed {
            continue;
        }
        if let Some(pkg_dir) = old["path"].as_str().filter(|s| !s.is_empty()) {
            unmanaged += artifact_skills(h, Path::new(pkg_dir)).map_or(0, |found| found.len());
        }
    }
    unmanaged
}

fn collect_removal_operations(
    reg: &Value,
    target: &Value,
    tid: &str,
    inv: &Value,
    installed: &[Value],
    desired_native: &[Value],
    target_clear: bool,
) -> Vec<Value> {
    let mut removal_ops = Vec::new();
    let mut with_market: Vec<&Value> = Vec::new();
    for market in broken_markets(inv) {
        let plugins = market["plugins"]
            .as_array()
            .map(Vec::as_slice)
            .unwrap_or_default();
        let ours = market["name"]
            .as_str()
            .and_then(|name| name.strip_prefix("muro-"));
        let listed = plugins.iter().any(|id| {
            desired_native.contains(id)
                || installed.iter().any(|entry| entry["id"] == *id && entry["removal_protected"] == true)
        }) || reg["plugins"].as_array().into_iter().flatten().any(|p| {
            p["id"].as_str() == ours
                && p["targets"]
                    .as_array()
                    .is_some_and(|a| a.contains(&json!(tid)))
        });
        if listed || (!plugins.is_empty() && !target_clear) {
            continue;
        }
        with_market.extend(plugins);
        removal_ops.push(json!({"target_id":tid,"plugin_id":"","name":market["name"],"kind":"remove-marketplace","from_version":"","to_version":"","reason":market["message"],"plugins":plugins}));
    }
    // Broken-marketplace fallback reads config.toml without installPolicy, so defer exclusive
    // removals until the broken marketplace is cleaned and normal inventory returns.
    let allow_exclusive = target["exclusive"] == true && broken_markets(inv).next().is_none();
    if target_clear {
        for old in installed {
            if old["removal_protected"] == true {
                continue;
            }
            let retired = old["component"] == native::HERMES_MCP
                && reg["plugins"].as_array().into_iter().flatten().any(|p| {
                    p["id"] == old["registry_id"]
                        && p["targets"].as_array().is_some_and(|ids| ids.contains(&target["id"]))
                });
            if (allow_exclusive || retired)
                && !desired_native.contains(&old["id"])
                && !with_market.contains(&&old["id"])
            {
                let mut removal = json!({"target_id":tid,"plugin_id":old["registry_id"].as_str().unwrap_or(""),"name":old["name"],"kind":"remove","from_version":old["version"],"to_version":"","reason":"Not in desired registry for this target","native_id":old["id"]});
                if retired {
                    removal["reason"] = json!("The plugin no longer includes its Hermes MCP package");
                }
                if old["present"] == false {
                    removal["present"] = json!(false);
                }
                removal_ops.push(removal);
            }
        }
    }
    removal_ops
}

fn plan(
    root: &Path,
    reg: &Value,
    receipts: &Value,
    (only_target, selected_plugin, reinstall): (Option<&str>, Option<&str>, Option<&str>),
    observed: Option<Value>,
    reader: Option<&projects::ProjectReader<'_>>,
) -> Result<Value> {
    let targets = planned_targets(reg, only_target)?;
    let instruction_bindings = instructions::bindings(root, reg)?;
    let invs = match observed {
        Some(observed) => observed,
        None => scan_inventories(root, &targets, receipts)?,
    };
    // A record that cannot be read holds nothing back: the plan tries again.
    let held = holds::read(root).unwrap_or_default();
    let currency = projects::Currency::new(reg, reader);
    let mut ops: Vec<Value> = vec![];
    let mut blockers = vec![];
    // The same blockers, by the pair they hold back (`target_id`, `plugin_id`, `reason`), so a cell can say
    // it is not ready instead of what the snapshot shows. A harness that cannot be read has none: its column says so.
    let mut blocked: Vec<Value> = vec![];
    let mut warnings: Vec<String> = vec![];
    let mut overlaps: Vec<Value> = vec![];
    let mut surface_warnings: Vec<Value> = vec![];
    let mut surface_lines: Vec<SurfaceLine> = vec![];
    let mut fleet_folding = serde_json::Map::new();
    let mut codex_agents = serde_json::Map::new();
    let mut fleet_requires_removals: Vec<Value> = vec![];
    for target in targets {
        let tid = str_field(target, "id")?;
        let h = str_field(target, "harness")?;
        let inv = invs
            .as_array()
            .unwrap()
            .iter()
            .find(|i| i["target_id"] == tid)
            .unwrap();
        if inv["complete"] != true {
            blockers.push(format!("{}: {}", text(&target["name"]), text(&inv["error"])));
            continue;
        }
        let installed = inv["plugins"].as_array().context("inventory plugins")?;
        let blocked_before = blockers.len();
        let mut desired_native = vec![];
        let mut owners: BTreeMap<String, BTreeSet<&str>> = BTreeMap::new();
        let mut protected_installs = BTreeSet::new();
        let mut replaces_by_plugin: BTreeMap<&str, (String, BTreeSet<String>)> = BTreeMap::new();
        let mut skills_by_plugin: BTreeMap<&str, (String, BTreeSet<String>)> = BTreeMap::new();
        let mut candidates: Vec<PreparedCandidate<'_>> = Vec::new();
        let mut prepare_failed_pids: BTreeSet<&str> = BTreeSet::new();
        for plugin in reg["plugins"]
            .as_array()
            .context("plugins")?
            .iter()
            .filter(|p| {
                p["targets"]
                    .as_array()
                    .is_some_and(|a| a.contains(&json!(tid)))
            })
        {
            let pid = str_field(plugin, "id")?;
            for old in installed.iter().filter(|i| i["registry_id"] == pid) {
                owners.entry(native::id_key(h, str_field(old, "id")?)).or_default().insert(pid);
            }
            // Without a build this plugin has no additional native identity to claim here.
            // Its installed identities above still protect it from another plugin's install.
            if selected_plugin.is_some_and(|selected| selected != pid)
                && plugin["distributions"].as_array().is_some_and(|builds| builds.iter().all(|d| d["harness"] != h))
            {
                desired_native.extend(installed.iter().filter(|i| i["registry_id"] == pid).map(|i| i["id"].clone()));
                prepare_failed_pids.insert(pid);
                continue;
            }
            let repairing = reinstall == Some(pid);
            let retained = repairing && receipt_for(receipts, tid, pid, None)
                .is_some_and(|receipt| receipt["adopted"] != true && receipt["unverified"] != true);
            let current = (!repairing).then(|| installed_stable_artifact(root, target, plugin, inv, receipts)).flatten();
            let version_is_current = current.is_some();
            let prepared = if let Some(artifact) = current {
                Ok(vec![artifact])
            } else {
                (if retained { Ok(()) } else { currency.check(plugin, h) }).and_then(|()| {
                    let prepare = || install_artifacts(root, plugin, h, receipts, tid, repairing);
                    let prepared = prepare();
                    if prepared.as_ref().is_err_and(|error| error.is::<ProjectAdapterChanged>())
                        && let Some(repair) = currency.reverify(plugin)
                    {
                        let rebuilt = repair?;
                        ensure!(plugin["resolved_project"]["digest"] == rebuilt.digest,
                            "The .mp source changed: check for updates before applying");
                        return prepare();
                    }
                    prepared
                })
            };
            let artifacts = match prepared {
                Ok(artifacts) => artifacts,
                Err(e) => {
                    if selected_plugin.is_none_or(|selected| selected == pid) {
                        blockers.push(format!("{} / {}: {e:#}", text(&target["name"]), text(&plugin["name"])));
                    }
                    blocked.push(json!({"target_id":tid,"plugin_id":pid,"reason":format!("{e:#}")}));
                    desired_native.extend(installed.iter().filter(|i| i["registry_id"] == pid).map(|i| i["id"].clone()));
                    prepare_failed_pids.insert(pid);
                    continue;
                }
            };
            let mut muro_meta = None;
            for artifact in &artifacts {
                if artifact["component"].is_null() {
                    let base_path = artifact["source_path"]
                        .as_str()
                        .or_else(|| artifact["path"].as_str());
                    if let Some(bp) = base_path {
                        muro_meta = fleet::read_muro_package(Path::new(bp))?;
                    }
                }
            }
            let hermes_pair = h == "hermes" && artifacts.iter().any(|a| a["component"] == native::HERMES_MCP);
            for artifact in &artifacts {
                let native_id = str_field(artifact, "native_id")?;
                let key = native::id_key(h, native_id);
                owners.entry(key.clone()).or_default().insert(pid);
                let owned = installed.iter().find(|i| i["registry_id"] == pid && i["component"] == artifact["component"]);
                let replacement = if h == "antigravity" && owned.is_none() {
                    antigravity_replacement(installed, native_id, &key)
                } else {
                    None
                };
                if replacement.is_none() && installed.iter().any(|i| {
                    (selected_plugin == Some(pid) || h == "antigravity" || (h == "hermes" && (hermes_pair || i["component"] == native::HERMES_MCP))) &&
                    i["id"].as_str().is_some_and(|id| native::id_key(h, id) == key) && (i["registry_id"] != pid || i["component"] != artifact["component"])
                }) {
                    protected_installs.insert(key);
                }
                desired_native.push(artifact["native_id"].clone());
                if let Some(old) = owned.or(replacement) {
                    desired_native.push(old["id"].clone());
                }
            }
            candidates.push(PreparedCandidate {
                plugin,
                pid,
                repairing,
                version_is_current,
                artifacts,
                muro_meta,
            });
        }
        // A pair can collide with two separate plugins. Collect every claim first, even from
        // already installed or blocked plugins, then drop every operation of each competing owner.
        let mut blocked_plugins: BTreeSet<&str> = BTreeSet::new();
        for (native_id, plugins) in owners {
            if plugins.len() > 1 || protected_installs.contains(&native_id) {
                if selected_plugin.is_none_or(|pid| plugins.contains(pid)) {
                    blockers.push(format!("{}: native installation {native_id} already belongs to another plugin", text(&target["name"])));
                }
                for pid in &plugins {
                    if !blocked.iter().any(|b| b["target_id"] == tid && b["plugin_id"] == *pid) {
                        blocked.push(json!({"target_id":tid,"plugin_id":pid,"reason":format!("native installation {native_id} already belongs to another plugin")}));
                    }
                }
                blocked_plugins.extend(plugins);
            }
        }

        let prelim_removals = if selected_plugin.is_none() {
            collect_removal_operations(reg, target, tid, inv, installed, &desired_native, blockers.len() == blocked_before)
        } else {
            Vec::new()
        };
        let prelim_removed_native: BTreeSet<&str> = prelim_removals
            .iter()
            .flat_map(|op| match op["kind"].as_str() {
                Some("remove") => op["native_id"].as_str().into_iter().collect::<Vec<_>>(),
                Some("remove-marketplace") => op["plugins"].as_array().into_iter().flatten().filter_map(Value::as_str).collect(),
                _ => Vec::new(),
            })
            .collect();
        let mut unmanaged_skills = count_unmanaged_skills(target, h, installed, &desired_native, &prelim_removed_native);

        let live_holds: BTreeMap<String, String> = holds::live(&held, tid).into_iter().collect();
        let is_active_updatable_candidate = |cand: &PreparedCandidate<'_>| -> bool {
            if blocked_plugins.contains(cand.pid) || live_holds.contains_key(cand.pid) {
                return false;
            }
            let installed_main = installed
                .iter()
                .find(|old| old["registry_id"] == cand.pid && old["component"].is_null());
            let currently_active =
                installed_main.is_some_and(|old| old["present"] != false && old["enabled"] != false);
            if let Some(sel) = selected_plugin
                && cand.pid != sel
                && !currently_active
            {
                return false;
            }
            if let Some(old) = installed_main
                && old["enabled"] == false
            {
                if h == "antigravity" {
                    return false;
                }
                let rec = receipt_for(receipts, tid, cand.pid, None).unwrap_or(&Value::Null);
                if h == "claude-code" && !rec.is_null() && rec["adopted"] != true {
                    return true;
                }
                let market_broken = old["id"]
                    .as_str()
                    .and_then(|id| id.split_once('@'))
                    .is_some_and(|(_, market)| broken_markets(inv).any(|b| b["name"] == market));
                return cand.repairing
                    || !cand.version_is_current
                    || old["present"] == false
                    || rec["unverified"] == true
                    || market_broken;
            }
            true
        };

        let desired_keys: BTreeSet<String> = desired_native
            .iter()
            .filter_map(Value::as_str)
            .map(|id| native::id_key(h, id))
            .collect();
        let prelim_removed_keys: BTreeSet<String> = prelim_removed_native
            .iter()
            .map(|id| native::id_key(h, id))
            .collect();
        let mut retained_muro: Vec<fleet::MuroPackageMeta> = Vec::new();
        let mut retained_non_muro_skills = 0usize;
        let mut retained_carrier_exists = false;
        for old in installed
            .iter()
            .filter(|old| old["present"] != false && old["enabled"] != false && old["component"].is_null())
        {
            if let Some(pid) = old["registry_id"].as_str().filter(|pid| {
                prepare_failed_pids.contains(*pid)
                    || blocked_plugins.contains(*pid)
                    || live_holds.contains_key(*pid)
            }) {
                let installed_dir = old["path"].as_str().filter(|s| !s.is_empty()).map(Path::new);
                let base_dir = receipt_for(receipts, tid, pid, None)
                    .and_then(|r| r["source_path"].as_str().or_else(|| r["path"].as_str()))
                    .map(Path::new)
                    .or(installed_dir);
                if let (Some(bdir), Some(idir)) = (base_dir, installed_dir)
                    && let Some(disk_meta) = fleet::installed_meta_reflecting_disk(bdir, idir)?
                {
                    if h != "codex" && fleet::installed_has_system_block(idir) {
                        retained_carrier_exists = true;
                    }
                    retained_muro.push(disk_meta);
                } else if let Some(idir) = installed_dir {
                    retained_non_muro_skills += artifact_skills(h, idir).map_or(0, |s| s.len());
                }
                continue;
            }
            if h == "codex"
                && let Some(oid) = old["id"].as_str()
            {
                let key = native::id_key(h, oid);
                if !desired_keys.contains(&key)
                    && !prelim_removed_keys.contains(&key)
                    && !(target["exclusive"] == true && selected_plugin.is_none())
                    && let Some(idir) = old["path"].as_str().filter(|s| !s.is_empty()).map(Path::new)
                    && !fleet::has_codex_session_context_hook(idir)
                    && let Some(disk_meta) = fleet::installed_meta_reflecting_disk(idir, idir)?
                {
                    let counted = artifact_skills("codex", idir).map_or(0, |s| s.len());
                    unmanaged_skills = unmanaged_skills.saturating_sub(counted);
                    retained_muro.push(disk_meta);
                }
            }
        }

        let mut updatable_muro: Vec<fleet::MuroPackageMeta> = candidates
            .iter()
            .filter(|cand| is_active_updatable_candidate(cand))
            .filter_map(|cand| cand.muro_meta.clone())
            .collect();
        updatable_muro.sort_by(|a, b| a.slug.cmp(&b.slug));
        let updatable_muro_slugs: BTreeSet<String> =
            updatable_muro.iter().map(|m| m.slug.clone()).collect();

        let mut active_muro = updatable_muro.clone();
        for disk_meta in &retained_muro {
            if !active_muro.iter().any(|m| m.slug == disk_meta.slug) {
                active_muro.push(disk_meta.clone());
            }
        }
        active_muro.sort_by(|a, b| a.slug.cmp(&b.slug));

        let non_muro_managed_skills: usize = candidates
            .iter()
            .filter(|cand| is_active_updatable_candidate(cand) && cand.muro_meta.is_none())
            .flat_map(|cand| cand.artifacts.iter())
            .filter_map(|a| a["path"].as_str())
            .map(|p| artifact_skills(h, Path::new(p)).map_or(0, |s| s.len()))
            .sum::<usize>()
            + retained_non_muro_skills;
        let unfolded_muro_skills: usize = active_muro.iter().map(|m| m.unfolded_skill_count()).sum();
        let folded = !active_muro.is_empty()
            && (unfolded_muro_skills + non_muro_managed_skills + unmanaged_skills) > SKILL_SURFACE_WARNING_THRESHOLD;

        let mut effective_muro: Vec<fleet::MuroPackageMeta> = updatable_muro
            .into_iter()
            .map(|mut meta| {
                if folded {
                    meta.entries.clear();
                }
                meta
            })
            .collect();
        for disk_meta in retained_muro {
            if !effective_muro.iter().any(|m| m.slug == disk_meta.slug) {
                effective_muro.push(disk_meta);
            }
        }
        effective_muro.sort_by(|a, b| a.slug.cmp(&b.slug));
        let exposed_muro_skills: usize = effective_muro.iter().map(|m| m.unfolded_skill_count()).sum();
        if !active_muro.is_empty() {
            fleet_folding.insert(
                tid.to_owned(),
                json!({
                    "folded": folded,
                    "unfolded_muro_skills": unfolded_muro_skills,
                    "exposed_muro_skills": exposed_muro_skills,
                    "unmanaged_skills": unmanaged_skills + non_muro_managed_skills,
                    "threshold": SKILL_SURFACE_WARNING_THRESHOLD,
                }),
            );
        }

        let system_block = fleet::fleet_system_block(&effective_muro, false);
        let first_muro_slug = if retained_carrier_exists {
            None
        } else {
            active_muro
                .iter()
                .find(|m| updatable_muro_slugs.contains(&m.slug))
                .map(|m| m.slug.clone())
        };

        for cand in &mut candidates {
            let active_cand = is_active_updatable_candidate(cand);
            let updating_inactive_cand = !active_cand
                && !blocked_plugins.contains(cand.pid)
                && !live_holds.contains_key(cand.pid)
                && selected_plugin.is_none_or(|sel| sel == cand.pid)
                && (!cand.version_is_current || cand.repairing);
            if (active_cand || updating_inactive_cand)
                && let Some(meta) = &cand.muro_meta
            {
                let is_carrier = active_cand && first_muro_slug.as_deref() == Some(meta.slug.as_str());
                let desired_policy = if h == "codex" {
                    String::new()
                } else {
                    fleet::non_codex_plugin_policy(&system_block, meta, is_carrier)
                };
                for artifact in &mut cand.artifacts {
                    if artifact["component"].is_null() {
                        let re_derived_stable = cand.version_is_current || artifact["retained"] == true;
                        *artifact = fleet::derive_muro_artifact(
                            root,
                            h,
                            cand.pid,
                            artifact,
                            meta,
                            &desired_policy,
                            folded,
                            re_derived_stable,
                            user_only_skill,
                        )?;
                        desired_native.push(artifact["native_id"].clone());
                    }
                }
            }
        }

        let mut codex_carrier_op: Option<Value> = None;
        for cand in &candidates {
            for artifact in &cand.artifacts {
                if let Some(artifact_path) = artifact["path"].as_str() {
                    let path = Path::new(artifact_path);
                    let found = artifact_replaces(path);
                    if !found.is_empty() {
                        replaces_by_plugin
                            .entry(cand.pid)
                            .or_insert_with(|| (text(&cand.plugin["name"]), BTreeSet::new()))
                            .1
                            .extend(found);
                    }
                    if let Some(skills) = artifact_skills(h, path)
                        && !skills.is_empty()
                    {
                        skills_by_plugin
                            .entry(cand.pid)
                            .or_insert_with(|| (text(&cand.plugin["name"]), BTreeSet::new()))
                            .1
                            .extend(skills);
                    }
                }
                if blocked_plugins.contains(cand.pid) {
                    continue;
                }
                let native_id = str_field(artifact, "native_id")?;
                let key = native::id_key(h, native_id);
                let owned = installed.iter().find(|i| i["registry_id"] == cand.pid && i["component"] == artifact["component"]);
                let replacement = if h == "antigravity" && owned.is_none() {
                    antigravity_replacement(installed, native_id, &key)
                } else {
                    None
                };
                let previous = owned.or(replacement);
                let receipt = if replacement.is_some() {
                    &Value::Null
                } else {
                    receipt_for(receipts, tid, cand.pid, artifact["component"].as_str()).unwrap_or(&Value::Null)
                };
                if h == "codex"
                    && codex_carrier_op.is_none()
                    && cand.muro_meta.is_some()
                    && artifact["component"].is_null()
                    && let Some(prev) = owned
                    && prev["enabled"] != false
                    && prev["present"] != false
                    && !live_holds.contains_key(cand.pid)
                    && selected_plugin.is_none_or(|sel| sel == cand.pid)
                {
                    codex_carrier_op = Some(json!({
                        "target_id": target["id"],
                        "plugin_id": cand.plugin["id"],
                        "name": cand.plugin["name"],
                        "kind": "update",
                        "from_version": prev["version"],
                        "to_version": artifact["version"],
                        "reason": "Files missing",
                        "artifact": artifact,
                        "previous_id": prev["id"],
                        "codex_agents_only": true,
                    }));
                }

                let is_sibling_in_scoped_plan = selected_plugin.is_some_and(|sel| sel != cand.pid);
                if is_sibling_in_scoped_plan {
                    let needs_fleet_reconcile = cand.muro_meta.is_some()
                        && owned.is_some()
                        && receipt["digest"].is_string()
                        && receipt["digest"] != artifact["digest"];
                    if !needs_fleet_reconcile {
                        continue;
                    }
                }
                if (cand.muro_meta.is_some() || !cand.version_is_current)
                    && let Some(mut op) = install_operation(target, cand.plugin, inv, artifact, previous, receipt, cand.repairing)
                {
                    if replacement.is_some() {
                        op["replaces_existing"] = json!(true);
                        op["reason"] = json!("An installed copy already uses this name on Antigravity CLI");
                    }
                    if is_sibling_in_scoped_plan {
                        op["fleet_reconcile"] = json!(true);
                    }
                    ops.push(op);
                }
            }
        }

        // A plugin that a running session of the harness had in use at the last try waits for that
        // session instead of being tried again (`holds`); the rest of the plan goes on.
        for (pid, reason) in holds::live(&held, tid) {
            if !ops.iter().any(|op| op["target_id"] == tid && op["plugin_id"] == pid.as_str()) {
                continue;
            }
            let name = reg["plugins"].as_array().into_iter().flatten()
                .find(|p| p["id"] == pid.as_str())
                .map_or_else(|| pid.clone(), |p| text(&p["name"]));
            if selected_plugin.is_none_or(|selected| selected == pid) {
                blockers.push(format!("{} / {name}: {reason}", text(&target["name"])));
            }
            blocked.push(json!({"target_id":tid,"plugin_id":pid,"reason":reason}));
            ops.retain(|op| op["target_id"] != tid || op["plugin_id"] != pid.as_str());
        }

        if selected_plugin.is_some() {
            if h == "codex" {
                let desired_codex_prompt = fleet::codex_system_prompt(&effective_muro, false);
                match fleet::plan_codex_agents(Path::new(str_field(target, "root")?), &desired_codex_prompt) {
                    Ok(codex_plan) => {
                        if codex_plan.needs_change
                            && !ops.iter().any(|op| op["target_id"] == tid)
                            && let Some(carrier) = codex_carrier_op
                        {
                            ops.push(carrier);
                        }
                        codex_agents.insert(
                            tid.to_owned(),
                            json!({
                                "expected_sha256": codex_plan.before_sha256,
                                "desired_content": codex_plan.desired_content,
                                "needs_change": codex_plan.needs_change,
                            }),
                        );
                    }
                    Err(err) => {
                        blockers.push(format!("{}: {err:#}", text(&target["name"])));
                        ops.retain(|op| op["target_id"] != tid);
                    }
                }
            }
            let empty_removed = BTreeSet::new();
            record_target_overlaps(target, tid, h, selected_plugin, &replaces_by_plugin, &blocked_plugins, installed, &desired_native, &empty_removed, &mut warnings, &mut overlaps);
            record_target_surface(target, tid, h, selected_plugin, &skills_by_plugin, &blocked_plugins, installed, &desired_native, &empty_removed, &mut surface_lines, &mut surface_warnings);
            continue;
        } // Installing one plugin never cleans up the harness.

        let final_removals = collect_removal_operations(
            reg,
            target,
            tid,
            inv,
            installed,
            &desired_native,
            blockers.len() == blocked_before,
        );
        ops.extend(final_removals);

        if h == "codex" {
            let desired_codex_prompt = fleet::codex_system_prompt(&effective_muro, false);
            match fleet::plan_codex_agents(Path::new(str_field(target, "root")?), &desired_codex_prompt) {
                Ok(codex_plan) => {
                    if codex_plan.needs_change && !ops.iter().any(|op| op["target_id"] == tid) {
                        if let Some(carrier) = codex_carrier_op {
                            ops.push(carrier);
                        } else if blockers.len() == blocked_before {
                            ops.push(json!({
                                "target_id": tid,
                                "plugin_id": "",
                                "name": "Codex AGENTS.md",
                                "kind": "update",
                                "from_version": "",
                                "to_version": "",
                                "reason": "Remove Muro system block from Codex AGENTS.md",
                                "codex_agents_cleanup": true,
                            }));
                        }
                    }
                    codex_agents.insert(
                        tid.to_owned(),
                        json!({
                            "expected_sha256": codex_plan.before_sha256,
                            "desired_content": codex_plan.desired_content,
                            "needs_change": codex_plan.needs_change,
                        }),
                    );
                }
                Err(err) => {
                    blockers.push(format!("{}: {err:#}", text(&target["name"])));
                    ops.retain(|op| op["target_id"] != tid);
                }
            }
        }

        let removed_native: BTreeSet<&str> = ops
            .iter()
            .filter(|op| op["target_id"] == tid)
            .flat_map(|op| match op["kind"].as_str() {
                Some("remove") => op["native_id"].as_str().into_iter().collect::<Vec<_>>(),
                Some("remove-marketplace") => op["plugins"].as_array().into_iter().flatten().filter_map(Value::as_str).collect(),
                _ => Vec::new(),
            })
            .collect();
        if !active_muro.is_empty() && !removed_native.is_empty() {
            let removed_keys: BTreeSet<String> = removed_native
                .iter()
                .map(|id| native::id_key(h, id))
                .collect();
            let removed_enabled: Vec<&Value> = installed
                .iter()
                .filter(|old| {
                    old["present"] != false
                        && old["enabled"] != false
                        && old["id"]
                            .as_str()
                            .is_some_and(|oid| removed_keys.contains(&native::id_key(h, oid)))
                })
                .collect();
            let removed_has_system_block = h != "codex"
                && removed_enabled
                    .iter()
                    .filter_map(|old| old["path"].as_str().filter(|s| !s.is_empty()))
                    .any(|dir| fleet::installed_has_system_block(Path::new(dir)));
            let removed_skills: usize = removed_enabled
                .iter()
                .filter_map(|old| old["path"].as_str().filter(|s| !s.is_empty()))
                .map(|dir| artifact_skills(h, Path::new(dir)).map_or(0, |s| s.len()))
                .sum();
            let skipping_removals_breaks_budget = !folded
                && (unfolded_muro_skills + non_muro_managed_skills + unmanaged_skills + removed_skills)
                    > SKILL_SURFACE_WARNING_THRESHOLD;
            if removed_has_system_block || skipping_removals_breaks_budget {
                fleet_requires_removals.push(json!(tid));
            }
        }
        record_target_overlaps(target, tid, h, selected_plugin, &replaces_by_plugin, &blocked_plugins, installed, &desired_native, &removed_native, &mut warnings, &mut overlaps);
        record_target_surface(target, tid, h, selected_plugin, &skills_by_plugin, &blocked_plugins, installed, &desired_native, &removed_native, &mut surface_lines, &mut surface_warnings);
    }
    warnings.extend(surface_messages(&surface_lines));
    ops.sort_by_key(uninstalls);
    ensure!(instructions::bindings(root, reg)? == instruction_bindings,
            "custom-instructions changed while preparing the plan; calculate a new plan");
    let inventory_hashes: BTreeMap<_, _> = invs.as_array().context("inventories")?.iter()
        .map(|inv| Ok((str_field(inv, "target_id")?, hash(inv))))
        .collect::<Result<_>>()?;
    Ok(json!({
        "id": uuid::Uuid::new_v4().to_string(),
        "revision": reg["revision"],
        "operations": ops,
        "blockers": blockers,
        "blocked": blocked,
        "warnings": warnings,
        "overlaps": overlaps,
        "surface_warnings": surface_warnings,
        "fleet_folding": fleet_folding,
        "fleet_requires_removals": fleet_requires_removals,
        "codex_agents": codex_agents,
        "inventory_scope": only_target,
        "inventory_hash": hash(&invs),
        "inventory_hashes": inventory_hashes,
        "custom_instructions_hash": hash(&instruction_bindings),
        "created": event("plan", "ready", "")["time"],
    }))
}
/// One native package is one operation, including the optional Hermes MCP package.
fn install_operation(target: &Value, plugin: &Value, inv: &Value, artifact: &Value, previous: Option<&Value>, receipt: &Value, reinstall: bool) -> Option<Value> {
    let h = target["harness"].as_str().unwrap_or("");
    // An entry that reports no `present` has its files, as a harness that cannot tell does.
    let files_missing = previous.is_some_and(|old| old["present"] == false);
    // The copy comes from a marketplace the harness cannot load (`broken` of the inventory):
    // installing it again from Muro's own source writes Muro's marketplace anew.
    let market_broken = previous.is_some_and(|old| {
        let market = old["id"]
            .as_str()
            .and_then(|id| id.split_once('@'))
            .map(|(_, market)| market);
        market.is_some_and(|market| broken_markets(inv).any(|b| b["name"] == market))
    });
    let mut reason = if previous.is_none() {
        "Missing desired distribution"
    } else {
        "Reconcile desired artifact"
    };
    // Only a copy Muro installed is switched on again: a person who adopted a copy and
    // disabled it chose that.
    let kind = if previous.is_none() {
        Some("install")
    } else if reinstall {
        Some("reinstall")
    } else if receipt["unverified"] == true || receipt["digest"] != artifact["digest"]
        || previous.unwrap()["version"] != artifact["version"]
    {
        Some("update")
    } else if previous.unwrap()["enabled"] == false
        && (h == "claude-code" || artifact["component"] == native::HERMES_MCP)
        && !receipt.is_null()
        && receipt["adopted"] != true
    {
        if h == "hermes" {
            reason = "Installed but switched off";
            Some("update")
        } else {
            Some("activate")
        }
    } else if files_missing {
        reason = "Files missing";
        Some("update")
    } else if market_broken {
        reason = "Its marketplace cannot be loaded";
        Some("reinstall")
    } else {
        None
    };
    kind.map(|kind| {
        let name = if artifact["component"].is_string() { &artifact["name"] } else { &plugin["name"] };
        let mut op = json!({"target_id":target["id"],"plugin_id":plugin["id"],"name":name,"kind":kind,
               "from_version":previous.map(|i|i["version"].clone()).unwrap_or(json!("")),"to_version":artifact["version"],
               "reason":reason,"artifact":artifact,"previous_id":previous.map(|i|i["id"].clone())});
        // agy keeps a plugin that is turned off turned off after an install (agy 1.5.19): that is the person's choice,
        // so the check after the install does not ask for it to be on.
        if matches!(h, "antigravity" | "deepseek") && previous.is_some_and(|old| old["enabled"] == false) {
            op["keeps_off"] = json!(true);
        }
        op
    })
}
/// The marketplaces of an inventory that its harness cannot load (`broken`, from `native::inventory`).
fn broken_markets(inventory: &Value) -> impl Iterator<Item = &Value> {
    inventory["broken"].as_array().into_iter().flatten()
}
/// The inventory read right after an operation must be complete, or nothing can be verified.
fn observed_complete(observed: &Value) -> Result<()> {
    ensure!(
        observed["complete"] == true,
        "Replacement verification failed: {}",
        text(&observed["error"])
    );
    Ok(())
}
/// The inventory read right after an install, an update or an activation must hold the plugin at
/// the version the operation set out to leave, switched on.
fn installed_as_planned(observed: &Value, op: &Value) -> Result<()> {
    observed_complete(observed)?;
    let entry = observed["plugins"].as_array().context("plugins")?.iter()
        .find(|p| p["registry_id"] == op["plugin_id"] && p["component"] == op["artifact"]["component"]
            && p["version"] == op["to_version"]
            && (p["enabled"] != false || op["keeps_off"] == true))
        .context("Replacement version or activation did not match")?;
    ensure!(op["kind"] == "activate" || installed_files_match(entry, &op["artifact"]),
        "Installed plugin files could not be verified against the prepared artifact");
    Ok(())
}
/// What `apply` answers: the snapshot, the verified count, and any changes left out.
fn applied_snapshot(
    root: &Path,
    reg: &Value,
    receipts: &Value,
    left_out: Option<&[Value]>,
    skipped_removals: usize,
    skipped_replacements: usize,
    applied: usize,
) -> Result<Value> {
    let mut result = snapshot(root, reg, receipts, false)?;
    if let Some(left_out) = left_out {
        result["left_out"] = json!(left_out);
    }
    result["skipped_removals"] = json!(skipped_removals);
    result["skipped_replacements"] = json!(skipped_replacements);
    result["applied"] = json!(applied);
    Ok(result)
}
/// Which automatic-sync toggle governs a planned operation, or whether it needs review.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AutoCategory {
    /// Installing a newly selected plugin, updating to a newer version/build, or reinstalling.
    InstallUpdate,
    /// Re-enabling a switched-off plugin, restoring missing files, or repairing a broken marketplace.
    Restore,
    /// Removing an unlisted plugin or a broken marketplace that uninstalls plugins.
    Remove,
    /// Replacing an unowned copy requires explicit confirmation.
    Replacement,
}

/// Classifies a planned operation for granular automatic-sync filtering.
pub fn auto_category(op: &Value) -> AutoCategory {
    if op["replaces_existing"] == true {
        AutoCategory::Replacement
    } else if uninstalls(op) {
        AutoCategory::Remove
    } else if op["kind"] == "activate"
        || op["kind"] == "remove-marketplace"
        || (op["kind"] == "update"
            && matches!(
                op["reason"].as_str(),
                Some("Files missing" | "Installed but switched off")
            ))
        || (op["kind"] == "reinstall" && op["reason"] == "Its marketplace cannot be loaded")
    {
        AutoCategory::Restore
    } else {
        AutoCategory::InstallUpdate
    }
}

/// Whether an operation uninstalls plugins: a `remove`, or a `remove-marketplace` that takes plugins
/// with it (`codex plugin remove` for each). Such an operation runs only on a person's confirmation
/// (or when the owner explicitly enables `auto_remove_unlisted`), and `skip_removals` leaves it out.
/// A broken marketplace with no plugin takes nothing away and goes with the other changes.
pub fn uninstalls(op: &Value) -> bool {
    op["kind"] == "remove"
        || (op["kind"] == "remove-marketplace"
            && op["plugins"].as_array().is_some_and(|plugins| !plugins.is_empty()))
}

fn lock_target(target: &Value) -> Result<fs::File> {
    let lock_path = Path::new(str_field(target, "root")?).join(".muro-plugin-writer.lock");
    ensure!(!lock_path.is_symlink(), "Linked target lock is not allowed");
    let lock = fs::OpenOptions::new().create(true).truncate(false).read(true).write(true)
        .open(lock_path).with_context(|| format!("Cannot lock target {}", target["name"]))?;
    lock.try_lock_exclusive().context("Another Muro instance is updating this target")?;
    Ok(lock)
}

fn rollback_path(root: &Path, target: &Value) -> Result<std::path::PathBuf> {
    let target_id = str_field(target, "id")?;
    id(target_id)?;
    Ok(root.join("recovery").join(format!("rollback-{target_id}.json")))
}

fn target_identity(target: &Value) -> String {
    hash(&json!([target["id"], target["harness"], target["root"], target["executable"]]))
}

/// Claude uninstalls a same-ID copy before replacing it. Keep the verified old receipt in
/// a separate durable record before that step so a crash cannot lose the rollback.
fn set_replacement_rollback(root: &Path, target: &Value, receipts: &Value, op: &Value) -> Result<bool> {
    if target["harness"] != "claude-code"
        || !matches!(op["kind"].as_str(), Some("update" | "reinstall"))
        || op["previous_id"] != op["artifact"]["native_id"] || !op["previous_id"].is_string()
    {
        return Ok(false);
    }
    let target_id = str_field(target, "id")?;
    let plugin_id = str_field(op, "plugin_id")?;
    let receipt = receipt_for(receipts, target_id, plugin_id, None)
        .filter(|receipt| receipt["adopted"] != true)
        .context("The existing Claude plugin has no verified rollback copy")?;
    // A failed first install has no previous verified copy to protect. Reattempting the
    // same Muro-owned identity must still work when its next command is healthy.
    if receipt["unverified"] == true { return Ok(false); }
    retained_artifact(root, receipt, "claude-code").context("Cannot protect the existing Claude plugin")?;
    write(&rollback_path(root, target)?, &json!({
        "target_hash": target_identity(target), "receipt": receipt, "next_digest": op["artifact"]["digest"]
    }))?;
    Ok(true)
}

fn recover_replacement(root: &Path, target: &Value, receipts: &Value) -> Result<()> {
    let path = rollback_path(root, target)?;
    let saved = read(&path)?;
    ensure!(saved["target_hash"] == target_identity(target), "The target changed since the interrupted update");
    let old = &saved["receipt"];
    let plugin_id = str_field(old, "plugin_id")?;
    let target_id = str_field(target, "id")?;
    let native_id = str_field(old, "native_id")?;
    let observed = native::inventory(target, receipts);
    observed_complete(&observed)?;
    let installed = observed["plugins"].as_array().context("plugins")?.iter()
        .find(|plugin| plugin["id"] == native_id && plugin["present"] != false);
    // The receipt is written only after verification. A crash between that write and deleting
    // the rollback file must not undo the committed version.
    let current = receipt_for(receipts, target_id, plugin_id, None);
    if installed.is_some_and(|entry| {
        current.is_some_and(|receipt| receipt["digest"] == saved["next_digest"]
            && entry["version"] == receipt["version"] && installed_files_match(entry, receipt))
            || (entry["version"] == old["version"] && installed_files_match(entry, old))
    }) {
        cache_inventories(root, [(target, &observed)])?;
        fs::remove_file(path)?;
        return Ok(());
    }
    let artifact = retained_artifact(root, old, "claude-code")?;
    ensure!(current == Some(old), "Installed plugin ownership changed since the interrupted update");
    let changed = native::install(target, plugin_id, Path::new(str_field(&artifact, "path")?),
        (str_field(&artifact, "name")?, str_field(&artifact, "version")?),
        installed.map(|_| native_id), "reinstall")?;
    ensure!(changed == native_id, "Restored Claude plugin identity changed");
    let observed = native::inventory(target, receipts);
    installed_as_planned(&observed, &json!({
        "kind":"reinstall", "plugin_id":plugin_id, "to_version":old["version"], "artifact":artifact
    }))?;
    cache_inventories(root, [(target, &observed)])?;
    fs::remove_file(path)?;
    Ok(())
}

fn recover_sync(root: &Path, reg: &Value, receipts: &mut Value) -> Result<Value> {
    let mut recovered = vec![];
    let mut errors = vec![];
    for target in reg["targets"].as_array().context("targets")? {
        if !rollback_path(root, target)?.try_exists()? { continue; }
        let result = lock_target(target).and_then(|_lock| recover_replacement(root, target, receipts));
        match result {
            Ok(()) => recovered.push(text(&target["name"])),
            Err(error) => errors.push(format!("{}: {error:#}", text(&target["name"]))),
        }
    }
    let path = root.join("journal.json");
    if path.exists() {
        let mut journal = read(&path)?;
        if journal["status"] == "running" {
            // Incomplete commands are never replayed. A fresh inventory supplies the next plan.
            if let Some(in_flight) = journal.get("in_flight") {
                match reconcile_interrupted_install(root, reg, receipts, in_flight) {
                    Ok(Some(target)) => recovered.push(target),
                    Ok(None) => {}
                    Err(error) => errors.push(format!("{error:#}")),
                }
            }
            sync_status::invalidate_plan(root, true)?;
            forget_inventories(root, reg["targets"].as_array().context("targets")?.iter()
                .filter_map(|target| target["id"].as_str()))?;
            journal["status"] = json!("interrupted");
            write(&path, &journal)?;
            log(root, "sync", "interrupted", "Muro stopped during sync. Check the current harness state before retrying.")?;
        }
    }
    if !recovered.is_empty() || !errors.is_empty() {
        sync_status::invalidate_plan(root, true)?;
        let message = if errors.is_empty() {
            format!("Verified the previous plugin installation on {}", recovered.join(", "))
        } else {
            format!("Plugin recovery still needed on {}", errors.join(". "))
        };
        log(root, "sync recovery", if errors.is_empty() { "complete" } else { "failed" }, &message)?;
    }
    Ok(json!({"recovered":recovered,"errors":errors}))
}

fn reconcile_interrupted_install(
    root: &Path, reg: &Value, receipts: &mut Value, in_flight: &Value,
) -> Result<Option<String>> {
    let op = &in_flight["operation"];
    if op["codex_agents_cleanup"] == true
        || !op["artifact"].is_object()
        || !matches!(op["kind"].as_str(), Some("install" | "update" | "reinstall"))
        || in_flight["registry_revision"] != reg["revision"]
    {
        return Ok(None);
    }
    let target_id = str_field(op, "target_id")?;
    let target = reg["targets"].as_array().context("targets")?.iter()
        .find(|target| target["id"] == target_id).context("Interrupted target was removed")?;
    if in_flight["target_hash"] != target_identity(target) || rollback_path(root, target)?.try_exists()? {
        return Ok(None);
    }
    let artifact = &op["artifact"];
    let native_id = str_field(artifact, "native_id")?;
    let _lock = lock_target(target)?;
    let observed = native::inventory(target, receipts);
    observed_complete(&observed)?;
    let entries = observed["plugins"].as_array().context("plugins")?;
    // If a rename was interrupted before the old copy went away, let a normal plan see
    // both copies. Do not mark the replacement as complete and orphan the old receipt.
    if op["previous_id"].as_str().is_some_and(|previous|
        previous != native_id && entries.iter().any(|entry| entry["id"] == previous))
        || !entries.iter().any(|entry| entry["id"] == native_id
            && entry["version"] == op["to_version"]
            && (entry["enabled"] != false || op["keeps_off"] == true)
            && installed_files_match(entry, artifact))
    {
        return Ok(None);
    }
    let name = match artifact["name"].as_str() {
        Some(name) => name.to_owned(),
        None => native::identity(str_field(target, "harness")?, Path::new(str_field(artifact, "path")?))?.0,
    };
    let mut next = receipts.clone();
    put_install_receipt(&mut next, op, native_id, &name)?;
    write(&root.join("receipts.json"), &next)?;
    *receipts = next;
    Ok(Some(text(&target["name"])))
}

fn verify_operation_inputs(
    root: &Path, reg: &Value, currency: &projects::Currency<'_>, target: &Value, op: &Value,
) -> Result<()> {
    if matches!(op["kind"].as_str(), Some("remove" | "remove-marketplace"))
        || op["codex_agents_cleanup"] == true
    {
        return Ok(());
    }
    let a = &op["artifact"];
    let base_digest = a["source_digest"].as_str().unwrap_or(str_field(a, "digest")?);
    let plugin = reg["plugins"].as_array().context("plugins")?.iter()
        .find(|plugin| plugin["id"] == op["plugin_id"]).context("Plugin disappeared")?;
    let harness = str_field(target, "harness")?;
    if a["retained"] != true {
        currency.check(plugin, harness)?;
        if let Some(distribution) = plugin["distributions"].as_array().into_iter().flatten()
            .find(|d| d["harness"] == harness && d["project_digest"].is_string())
        {
            let key = if a["component"] == native::HERMES_MCP {
                "project_companion_digest"
            } else {
                "project_artifact_digest"
            };
            ensure!(distribution[key].is_string() && distribution[key] == base_digest,
                "Project adapter differs from its verified archive. Check for updates before applying");
        }
    }
    instructions::ensure_distribution(root, plugin, a)?;
    ensure!(tree_hash(Path::new(str_field(a, "source")?))? == base_digest
        && tree_hash(Path::new(str_field(a, "path")?))? == a["digest"],
        "Artifact changed since plan; prepare again");
    Ok(())
}

fn execute_operation(root: &Path, target: &Value, receipts: &mut Value, op: &Value) -> Result<()> {
    if op["codex_agents_cleanup"] == true {
        let observed = native::inventory(target, receipts);
        observed_complete(&observed)?;
        return cache_inventories(root, [(target, &observed)]);
    }
    let mut next = receipts.clone();
    let mut install = None;
    match str_field(op, "kind")? {
        "remove" => {
            native::remove(target, str_field(op, "native_id")?)?;
            next.as_object_mut().context("receipts")?.retain(|_, receipt|
                receipt["target_id"] != op["target_id"] || receipt["native_id"] != op["native_id"]);
        }
        "remove-marketplace" => {
            let plugins: Vec<_> = op["plugins"].as_array().into_iter().flatten()
                .filter_map(Value::as_str).collect();
            native::remove_marketplace(target, str_field(op, "name")?, &plugins)?;
            next.as_object_mut().context("receipts")?.retain(|_, receipt|
                receipt["target_id"] != op["target_id"]
                || !receipt["native_id"].as_str().is_some_and(|id| plugins.contains(&id)));
        }
        "activate" => native::activate(target, str_field(op, "previous_id")?)?,
        kind @ ("install" | "update" | "reinstall") => {
            let artifact = &op["artifact"];
            let path = Path::new(str_field(artifact, "path")?);
            let name = match artifact["name"].as_str() {
                Some(name) => name.to_owned(),
                None => native::identity(str_field(target, "harness")?, path)?.0,
            };
            let target_id = str_field(op, "target_id")?;
            let plugin_id = str_field(op, "plugin_id")?;
            let skip_native_reinstall = op["codex_agents_only"] == true
                && installed_as_planned(&native::inventory(target, &next), op).is_ok();
            let native_id = if skip_native_reinstall {
                str_field(artifact, "native_id")?.to_owned()
            } else {
                native::install(target, plugin_id, path,
                    (&name, str_field(artifact, "version")?), op["previous_id"].as_str(), kind)?
            };
            let component = artifact["component"].as_str();
            let key = put_install_receipt(&mut next, op, &native_id, &name)?;
            if receipt_for(receipts, target_id, plugin_id, component).is_none() {
                install = Some(key);
            }
        }
        kind => bail!("Unknown planned operation: {kind}"),
    }
    let observed = native::inventory(target, &next);
    let verification = match op["kind"].as_str() {
        Some("remove") => observed_complete(&observed).and_then(|()| {
            ensure!(!observed["plugins"].as_array().context("plugins")?.iter()
                .any(|entry| entry["id"] == op["native_id"]), "Uninstall did not remove {}", op["name"]);
            Ok(())
        }),
        Some("remove-marketplace") => observed_complete(&observed).and_then(|()| {
            ensure!(!broken_markets(&observed).any(|market| market["name"] == op["name"]),
                "The marketplace {} is still configured", op["name"]);
            Ok(())
        }),
        _ => installed_as_planned(&observed, op),
    };
    if let Err(error) = verification {
        if let Some(key) = install {
            // Keep ownership discoverable after a first install, but keep the work pending
            // until the host proves the bytes and state actually installed.
            next[&key]["unverified"] = json!(true);
            write(&root.join("receipts.json"), &next)?;
            *receipts = next;
        }
        return Err(error);
    }
    write(&root.join("receipts.json"), &next)?;
    *receipts = next;
    cache_inventories(root, [(target, &observed)])
}

fn put_install_receipt(receipts: &mut Value, op: &Value, native_id: &str, name: &str) -> Result<String> {
    let target_id = str_field(op, "target_id")?;
    let plugin_id = str_field(op, "plugin_id")?;
    let artifact = &op["artifact"];
    let component = artifact["component"].as_str();
    let key = if let Some(part) = component {
        serde_json::to_string(&[target_id, plugin_id, part])?
    } else {
        receipt_key(target_id, plugin_id)
    };
    receipts.as_object_mut().context("receipts")?.retain(|_, receipt|
        receipt["target_id"] != target_id || receipt["plugin_id"] != plugin_id
        || receipt["component"].as_str() != component);
    let mut record = json!({"target_id":target_id,"plugin_id":plugin_id,"native_id":native_id,
        "name":name,"version":op["to_version"],"digest":artifact["digest"],"path":artifact["path"],
        "custom_instructions_digest":artifact["custom_instructions_digest"]});
    if artifact["source_digest"].is_string() {
        record["source_digest"] = artifact["source_digest"].clone();
    }
    if artifact["source_path"].is_string() {
        record["source_path"] = artifact["source_path"].clone();
    }
    if let Some(part) = component {
        record["component"] = json!(part);
    }
    receipts[&key] = record;
    Ok(key)
}

fn reconcile_codex_agents_from_installed(
    reg: &Value,
    target: &Value,
    receipts: &Value,
) -> Result<()> {
    let tid = str_field(target, "id")?;
    let codex_root = Path::new(str_field(target, "root")?);
    let observed = native::inventory(target, receipts);
    observed_complete(&observed)?;
    let installed = observed["plugins"].as_array().context("plugins")?;

    let mut active_muro: Vec<fleet::MuroPackageMeta> = Vec::new();
    for entry in installed.iter().filter(|old| old["present"] != false && old["enabled"] != false) {
        let installed_dir = entry["path"].as_str().filter(|s| !s.is_empty()).map(Path::new);
        let managed_pid = entry["registry_id"].as_str().filter(|pid| {
            reg["plugins"].as_array().into_iter().flatten().any(|p| {
                p["id"].as_str() == Some(*pid)
                    && p["targets"].as_array().is_some_and(|ids| ids.contains(&json!(tid)))
            })
        });
        if let Some(pid) = managed_pid {
            let base_dir = receipt_for(receipts, tid, pid, None)
                .and_then(|r| r["source_path"].as_str().or_else(|| r["path"].as_str()))
                .map(Path::new)
                .or(installed_dir);
            if let Some(bdir) = base_dir {
                let idir = installed_dir.unwrap_or(bdir);
                if let Some(disk_meta) = fleet::installed_meta_reflecting_disk(bdir, idir)?
                    && !active_muro.iter().any(|m| m.slug == disk_meta.slug)
                {
                    active_muro.push(disk_meta);
                }
            }
            continue;
        }
        if let Some(idir) = installed_dir
            && !fleet::has_codex_session_context_hook(idir)
            && let Some(disk_meta) = fleet::installed_meta_reflecting_disk(idir, idir)?
            && !active_muro.iter().any(|m| m.slug == disk_meta.slug)
        {
            active_muro.push(disk_meta);
        }
    }
    active_muro.sort_by(|a, b| a.slug.cmp(&b.slug));
    let prompt = fleet::codex_system_prompt(&active_muro, false);
    let codex_plan = fleet::plan_codex_agents(codex_root, &prompt)?;
    if codex_plan.needs_change {
        fleet::write_codex_agents_atomic(codex_root, codex_plan.desired_content.as_deref())?;
    }
    Ok(())
}

fn apply_failure_summary(in_use: &BTreeSet<String>) -> String {
    let details = "See Activity for details.";
    let Some(first) = in_use.first() else {
        return details.to_owned();
    };
    let harnesses = match in_use.len() {
        1 => first.to_owned(),
        2 => format!("{first} and {}", in_use.last().unwrap()),
        n => format!("{first} and {} more harnesses", n - 1),
    };
    format!("Plugin files are in use on {harnesses}. Close the apps using them, then review and retry. {details}")
}

/// Keep the stale-source guard for removals. A stable no-op may carry an older archive
/// digest after a version-only check, so prove that today's archive still offers that build.
fn verify_removal_sources(
    root: &Path,
    reg: &Value,
    receipts: &Value,
    currency: &projects::Currency<'_>,
    target: &Value,
    inventory: &Value,
) -> Result<()> {
    let harness = str_field(target, "harness")?;
    for plugin in reg["plugins"].as_array().context("plugins")?.iter().filter(|plugin|
        plugin["targets"].as_array().is_some_and(|ids| ids.contains(&target["id"])))
    {
        let Err(stale) = currency.check(plugin, harness) else { continue };
        let Some(artifact) = installed_stable_artifact(root, target, plugin, inventory, receipts) else {
            return Err(stale);
        };
        let Some(verified) = currency.reverify(plugin) else { return Err(stale) };
        let verified = verified.with_context(|| stale.to_string())?;
        let adapter = verified.release.join("adapters").join(harness);
        ensure!(verified.matches_checked_version(plugin)
            && adapter.join("INSTALL.md").is_file()
            && native::distribution_identity(harness, &adapter, &artifact)
                .is_ok_and(|(name, version)| artifact["name"] == name && artifact["version"] == version),
            "{stale:#}");
    }
    Ok(())
}

fn apply(
    root: &Path, reg: &Value, receipts: &mut Value, payload: &Value,
    reader: Option<&projects::ProjectReader<'_>>,
) -> Result<Value> {
    let pid = str_field(payload, "plan_id")?;
    id(pid)?;
    // With `allow_blocked` the operations that are ready run and the blockers are reported
    // as left out; `plan` gives a harness with a blocker no removal.
    let allow_blocked = match &payload["allow_blocked"] {
        Value::Null => false,
        v => v.as_bool().context("allow_blocked must be a boolean")?,
    };
    // With `skip_removals` the removals of the plan are left alone and counted in the answer.
    let skip_removals = match &payload["skip_removals"] {
        Value::Null => false,
        v => v.as_bool().context("skip_removals must be a boolean")?,
    };
    let skip_replacements = match &payload["skip_replacements"] {
        Value::Null => false,
        v => v.as_bool().context("skip_replacements must be a boolean")?,
    };
    let skip_install_update = match &payload["skip_install_update"] {
        Value::Null => false,
        v => v.as_bool().context("skip_install_update must be a boolean")?,
    };
    let skip_restore = match &payload["skip_restore"] {
        Value::Null => false,
        v => v.as_bool().context("skip_restore must be a boolean")?,
    };
    let path = root.join("plans").join(format!("{pid}.json"));
    let plan = read(&path).context("The saved plan is unavailable. Check again before applying.")?;
    ensure!(
        plan["revision"] == reg["revision"],
        "Registry revision changed; calculate a new plan"
    );
    let left_out = plan["blockers"].as_array().context("blockers")?;
    ensure!(
        allow_blocked || left_out.is_empty(),
        "Plan has blockers; resolve them before applying"
    );
    let ops = plan["operations"].as_array().context("operations")?;
    let replacements = ops.iter().filter(|op| auto_category(op) == AutoCategory::Replacement).count();
    ensure!(
        skip_replacements || replacements == 0
            || payload["confirm_replacements"].as_u64() == Some(replacements as u64),
        "Review and confirm the replacement of {replacements} existing Antigravity installations"
    );
    // A plan that uninstalls runs only when the request names how many plugins it uninstalls:
    // a caller that has not read the plan, or does not know the field, removes nothing.
    // `confirm_removals` counts the operations; the refusal says how many plugins they take away.
    let removals = ops.iter().filter(|o| uninstalls(o)).count();
    let plugins: usize = ops
        .iter()
        .filter(|o| uninstalls(o))
        .map(|o| o["plugins"].as_array().map_or(1, Vec::len))
        .sum();
    let noun = if plugins == 1 { "plugin" } else { "plugins" };
    ensure!(
        skip_removals
            || removals == 0
            || payload["confirm_removals"].as_u64() == Some(removals as u64),
        "This plan uninstalls {plugins} {noun}; review it and confirm the removals"
    );
    let skipped = if skip_removals { removals } else { 0 };
    let skipped_replacements = if skip_replacements { replacements } else { 0 };
    let executed: Vec<&Value> = ops
        .iter()
        .filter(|o| match auto_category(o) {
            AutoCategory::InstallUpdate => !skip_install_update,
            AutoCategory::Restore => !skip_restore,
            AutoCategory::Remove => !skip_removals,
            AutoCategory::Replacement => !skip_replacements,
        })
        .collect();
    if executed.is_empty() {
        return applied_snapshot(
            root,
            reg,
            receipts,
            allow_blocked.then_some(left_out.as_slice()),
            skipped,
            skipped_replacements,
            0,
        );
    }
    ensure!(plan["custom_instructions_hash"] == hash(&instructions::bindings(root, reg)?),
        "custom-instructions changed since plan; calculate a new plan");
    let changed: Vec<&Value> = reg["targets"].as_array().context("targets")?.iter()
        .filter(|target| executed.iter().any(|op| op["target_id"] == target["id"]))
        .collect();
    let mut locks = BTreeMap::new();
    let mut blocked_targets = BTreeMap::new();
    for target in &changed {
        let target_id = str_field(target, "id")?;
        match lock_target(target) {
            Ok(lock) => { locks.insert(target_id, lock); }
            Err(error) => { blocked_targets.insert(target_id, format!("{error:#}")); }
        }
    }

    let invs = if plan["inventory_hashes"].is_object() {
        let locked: Vec<_> = changed.iter().copied().filter(|target|
            target["id"].as_str().is_some_and(|id| locks.contains_key(id))).collect();
        scan_inventories(root, &locked, receipts)?
    } else if let Some(scope) = plan.get("inventory_scope") {
        let targets = planned_targets(reg, scope.as_str())?;
        scan_inventories(root, &targets, receipts)?
    } else {
        inventories(root, reg, receipts, true)?
    };
    let has_per_target_hashes = plan["inventory_hashes"].is_object();
    if !has_per_target_hashes {
        for target in &changed {
            let target_id = str_field(target, "id")?;
            if let Some(inventory) = invs
                .as_array()
                .context("inventory")?
                .iter()
                .find(|inventory| inventory["target_id"] == target_id)
                && inventory["complete"] != true
            {
                let reason = inventory["error"]
                    .as_str()
                    .filter(|message| !message.is_empty())
                    .unwrap_or("Target inventory could not be read");
                sync_status::invalidate_plan(root, true)?;
                let message = format!("{}: {reason}", text(&target["name"]));
                log(root, "sync", "failed", &message)?;
                bail!("{message}");
            }
        }
        ensure!(hash(&invs) == str_field(&plan, "inventory_hash")?,
            "Installed inventory changed; calculate a new plan");
    }
    let currency = projects::Currency::new(reg, reader);
    let mut scan_failed = false;
    for target in &changed {
        let target_id = str_field(target, "id")?;
        if blocked_targets.contains_key(target_id) { continue; }
        let operations: Vec<_> = executed.iter().copied().filter(|op| op["target_id"] == target_id).collect();
        let checked = (|| -> Result<()> {
            let Some(inventory) = invs.as_array().context("inventory")?.iter()
                .find(|inventory| inventory["target_id"] == target_id)
            else { bail!("Target inventory missing; calculate a new plan") };
            if inventory["complete"] != true {
                scan_failed = true;
                bail!(
                    "{}",
                    inventory["error"]
                        .as_str()
                        .filter(|message| !message.is_empty())
                        .unwrap_or("Target inventory could not be read")
                );
            }
            if has_per_target_hashes {
                let expected = plan["inventory_hashes"][target_id]
                    .as_str()
                    .context("Target inventory hash missing; calculate a new plan")?;
                ensure!(hash(inventory) == expected, "Installed inventory changed; calculate a new plan");
            }
            ensure!(!rollback_path(root, target)?.try_exists()?,
                "An interrupted update on this target still needs recovery");
            if skip_removals
                && plan["fleet_requires_removals"]
                    .as_array()
                    .is_some_and(|ids| ids.iter().any(|id| id == target_id))
            {
                bail!("Confirm plugin removals on this harness so its Fleet Surface stays within the 15-skill budget and free of duplicate Muro system policies");
            }
            if operations.iter().any(|op| uninstalls(op)) {
                ensure!(!plan["blocked"].as_array().into_iter().flatten().any(|entry| entry["target_id"] == target_id),
                    "A wanted plugin is blocked; calculate a new plan before uninstalling");
                verify_removal_sources(root, reg, receipts, &currency, target, inventory)?;
            }
            for op in operations {
                verify_operation_inputs(root, reg, &currency, target, op)?;
            }
            if target["harness"] == "codex"
                && let Some(codex_state) = plan["codex_agents"].get(target_id)
                && codex_state.is_object()
            {
                fleet::verify_codex_agents_unchanged(
                    Path::new(str_field(target, "root")?),
                    codex_state["expected_sha256"].as_str(),
                )?;
            }
            if let Ok(config) = native::config(target)
                && config.exists()
            {
                write(&root.join("recovery").join(pid).join(format!("{target_id}.json")),
                    &json!({"path":config,"contents":read(&config)?}))?;
            }
            Ok(())
        })();
        if let Err(error) = checked {
            blocked_targets.insert(target_id, format!("{error:#}"));
        }
    }

    if !changed.is_empty()
        && changed
            .iter()
            .all(|target| target["id"].as_str().is_some_and(|id| blocked_targets.contains_key(id)))
    {
        sync_status::invalidate_plan(root, scan_failed)?;
        let reasons = changed.iter().filter_map(|target| {
            let reason = blocked_targets.get(target["id"].as_str()?)?;
            Some(format!("{}: {reason}", text(&target["name"])))
        }).collect::<Vec<_>>().join(". ");
        if scan_failed {
            log(root, "sync", "failed", &reasons)?;
        }
        bail!("{reasons}");
    }
    sync_status::invalidate_plan(root, false)?;
    let changed_ids: Vec<_> = changed.iter().filter_map(|target| target["id"].as_str())
        .filter(|id| !blocked_targets.contains_key(*id)).collect();
    let plugin_install = plan["plugin_id"].is_string();
    if plugin_install {
        sync_status::invalidate_counts(root)?;
    }
    forget_inventories(root, changed_ids)?;
    let journal = root.join("journal.json");
    let mut done = vec![];
    let mut deferred = vec![];
    let mut in_use = BTreeSet::new();
    let mut busy_targets = BTreeSet::new();
    let mut refresh = BTreeSet::new();
    for &op in &executed {
        let target_id = str_field(op, "target_id")?;
        let target = changed.iter().copied().find(|target| target["id"] == target_id)
            .context("Target disappeared")?;
        let subject = format!("{} / {}", text(&target["name"]), text(&op["name"]));
        if let Some(reason) = blocked_targets.get(target_id) {
            deferred.push(json!(format!("{subject}: {reason}")));
            continue;
        }
        if uninstalls(op) && busy_targets.contains(target_id) {
            deferred.push(json!(format!("{subject}: removal waits until the blocked update can run")));
            continue;
        }
        write(&journal, &json!({"plan_id":pid,"status":"running","completed":done,"blockers":left_out,
            "in_flight":{"operation":op,"target_hash":target_identity(target),"registry_revision":reg["revision"]}}))?;
        let rollback = set_replacement_rollback(root, target, receipts, op);
        let result = rollback.and_then(|rollback| {
            match execute_operation(root, target, receipts, op) {
                Ok(()) => {
                    if rollback { fs::remove_file(rollback_path(root, target)?)?; }
                    Ok(())
                }
                Err(error) if rollback => match recover_replacement(root, target, receipts) {
                    Ok(()) => Err(error.context("The previous Claude plugin was restored")),
                    Err(recovery) => Err(error.context(format!("Automatic rollback needs recovery: {recovery:#}"))),
                },
                Err(error) => Err(error),
            }
        });
        if let Err(error) = result {
            refresh.insert(target_id);
            let reason = format!("{error:#}");
            deferred.push(json!(format!("{subject}: {reason}")));
            let files_in_use = native::files_in_use(&error);
            if files_in_use {
                in_use.insert(text(&target["name"]));
            }
            if let Some(busy) = error.downcast_ref::<native::InUse>() {
                let _ = holds::record(root, op, busy);
                busy_targets.insert(target_id);
            } else if !(files_in_use && target["harness"] == "codex" && op["kind"] == "remove") {
                // A Codex cache removal affects a single native ID. Sharing violations can
                // leave that copy pending while the remaining reviewed removals run.
                blocked_targets.insert(target_id, format!("An earlier change on this target failed. {reason}"));
            }
            write(&journal, &json!({"plan_id":pid,"status":"running","completed":done,"blockers":left_out,"left_out":deferred}))?;
            continue;
        }
        done.push(op.clone());
        let _ = holds::release(root, op);
        write(&journal, &json!({"plan_id":pid,"status":"running","completed":done,"blockers":left_out,"left_out":deferred}))?;
    }
    for &target in &changed {
        let target_id = str_field(target, "id")?;
        if target["harness"] != "codex"
            || blocked_targets.contains_key(target_id)
            || !done.iter().any(|op| op["target_id"] == target_id)
        {
            continue;
        }
        let planned_count = ops.iter().filter(|op| op["target_id"] == target_id).count();
        let done_count = done.iter().filter(|op| op["target_id"] == target_id).count();
        let codex_update = if planned_count == done_count
            && let Some(codex_state) = plan["codex_agents"].get(target_id)
            && codex_state.is_object()
        {
            if codex_state["needs_change"] == true {
                fleet::write_codex_agents_atomic(
                    Path::new(str_field(target, "root")?),
                    codex_state["desired_content"].as_str(),
                )
            } else {
                Ok(())
            }
        } else {
            reconcile_codex_agents_from_installed(reg, target, receipts)
        };
        if let Err(error) = codex_update {
            deferred.push(json!(format!("{} / Codex AGENTS.md: {error:#}", text(&target["name"]))));
        }
    }
    let refresh: Vec<_> = changed.iter().copied().filter(|target|
        target["id"].as_str().is_some_and(|id| refresh.contains(id))).collect();
    if !refresh.is_empty() && let Err(error) = scan_inventories(root, &refresh, receipts) {
        deferred.push(json!(format!("Could not refresh the affected harnesses: {error:#}")));
    }
    let status = if deferred.is_empty() && left_out.is_empty() {
        "complete"
    } else if done.is_empty() {
        "failed"
    } else {
        "partial"
    };
    let all_left_out: Vec<_> = left_out.iter().chain(&deferred).cloned().collect();
    write(&journal, &json!({"plan_id":pid,"status":status,"completed":done,"left_out":all_left_out}))?;

    let mut message = format!("{} {} applied and checked", done.len(), if done.len() == 1 { "change" } else { "changes" });
    if !deferred.is_empty() || !left_out.is_empty() {
        let reasons = left_out.iter().chain(&deferred).filter_map(Value::as_str).collect::<Vec<_>>().join(". ");
        message.push_str(&format!(". Left out: {reasons}"));
    }
    log(root, "sync", status, &message)?;
    if !plugin_install && !done.is_empty() {
        let mut synced = done.iter().map(|op| str_field(op, "target_id")).collect::<Result<Vec<_>>>()?;
        synced.sort_unstable();
        synced.dedup();
        sync_status::record_sync(root, &synced, done.len())?;
    }
    if !plugin_install && plan["inventory_scope"].is_null() {
        // The per-operation checks already observed the changed targets; the others were
        // read during preflight. Reuse those observations when publishing remaining work.
        let publish = (|| {
            let observed = enabled_observations(reg, &inventories(root, reg, receipts, false)?)?;
            let remaining = self::plan(root, reg, receipts, (None, None, None), Some(observed), reader)?;
            persist_plan(root, reg, &remaining, (None, None, None), None)
        })();
        if let Err(error) = publish {
            log(root, "plan", "failed", &format!("The harnesses could not be read again after the sync: {error:#}"))?;
        }
    }
    if done.is_empty() && !allow_blocked {
        let recovery = apply_failure_summary(&in_use);
        let summary = format!("0 changes applied. {} left out. {recovery}", all_left_out.len());
        return Err(ApplyFailure { summary, detail: message }.into());
    }
    let mut result = applied_snapshot(root, reg, receipts,
        (allow_blocked || !all_left_out.is_empty()).then_some(all_left_out.as_slice()),
        skipped, skipped_replacements, done.len())?;
    result["status"] = json!(status);
    result["failures"] = json!(deferred);
    if !deferred.is_empty() {
        result["failure_summary"] = json!(apply_failure_summary(&in_use));
    }
    Ok(result)
}
fn maintenance(root: &Path, reg: &Value, receipts: &Value, p: &Value) -> Result<Value> {
    let kind = str_field(p, "kind")?;
    match kind {
        "verify" => {
            let mut details = vec![];
            for (_, r) in receipts.as_object().context("receipts")? {
                let path = Path::new(str_field(r, "path")?);
                match tree_hash(path) {
                    Ok(h) if r["digest"] == h => details.push(format!(
                        "{} / {}: artifact intact",
                        r["target_id"], r["plugin_id"]
                    )),
                    _ => details.push(format!(
                        "{} / {}: artifact missing or changed; resolve and reinstall",
                        r["target_id"], r["plugin_id"]
                    )),
                }
            }
            let inv = inventories(root, reg, receipts, true)?;
            for i in inv.as_array().unwrap() {
                if i["complete"] != true {
                    details.push(format!("Inventory error: {}", text(&i["error"])));
                }
            }
            Ok(json!({"message":"Artifact and inventory inspection complete","details":details}))
        }
        "cleanup" => {
            let mut removed = vec![];
            let dir = root.join("artifacts");
            if dir.exists() {
                for e in fs::read_dir(&dir)? {
                    let e = e?;
                    let name = e.file_name().to_string_lossy().to_string();
                    if !receipts
                        .as_object()
                        .unwrap()
                        .values()
                        .any(|r| r["digest"] == name || r["source_digest"] == name)
                    {
                        ensure!(
                            name.len() == 64
                                && name.chars().all(|c| c.is_ascii_hexdigit())
                                && !e.path().is_symlink(),
                            "Unexpected artifact directory"
                        );
                        let resolved = e.path().canonicalize()?;
                        ensure!(
                            resolved.starts_with(dir.canonicalize()?),
                            "Artifact outside cache"
                        );
                        fs::remove_dir_all(resolved)?;
                        removed.push(name);
                    }
                }
            }
            log(
                root,
                "maintenance",
                "complete",
                "Unused builds removed. Check again before the next sync.",
            )?;
            Ok(
                json!({"message":format!("Removed {} unused artifacts",removed.len()),"details":removed}),
            )
        }
        _ => bail!("Unknown maintenance action"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn skill_inventory_only_uses_the_hosts_structured_visibility_flag() {
        let temporary = tempfile::tempdir().unwrap();
        let skill = temporary.path().join("skills").join("example");
        fs::create_dir_all(skill.join("agents")).unwrap();
        let markdown = skill.join("SKILL.md");
        fs::write(&markdown, "---\nname: example\ndisable-model-invocation: true\n").unwrap();
        let policy = skill.join("agents").join("openai.yaml");
        fs::write(&policy, "policy: {allow_implicit_invocation: false} # explicit only\n").unwrap();

        assert_eq!(artifact_skills("codex", temporary.path()), Some(BTreeSet::new()));
        let visible = Some(BTreeSet::from(["example".to_owned()]));
        assert_eq!(artifact_skills("claude-code", temporary.path()), visible);

        fs::write(&markdown, "---\nname: example\nmetadata:\n  disable-model-invocation: true\n---\n").unwrap();
        fs::write(&policy, "interface: {allow_implicit_invocation: false}\npolicy: {allow_implicit_invocation: 'false'}\n").unwrap();
        assert_eq!(artifact_skills("claude-code", temporary.path()), visible);
        assert_eq!(artifact_skills("codex", temporary.path()), visible);
    }

    #[test]
    fn harnesses_that_change_alike_share_one_surface_warning() {
        let line = |target: &str, installed, total, adds: &str| SurfaceLine { target_name: target.to_owned(), installed, total, adds: adds.to_owned() };
        let tail = "Above 15 a host picks the right skill less often. Sync fewer plugins to a harness, or harmonize a package into fewer, wider entries.";
        assert_eq!(surface_messages(&[]), Vec::<String>::new());
        assert_eq!(
            surface_messages(&[line("Claude Code", 8, 16, "Suite B adds 8")]),
            vec![format!("Claude Code goes from 8 to 16 skills: Suite B adds 8. {tail}")]
        );
        // The same change on three harnesses is said once; a harness with another count keeps its own line, in the order they were read.
        assert_eq!(
            surface_messages(&[
                line("Claude Code", 8, 16, "Suite B adds 8"),
                line("Pi", 12, 20, "Suite B adds 8"),
                line("Codex CLI", 8, 16, "Suite B adds 8"),
                line("Antigravity CLI", 8, 16, "Suite B adds 8"),
            ]),
            vec![
                format!("Claude Code, Codex CLI and Antigravity CLI each go from 8 to 16 skills: Suite B adds 8. {tail}"),
                format!("Pi goes from 12 to 20 skills: Suite B adds 8. {tail}"),
            ]
        );
        assert_eq!(
            surface_messages(&[line("Claude Code", 0, 16, "Suite A adds 8 and Suite B adds 8"), line("Pi", 0, 16, "Suite A adds 8 and Suite B adds 8")]),
            vec![format!("Claude Code and Pi each go from 0 to 16 skills: Suite A adds 8 and Suite B adds 8. {tail}")]
        );
        // The same count reached through other plugins is another fact.
        assert_eq!(surface_messages(&[line("Claude Code", 0, 16, "Suite A adds 16"), line("Pi", 0, 16, "Suite B adds 16")]).len(), 2);
        assert_eq!(name_list::<&str>(&[]), "");
        assert_eq!(name_list(&["A"]), "A");
        assert_eq!(name_list(&["A", "B"]), "A and B");
        assert_eq!(name_list(&["A", "B", "C"]), "A, B and C");
    }
    #[test]
    fn startup_recognizes_an_interrupted_install_only_from_verified_installed_bytes() {
        let temporary = tempfile::tempdir().unwrap();
        let root = temporary.path().join("registry");
        let profile = temporary.path().join("profile");
        let source = temporary.path().join("source");
        fs::create_dir(&profile).unwrap();
        fs::create_dir(&source).unwrap();
        fs::write(source.join("package.json"), r#"{"name":"demo","version":"1.0.0","type":"module","main":"index.js"}"#).unwrap();
        fs::write(source.join("index.js"), "export default async () => ({})").unwrap();
        let target = json!({"id":"oc","name":"OpenCode","harness":"opencode","root":profile,
            "executable":"","enabled":true,"exclusive":false});
        let saved = request(&root, "save_target", json!({"revision":0,"target":target})).unwrap();
        let saved = request(&root, "save_plugin", json!({"revision":saved["registry"]["revision"],
            "plugin":{"id":"demo","name":"Demo","source":source,"policy":"head","pinned_version":"",
                "targets":["oc"],"distributions":[{"harness":"opencode","path":source,"version":"1.0.0"}]}})).unwrap();
        let plan = request(&root, "plan", json!({})).unwrap();
        let op = &plan["operations"][0];
        write(&profile.join("opencode.json"), &json!({"plugins":[op["artifact"]["native_id"]]})).unwrap();
        let journal = root.join("journal.json");
        write(&journal, &json!({"status":"running","plan_id":plan["id"],"completed":[],
            "in_flight":{"operation":op,"target_hash":target_identity(&target),
                "registry_revision":saved["registry"]["revision"]}})).unwrap();

        assert_eq!(request(&root, "recover_sync", json!({})).unwrap()["recovered"], json!(["OpenCode"]));
        assert_eq!(read(&journal).unwrap()["status"], "interrupted");
        assert_eq!(request(&root, "plan", json!({})).unwrap()["operations"], json!([]));
    }
    #[test]
    fn snapshots_read_cli_observations_without_running_the_host_and_use_current_ownership() {
        let data = tempfile::tempdir().unwrap();
        let target = json!({"id":"claude","name":"Claude Code","harness":"claude-code",
            "root":data.path(),"executable":"no-such-executable"});
        let registry = json!({"targets":[target]});
        let empty = inventories(data.path(), &registry, &json!({}), false).unwrap();
        assert_eq!(empty[0]["unscanned"], true);
        assert!(empty[0]["error"].as_str().unwrap().contains("Check now"));
        let observed = json!({"target_id":"claude","target_hash":hash(&target),"complete":true,
            "plugins":[{"id":"demo@m","managed":true,"registry_id":"previous","receipt_id":"old","component":"old"}]});
        write(&data.path().join("inventory.json"), &json!({"claude":observed})).unwrap();
        let receipts = json!({"new":{"target_id":"claude","native_id":"demo@m","plugin_id":"new-owner"}});
        let current = inventories(data.path(), &registry, &receipts, false).unwrap();
        assert_eq!(current[0]["complete"], true);
        assert_eq!(current[0]["plugins"][0], json!({"id":"demo@m","managed":true,"registry_id":"new-owner","receipt_id":"new"}));
        let unowned = inventories(data.path(), &registry, &json!({}), false).unwrap();
        assert_eq!(unowned[0]["plugins"][0], json!({"id":"demo@m","managed":false}));
    }

    #[test]
    fn a_snapshot_during_plugin_removal_keeps_the_last_complete_revision() {
        let data = tempfile::tempdir().unwrap();
        let root = data.path();
        let target = json!({"id":"claude","name":"Claude Code","harness":"claude-code","root":root});
        let mut registry = read_registry(root).unwrap();
        registry["targets"] = json!([target]);
        registry["plugins"] = json!([{"id":"demo","targets":["claude"]}]);
        save_registry(root, &mut registry).unwrap();
        write(&root.join("inventory.json"), &json!({"claude":{
            "target_id":"claude","target_hash":hash(&target),"complete":true,
            "plugins":[{"id":"demo@m"}]
        }})).unwrap();
        let receipts = root.join("receipts.json");
        write(&receipts, &json!({"receipt":{"target_id":"claude","native_id":"demo@m","plugin_id":"demo"}})).unwrap();
        let before = request(root, "snapshot", json!({})).unwrap();
        assert_eq!(before["inventory"][0]["plugins"][0]["registry_id"], "demo");

        let (writer, mut registry) = locked_registry(root).unwrap();
        registry["plugins"] = json!([]);
        save_registry(root, &mut registry).unwrap();
        // The new registry is on disk and the old receipts are still on disk.
        assert_eq!(request(root, "snapshot", json!({})).unwrap(), before);
        write(&receipts, &json!({})).unwrap();
        drop(writer);

        let after = request(root, "snapshot", json!({})).unwrap();
        assert_eq!(after["registry"]["plugins"], json!([]));
        assert_eq!(after["inventory"][0]["plugins"][0]["managed"], false);
    }

    #[test]
    fn a_linked_row_resolves_the_listed_archive_without_selecting_new_targets_or_another_plugin() {
        let data = tempfile::tempdir().unwrap();
        let archive = data.path().join("project.mp");
        fs::write(&archive, "the project file").unwrap();
        let digest = projects::file_digest(&archive).unwrap();
        let cache = data.path().join("unpack/release");
        let release = cache.join("sample");
        for harness in ["pi", "opencode"] {
            let adapter = release.join("adapters").join(harness);
            fs::create_dir_all(&adapter).unwrap();
            fs::write(adapter.join("package.json"), r#"{"name":"sample","version":"1"}"#).unwrap();
            fs::write(adapter.join("INSTALL.md"), "Install").unwrap();
        }
        let legacy = json!({"id":"sample","project":"sample","source":cache,"name":"My sample","policy":"head",
            "targets":["pi-main"],"distributions":[{"harness":"pi","origin":"muro","project_digest":digest}]});
        let registry = json!({"projects":[{"id":"sample","path":archive}], "settings":{}});
        let before = resolve_plugin(data.path(), &registry, &legacy, None).unwrap();
        assert_eq!(before["distributions"], legacy["distributions"]);
        let build = |release: &Path| projects::VerifiedBuild {
            release:release.to_path_buf(), version:"1".into(), digest:digest.clone(),
        };
        let mut empty = legacy.clone();
        empty["distributions"] = json!([]);
        let recovered = resolve_plugin(data.path(), &registry, &empty, Some(&|_, _| Ok(build(&release)))).unwrap();
        assert_eq!(recovered["resolved_project"]["harnesses"], json!(["opencode", "pi"]));
        assert_eq!(recovered["targets"], legacy["targets"]);
        let resolved = resolve_plugin(data.path(), &registry, &legacy, Some(&|_, _| Ok(build(&release)))).unwrap();
        for field in ["id", "project", "name", "targets"] {
            assert_eq!(resolved[field], legacy[field]);
        }
        assert_eq!(resolved["source"], json!(archive));
        assert_eq!(resolved["resolved_project"]["harnesses"], json!(["opencode","pi"]));
        let error = resolve_plugin(data.path(), &registry, &resolved, Some(&|_, _| Ok(build(&cache.join("other"))))).unwrap_err();
        assert!(format!("{error:#}").contains("now holds other, but this plugin belongs to sample"));
    }

    #[test]
    fn source_preview_shows_only_the_verified_harnesses_without_saving_a_plugin() {
        let data = tempfile::tempdir().unwrap();
        let fixture = tempfile::tempdir().unwrap();
        let archive = fixture.path().join("sample.mp");
        fs::write(&archive, "test archive").unwrap();
        let release = fixture.path().join("release/sample");
        let adapter = release.join("adapters/codex");
        fs::create_dir_all(adapter.join(".codex-plugin")).unwrap();
        fs::write(adapter.join(".codex-plugin/plugin.json"), r#"{"name":"sample","version":"2"}"#).unwrap();
        fs::write(adapter.join("INSTALL.md"), "Install Codex").unwrap();
        let source = json!({"id":"draft","source":archive,"policy":"head","pinned_version":"",
            "targets":[],"name":"","distributions":[{"harness":"pi","path":adapter,"version":"2"}]});
        let before = request(data.path(), "registry", json!({})).unwrap();
        let preview = request_with_projects(data.path(), "inspect_plugin_source", json!({"plugin":source}), &|_, file| {
            Ok(projects::VerifiedBuild { release:release.clone(), version:"2".into(), digest:projects::file_digest(file)? })
        }).unwrap();
        assert_eq!(preview, json!({"harnesses":["codex"],"project_version":"2"}));
        assert_eq!(request(data.path(), "registry", json!({})).unwrap(), before);
        assert!(!data.path().join("inventory.json").exists());
    }

    #[test]
    fn a_failed_verification_gives_the_error_as_text_not_as_a_json_value() {
        let observed = json!({"complete":false,"error":r"Target configuration directory does not exist: C:\gone"});
        assert_eq!(
            observed_complete(&observed).unwrap_err().to_string(),
            r"Replacement verification failed: Target configuration directory does not exist: C:\gone"
        );
        assert!(observed_complete(&json!({"complete":true,"error":null})).is_ok());
    }
    #[test]
    fn the_digest_of_an_installed_copy_is_its_folder_hash_or_none_when_there_is_no_folder() {
        let tmp = tempfile::tempdir().unwrap();
        fs::write(tmp.path().join("SKILL.md"), "INSTALLED").unwrap();
        let digest = tree_hash(tmp.path()).unwrap();
        assert_eq!(installed_digest(&json!({"path":tmp.path()})), digest);
        // An entry with no folder, or one whose folder is gone, has none: the plan then updates.
        for path in [json!(""), json!(null), json!(tmp.path().join("gone"))] {
            assert_eq!(installed_digest(&json!({"path":path})), "");
        }
        assert_eq!(installed_digest(&json!({})), "");
    }
    #[test]
    fn a_copy_of_the_same_name_is_taken_over_from_the_person_or_from_another_plugin_once() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path();
        let copy = root.join("cache/sample/sample/0.6.0");
        fs::create_dir_all(&copy).unwrap();
        fs::write(copy.join("SKILL.md"), "PUBLISHED").unwrap();
        let mut registry = json!({"targets":[{"id":"cc","name":"Claude Code"},{"id":"cx","name":"Codex"}],"plugins":[
            {"id":"sample","name":"Sample","targets":["cc","cx"]},
            {"id":"adopted","name":"sample","targets":["cc","cx"]}]});
        let entry = |registry_id: Option<&str>| {
            let mut e = json!({"id":"sample@sample","name":"sample@sample","plugin_name":"sample",
                "version":"0.6.0","path":copy.to_string_lossy(),"managed":registry_id.is_some()});
            if let Some(owner) = registry_id { e["registry_id"] = json!(owner); }
            e
        };
        // Held by another plugin of the list: it lets that harness go, and its receipt goes with it.
        let mut receipts = json!({});
        for target in ["cc", "cx"] {
            receipts[receipt_key(target, "adopted")] =
                json!({"target_id":target,"plugin_id":"adopted","native_id":"sample@sample"});
        }
        assert!(claim(root, &mut registry, &mut receipts, "sample", "cc", "sample", &[entry(Some("adopted"))]).unwrap());
        assert_eq!(registry["plugins"][1]["targets"], json!(["cx"]), "only that harness");
        let all = receipts.as_object().unwrap();
        assert_eq!(all.len(), 2, "{receipts}");
        let taken = &receipts[receipt_key("cc", "sample")];
        assert_eq!((taken["native_id"].as_str(), taken["version"].as_str(), taken["adopted"].as_bool()), (Some("sample@sample"), Some("0.6.0"), Some(true)));
        assert_eq!(taken["digest"], json!(tree_hash(&copy).unwrap()));
        assert_eq!(receipts[receipt_key("cx", "adopted")]["plugin_id"], "adopted", "the other harness is untouched");
        // A copy the person installed, that no plugin of the list holds.
        assert!(claim(root, &mut registry, &mut receipts, "sample", "cx", "sample", &[entry(None)]).unwrap());
        assert_eq!(receipts[receipt_key("cx", "sample")]["plugin_id"], "sample");
        // Nothing to take: the plugin has its own copy there, the name differs, or the files are gone.
        let before = (registry.clone(), receipts.clone());
        let mut gone = entry(None);
        gone["present"] = json!(false);
        for entries in [vec![entry(Some("sample")), entry(None)], vec![entry(None)], vec![gone]] {
            let name = if entries.len() == 1 && entries[0]["present"] != false { "other" } else { "sample" };
            assert!(!claim(root, &mut registry, &mut receipts, "sample", "cx", name, &entries).unwrap());
        }
        assert_eq!((registry.clone(), receipts.clone()), before);
        // A plugin that does not list the harness takes nothing there.
        registry["plugins"][0]["targets"] = json!(["cx"]);
        let error = claim(root, &mut registry, &mut receipts, "sample", "cc", "sample", &[entry(None)]).unwrap_err();
        assert_eq!(error.to_string(), "Sample must list Claude Code to take over the copy there");
    }
    #[test]
    fn verification_compares_installed_files_with_the_artifact_and_requires_a_path() {
        let tmp = tempfile::tempdir().unwrap();
        fs::write(tmp.path().join("SKILL.md"), "ORIGINAL").unwrap();
        let op = json!({"artifact":{"digest":tree_hash(tmp.path()).unwrap()}});
        let entry = json!({"path":tmp.path()});
        assert!(installed_files_match(&entry, &op["artifact"]));
        fs::write(tmp.path().join("SKILL.md"), "BROKEN").unwrap();
        assert!(!installed_files_match(&entry, &op["artifact"]));
        assert!(!installed_files_match(&json!({"path":tmp.path().join("missing")}), &op["artifact"]));
        assert!(!installed_files_match(&json!({"path":""}), &op["artifact"]));
    }
    #[test]
    fn a_claude_code_plugin_without_a_manifest_is_prepared_under_its_resolved_name_and_version() {
        let tmp = tempfile::tempdir().unwrap();
        let data = tmp.path().join("data");
        let source = tmp.path().join("ay");
        fs::create_dir_all(&data).unwrap();
        fs::create_dir_all(source.join("skills/hello")).unwrap();
        fs::write(source.join("skills/hello/SKILL.md"), "Say hello.").unwrap();
        let plugin = json!({"id":"p1","name":"Ay","policy":"head","distributions":[
            {"harness":"claude-code","path":source,"name":"ay","version":"0123456789ab","origin":"native"}]});
        let artifact = prepare(&data, &plugin, "claude-code").unwrap();
        assert_eq!(artifact["name"], "ay");
        assert_eq!(artifact["version"], "0123456789ab");
        assert_eq!(artifact["native_id"], "ay@muro-p1");
        // The receipt keeps the name, so a reinstall of the retained copy needs no manifest either.
        let receipt = json!({"path":artifact["path"],"digest":artifact["digest"],"native_id":"ay@muro-p1",
            "name":"ay","version":"0123456789ab"});
        let retained = retained_artifact(&data, &receipt, "claude-code").unwrap();
        assert_eq!(retained["name"], "ay");
        assert_eq!(retained["version"], "0123456789ab");
    }

    #[test]
    fn auto_category_maps_install_restore_removal_and_reviewed_replacement_operations() {
        assert_eq!(
            auto_category(&json!({"kind":"install","reason":"Missing desired distribution"})),
            AutoCategory::InstallUpdate
        );
        assert_eq!(
            auto_category(&json!({"kind":"update","reason":"Reconcile desired artifact"})),
            AutoCategory::InstallUpdate
        );
        assert_eq!(
            auto_category(&json!({"kind":"update","replaces_existing":true})),
            AutoCategory::Replacement
        );
        assert_eq!(
            auto_category(&json!({"kind":"activate","reason":"Reconcile desired artifact"})),
            AutoCategory::Restore
        );
        assert_eq!(
            auto_category(&json!({"kind":"update","reason":"Files missing"})),
            AutoCategory::Restore
        );
        assert_eq!(
            auto_category(&json!({"kind":"update","reason":"Installed but switched off"})),
            AutoCategory::Restore
        );
        assert_eq!(
            auto_category(&json!({"kind":"reinstall","reason":"Its marketplace cannot be loaded"})),
            AutoCategory::Restore
        );
        assert_eq!(
            auto_category(&json!({"kind":"remove","reason":"Not in desired registry for this target"})),
            AutoCategory::Remove
        );
        assert_eq!(
            auto_category(&json!({"kind":"remove-marketplace","plugins":["a@m"]})),
            AutoCategory::Remove
        );
        assert_eq!(
            auto_category(&json!({"kind":"remove-marketplace","plugins":[]})),
            AutoCategory::Restore
        );
    }

    #[test]
    fn granular_auto_apply_settings_default_and_validate() {
        let data = tempfile::tempdir().unwrap();
        let initial = request(data.path(), "registry", json!({})).unwrap();
        assert_eq!(initial["settings"]["auto_install_update"], true);
        assert_eq!(initial["settings"]["auto_restore"], true);
        assert_eq!(initial["settings"]["auto_remove_unlisted"], false);

        let mut next = initial["settings"].clone();
        next["auto_install_update"] = json!(false);
        next["auto_remove_unlisted"] = json!(true);
        let saved = request(
            data.path(),
            "settings",
            json!({"revision":initial["revision"],"settings":next}),
        )
        .unwrap();
        assert_eq!(saved["registry"]["settings"]["auto_install_update"], false);
        assert_eq!(saved["registry"]["settings"]["auto_restore"], true);
        assert_eq!(saved["registry"]["settings"]["auto_remove_unlisted"], true);

        let mut bad = saved["registry"]["settings"].clone();
        bad["auto_remove_unlisted"] = json!("yes");
        let err = request(
            data.path(),
            "settings",
            json!({"revision":saved["registry"]["revision"],"settings":bad}),
        )
        .unwrap_err();
        assert!(err.to_string().contains("auto_remove_unlisted must be boolean"));
    }
}
