pub mod autostart;
pub mod cli;
pub mod discovery;
pub mod exec;
pub mod factory;
pub mod jobs;
pub mod mcp_server;
pub mod models;
mod process_tree;
pub mod project_jobs;
pub mod projects;
pub mod simulate;
pub mod sync_gate;
pub mod tray;
pub mod watch;

use anyhow::{Context, Result};
use serde_json::{Value, json};
use std::path::Path;

/// Opens a folder in the system's file manager. The one launch, for the custom-instructions folder and
/// for the folder of a project file.
pub fn open_in_file_manager(path: &Path) -> Result<()> {
    #[cfg(windows)]
    let mut command = std::process::Command::new("explorer.exe");
    #[cfg(target_os = "macos")]
    let mut command = std::process::Command::new("open");
    #[cfg(all(unix, not(target_os = "macos")))]
    let mut command = std::process::Command::new("xdg-open");
    command
        .arg(path)
        .spawn()
        .with_context(|| format!("Cannot open the folder {}", path.display()))?;
    Ok(())
}

pub fn request(data: &Path, action: &str, payload: Value) -> Result<Value> {
    request_with_progress(data, action, payload, None)
}

fn request_with_progress(
    data: &Path,
    action: &str,
    payload: Value,
    progress: Option<&dyn Fn(Value)>,
) -> Result<Value> {
    match action {
        "projects" => projects::projects(data),
        "project" => projects::project(data, &payload),
        "open_project" => projects::open(data, &payload),
        "install_project" => projects::install(data, &payload),
        "extract_project" => projects::extract(data, &payload),
        "extract_plugin" => projects::extract_plugin(data, &payload),
        "remove_project" => projects::remove(data, &payload),
        "open_folder" => projects::open_folder(data, &payload),
        "create_project" => project_jobs::create(data, &payload),
        "project_job" => project_jobs::change(data, &payload),
        "rebuild_project" => project_jobs::rebuild(data, &payload),
        "edit_project" => project_jobs::edit(data, &payload),
        "release_project" => project_jobs::release(data, &payload),
        "delete_project" => project_jobs::delete(data, &payload),
        "project_updates" => project_jobs::updates(data, &payload),
        "env_present" => projects::env_present(&payload),
        "simulate" => simulate::simulate(data, &payload),
        "cancel_simulation" => simulate::cancel(data, &payload),
        "models" => models::models(data, &payload),
        "discover" => Ok(json!(cli::discover(data, None)?)),
        "mcp_status" => mcp_server::status(data, &payload),
        "install_mcp" => mcp_server::install(data, &payload),
        "remove_mcp" => mcp_server::remove(data, &payload),
        "recover_jobs" => {
            jobs::recover(data)?;
            Ok(json!({"status":"ok"}))
        }
        "automation_record" => {
            record_automation(data, payload["error"].as_str())?;
            Ok(json!({"status":"ok"}))
        }
        "sync_now" => sync_now(data, &payload),
        "adapt" => jobs::start(data, &payload),
        "jobs" => Ok(json!(jobs::list(data)?)),
        "cancel_job" => jobs::cancel(data, payload["id"].as_str().unwrap_or("")),
        "open_custom_instructions" => {
            let info = muro_registry::service::request(data, "custom_instructions",
                json!({"id":payload["id"],"create":true}))?;
            let path = info["path"].as_str().context("Instruction directory missing")?;
            open_in_file_manager(Path::new(path))?;
            Ok(info)
        }
        "snapshot" => {
            let mut snapshot = muro_registry::service::request(data, action, payload)?;
            snapshot["jobs"] = json!(jobs::list(data)?);
            snapshot["data_dir"] = json!(data);
            if let Ok(bytes) = std::fs::read(data.join("automation-status.json")) {
                if let Ok(event) = serde_json::from_slice::<Value>(&bytes) {
                    if let Some(activity) = snapshot["activity"].as_array_mut() {
                        activity.push(event);
                    }
                }
            }
            Ok(snapshot)
        }
        _ => muro_registry::service::request_with_project_versions(
            data, action, payload,
            Some(&|settings, file| {
                factory::Factory::from_settings(settings)?.verified_build(file, &projects::cache_dir(data))
            }),
            Some(&|settings, file| factory::Factory::from_settings(settings)?.project_version(file)),
            progress,
        ),
    }
}

/// One sync of the enabled harnesses, for the tray and the continuous background watcher: a registry
/// `check`, then, when `apply` (default true), an `apply` of the operations allowed by the owner's
/// granular settings (`auto_install_update`, `auto_restore`, `auto_remove_unlisted`), leaving blockers
/// out. Unlisted removals run automatically only when `auto_remove_unlisted` is explicitly enabled;
/// otherwise they wait for a person's confirmation (ADR-0029, amended 2026-11-30). With `apply` false
/// it only checks. The outcome is recorded for the Activity page: an `Automatic sync` when it applies,
/// a `Background check` when it only checks.
fn sync_now(data: &Path, payload: &Value) -> Result<Value> {
    let apply = match &payload["apply"] {
        Value::Null => true,
        v => v.as_bool().context("apply must be a boolean")?,
    };
    let automatic = match &payload["automatic"] {
        Value::Null => false,
        v => v.as_bool().context("automatic must be a boolean")?,
    };
    let mut check = json!({});
    if let Some(plugin_ids) = payload.get("plugin_ids") {
        check["plugin_ids"] = plugin_ids.clone();
    }
    let outcome = check_and_apply(data, apply, automatic, check);
    let apply = outcome.as_ref().map_or(apply, |(_, _, actual)| *actual);
    // `partial`: the run applied changes and left out what was not ready or not checked; the message
    // says both. A run that applied nothing and has problems is `failed`, as before.
    let (status, message) = match &outcome {
        Err(e) => ("failed", format!("{e:#}")),
        Ok((result, unchecked, _)) => {
            let blockers: Vec<&str> = result["blockers"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(Value::as_str)
                .collect();
            let mut problems = vec![];
            if !unchecked.is_empty() {
                problems.push(format!("Sources not checked: {}", unchecked.join(", ")));
            }
            if !blockers.is_empty() {
                problems.push(blockers.join("; "));
            }
            if problems.is_empty() {
                ("complete", summary(apply, result))
            } else if apply && result["applied"].as_u64().unwrap_or(0) > 0 {
                ("partial", format!("{}. Left out: {}", summary(apply, result), problems.join(". ")))
            } else {
                ("failed", problems.join(". "))
            }
        }
    };
    let action = if apply { "Automatic sync" } else { "Background check" };
    let recorded = record(data, action, status, &message);
    let (result, _, _) = outcome?;
    recorded?;
    Ok(result)
}

/// What a sync that found no blocker tells a person: the changes it applied, or the changes
/// that are waiting when it only checked (or left disabled categories out), plus any removals
/// still waiting for manual confirmation.
fn summary(apply: bool, result: &Value) -> String {
    let removals = result["removals"].as_u64().unwrap_or(0);
    let (count, said) = if apply {
        (result["applied"].as_u64(), "applied")
    } else {
        // What is pending of a check holds the removals too: they are said apart.
        (result["pending"].as_u64().map(|n| n.saturating_sub(removals)), "waiting")
    };
    let changes = match count {
        Some(1) => Some(format!("1 change {said}")),
        Some(n) if n > 1 => Some(format!("{n} changes {said}")),
        _ => None,
    };
    let confirmation = match removals {
        0 => None,
        1 => Some("1 removal waits for your confirmation".to_owned()),
        n => Some(format!("{n} removals wait for your confirmation")),
    };
    let waiting = result["pending"].as_u64().unwrap_or(0).saturating_sub(removals);
    match (changes, confirmation) {
        (Some(changes), Some(confirmation)) => format!("{changes}. {confirmation}"),
        (Some(message), None) | (None, Some(message)) => message,
        (None, None) if apply && waiting == 1 => "1 change waiting".into(),
        (None, None) if apply && waiting > 1 => format!("{waiting} changes waiting"),
        (None, None) if apply => "Nothing to apply".into(),
        (None, None) => "Everything is in sync".into(),
    }
}

/// The result of one sync, and the names of the plugins whose source could not be resolved.
fn check_and_apply(data: &Path, apply: bool, automatic: bool, check: Value) -> Result<(Value, Vec<String>, bool)> {
    use muro_registry::service::{AutoCategory, auto_category};

    muro_registry::service::request(data, "recover_sync", json!({}))?;
    let checked = request(data, "check", check)?;
    let unresolved = checked["snapshot"]["sync"]["unresolved_sources"].as_array().into_iter()
        .flatten().filter_map(Value::as_str);
    let unchecked = checked["errors"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|error| error["plugin_id"].as_str())
        .chain(unresolved)
        .collect::<std::collections::BTreeSet<_>>()
        .into_iter()
        .map(|id| {
            checked["snapshot"]["registry"]["plugins"]
                .as_array()
                .into_iter()
                .flatten()
                .find(|plugin| plugin["id"] == id)
                .and_then(|plugin| plugin["name"].as_str())
                .unwrap_or(id)
                .to_owned()
        })
        .collect();
    let settings = &checked["snapshot"]["registry"]["settings"];
    // The automatic worker may have read its previous settings before a pause took effect.
    let apply = apply && (!automatic || settings["auto_sync"] == true);
    let auto_install_update = settings["auto_install_update"].as_bool().unwrap_or(true);
    let auto_restore = settings["auto_restore"].as_bool().unwrap_or(true);
    let auto_remove_unlisted = settings["auto_remove_unlisted"].as_bool().unwrap_or(false);

    let plan = &checked["plan"];
    let planned = plan["operations"]
        .as_array()
        .context("Plan operations missing")?;
    let operations = planned.len();
    let removals = planned
        .iter()
        .filter(|op| matches!(auto_category(op), AutoCategory::Remove))
        .count();
    let eligible = planned
        .iter()
        .filter(|op| match auto_category(op) {
            AutoCategory::InstallUpdate => auto_install_update,
            AutoCategory::Restore => auto_restore,
            AutoCategory::Remove => auto_remove_unlisted,
            AutoCategory::Replacement => false,
        })
        .count();
    let (applied, pending, blockers, remaining_removals) = if apply && eligible > 0 {
        let mut payload = json!({
            "plan_id": plan["id"],
            "allow_blocked": true,
            "skip_install_update": !auto_install_update,
            "skip_restore": !auto_restore,
            "skip_removals": !auto_remove_unlisted,
            "skip_replacements": true,
        });
        if auto_remove_unlisted && removals > 0 {
            payload["confirm_removals"] = json!(removals);
        }
        let result = muro_registry::service::request(data, "apply", payload)?;
        let applied = result["applied"].as_u64().context("Applied operation count missing")? as usize;
        let pending = result["sync"]["pending"].as_u64().map_or(operations.saturating_sub(applied), |n| n as usize);
        let remaining_removals = result["sync"]["plan"]["operations"].as_array()
            .map_or(removals, |ops| ops.iter().filter(|op| matches!(auto_category(op), AutoCategory::Remove)).count());
        (applied, pending, result["left_out"].clone(), remaining_removals)
    } else {
        (0, operations, plan["blockers"].clone(), removals)
    };
    let waiting_removals = if apply && auto_remove_unlisted {
        0
    } else {
        remaining_removals
    };
    Ok((
        json!({"applied":applied,"pending":pending,
               "blockers":blockers,"errors":checked["errors"],"removals":waiting_removals}),
        unchecked,
        apply,
    ))
}

pub fn record_automation(data: &Path, error: Option<&str>) -> Result<()> {
    record(
        data,
        "Automatic sync",
        if error.is_some() { "failed" } else { "complete" },
        error.unwrap_or("Automatic sync verified"),
    )
}

/// Replaces `automation-status.json`, the event the Activity page shows for the background work.
/// `status` is complete, partial (applied, with items left out) or failed.
fn record(data: &Path, action: &str, status: &str, message: &str) -> Result<()> {
    use std::io::Write;
    let time = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)?
        .as_secs();
    let event = json!({"id":"automation","time":time.to_string(),"action":action,"status":status,"message":message});
    let mut file = tempfile::NamedTempFile::new_in(data)?;
    file.write_all(&serde_json::to_vec_pretty(&event)?)?;
    file.as_file().sync_all()?;
    file.persist(data.join("automation-status.json"))
        .map_err(|e| e.error)?;
    Ok(())
}
