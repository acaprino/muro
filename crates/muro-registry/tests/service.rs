use muro_registry::service::{merged_distributions, request};
use serde_json::{Value, json};
use std::{fs, path::Path};

fn snapshot(root: &Path) -> Value {
    request(root, "snapshot", json!({})).unwrap()
}
fn target(root: &Path, profile: &Path) {
    target_as(root, profile, "oc", true);
}
fn target_as(root: &Path, profile: &Path, id: &str, enabled: bool) {
    let s = snapshot(root);
    request(root,"save_target",json!({"revision":s["registry"]["revision"],"target":{"id":id,"harness":"opencode","name":"Test","root":profile,"executable":"","exclusive":true,"enabled":enabled}})).unwrap();
}
fn plugin(root: &Path, artifact: &Path) {
    plugin_as(root, artifact, "example", &["oc"]);
}
fn plugin_as(root: &Path, artifact: &Path, id: &str, targets: &[&str]) {
    let s = snapshot(root);
    request(root,"save_plugin",json!({"revision":s["registry"]["revision"],"plugin":{"id":id,"name":"Example","source":artifact,"policy":"pinned","pinned_version":"1.0.0","targets":targets,"distributions":[{"harness":"opencode","path":artifact,"version":"1.0.0"}]}})).unwrap();
}
fn remove_target(root: &Path, id: &str) -> anyhow::Result<Value> {
    let s = snapshot(root);
    request(root, "remove_target", json!({"revision":s["registry"]["revision"],"id":id}))
}
fn fixture() -> (
    tempfile::TempDir,
    std::path::PathBuf,
    std::path::PathBuf,
    std::path::PathBuf,
) {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path().join("registry");
    let profile = temp.path().join("profile");
    let artifact = temp.path().join("artifact");
    fs::create_dir_all(&profile).unwrap();
    fs::create_dir_all(&artifact).unwrap();
    fs::write(
        artifact.join("package.json"),
        r#"{"name":"example","version":"1.0.0","type":"module","main":"index.js"}"#,
    )
    .unwrap();
    fs::write(artifact.join("index.js"), "export default async () => ({})").unwrap();
    (temp, root, profile, artifact)
}

#[test]
fn custom_instruction_folder_is_listed_without_changing_registry_revision() {
    let (_t, r, p, a) = fixture();
    target(&r, &p);
    plugin(&r, &a);
    let before = snapshot(&r);
    let info = request(&r, "custom_instructions", json!({"id":"example", "create":true})).unwrap();
    let folder = Path::new(info["path"].as_str().unwrap());
    assert!(folder.is_dir());
    fs::create_dir(folder.join("nested")).unwrap();
    fs::write(folder.join("nested/recap-à.MD"), "Recap corrente.\r\n").unwrap();
    fs::write(folder.join("ignored.txt"), "not an instruction").unwrap();
    let after = snapshot(&r);
    assert_eq!(before["registry"]["revision"], after["registry"]["revision"]);
    assert_eq!(after["custom_instructions"][0]["files"], json!(["custom-instructions/nested/recap-à.MD"]));
    assert_eq!(after["custom_instructions"][0]["stale_harnesses"], json!(["opencode"]));
    assert_ne!(info["digest"], after["custom_instructions"][0]["digest"]);
}

#[test]
fn custom_instructions_block_native_artifact_and_invalidate_a_prepared_plan() {
    let (_t, r, p, a) = fixture();
    target(&r, &p);
    plugin(&r, &a);
    let plan = request(&r, "plan", json!({})).unwrap();
    let info = request(&r, "custom_instructions", json!({"id":"example", "create":true})).unwrap();
    fs::write(Path::new(info["path"].as_str().unwrap()).join("recap.md"), "Report progress").unwrap();
    assert!(request(&r, "apply", json!({"plan_id":plan["id"]})).is_err());
    let blocked = request(&r, "plan", json!({})).unwrap();
    assert!(blocked["blockers"].to_string().contains("custom-instructions"));
    assert!(!p.join("opencode.json").exists());
}

#[test]
fn deleting_last_instruction_invalidates_an_adapted_distribution() {
    let (_t, r, p, a) = fixture();
    target(&r, &p);
    plugin(&r, &a);
    let info = request(&r, "custom_instructions", json!({"id":"example", "create":true})).unwrap();
    let file = Path::new(info["path"].as_str().unwrap()).join("recap.md");
    fs::write(&file, "Report progress").unwrap();
    let state = snapshot(&r);
    let mut updated = state["registry"]["plugins"][0].clone();
    updated["upstream_revision"] = json!("revision");
    updated["upstream_version"] = json!("local");
    updated["distributions"][0]["origin"] = json!("muro");
    updated["distributions"][0]["source_revision"] = json!("revision");
    updated["distributions"][0]["custom_instructions_digest"] = state["custom_instructions"][0]["digest"].clone();
    request(&r,"save_plugin",json!({"revision":state["registry"]["revision"],"plugin":updated})).unwrap();
    let plan = request(&r,"plan",json!({})).unwrap();
    assert_eq!(plan["blockers"],json!([]));
    request(&r,"apply",json!({"plan_id":plan["id"]})).unwrap();
    fs::remove_file(file).unwrap();
    let state = snapshot(&r);
    assert_eq!(state["custom_instructions"][0]["files"], json!([]));
    assert_eq!(state["custom_instructions"][0]["stale_harnesses"], json!(["opencode"]));
    assert!(request(&r,"plan",json!({})).unwrap()["blockers"].to_string().contains("custom-instructions"));
    assert!(request(&r,"plan",json!({"reinstall":"example"})).unwrap()["blockers"].to_string().contains("custom-instructions"));
}

#[test]
fn stale_job_cannot_record_an_old_custom_instruction_snapshot() {
    let (_t, r, p, a) = fixture();
    target(&r, &p);
    plugin(&r, &a);
    let info = request(&r, "custom_instructions", json!({"id":"example", "create":true})).unwrap();
    let state = snapshot(&r);
    fs::write(Path::new(info["path"].as_str().unwrap()).join("recap.md"), "New instructions").unwrap();
    let result = request(&r,"save_plugin",json!({"revision":state["registry"]["revision"],
        "plugin":state["registry"]["plugins"][0], "expected_custom_instructions_digest":info["digest"]}));
    assert!(result.unwrap_err().to_string().contains("changed during adaptation"));
    assert_eq!(snapshot(&r)["registry"],state["registry"]);
}
#[test]
fn persists_registry_and_rejects_stale_edit() {
    let (_t, r, p, a) = fixture();
    target(&r, &p);
    plugin(&r, &a);
    assert_eq!(
        snapshot(&r)["registry"]["plugins"]
            .as_array()
            .unwrap()
            .len(),
        1
    );
    assert!(
        request(&r, "remove_plugin", json!({"id":"example","revision":0}))
            .unwrap_err()
            .to_string()
            .contains("revision")
    );
    assert_eq!(
        snapshot(&r)["registry"]["plugins"]
            .as_array()
            .unwrap()
            .len(),
        1
    );
}
#[test]
fn changing_source_requires_clearing_old_distributions_even_through_cli() {
    let (_t, r, p, a) = fixture();
    target(&r, &p);
    plugin(&r, &a);
    let state = snapshot(&r);
    let mut changed = state["registry"]["plugins"][0].clone();
    changed["source"] = json!(a.with_extension("other"));
    assert!(request(&r,"save_plugin",json!({"revision":state["registry"]["revision"],"plugin":changed})).is_err());
    assert_eq!(snapshot(&r)["registry"]["plugins"][0]["source"], json!(a));
}
#[test]
fn reinstall_uses_retained_verified_artifact_after_source_is_removed() {
    let (_t, r, p, a) = fixture();
    target(&r, &p);
    plugin(&r, &a);
    let plan = request(&r,"plan",json!({})).unwrap();
    request(&r,"apply",json!({"plan_id":plan["id"]})).unwrap();
    let receipt = serde_json::from_slice::<Value>(&fs::read(r.join("receipts.json")).unwrap()).unwrap();
    let retained = receipt.as_object().unwrap().values().next().unwrap()["path"].clone();
    fs::rename(&a, a.with_extension("moved")).unwrap();
    let plan = request(&r,"plan",json!({"reinstall":"example"})).unwrap();
    assert_eq!(plan["blockers"], json!([]), "{plan}");
    assert_eq!(plan["operations"][0]["kind"], "reinstall");
    assert_eq!(plan["operations"][0]["artifact"]["path"], retained);
    request(&r,"apply",json!({"plan_id":plan["id"]})).unwrap();
}
#[test]
fn receipt_keys_distinguish_valid_hyphenated_id_pairs() {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path().join("registry");
    for (target_id, plugin_id, name) in [("x--y","z","alpha"),("x","y--z","beta")] {
        let profile = temp.path().join(format!("profile-{target_id}"));
        let artifact = temp.path().join(format!("source-{plugin_id}"));
        fs::create_dir_all(&profile).unwrap();
        fs::create_dir_all(&artifact).unwrap();
        fs::write(artifact.join("package.json"),format!(r#"{{"name":"{name}","version":"1.0.0","main":"index.js"}}"#)).unwrap();
        fs::write(artifact.join("index.js"),"export default () => ({})").unwrap();
        let state = snapshot(&root);
        request(&root,"save_target",json!({"revision":state["registry"]["revision"],"target":{"id":target_id,"harness":"opencode","name":name,"root":profile,"executable":"","exclusive":false,"enabled":true}})).unwrap();
        let state = snapshot(&root);
        request(&root,"save_plugin",json!({"revision":state["registry"]["revision"],"plugin":{"id":plugin_id,"name":name,"source":artifact,"policy":"stable","pinned_version":"","targets":[target_id],"distributions":[{"harness":"opencode","path":artifact,"version":"1.0.0"}]}})).unwrap();
    }
    let plan = request(&root,"plan",json!({})).unwrap();
    assert_eq!(plan["blockers"],json!([]));
    request(&root,"apply",json!({"plan_id":plan["id"]})).unwrap();
    let receipts:Value=serde_json::from_slice(&fs::read(root.join("receipts.json")).unwrap()).unwrap();
    assert_eq!(receipts.as_object().unwrap().len(),2);
    assert_eq!(request(&root,"plan",json!({})).unwrap()["operations"],json!([]));
}
#[test]
fn sync_preserves_config_and_second_pass_is_empty() {
    let (_t, r, p, a) = fixture();
    fs::write(
        p.join("opencode.json"),
        r#"{"model":"untouched","plugins":["external-plugin@1.0.0"]}"#,
    )
    .unwrap();
    target(&r, &p);
    plugin(&r, &a);
    let plan = request(&r, "plan", json!({})).unwrap();
    assert_eq!(plan["operations"].as_array().unwrap().len(), 2);
    assert_eq!(plan["blockers"], json!([]));
    request(&r, "apply", json!({"plan_id":plan["id"],"confirm_removals":1})).unwrap();
    let config: Value =
        serde_json::from_slice(&fs::read(p.join("opencode.json")).unwrap()).unwrap();
    assert_eq!(config["model"], "untouched");
    assert_eq!(config["plugins"].as_array().unwrap().len(), 1);
    assert_eq!(
        request(&r, "plan", json!({})).unwrap()["operations"],
        json!([])
    );
    assert_eq!(
        request(&r, "plan", json!({"reinstall":"example"})).unwrap()["operations"][0]["kind"],
        "reinstall"
    );
}
#[test]
fn changed_inventory_refuses_old_plan() {
    let (_t, r, p, a) = fixture();
    target(&r, &p);
    plugin(&r, &a);
    let plan = request(&r, "plan", json!({})).unwrap();
    fs::write(p.join("opencode.json"), r#"{"plugins":["new-external"]}"#).unwrap();
    assert!(
        request(&r, "apply", json!({"plan_id":plan["id"]}))
            .unwrap_err()
            .to_string()
            .contains("changed")
    );
}
#[test]
fn corrupt_inventory_blocks_without_mutation() {
    let (_t, r, p, a) = fixture();
    target(&r, &p);
    plugin(&r, &a);
    fs::write(p.join("opencode.json"), "{broken").unwrap();
    let plan = request(&r, "plan", json!({})).unwrap();
    assert!(!plan["blockers"].as_array().unwrap().is_empty());
    assert!(request(&r, "apply", json!({"plan_id":plan["id"]})).is_err());
    assert_eq!(
        fs::read_to_string(p.join("opencode.json")).unwrap(),
        "{broken"
    );
}
#[test]
fn changed_artifact_blocks_removal() {
    let (_t, r, p, a) = fixture();
    fs::write(
        p.join("opencode.json"),
        r#"{"plugins":["keep-until-ready"]}"#,
    )
    .unwrap();
    target(&r, &p);
    plugin(&r, &a);
    let plan = request(&r, "plan", json!({})).unwrap();
    fs::write(a.join("index.js"), "changed").unwrap();
    let error = request(&r, "apply", json!({"plan_id":plan["id"],"confirm_removals":1}))
        .unwrap_err();
    assert_eq!(error.to_string(), "Test: Artifact changed since plan; prepare again");
    assert!(
        fs::read_to_string(p.join("opencode.json"))
            .unwrap()
            .contains("keep-until-ready")
    );
}
#[test]
fn invalid_ids_and_overlapping_targets_are_rejected() {
    let (_t, r, p, _a) = fixture();
    target(&r, &p);
    let s = snapshot(&r);
    assert!(request(&r,"save_target",json!({"revision":s["registry"]["revision"],"target":{"id":"second","harness":"opencode","name":"Other","root":p,"executable":"","exclusive":false,"enabled":true}})).is_err());
    assert!(
        request(
            &r,
            "remove_plugin",
            json!({"id":"../escape","revision":s["registry"]["revision"]})
        )
        .is_err()
    );
}

#[test]
fn upstream_tag_is_distinct_from_native_version() {
    let (_t, r, p, a) = fixture();
    target(&r, &p);
    plugin(&r, &a);
    let s = snapshot(&r);
    let mut entry = s["registry"]["plugins"][0].clone();
    entry["pinned_version"] = json!("v1.0.0");
    entry["upstream_version"] = json!("v1.0.0");
    entry["upstream_revision"] = json!("0123456789012345678901234567890123456789");
    entry["distributions"][0]["source_revision"] = entry["upstream_revision"].clone();
    request(
        &r,
        "save_plugin",
        json!({"revision":s["registry"]["revision"],"plugin":entry}),
    )
    .unwrap();
    assert_eq!(
        request(&r, "plan", json!({})).unwrap()["blockers"],
        json!([])
    );
}

#[test]
fn two_logical_plugins_cannot_own_one_native_install() {
    let (_t, r, p, a) = fixture();
    target(&r, &p);
    plugin(&r, &a);
    let s = snapshot(&r);
    let mut entry = s["registry"]["plugins"][0].clone();
    entry["id"] = json!("duplicate");
    request(
        &r,
        "save_plugin",
        json!({"revision":s["registry"]["revision"],"plugin":entry}),
    )
    .unwrap();
    assert!(
        !request(&r, "plan", json!({})).unwrap()["blockers"]
            .as_array()
            .unwrap()
            .is_empty()
    );
}

/// A second build folder whose package name differs from the fixture's, so its native id does too.
fn second_artifact(temp: &Path) -> std::path::PathBuf {
    let dir = temp.join("second-artifact");
    fs::create_dir_all(&dir).unwrap();
    fs::write(
        dir.join("package.json"),
        r#"{"name":"second","version":"1.0.0","type":"module","main":"index.js"}"#,
    )
    .unwrap();
    fs::write(dir.join("index.js"), "export default async () => ({})").unwrap();
    dir
}

#[test]
fn a_single_plugin_install_leaves_other_plugins_and_target_sync_times_alone() {
    let (temp, root, profile, artifact) = fixture();
    target(&root, &profile);
    plugin_as(&root, &artifact, "example", &[]);
    plugin_as(&root, &second_artifact(temp.path()), "second", &["oc"]);
    let config = profile.join("opencode.json");
    fs::write(&config, r#"{"plugins":["independent-plugin"]}"#).unwrap();
    let scope = json!({"target_id":"oc","plugin_id":"example"});
    assert!(request(&root, "plan", scope.clone()).is_err());
    assert!(request(&root, "plan", json!({"plugin_id":"example"})).is_err());
    assert!(request(&root, "plan", json!({"target_id":"oc","plugin_id":"unknown"})).is_err());

    let before = snapshot(&root);
    let select = |revision: &Value| request(&root, "select_plugin_target",
        json!({"id":"example","target_id":"oc","revision":revision}));
    let saved = select(&before["registry"]["revision"]).unwrap();
    let mut expected = before["registry"]["plugins"].as_array().unwrap().clone();
    expected.iter_mut().find(|p| p["id"] == "example").unwrap()["targets"] = json!(["oc"]);
    assert_eq!(saved["registry"]["plugins"], json!(expected));
    let repeated = select(&saved["registry"]["revision"]).unwrap();
    assert_eq!(saved["registry"], repeated["registry"]);
    let full = request(&root, "plan", json!({})).unwrap();
    assert_eq!(full["operations"].as_array().unwrap().len(), 3, "{full}");
    let old = age_checks(&root);
    let plan = request(&root, "plan", scope).unwrap();
    let ops = plan["operations"].as_array().unwrap();
    assert_eq!(ops.len(), 1, "{plan}");
    assert_eq!(ops[0]["plugin_id"], "example");
    assert_eq!(ops[0]["kind"], "install");
    let after = request(&root, "apply", json!({"plan_id":plan["id"]})).unwrap();
    let installed = after["inventory"][0]["plugins"].as_array().unwrap();
    assert_eq!(installed.len(), 2, "{installed:?}");
    assert!(installed.iter().any(|i| i["registry_id"] == "example"));
    assert!(installed.iter().any(|i| i["id"] == "independent-plugin" && i["managed"] == false));
    assert_eq!(after["sync"]["targets"]["oc"]["checked"], old);
    assert!(after["sync"]["targets"]["oc"]["synced"].is_null());
    assert!(after["sync"]["pending"].is_null());
}

#[test]
fn one_plugin_can_be_installed_when_another_selected_plugin_has_no_build_for_the_harness() {
    let (_temp, root, profile, artifact) = fixture();
    target(&root, &profile);
    plugin(&root, &artifact);
    let state = snapshot(&root);
    let mut missing = state["registry"]["plugins"][0].clone();
    missing["id"] = json!("other");
    missing["name"] = json!("No build here");
    missing["distributions"] = json!([]);
    request(&root, "save_plugin", json!({"revision":state["registry"]["revision"],"plugin":missing})).unwrap();
    for payload in [json!({}), json!({"target_id":"oc","plugin_id":"other"})] {
        let blocked = request(&root, "plan", payload).unwrap();
        assert!(blocked["blockers"].to_string().contains("No build here"), "{blocked}");
    }
    let chosen = request(&root, "plan", json!({"target_id":"oc","plugin_id":"example"})).unwrap();
    assert_eq!(chosen["blockers"], json!([]));
    assert_eq!(chosen["operations"].as_array().unwrap().len(), 1);
    assert_eq!(chosen["operations"][0]["plugin_id"], "example");
    request(&root, "apply", json!({"plan_id":chosen["id"]})).unwrap();
}

#[test]
fn a_scoped_install_cannot_win_a_native_identity_by_list_order_or_adopt_it() {
    let (_t, root, profile, artifact) = fixture();
    target(&root, &profile);
    plugin(&root, &artifact);
    let scope = json!({"target_id":"oc","plugin_id":"example"});
    let ready = request(&root, "plan", scope.clone()).unwrap();
    let native = ready["operations"][0]["artifact"]["native_id"].clone();
    plugin_as(&root, &artifact, "duplicate", &["oc"]);
    for pid in ["example", "duplicate"] {
        let plan = request(&root, "plan", json!({"target_id":"oc","plugin_id":pid})).unwrap();
        assert_eq!(plan["operations"], json!([]), "{plan}");
        assert!(!plan["blockers"].as_array().unwrap().is_empty());
    }
    let revision = snapshot(&root)["registry"]["revision"].clone();
    request(&root, "remove_plugin", json!({"revision":revision,"id":"duplicate"})).unwrap();
    fs::write(profile.join("opencode.json"), json!({"plugins":[native]}).to_string()).unwrap();
    let blocked = request(&root, "plan", scope).unwrap();
    assert_eq!(blocked["operations"], json!([]), "{blocked}");
    assert!(!blocked["blockers"].as_array().unwrap().is_empty());
}

/// Targets `oc` and `other` with the example plugin to install on both, a disabled target
/// `off`, and a full plan already calculated (2 operations).
fn two_targets(temp: &Path, root: &Path, profile: &Path, artifact: &Path) {
    let other = temp.join("other-profile");
    let off = temp.join("disabled-profile");
    fs::create_dir_all(&other).unwrap();
    fs::create_dir_all(&off).unwrap();
    target(root, profile);
    target_as(root, &other, "other", true);
    target_as(root, &off, "off", false);
    plugin_as(root, artifact, "example", &["oc", "other"]);
    let plan = request(root, "plan", json!({})).unwrap();
    assert_eq!(plan["operations"].as_array().unwrap().len(), 2);
}
fn is_epoch_seconds(v: &Value) -> bool {
    v.as_str()
        .is_some_and(|s| s.len() == 10 && s.chars().all(|c| c.is_ascii_digit()))
}
/// Moves the recorded check times back to an old time and returns it, so a check that runs
/// within the same second still shows as a new time.
fn age_checks(root: &Path) -> Value {
    let mut aged = snapshot(root)["sync"].clone();
    aged.as_object_mut().unwrap().remove("plan");
    let old = json!("1000000000");
    aged["last_check"] = old.clone();
    for times in aged["targets"].as_object_mut().unwrap().values_mut() {
        times["checked"] = old.clone();
    }
    fs::write(
        root.join("sync-status.json"),
        serde_json::to_vec(&aged).unwrap(),
    )
    .unwrap();
    old
}

#[test]
fn snapshot_carries_an_empty_sync_state_before_any_check() {
    let (_t, r, p, a) = fixture();
    target(&r, &p);
    plugin(&r, &a);
    assert_eq!(
        snapshot(&r)["sync"],
        json!({"last_check":null,"last_sync":null,"revision":null,"pending":null,"blockers":null,"errors":null,"targets":{},"plan":null})
    );
    assert!(!r.join("sync-status.json").exists());
}

#[test]
fn plan_records_the_check_and_the_pending_count() {
    let (_t, r, p, a) = fixture();
    target(&r, &p);
    plugin(&r, &a);
    let plan = request(&r, "plan", json!({})).unwrap();
    assert_eq!(plan["operations"].as_array().unwrap().len(), 1);
    assert!(r.join("sync-status.json").is_file());
    let s = snapshot(&r);
    let sync = &s["sync"];
    assert!(is_epoch_seconds(&sync["last_check"]), "{sync}");
    assert_eq!(sync["pending"], 1);
    assert_eq!(sync["blockers"], 0);
    assert_eq!(sync["revision"], s["registry"]["revision"]);
    assert_eq!(sync["targets"]["oc"]["checked"], sync["last_check"]);
    assert_eq!(sync["plan"], plan);
    assert!(sync["targets"]["oc"]["synced"].is_null());
    assert!(sync["last_sync"].is_null());
}

#[test]
fn applying_a_plan_publishes_new_work_and_a_scan_invalidates_that_observation() {
    let (_temp, root, profile, artifact) = fixture();
    target(&root, &profile);
    plugin(&root, &artifact);
    let check = request(&root, "check", json!({"plugin_ids":[]})).unwrap();
    assert_eq!(check["errors"], json!([]));
    assert_eq!(check["snapshot"]["sync"]["plan"], check["plan"]);
    assert!(check["plan"]["operations"].as_array().is_some_and(|ops| ops.len() == 1));
    let applied = request(&root, "apply", json!({"plan_id":check["plan"]["id"]})).unwrap();
    assert_eq!(applied["applied"], 1);
    assert_eq!(applied["sync"]["plan"]["operations"], json!([]));
    assert_ne!(applied["sync"]["observation"], check["snapshot"]["sync"]["observation"]);
    fs::write(root.join("inventory.json"), "{damaged").unwrap();
    let scanned = request(&root, "scan", json!({})).unwrap();
    assert_eq!(scanned["inventory"][0]["complete"], true);
    assert_eq!(scanned["sync"]["plan"], Value::Null);
    assert_ne!(scanned["sync"]["observation"], applied["sync"]["observation"]);
    assert_eq!(scanned["inventory"][0]["plugins"][0]["registry_id"], "example");
}

#[test]
fn a_profile_locked_after_planning_leaves_the_other_profile_free_to_install() {
    let (temp, root, profile, artifact) = fixture();
    two_targets(temp.path(), &root, &profile, &artifact);
    let plan = request(&root, "plan", json!({})).unwrap();
    assert_eq!(plan["operations"].as_array().unwrap().len(), 2);
    let lock = fs::OpenOptions::new().create(true).truncate(false).read(true).write(true)
        .open(profile.join(".muro-plugin-writer.lock")).unwrap();
    fs2::FileExt::try_lock_exclusive(&lock).unwrap();
    let result = request(&root, "apply", json!({"plan_id":plan["id"]})).unwrap();
    assert_eq!(result["status"], "partial");
    assert_eq!(result["applied"], 1);
    assert!(result["failures"].to_string().contains("Another Muro instance is updating this target"));
    assert_eq!(result["sync"]["plan"]["operations"][0]["target_id"], "oc");
}

#[test]
fn global_removal_policy_changes_all_targets_in_one_revision() {
    let (temp, root, profile, artifact) = fixture();
    two_targets(temp.path(), &root, &profile, &artifact);
    let before = revision_of(&root).as_u64().unwrap();
    let immediate = request(&root, "set_removal_policy", json!({"revision":before,"mode":"immediate"})).unwrap();
    assert_eq!(immediate["registry"]["revision"], before + 1);
    assert!(immediate["registry"]["targets"].as_array().unwrap().iter().all(|target| target["exclusive"] == true));
    assert_eq!(immediate["registry"]["settings"]["auto_sync"], true);
    assert_eq!(immediate["registry"]["settings"]["auto_remove_unlisted"], true);
    assert!(request(&root, "set_removal_policy", json!({"revision":before,"mode":"keep"})).is_err());
    let keep = request(&root, "set_removal_policy", json!({"revision":before + 1,"mode":"keep"})).unwrap();
    assert!(keep["registry"]["targets"].as_array().unwrap().iter().all(|target| target["exclusive"] == false));
    assert_eq!(keep["registry"]["settings"]["auto_remove_unlisted"], false);
}

#[test]
fn plan_retention_bounds_history_without_removing_other_files() {
    let (_temp, root, profile, artifact) = fixture();
    target(&root, &profile);
    plugin(&root, &artifact);
    let folder = root.join("plans");
    fs::create_dir(&folder).unwrap();
    for _ in 0..140 {
        fs::write(folder.join(format!("{}.json", uuid::Uuid::new_v4())), "{}").unwrap();
    }
    fs::write(folder.join("notes.txt"), "keep unrelated files").unwrap();
    let current = request(&root, "plan", json!({})).unwrap();
    assert_eq!(snapshot(&root)["sync"]["plan"], current);
    assert_eq!(fs::read_dir(&folder).unwrap().count(), 129);
    assert!(folder.join("notes.txt").is_file());
}

#[test]
fn apply_records_the_sync_and_clears_the_pending_count() {
    let (_t, r, p, a) = fixture();
    target(&r, &p);
    plugin(&r, &a);
    let plan = request(&r, "plan", json!({})).unwrap();
    let applied = request(&r, "apply", json!({"plan_id":plan["id"]})).unwrap();
    let sync = &applied["sync"];
    assert!(is_epoch_seconds(&sync["last_sync"]), "{sync}");
    assert_eq!(sync["targets"]["oc"]["synced"], sync["last_sync"]);
    assert_eq!(sync["pending"], 0);
    assert_eq!(snapshot(&r)["sync"], *sync);
}

#[test]
fn apply_that_fails_does_not_record_a_sync() {
    let (_t, r, p, a) = fixture();
    target(&r, &p);
    plugin(&r, &a);
    let plan = request(&r, "plan", json!({})).unwrap();
    fs::write(a.join("index.js"), "changed").unwrap();
    assert!(request(&r, "apply", json!({"plan_id":plan["id"]})).is_err());
    let sync = &snapshot(&r)["sync"];
    assert!(sync["last_sync"].is_null());
    assert!(sync["targets"]["oc"]["synced"].is_null());
    assert_eq!(sync["pending"], 1);
}

#[test]
fn plan_for_one_target_leaves_the_others_out() {
    let (t, r, p, a) = fixture();
    two_targets(t.path(), &r, &p, &a);
    let plan = request(&r, "plan", json!({"target_id":"other"})).unwrap();
    let ops = plan["operations"].as_array().unwrap();
    assert_eq!(ops.len(), 1);
    assert_eq!(ops[0]["target_id"], "other");
    assert_eq!(plan["blockers"], json!([]));
    assert!(
        request(&r, "plan", json!({"target_id":"missing"}))
            .unwrap_err()
            .to_string()
            .contains("Target not found")
    );
    assert!(
        request(&r, "plan", json!({"target_id":"off"}))
            .unwrap_err()
            .to_string()
            .contains("disabled")
    );
    for action in ["plan", "check"] {
        assert_eq!(
            request(&r, action, json!({"target_id":7}))
                .unwrap_err()
                .to_string(),
            "target_id must be a string",
            "{action}"
        );
    }
}

#[test]
fn checking_and_applying_one_target_preserves_the_other_targets_observations() {
    let (temp, root, profile, artifact) = fixture();
    two_targets(temp.path(), &root, &profile, &artifact);
    let cached = || serde_json::from_slice::<Value>(&fs::read(root.join("inventory.json")).unwrap()).unwrap();
    let before = cached();
    assert_eq!(before["oc"]["complete"], true);
    assert!(before.get("off").is_none(), "ordinary plans do not inspect disabled profiles");
    fs::write(profile.join("opencode.json"), "{invalid").unwrap();
    let plan = request(&root, "plan", json!({"target_id":"other"})).unwrap();
    assert_eq!(cached()["oc"], before["oc"]);
    fs::write(profile.join("opencode.json"), r#"{"plugins":["changed-outside-the-plan"]}"#).unwrap();
    let applied = request(&root, "apply", json!({"plan_id":plan["id"]})).unwrap();
    assert_eq!(applied["sync"]["targets"]["other"]["synced"], applied["sync"]["last_sync"]);
    assert_eq!(cached()["oc"], before["oc"]);
    let fresh = request(&root, "scan", json!({})).unwrap();
    assert_eq!(fresh["inventory"][0]["plugins"][0]["id"], "changed-outside-the-plan");
    assert_eq!(cached()["off"]["complete"], true, "an explicit scan still covers every profile");
}

#[test]
fn check_for_an_unknown_or_a_disabled_target_fails_and_changes_nothing() {
    let (t, r, p, a) = fixture();
    two_targets(t.path(), &r, &p, &a);
    // The plugin was never resolved: a check that ran would record its revision and raise the
    // registry revision, so an unchanged revision shows that nothing ran.
    let before = snapshot(&r);
    let registry = fs::read(r.join("registry.json")).unwrap();
    let status = fs::read(r.join("sync-status.json")).unwrap();
    for (id, message) in [("missing", "Target not found"), ("off", "Target is disabled")] {
        let error = request(&r, "check", json!({"target_id":id}))
            .unwrap_err()
            .to_string();
        assert_eq!(error, message, "{id}");
    }
    let after = snapshot(&r);
    assert_eq!(after["registry"]["revision"], before["registry"]["revision"]);
    assert_eq!(after["registry"], before["registry"]);
    assert_eq!(after["activity"], before["activity"]);
    assert_eq!(fs::read(r.join("registry.json")).unwrap(), registry);
    assert_eq!(fs::read(r.join("sync-status.json")).unwrap(), status);
}

#[test]
fn a_removed_target_takes_its_times_with_it() {
    let (t, r, p, a) = fixture();
    // A target nobody checked has no times to take: no record is written for it.
    target(&r, &p);
    remove_target(&r, "oc").unwrap();
    assert!(!r.join("sync-status.json").exists());
    // Two harnesses, both checked and synced.
    two_targets(t.path(), &r, &p, &a);
    let plan = request(&r, "plan", json!({})).unwrap();
    request(&r, "apply", json!({"plan_id":plan["id"]})).unwrap();
    let synced = snapshot(&r)["sync"].clone();
    assert!(is_epoch_seconds(&synced["targets"]["other"]["synced"]), "{synced}");
    // `other` leaves its plugin, then the registry.
    plugin_as(&r, &a, "example", &["oc"]);
    let removed = remove_target(&r, "other").unwrap();
    assert!(removed["sync"]["targets"].get("other").is_none(), "{removed}");
    let sync = snapshot(&r)["sync"].clone();
    assert!(sync["targets"].get("other").is_none(), "{sync}");
    assert_eq!(sync["targets"]["oc"], synced["targets"]["oc"]);
    // A new harness with the same id starts with no times of its own.
    let again = t.path().join("other-profile");
    target_as(&r, &again, "other", true);
    plugin_as(&r, &a, "example", &["oc", "other"]);
    assert!(snapshot(&r)["sync"]["targets"].get("other").is_none());
    request(&r, "plan", json!({})).unwrap();
    let sync = snapshot(&r)["sync"].clone();
    assert!(is_epoch_seconds(&sync["targets"]["other"]["checked"]), "{sync}");
    assert!(sync["targets"]["other"]["synced"].is_null(), "{sync}");
}

#[test]
fn plan_for_one_target_records_only_that_targets_check() {
    let (t, r, p, a) = fixture();
    two_targets(t.path(), &r, &p, &a);
    let old = age_checks(&r);
    let aged = snapshot(&r)["sync"].clone();
    assert_eq!(aged["targets"]["other"]["checked"], old);
    let plan = request(&r, "plan", json!({"target_id":"other"})).unwrap();
    assert_eq!(plan["operations"].as_array().unwrap().len(), 1);
    let sync = snapshot(&r)["sync"].clone();
    assert_eq!(sync["last_check"], old);
    assert_eq!(sync["pending"], 2);
    assert_eq!(sync["blockers"], 0);
    assert_eq!(sync["revision"], aged["revision"]);
    assert_eq!(sync["targets"]["oc"]["checked"], old);
    assert!(
        is_epoch_seconds(&sync["targets"]["other"]["checked"]),
        "{sync}"
    );
    assert_ne!(sync["targets"]["other"]["checked"], old);
    request(&r, "check", json!({"target_id":"oc"})).unwrap();
    let sync = snapshot(&r)["sync"].clone();
    assert_eq!(sync["last_check"], old);
    assert_eq!(sync["pending"], 2);
    assert_eq!(sync["revision"], aged["revision"]);
    assert_ne!(sync["targets"]["oc"]["checked"], old);
}

#[test]
fn apply_for_one_target_lowers_the_pending_count() {
    let (t, r, p, a) = fixture();
    two_targets(t.path(), &r, &p, &a);
    assert_eq!(snapshot(&r)["sync"]["pending"], 2);
    let plan = request(&r, "plan", json!({"target_id":"other"})).unwrap();
    request(&r, "apply", json!({"plan_id":plan["id"]})).unwrap();
    let sync = &snapshot(&r)["sync"];
    assert_eq!(sync["pending"], 1);
    assert_eq!(sync["blockers"], 0);
    assert_eq!(sync["targets"]["other"]["synced"], sync["last_sync"]);
    assert!(sync["targets"]["oc"]["synced"].is_null());
    assert!(sync["targets"].get("off").is_none());
}

#[test]
fn check_reports_a_source_that_cannot_be_resolved_and_still_plans() {
    let (t, r, p, a) = fixture();
    let gone = t.path().join("gone");
    fs::create_dir_all(&gone).unwrap();
    target(&r, &p);
    plugin_as(&r, &gone, "broken", &[]);
    plugin(&r, &a);
    fs::remove_dir_all(&gone).unwrap();
    let out = request(&r, "check", json!({})).unwrap();
    let errors = out["errors"].as_array().unwrap();
    assert_eq!(errors.len(), 1, "{out}");
    assert_eq!(errors[0]["plugin_id"], "broken");
    assert_eq!(
        errors[0]["message"],
        format!("Source folder not found: {}", gone.display())
    );
    assert!(!r.join("sources").exists());
    let plan = &out["plan"];
    assert_eq!(plan["blockers"], json!([]), "{plan}");
    assert_eq!(plan["operations"].as_array().unwrap().len(), 1);
    assert!(
        r.join("plans")
            .join(format!("{}.json", plan["id"].as_str().unwrap()))
            .is_file()
    );
    let s = snapshot(&r);
    assert_eq!(out["snapshot"]["registry"], s["registry"]);
    assert_eq!(out["snapshot"]["sync"], s["sync"]);
    assert!(is_epoch_seconds(&s["sync"]["last_check"]));
    let plugins = s["registry"]["plugins"].as_array().unwrap();
    assert_eq!(plugins[1]["upstream_version"], "local");
    assert!(plugins[0]["upstream_revision"].is_null());
    request(&r, "apply", json!({"plan_id":plan["id"]})).unwrap();
}

#[test]
fn check_with_nothing_new_keeps_the_registry_revision() {
    let (_t, r, p, a) = fixture();
    target(&r, &p);
    plugin(&r, &a);
    let first = request(&r, "check", json!({})).unwrap();
    let revision = first["snapshot"]["registry"]["revision"].clone();
    let on_disk = fs::read(r.join("registry.json")).unwrap();
    let old = age_checks(&r);
    let second = request(&r, "check", json!({})).unwrap();
    assert_eq!(second["errors"], json!([]));
    assert_eq!(second["snapshot"]["registry"]["revision"], revision);
    assert_eq!(fs::read(r.join("registry.json")).unwrap(), on_disk);
    assert_eq!(second["snapshot"]["registry"], snapshot(&r)["registry"]);
    let sync = &second["snapshot"]["sync"];
    assert!(is_epoch_seconds(&sync["last_check"]), "{sync}");
    assert_ne!(sync["last_check"], old);
    assert_eq!(sync["targets"]["oc"]["checked"], sync["last_check"]);
    assert_eq!(sync["revision"], revision);
    // The plan an open interface holds from the first check is still current.
    request(&r, "apply", json!({"plan_id":first["plan"]["id"]})).unwrap();
}

#[test]
fn check_that_resolves_a_new_revision_raises_the_registry_revision() {
    let (_t, r, p, a) = fixture();
    target(&r, &p);
    plugin(&r, &a);
    let before = snapshot(&r)["registry"]["revision"].as_u64().unwrap();
    let first = request(&r, "check", json!({})).unwrap();
    assert_eq!(first["snapshot"]["registry"]["revision"], before + 1);
    let resolved = first["snapshot"]["registry"]["plugins"][0]["upstream_revision"].clone();
    assert!(resolved.is_string(), "{first}");
    fs::write(a.join("index.js"), "export default () => ({ v: 2 })").unwrap();
    let second = request(&r, "check", json!({})).unwrap();
    let registry = &second["snapshot"]["registry"];
    assert_eq!(registry["revision"], before + 2);
    assert_ne!(registry["plugins"][0]["upstream_revision"], resolved);
    assert_eq!(snapshot(&r)["registry"], *registry);
    assert_eq!(second["plan"]["revision"], registry["revision"]);
}

/// Plans with blockers: `apply` installs what is ready only when the caller allows it, and a
/// plan never removes anything on a harness that has a blocker. The module name is what
/// `cargo test -p muro-registry --test service blocker` finds.
mod blockers {
    use super::*;

    /// The fixture target with the example plugin listed and the other one ready to install,
    /// and the plan for it: one install, one blocker.
    fn one_ready_one_blocked(temp: &Path, r: &Path, p: &Path, a: &Path) -> Value {
        let second = second_artifact(temp);
        target(r, p);
        plugin(r, a);
        plugin_as(r, &second, "second", &["oc"]);
        fs::remove_dir_all(&second).unwrap();
        let plan = request(r, "plan", json!({})).unwrap();
        let ops = plan["operations"].as_array().unwrap();
        assert_eq!(ops.len(), 1, "{plan}");
        assert_eq!(ops[0]["kind"], "install");
        assert_eq!(ops[0]["plugin_id"], "example");
        assert_eq!(plan["blockers"].as_array().unwrap().len(), 1, "{plan}");
        plan
    }
    /// A second plugin, ready to install on the fixture target: the apply of a plan that has
    /// blockers then does real work there.
    fn ready_second(temp: &Path, r: &Path) {
        plugin_as(r, &second_artifact(temp), "second", &["oc"]);
    }
    /// The plan has one install, the second plugin's, and no removal.
    fn assert_installs_only_the_second(plan: &Value) {
        let ops = plan["operations"].as_array().unwrap();
        assert_eq!(ops.len(), 1, "{plan}");
        assert_eq!(ops[0]["kind"], "install", "{plan}");
        assert_eq!(ops[0]["plugin_id"], "second", "{plan}");
        assert_eq!(removals(plan), Vec::<Value>::new(), "{plan}");
    }
    /// After an apply that allowed the blocker: the second plugin is installed, and the
    /// blocked plugin's inventory entry (`kept`, read before), its installed copy and its entry
    /// in the harness configuration are still there.
    fn assert_second_installed_beside(r: &Path, p: &Path, kept: &Value) {
        let after = installed(r);
        // Entries Muro does not manage (a plugin someone added by hand) have no registry id.
        let mut ids: Vec<_> = after
            .iter()
            .filter_map(|i| i["registry_id"].as_str())
            .collect();
        ids.sort_unstable();
        assert_eq!(ids, ["example", "second"], "{after:?}");
        let entry = after.iter().find(|i| i["registry_id"] == "example");
        assert_eq!(entry, Some(kept));
        assert!(Path::new(kept["path"].as_str().unwrap()).is_dir(), "{kept}");
        let config = fs::read_to_string(p.join("opencode.json")).unwrap();
        assert!(config.contains(kept["id"].as_str().unwrap()), "{config}");
    }
    /// The fixture's exclusive target with the example plugin installed.
    fn installed_example(r: &Path, p: &Path, a: &Path) {
        target(r, p);
        assert_eq!(snapshot(r)["registry"]["targets"][0]["exclusive"], true);
        plugin(r, a);
        let plan = request(r, "plan", json!({})).unwrap();
        request(r, "apply", json!({"plan_id":plan["id"]})).unwrap();
    }
    fn installed(r: &Path) -> Vec<Value> {
        snapshot(r)["inventory"][0]["plugins"]
            .as_array()
            .unwrap()
            .clone()
    }
    fn apply_allowing_blockers(r: &Path, plan: &Value) -> Value {
        let payload = json!({"plan_id":plan["id"],"allow_blocked":true});
        request(r, "apply", payload).unwrap()
    }
    fn removals(plan: &Value) -> Vec<Value> {
        plan["operations"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|o| o["kind"] == "remove")
            .map(|o| o["native_id"].clone())
            .collect()
    }

    #[test]
    fn a_plan_with_blockers_is_still_refused_by_default() {
        let (t, r, p, a) = fixture();
        let plan = one_ready_one_blocked(t.path(), &r, &p, &a);
        for payload in [
            json!({"plan_id":plan["id"]}),
            json!({"plan_id":plan["id"],"allow_blocked":false}),
        ] {
            assert_eq!(
                request(&r, "apply", payload).unwrap_err().to_string(),
                "Plan has blockers; resolve them before applying"
            );
        }
        let payload = json!({"plan_id":plan["id"],"allow_blocked":"yes"});
        assert!(
            request(&r, "apply", payload)
                .unwrap_err()
                .to_string()
                .contains("allow_blocked must be a boolean")
        );
        assert!(!p.join("opencode.json").exists());
        let sync = &snapshot(&r)["sync"];
        assert!(sync["last_sync"].is_null());
        assert_eq!(sync["pending"], 1);
    }

    #[test]
    fn a_plan_with_blockers_applies_what_is_ready_when_allowed() {
        let (t, r, p, a) = fixture();
        let plan = one_ready_one_blocked(t.path(), &r, &p, &a);
        let applied = apply_allowing_blockers(&r, &plan);
        assert_eq!(applied["status"], "partial");
        assert_eq!(applied["left_out"].as_array().unwrap().len(), 1);
        assert_eq!(applied["left_out"], plan["blockers"]);
        let ids: Vec<_> = installed(&r)
            .iter()
            .map(|i| i["registry_id"].clone())
            .collect();
        assert_eq!(ids, vec![json!("example")]);
        assert_eq!(applied["sync"]["pending"], 0);
        assert_eq!(applied["sync"]["blockers"], 1);
        let sync = &applied["sync"];
        assert!(is_epoch_seconds(&sync["targets"]["oc"]["synced"]), "{sync}");
        assert_eq!(snapshot(&r)["sync"], *sync);
        let next = request(&r, "plan", json!({})).unwrap();
        assert_eq!(next["operations"], json!([]));
        assert_eq!(next["blockers"].as_array().unwrap().len(), 1);
    }

    #[test]
    fn a_blocked_plugin_is_never_removed_by_exclusive_sync() {
        let (t, r, p, a) = fixture();
        installed_example(&r, &p, &a);
        let kept = installed(&r)[0].clone();
        fs::rename(&a, a.with_extension("moved")).unwrap();
        ready_second(t.path(), &r);
        let plan = request(&r, "plan", json!({})).unwrap();
        assert_eq!(plan["blockers"].as_array().unwrap().len(), 1, "{plan}");
        assert_installs_only_the_second(&plan);
        apply_allowing_blockers(&r, &plan);
        assert_second_installed_beside(&r, &p, &kept);
    }

    #[test]
    fn a_harness_with_a_blocker_gets_no_removal() {
        let (t, r, p, a) = fixture();
        installed_example(&r, &p, &a);
        let kept_entry = installed(&r)[0].clone();
        let path = p.join("opencode.json");
        let mut config: Value = serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
        config["plugins"]
            .as_array_mut()
            .unwrap()
            .push(json!("outside-plugin@1.0.0"));
        fs::write(&path, serde_json::to_vec(&config).unwrap()).unwrap();
        let moved = a.with_extension("moved");
        fs::rename(&a, &moved).unwrap();
        ready_second(t.path(), &r);
        let plan = request(&r, "plan", json!({})).unwrap();
        assert_eq!(plan["blockers"].as_array().unwrap().len(), 1, "{plan}");
        assert_installs_only_the_second(&plan);
        apply_allowing_blockers(&r, &plan);
        let kept = fs::read_to_string(&path).unwrap();
        assert!(kept.contains("outside-plugin@1.0.0"), "{kept}");
        assert_second_installed_beside(&r, &p, &kept_entry);
        // With the blocker gone the harness is clear, and only then is the outside plugin removed.
        fs::rename(&moved, &a).unwrap();
        let plan = request(&r, "plan", json!({})).unwrap();
        assert_eq!(plan["blockers"], json!([]), "{plan}");
        assert_eq!(removals(&plan), vec![json!("outside-plugin@1.0.0")]);
        assert_eq!(plan["operations"].as_array().unwrap().len(), 1, "{plan}");
    }

    /// A managed harness whose folder was deleted is a blocker of every plan; `apply` locks
    /// only the harnesses its plan changes, so the others still sync.
    #[test]
    fn a_harness_whose_folder_is_gone_does_not_stop_the_others() {
        let (t, r, p, a) = fixture();
        let gone = t.path().join("gone-profile");
        fs::create_dir_all(&gone).unwrap();
        target(&r, &p);
        target_as(&r, &gone, "gone", true);
        plugin(&r, &a);
        fs::remove_dir_all(&gone).unwrap();
        let plan = request(&r, "plan", json!({})).unwrap();
        let ops = plan["operations"].as_array().unwrap();
        assert_eq!(ops.len(), 1, "{plan}");
        assert_eq!(ops[0]["target_id"], "oc");
        assert_eq!(plan["blockers"].as_array().unwrap().len(), 1, "{plan}");
        let applied = apply_allowing_blockers(&r, &plan);
        assert_eq!(applied["left_out"], plan["blockers"]);
        let ids: Vec<_> = installed(&r)
            .iter()
            .map(|i| i["registry_id"].clone())
            .collect();
        assert_eq!(ids, vec![json!("example")]);
        assert!(!gone.exists());
    }
}

#[test]
fn verify_names_a_harness_it_cannot_read_in_words_not_as_a_json_value() {
    let (t, r, p, a) = fixture();
    let gone = t.path().join("gone-profile");
    fs::create_dir_all(&gone).unwrap();
    target(&r, &p);
    target_as(&r, &gone, "gone", true);
    plugin(&r, &a);
    fs::remove_dir_all(&gone).unwrap();
    let out = request(&r, "maintenance", json!({"kind":"verify"})).unwrap();
    assert_eq!(
        out["details"],
        json!([format!(
            "Inventory error: Target configuration directory does not exist: {}",
            gone.display()
        )])
    );
}

#[test]
fn close_to_tray_defaults_to_true_and_must_be_boolean() {
    let (_t, r, _p, _a) = fixture();
    let s = snapshot(&r);
    assert_eq!(s["registry"]["settings"]["close_to_tray"], true);
    let mut older = s["registry"].clone();
    older["settings"]
        .as_object_mut()
        .unwrap()
        .remove("close_to_tray");
    fs::write(r.join("registry.json"), serde_json::to_vec(&older).unwrap()).unwrap();
    assert_eq!(snapshot(&r)["registry"]["settings"]["close_to_tray"], true);
    let mut settings = s["registry"]["settings"].clone();
    for wrong in [json!("no"), json!(null)] {
        settings["close_to_tray"] = wrong;
        assert!(
            request(
                &r,
                "settings",
                json!({"revision":s["registry"]["revision"],"settings":settings})
            )
            .unwrap_err()
            .to_string()
            .contains("close_to_tray")
        );
    }
    settings["close_to_tray"] = json!(false);
    request(
        &r,
        "settings",
        json!({"revision":s["registry"]["revision"],"settings":settings}),
    )
    .unwrap();
    assert_eq!(snapshot(&r)["registry"]["settings"]["close_to_tray"], false);
}

/// Saves `settings` with one field changed, at the revision of the snapshot, and returns the snapshot the service answers.
fn save_setting(root: &Path, field: &str, value: Value) -> Value {
    let s = snapshot(root);
    let mut settings = s["registry"]["settings"].clone();
    settings[field] = value;
    request(
        root,
        "settings",
        json!({"revision":s["registry"]["revision"],"settings":settings}),
    )
    .unwrap()
}

#[test]
fn a_settings_save_keeps_the_last_plan_current() {
    let (_t, r, p, a) = fixture();
    target(&r, &p);
    plugin(&r, &a);
    request(&r, "plan", json!({})).unwrap();
    let before = snapshot(&r);
    assert_eq!(before["sync"]["revision"], before["registry"]["revision"]);
    assert_eq!(before["sync"]["pending"], 1);

    let saved = save_setting(&r, "auto_sync", json!(true));
    assert_eq!(saved["registry"]["settings"]["auto_sync"], true);
    assert_eq!(
        saved["registry"]["revision"].as_u64(),
        Some(before["registry"]["revision"].as_u64().unwrap() + 1)
    );
    // Settings do not change what a sync would do: the plan stays the current one.
    assert_eq!(saved["sync"]["revision"], saved["registry"]["revision"]);
    assert_eq!(saved["sync"]["pending"], before["sync"]["pending"]);
    assert_eq!(saved["sync"]["blockers"], before["sync"]["blockers"]);
    assert_eq!(saved["sync"]["last_check"], before["sync"]["last_check"]);
    assert_eq!(saved["sync"]["targets"], before["sync"]["targets"]);
    assert_eq!(snapshot(&r)["sync"], saved["sync"]);

    // And it keeps doing so for the next save.
    let again = save_setting(&r, "close_to_tray", json!(false));
    assert_eq!(again["sync"]["revision"], again["registry"]["revision"]);
}

#[test]
fn a_change_to_what_a_sync_does_still_makes_the_plan_stale() {
    let (_t, r, p, a) = fixture();
    target(&r, &p);
    plugin(&r, &a);
    request(&r, "plan", json!({})).unwrap();
    let before = snapshot(&r);
    let other = _t.path().join("other-profile");
    fs::create_dir_all(&other).unwrap();
    target_as(&r, &other, "other", true);
    let s = snapshot(&r);
    assert_ne!(s["sync"]["revision"], s["registry"]["revision"]);
    assert_eq!(s["sync"]["revision"], before["sync"]["revision"]);
}

#[test]
fn a_settings_save_does_not_make_a_stale_plan_current() {
    let (_t, r, p, a) = fixture();
    target(&r, &p);
    plugin(&r, &a);
    request(&r, "plan", json!({})).unwrap();
    let planned = snapshot(&r)["sync"]["revision"].clone();
    let other = _t.path().join("other-profile");
    fs::create_dir_all(&other).unwrap();
    target_as(&r, &other, "other", true);
    let saved = save_setting(&r, "auto_sync", json!(true));
    assert_eq!(saved["sync"]["revision"], planned);
    assert_ne!(saved["sync"]["revision"], saved["registry"]["revision"]);
}

#[test]
fn a_settings_save_before_any_check_records_nothing() {
    let (_t, r, p, a) = fixture();
    target(&r, &p);
    plugin(&r, &a);
    let saved = save_setting(&r, "auto_sync", json!(true));
    assert!(saved["sync"]["revision"].is_null());
    assert!(!r.join("sync-status.json").exists());
}

// ---------- the fix wave after the final review ----------

#[test]
fn status_is_the_revision_the_settings_and_the_sync_state_and_needs_no_lock() {
    let (_t, r, p, a) = fixture();
    target(&r, &p);
    plugin(&r, &a);
    request(&r, "plan", json!({})).unwrap();
    let full = snapshot(&r);
    // A check or a save that holds the writer lock for minutes must not blind the tray and the worker.
    let held = fs::OpenOptions::new()
        .read(true)
        .write(true)
        .open(r.join("writer.lock"))
        .unwrap();
    fs2::FileExt::try_lock_exclusive(&held).unwrap();
    let status = request(&r, "status", json!({})).unwrap();
    let mut expected = full["sync"].clone();
    expected.as_object_mut().unwrap().remove("plan");
    assert_eq!(status,
        json!({"revision":full["registry"]["revision"],"settings":full["registry"]["settings"],"sync":expected}));
    assert_eq!(request(&r, "snapshot", json!({})).unwrap(), full);
}

#[test]
fn the_registry_is_read_without_the_lock_a_writer_holds() {
    let (_t, r, p, a) = fixture();
    target(&r, &p);
    plugin(&r, &a);
    let full = snapshot(&r);
    let held = fs::OpenOptions::new()
        .read(true)
        .write(true)
        .open(r.join("writer.lock"))
        .unwrap();
    fs2::FileExt::try_lock_exclusive(&held).unwrap();
    assert_eq!(muro_registry::service::read_registry(&r).unwrap(), full["registry"]);
    assert!(
        request(&r, "registry", json!({}))
            .unwrap_err()
            .to_string()
            .contains("Registry is busy"),
        "the locked read still waits for the writer"
    );
}

#[test]
fn status_of_a_registry_never_written_is_the_default_one() {
    let (_t, r, _p, _a) = fixture();
    let status = request(&r, "status", json!({})).unwrap();
    assert_eq!(status["revision"], 0);
    assert_eq!(status["settings"]["close_to_tray"], true);
    let mut expected = snapshot(&r)["sync"].clone();
    assert_eq!(expected.as_object_mut().unwrap().remove("plan"), Some(Value::Null));
    assert_eq!(status["sync"], expected);
    assert!(!r.join("registry.json").exists(), "a read writes nothing");
}

#[test]
fn check_records_the_sources_it_could_not_resolve_and_a_clean_check_clears_them() {
    let (t, r, p, a) = fixture();
    let gone = t.path().join("gone");
    fs::create_dir_all(&gone).unwrap();
    target(&r, &p);
    plugin_as(&r, &gone, "broken", &[]);
    plugin(&r, &a);
    fs::remove_dir_all(&gone).unwrap();
    assert!(snapshot(&r)["sync"]["errors"].is_null(), "no check yet");
    let out = request(&r, "check", json!({})).unwrap();
    assert_eq!(out["errors"].as_array().unwrap().len(), 1, "{out}");
    assert_eq!(out["snapshot"]["sync"]["errors"], 1);
    assert_eq!(snapshot(&r)["sync"]["errors"], 1);
    // A plan resolves no source: it neither clears the count nor invents one.
    request(&r, "plan", json!({})).unwrap();
    assert_eq!(snapshot(&r)["sync"]["errors"], 1);
    // The source is back: the next check resolves it, and the count is zero, not missing.
    fs::create_dir_all(&gone).unwrap();
    let out = request(&r, "check", json!({})).unwrap();
    assert_eq!(out["errors"], json!([]), "{out}");
    assert_eq!(snapshot(&r)["sync"]["errors"], 0);
}

#[test]
fn the_activity_log_keeps_the_last_500_events() {
    let (_t, r, p, _a) = fixture();
    target(&r, &p);
    let old: Vec<Value> = (0..600)
        .map(|n| json!({"id":format!("e{n}"),"time":"1000000000","action":"check","status":"complete","message":""}))
        .collect();
    fs::write(r.join("activity.json"), serde_json::to_vec(&old).unwrap()).unwrap();
    save_setting(&r, "auto_sync", json!(true));
    let activity = snapshot(&r)["activity"].as_array().unwrap().clone();
    assert_eq!(activity.len(), 500);
    assert_eq!(activity[0]["id"], "e101", "the oldest go first");
    assert_eq!(activity[498]["id"], "e599");
    assert_eq!(activity[499]["action"], "settings", "the new event is kept");
    // Under the limit nothing is dropped.
    save_setting(&r, "auto_sync", json!(false));
    assert_eq!(snapshot(&r)["activity"].as_array().unwrap().len(), 500);
}

#[test]
fn a_corrupt_sync_status_reads_as_no_record_and_the_next_check_rewrites_it() {
    let (_t, r, p, a) = fixture();
    target(&r, &p);
    plugin(&r, &a);
    let none = json!({"last_check":null,"last_sync":null,"revision":null,"pending":null,"blockers":null,"errors":null,"targets":{}});
    for broken in ["{broken", "[]", r#"{"targets":3}"#, ""] {
        fs::write(r.join("sync-status.json"), broken).unwrap();
        let mut published = none.clone();
        published["plan"] = Value::Null;
        assert_eq!(snapshot(&r)["sync"], published, "{broken:?}");
        assert_eq!(request(&r, "status", json!({})).unwrap()["sync"], none);
    }
    request(&r, "plan", json!({})).unwrap();
    assert_eq!(snapshot(&r)["sync"]["pending"], 1);
    serde_json::from_slice::<Value>(&fs::read(r.join("sync-status.json")).unwrap()).unwrap();
    // A sync that follows a damaged record records itself on a fresh one.
    let plan = request(&r, "plan", json!({})).unwrap();
    fs::write(r.join("sync-status.json"), "{broken").unwrap();
    request(&r, "apply", json!({"plan_id":plan["id"]})).unwrap();
    assert!(snapshot(&r)["sync"]["last_sync"].is_string());
    // A record written before `errors` existed still reads with it, empty.
    let old = json!({"last_check":"1000","last_sync":null,"revision":3,"pending":0,"blockers":0,"targets":{}});
    fs::write(r.join("sync-status.json"), serde_json::to_vec(&old).unwrap()).unwrap();
    let sync = snapshot(&r)["sync"].clone();
    assert!(sync["errors"].is_null(), "{sync}");
    assert_eq!(sync["last_check"], "1000");
}

/// An `opencode.json` that lists `entries` as its plugins, the way a person's own installation does.
fn list_plugins(profile: &Path, entries: &[&Path]) {
    let list: Vec<String> = entries
        .iter()
        .map(|p| p.to_string_lossy().to_string())
        .collect();
    fs::write(
        profile.join("opencode.json"),
        serde_json::to_vec(&json!({"plugins":list})).unwrap(),
    )
    .unwrap();
}
/// What "Add to my list" saves: the plugin's own folder is its source and its one build.
fn listed(id: &str, folder: &Path, version: &str, targets: &[&str]) -> Value {
    json!({"id":id,"name":id,"source":folder,"policy":"pinned","pinned_version":version,"targets":targets,
           "distributions":[{"harness":"opencode","path":folder,"version":version}]})
}
fn adopting(root: &Path, plugin: Value, adopt: Value) -> anyhow::Result<Value> {
    let revision = snapshot(root)["registry"]["revision"].clone();
    request(
        root,
        "save_plugin",
        json!({"revision":revision,"plugin":plugin,"adopt":adopt}),
    )
}
fn native_id(folder: &Path) -> Value {
    json!(folder.to_string_lossy())
}
fn receipts(root: &Path) -> Value {
    fs::read(root.join("receipts.json"))
        .ok()
        .map_or(json!({}), |bytes| serde_json::from_slice(&bytes).unwrap())
}

#[test]
fn a_plugin_added_from_what_is_installed_is_found_installed_by_the_next_plan() {
    let (_t, r, p, a) = fixture();
    list_plugins(&p, &[&a]);
    target(&r, &p);
    adopting(
        &r,
        listed("example", &a, "1.0.0", &["oc"]),
        json!({"target_id":"oc","native_id":native_id(&a)}),
    )
    .unwrap();
    // The harness is exclusive: a plan that did not know the installation would install a second
    // copy and remove the person's own.
    let plan = request(&r, "plan", json!({})).unwrap();
    assert_eq!(plan["operations"], json!([]), "{plan}");
    assert_eq!(plan["blockers"], json!([]), "{plan}");
    let s = snapshot(&r);
    let entry = &s["inventory"][0]["plugins"][0];
    assert_eq!(entry["managed"], true, "{entry}");
    assert_eq!(entry["registry_id"], "example");
    // The receipt is the one an install by Muro leaves, for the installed copy.
    let all = receipts(&r);
    assert_eq!(all.as_object().unwrap().len(), 1, "{all}");
    let receipt = &all[serde_json::to_string(&["oc", "example"]).unwrap()];
    assert_eq!(receipt["target_id"], "oc");
    assert_eq!(receipt["plugin_id"], "example");
    assert_eq!(receipt["native_id"], native_id(&a));
    assert_eq!(receipt["version"], "1.0.0");
    assert_eq!(receipt["path"], native_id(&a));
    let digest = receipt["digest"].as_str().unwrap();
    assert!(digest.len() == 64 && digest.chars().all(|c| c.is_ascii_hexdigit()), "{receipt}");
    assert!(receipt["custom_instructions_digest"].is_string(), "{receipt}");
    // A reinstall has no retained build to restore from: it builds from the list's own.
    let reinstall = request(&r, "plan", json!({"reinstall":"example"})).unwrap();
    assert_eq!(reinstall["blockers"], json!([]), "{reinstall}");
    assert_eq!(reinstall["operations"][0]["kind"], "reinstall", "{reinstall}");
}

#[test]
fn an_adopted_installation_that_differs_from_the_build_is_updated_in_place() {
    let (t, r, p, a) = fixture();
    let installed = t.path().join("installed");
    fs::create_dir_all(&installed).unwrap();
    fs::copy(a.join("package.json"), installed.join("package.json")).unwrap();
    fs::copy(a.join("index.js"), installed.join("index.js")).unwrap();
    list_plugins(&p, &[&installed]);
    // The list holds a newer build of the same plugin than the copy the person has.
    fs::write(
        a.join("package.json"),
        r#"{"name":"example","version":"1.1.0","type":"module","main":"index.js"}"#,
    )
    .unwrap();
    target(&r, &p);
    adopting(
        &r,
        listed("example", &a, "1.1.0", &["oc"]),
        json!({"target_id":"oc","native_id":native_id(&installed)}),
    )
    .unwrap();
    let plan = request(&r, "plan", json!({})).unwrap();
    let ops = plan["operations"].as_array().unwrap();
    assert_eq!(ops.len(), 1, "an update, no install and no removal: {plan}");
    assert_eq!(ops[0]["kind"], "update");
    assert_eq!(ops[0]["from_version"], "1.0.0");
    assert_eq!(ops[0]["to_version"], "1.1.0");
    assert_eq!(ops[0]["previous_id"], native_id(&installed));
    request(&r, "apply", json!({"plan_id":plan["id"]})).unwrap();
    let config: Value = serde_json::from_slice(&fs::read(p.join("opencode.json")).unwrap()).unwrap();
    assert_eq!(config["plugins"].as_array().unwrap().len(), 1, "{config}");
    assert_eq!(
        request(&r, "plan", json!({})).unwrap()["operations"],
        json!([])
    );
}

#[test]
fn an_adoption_the_installation_does_not_support_is_refused_and_saves_nothing() {
    let (t, r, p, a) = fixture();
    let other = t.path().join("other");
    fs::create_dir_all(&other).unwrap();
    fs::copy(a.join("package.json"), other.join("package.json")).unwrap();
    list_plugins(&p, &[&a, &other]);
    target(&r, &p);
    let revision = snapshot(&r)["registry"]["revision"].clone();
    let refused = |plugin: Value, adopt: Value, expected: &str| {
        let error = adopting(&r, plugin, adopt).unwrap_err().to_string();
        assert!(error.contains(expected), "{expected:?} not in {error:?}");
        assert_eq!(snapshot(&r)["registry"]["revision"], revision, "nothing saved");
        assert_eq!(snapshot(&r)["registry"]["plugins"], json!([]));
        assert_eq!(receipts(&r), json!({}), "no receipt");
    };
    let example = || listed("example", &a, "1.0.0", &["oc"]);
    refused(example(), json!({"target_id":"oc","native_id":"not-installed"}), "is not installed on");
    refused(example(), json!({"target_id":"nowhere","native_id":native_id(&a)}), "Target not found");
    refused(example(), json!({"target_id":"oc"}), "native_id");
    refused(example(), json!({"native_id":native_id(&a)}), "target_id");
    refused(example(), json!("oc"), "adopt must be");
    refused(listed("example", &a, "1.0.0", &[]), json!({"target_id":"oc","native_id":native_id(&a)}), "must list");
    fs::write(p.join("opencode.json"), "{broken").unwrap();
    refused(example(), json!({"target_id":"oc","native_id":native_id(&a)}), "could not be read");
    list_plugins(&p, &[&a, &other]);

    // One installation belongs to one plugin of the list.
    adopting(&r, example(), json!({"target_id":"oc","native_id":native_id(&a)})).unwrap();
    let revision = snapshot(&r)["registry"]["revision"].clone();
    let error = adopting(
        &r,
        listed("second", &a, "1.0.0", &["oc"]),
        json!({"target_id":"oc","native_id":native_id(&a)}),
    )
    .unwrap_err()
    .to_string();
    assert!(error.contains("already belongs to"), "{error}");
    assert_eq!(snapshot(&r)["registry"]["revision"], revision);
    assert_eq!(receipts(&r).as_object().unwrap().len(), 1);
    // And only a plugin that is being added adopts: one that is in the list already is not rebound.
    let error = adopting(
        &r,
        listed("example", &a, "1.0.0", &["oc"]),
        json!({"target_id":"oc","native_id":native_id(&other)}),
    )
    .unwrap_err()
    .to_string();
    assert!(error.contains("being added"), "{error}");
    assert_eq!(snapshot(&r)["registry"]["revision"], revision);
}

// ---------- confirmed removals, receipts that survive a failed check, recovery ----------

fn removal_count(plan: &Value) -> usize {
    plan["operations"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|o| o["kind"] == "remove")
        .count()
}
/// The payload that applies `plan` and confirms the removals it holds.
fn confirmed(plan: &Value) -> Value {
    json!({"plan_id":plan["id"],"confirm_removals":removal_count(plan)})
}
/// The plugin entries in the fixture target's `opencode.json`.
fn configured(profile: &Path) -> Vec<String> {
    let config: Value =
        serde_json::from_slice(&fs::read(profile.join("opencode.json")).unwrap()).unwrap();
    config["plugins"]
        .as_array()
        .unwrap()
        .iter()
        .map(|entry| entry.as_str().unwrap().to_owned())
        .collect()
}
/// Rewrites, in the stored `plan`, the version each operation expects the harness to report once
/// it has run, so the check that follows an install fails.
fn expect_version(root: &Path, plan: &Value, version: &str) {
    let path = root
        .join("plans")
        .join(format!("{}.json", plan["id"].as_str().unwrap()));
    let mut stored: Value = serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
    for op in stored["operations"].as_array_mut().unwrap() {
        op["to_version"] = json!(version);
    }
    fs::write(&path, serde_json::to_vec(&stored).unwrap()).unwrap();
}

/// `apply` and the plugins a plan uninstalls: a plan that removes runs only when the request
/// carries the number of its removals, and a request that skips them leaves every one installed.
mod confirmed_removals {
    use super::*;

    const OUTSIDE: [&str; 3] = ["outside-a@1.0.0", "outside-b@1.0.0", "outside-c@1.0.0"];

    /// Plugins the person installed and the list does not hold, in the fixture target's
    /// configuration.
    fn install_outside(profile: &Path, outside: &[&str]) {
        let config = json!({"model":"untouched","plugins":outside});
        fs::write(
            profile.join("opencode.json"),
            serde_json::to_vec(&config).unwrap(),
        )
        .unwrap();
    }
    /// The exclusive fixture target with the example plugin in the list and `outside` installed
    /// beside it, and the plan for it: one install, and one removal for each of `outside`.
    fn plan_with_removals(r: &Path, p: &Path, a: &Path, outside: &[&str]) -> Value {
        install_outside(p, outside);
        target(r, p);
        plugin(r, a);
        let plan = request(r, "plan", json!({})).unwrap();
        assert_eq!(plan["blockers"], json!([]), "{plan}");
        assert_eq!(
            plan["operations"].as_array().unwrap().len(),
            outside.len() + 1,
            "{plan}"
        );
        assert_eq!(removal_count(&plan), outside.len(), "{plan}");
        plan
    }

    #[test]
    fn a_plan_that_uninstalls_is_refused_unless_the_request_carries_its_count() {
        let (_t, r, p, a) = fixture();
        let plan = plan_with_removals(&r, &p, &a, &OUTSIDE);
        let before = fs::read(p.join("opencode.json")).unwrap();
        let refusal = "This plan uninstalls 3 plugins; review it and confirm the removals";
        // A request that does not know the field, and every count but the plan's own.
        let error = request(&r, "apply", json!({"plan_id":plan["id"]})).unwrap_err();
        assert_eq!(error.to_string(), refusal);
        for confirm in [json!(null), json!(0), json!(2), json!(4), json!("3")] {
            let payload = json!({"plan_id":plan["id"],"confirm_removals":confirm});
            let error = request(&r, "apply", payload).unwrap_err();
            assert_eq!(error.to_string(), refusal, "{confirm}");
        }
        // Nothing was written: no harness, no receipt, no journal, no copy of the configuration.
        assert_eq!(fs::read(p.join("opencode.json")).unwrap(), before);
        assert!(!r.join("receipts.json").exists());
        assert!(!r.join("journal.json").exists());
        assert!(!r.join("recovery").exists());
        assert!(snapshot(&r)["sync"]["last_sync"].is_null());
        // With the count the plan runs whole, and reports no removal skipped.
        let payload = json!({"plan_id":plan["id"],"confirm_removals":3});
        let applied = request(&r, "apply", payload).unwrap();
        assert_eq!(applied["skipped_removals"], 0);
        assert_eq!(applied["sync"]["pending"], 0);
        let ids = configured(&p);
        assert_eq!(ids.len(), 1, "{ids:?}");
        assert!(ids.iter().all(|id| !id.starts_with("outside-")), "{ids:?}");
    }

    #[test]
    fn the_refusal_for_one_removal_names_one_plugin() {
        let (_t, r, p, a) = fixture();
        let plan = plan_with_removals(&r, &p, &a, &OUTSIDE[..1]);
        let error = request(&r, "apply", json!({"plan_id":plan["id"]})).unwrap_err();
        assert_eq!(
            error.to_string(),
            "This plan uninstalls 1 plugin; review it and confirm the removals"
        );
        request(&r, "apply", confirmed(&plan)).unwrap();
        assert_eq!(configured(&p).len(), 1);
    }

    #[test]
    fn skipped_removals_leave_every_plugin_installed_and_are_counted() {
        let (_t, r, p, a) = fixture();
        let plan = plan_with_removals(&r, &p, &a, &OUTSIDE);
        let payload = json!({"plan_id":plan["id"],"skip_removals":true});
        let applied = request(&r, "apply", payload).unwrap();
        assert_eq!(applied["skipped_removals"], 3);
        assert!(applied.get("left_out").is_none(), "{applied}");
        // The install ran, the three plugins outside the list are still there.
        let ids = configured(&p);
        assert_eq!(ids.len(), 4, "{ids:?}");
        for outside in OUTSIDE {
            assert!(ids.contains(&outside.to_owned()), "{ids:?}");
        }
        assert_eq!(receipts(&r).as_object().unwrap().len(), 1);
        let sync = &applied["sync"];
        assert_eq!(sync["pending"], 3, "the removals are still pending");
        assert!(is_epoch_seconds(&sync["targets"]["oc"]["synced"]), "{sync}");
        // The next plan holds the removals alone.
        let next = request(&r, "plan", json!({})).unwrap();
        assert_eq!(removal_count(&next), 3, "{next}");
        assert_eq!(next["operations"].as_array().unwrap().len(), 3, "{next}");
        let payload = json!({"plan_id":next["id"],"skip_removals":"yes"});
        let error = request(&r, "apply", payload).unwrap_err();
        assert!(
            error
                .to_string()
                .contains("skip_removals must be a boolean"),
            "{error:#}"
        );
    }

    #[test]
    fn skipping_the_removals_of_a_plan_that_only_removes_changes_and_locks_nothing() {
        let (_t, r, p, _a) = fixture();
        install_outside(&p, &OUTSIDE[..2]);
        target(&r, &p);
        let plan = request(&r, "plan", json!({})).unwrap();
        assert_eq!(removal_count(&plan), 2, "{plan}");
        assert_eq!(plan["operations"].as_array().unwrap().len(), 2, "{plan}");
        let before = fs::read(p.join("opencode.json")).unwrap();
        // Another instance holds the target: only an apply that executes something is stopped.
        let held = fs::OpenOptions::new()
            .create(true)
            .truncate(false)
            .read(true)
            .write(true)
            .open(p.join(".muro-plugin-writer.lock"))
            .unwrap();
        fs2::FileExt::try_lock_exclusive(&held).unwrap();
        let error = request(&r, "apply", json!({"plan_id":plan["id"]})).unwrap_err();
        assert_eq!(
            error.to_string(),
            "This plan uninstalls 2 plugins; review it and confirm the removals",
            "the refusal comes before any lock"
        );
        let error = request(&r, "apply", confirmed(&plan)).unwrap_err();
        assert!(
            error.to_string().contains("Another Muro instance"),
            "{error:#}"
        );
        let payload = json!({"plan_id":plan["id"],"skip_removals":true});
        let applied = request(&r, "apply", payload).unwrap();
        assert_eq!(applied["skipped_removals"], 2);
        assert_eq!(fs::read(p.join("opencode.json")).unwrap(), before);
        assert!(!r.join("journal.json").exists());
        assert!(!r.join("recovery").exists());
        assert!(!r.join("receipts.json").exists());
        let sync = &applied["sync"];
        assert!(sync["last_sync"].is_null(), "{sync}");
        assert_eq!(sync["pending"], 2);
        let events = applied["activity"].as_array().unwrap();
        assert!(events.iter().all(|e| e["action"] != "sync"), "{events:?}");
        // Released, the same plan runs with its count.
        fs2::FileExt::unlock(&held).unwrap();
        request(&r, "apply", confirmed(&plan)).unwrap();
        assert!(configured(&p).is_empty());
    }

    #[test]
    fn an_apply_that_executes_nothing_still_reports_what_it_left_out() {
        let (t, r, p, _a) = fixture();
        let gone = t.path().join("gone-profile");
        fs::create_dir_all(&gone).unwrap();
        install_outside(&p, &OUTSIDE[..1]);
        target(&r, &p);
        target_as(&r, &gone, "gone", true);
        fs::remove_dir_all(&gone).unwrap();
        let plan = request(&r, "plan", json!({})).unwrap();
        assert_eq!(removal_count(&plan), 1, "{plan}");
        assert_eq!(plan["blockers"].as_array().unwrap().len(), 1, "{plan}");
        let payload = json!({"plan_id":plan["id"],"allow_blocked":true,"skip_removals":true});
        let applied = request(&r, "apply", payload).unwrap();
        assert_eq!(applied["left_out"], plan["blockers"]);
        assert_eq!(applied["skipped_removals"], 1);
        assert_eq!(configured(&p), vec![OUTSIDE[0].to_owned()]);
    }
}

#[test]
fn an_install_that_fails_its_check_is_recorded_when_it_is_the_first() {
    let (_t, r, p, a) = fixture();
    target(&r, &p);
    plugin(&r, &a);
    let plan = request(&r, "plan", json!({})).unwrap();
    expect_version(&r, &plan, "9.9.9");
    let error = request(&r, "apply", json!({"plan_id":plan["id"]})).unwrap_err();
    assert!(error.to_string().contains("did not match"), "{error:#}");
    let all = receipts(&r);
    assert_eq!(all.as_object().unwrap().len(), 1, "{all}");
    assert_eq!(
        all.as_object().unwrap().values().next().unwrap()["plugin_id"],
        "example"
    );
    // The copy is installed, and the next plan finds it managed.
    let s = snapshot(&r);
    let entry = &s["inventory"][0]["plugins"][0];
    assert_eq!(entry["registry_id"], "example", "{entry}");
}

#[test]
fn an_update_that_fails_its_check_leaves_the_receipt_of_the_version_it_replaced() {
    let (_t, r, p, a) = fixture();
    target(&r, &p);
    plugin(&r, &a);
    let first = request(&r, "plan", json!({})).unwrap();
    request(&r, "apply", json!({"plan_id":first["id"]})).unwrap();
    let recorded = fs::read(r.join("receipts.json")).unwrap();
    // The list holds a newer build of the plugin than the installed one.
    fs::write(
        a.join("package.json"),
        r#"{"name":"example","version":"1.1.0","type":"module","main":"index.js"}"#,
    )
    .unwrap();
    let s = snapshot(&r);
    let mut newer = s["registry"]["plugins"][0].clone();
    newer["pinned_version"] = json!("1.1.0");
    newer["distributions"][0]["version"] = json!("1.1.0");
    request(
        &r,
        "save_plugin",
        json!({"revision":s["registry"]["revision"],"plugin":newer}),
    )
    .unwrap();
    let plan = request(&r, "plan", json!({})).unwrap();
    assert_eq!(plan["operations"].as_array().unwrap().len(), 1, "{plan}");
    assert_eq!(plan["operations"][0]["kind"], "update");
    expect_version(&r, &plan, "9.9.9");
    let error = request(&r, "apply", json!({"plan_id":plan["id"]})).unwrap_err();
    assert!(error.to_string().contains("did not match"), "{error:#}");
    assert_eq!(fs::read(r.join("receipts.json")).unwrap(), recorded);
}

#[test]
fn a_reinstall_puts_the_recorded_copy_back_when_nothing_is_installed() {
    let (_t, r, p, a) = fixture();
    target(&r, &p);
    plugin(&r, &a);
    let plan = request(&r, "plan", json!({})).unwrap();
    request(&r, "apply", json!({"plan_id":plan["id"]})).unwrap();
    let receipt = receipts(&r)
        .as_object()
        .unwrap()
        .values()
        .next()
        .unwrap()
        .clone();
    // An update uninstalled the copy and its install failed: the receipt is still the old one.
    fs::write(p.join("opencode.json"), r#"{"plugins":[]}"#).unwrap();
    fs::rename(&a, a.with_extension("moved")).unwrap();
    let plan = request(&r, "plan", json!({"reinstall":"example"})).unwrap();
    assert_eq!(plan["blockers"], json!([]), "{plan}");
    let ops = plan["operations"].as_array().unwrap();
    assert_eq!(ops.len(), 1, "{plan}");
    assert_eq!(ops[0]["kind"], "install");
    assert_eq!(ops[0]["artifact"]["path"], receipt["path"]);
    assert_eq!(ops[0]["artifact"]["digest"], receipt["digest"]);
    assert_eq!(ops[0]["to_version"], receipt["version"]);
    request(&r, "apply", json!({"plan_id":plan["id"]})).unwrap();
    assert_eq!(
        configured(&p),
        vec![receipt["native_id"].as_str().unwrap().to_owned()]
    );
    assert_eq!(
        snapshot(&r)["inventory"][0]["plugins"][0]["registry_id"],
        "example"
    );
}

#[test]
fn removing_a_plugin_from_the_list_deletes_its_receipts_and_frees_its_copy() {
    let (t, r, p, a) = fixture();
    target(&r, &p);
    plugin(&r, &a);
    plugin_as(&r, &second_artifact(t.path()), "second", &["oc"]);
    let plan = request(&r, "plan", json!({})).unwrap();
    assert_eq!(plan["operations"].as_array().unwrap().len(), 2, "{plan}");
    request(&r, "apply", json!({"plan_id":plan["id"]})).unwrap();
    assert_eq!(receipts(&r).as_object().unwrap().len(), 2);
    let key = serde_json::to_string(&["oc", "example"]).unwrap();
    let copy = receipts(&r)[&key]["native_id"].clone();
    let revision = snapshot(&r)["registry"]["revision"].clone();
    let removed = request(
        &r,
        "remove_plugin",
        json!({"id":"example","revision":revision}),
    )
    .unwrap();
    // Its receipts are gone, the other plugin's stay.
    let all = receipts(&r);
    assert_eq!(all.as_object().unwrap().len(), 1, "{all}");
    assert!(
        all.as_object()
            .unwrap()
            .values()
            .all(|receipt| receipt["plugin_id"] == "second"),
        "{all}"
    );
    // The snapshot the request answers already shows the copy as not managed.
    let entries = removed["inventory"][0]["plugins"].as_array().unwrap();
    let freed = entries.iter().find(|i| i["id"] == copy).unwrap();
    assert_eq!(freed["managed"], false, "{freed}");
    assert!(freed.get("registry_id").is_none(), "{freed}");
    assert!(
        entries
            .iter()
            .any(|i| i["registry_id"] == "second" && i["managed"] == true)
    );
    // It can be added to the list again.
    adopting(
        &r,
        listed("example", &a, "1.0.0", &["oc"]),
        json!({"target_id":"oc","native_id":copy}),
    )
    .unwrap();
    assert_eq!(receipts(&r).as_object().unwrap().len(), 2);
    assert_eq!(
        request(&r, "plan", json!({})).unwrap()["operations"],
        json!([])
    );
}

#[test]
fn one_adaptation_registers_an_adapter_for_every_harness_without_a_build() {
    let native =
        json!({"harness":"claude-code","path":"/source","version":"1.0.0","origin":"native"});
    let adapters: Vec<Value> = ["claude-code", "codex", "opencode", "pi", "hermes"]
        .iter()
        .map(|h| json!({"harness":h,"path":format!("/release/{h}")}))
        .collect();
    let built = |h: &str| {
        json!({"harness":h,"path":format!("/release/{h}"),"version":"1.2.0","origin":"muro",
               "source_revision":"rev-1","custom_instructions_digest":"digest-1"})
    };
    let merged = merged_distributions(
        &[native.clone()],
        &adapters,
        "codex",
        "1.2.0",
        &json!("rev-1"),
        "digest-1",
    );
    // The native Claude Code distribution is untouched; the asked harness and the three without a
    // build get theirs.
    assert_eq!(
        merged,
        vec![
            native,
            built("codex"),
            built("opencode"),
            built("pi"),
            built("hermes")
        ]
    );
}

#[test]
fn an_adaptation_replaces_the_asked_harness_and_earlier_adaptations_only() {
    let old = |harness: &str, origin: &str| {
        json!({"harness":harness,"path":format!("/old/{harness}"),"version":"0.9.0","origin":origin,
               "source_revision":"rev-0"})
    };
    let current = vec![
        old("claude-code", "native"),
        old("codex", "manual"),
        old("opencode", "muro"),
        old("pi", "manual"),
    ];
    let adapters: Vec<Value> = ["claude-code", "codex", "opencode", "pi", "hermes"]
        .iter()
        .map(|h| json!({"harness":h,"path":format!("/release/{h}")}))
        .collect();
    let built = |h: &str| {
        json!({"harness":h,"path":format!("/release/{h}"),"version":"1.2.0","origin":"muro",
               "source_revision":"rev-1","custom_instructions_digest":"digest-1"})
    };
    let merge = |asked: &str| {
        merged_distributions(
            &current,
            &adapters,
            asked,
            "1.2.0",
            &json!("rev-1"),
            "digest-1",
        )
    };
    // Replaced where they stand, added at the end.
    assert_eq!(
        merge("codex"),
        vec![
            current[0].clone(),
            built("codex"),
            built("opencode"),
            current[3].clone(),
            built("hermes")
        ]
    );
    // A distribution a person entered is replaced only when its harness is the one asked.
    let merged = merge("pi");
    assert_eq!(merged[1], current[1]);
    assert_eq!(merged[3], built("pi"));
    assert_eq!(
        merged_distributions(&current, &[], "codex", "1.2.0", &json!("rev-1"), "digest-1"),
        current
    );
}

/// `register_distributions`: the result of an adaptation lands on the plugin as it is when the job
/// finishes.
mod registered_adaptation {
    use super::*;

    /// The example plugin with the upstream revision `upstream`, as the registry holds it.
    fn plugin_at(r: &Path, a: &Path, upstream: &str) -> Value {
        let revision = snapshot(r)["registry"]["revision"].clone();
        let plugin = json!({"id":"example","name":"Example","source":a,"policy":"pinned",
            "pinned_version":"1.0.0","targets":["oc"],
            "distributions":[{"harness":"opencode","path":a,"version":"1.0.0"}],
            "upstream_revision":upstream});
        request(
            r,
            "save_plugin",
            json!({"revision":revision,"plugin":plugin}),
        )
        .unwrap();
        snapshot(r)["registry"]["plugins"][0].clone()
    }
    fn instructions_digest(r: &Path) -> Value {
        snapshot(r)["custom_instructions"][0]["digest"].clone()
    }
    /// What the job sends when it finishes: the plugin as it read it at the start, the digest of
    /// the custom instructions it took, and the adapters it built, asked for Codex.
    fn registration(started: &Value, digest: &Value, adapters: Value) -> Value {
        json!({"id":started["id"],"source":started["source"],
               "upstream_revision":started["upstream_revision"],
               "expected_custom_instructions_digest":digest,"asked":"codex","version":"1.2.0",
               "adapters":adapters})
    }

    #[test]
    fn an_adaptation_that_finishes_after_the_registry_changed_lands_on_the_current_record() {
        let (t, r, p, a) = fixture();
        target(&r, &p);
        let started = plugin_at(&r, &a, "rev-1");
        let digest = instructions_digest(&r);
        let claude = t.path().join("release").join("claude-code");
        let codex = t.path().join("release").join("codex");
        let adapters =
            json!([{"harness":"claude-code","path":claude},{"harness":"codex","path":codex}]);
        // While the job ran: a settings save raised the revision, and the person renamed the plugin.
        save_setting(&r, "auto_sync", json!(true));
        let mut renamed = snapshot(&r)["registry"]["plugins"][0].clone();
        renamed["name"] = json!("Renamed");
        let revision = snapshot(&r)["registry"]["revision"].clone();
        request(
            &r,
            "save_plugin",
            json!({"revision":revision,"plugin":renamed}),
        )
        .unwrap();
        let before = snapshot(&r)["registry"]["revision"].as_u64().unwrap();
        let registered = request(
            &r,
            "register_distributions",
            registration(&started, &digest, adapters),
        )
        .unwrap();
        let plugin = &registered["registry"]["plugins"][0];
        assert_eq!(plugin["name"], "Renamed");
        let built = |harness: &str, path: &Path| {
            json!({"harness":harness,"path":path,"version":"1.2.0","origin":"muro",
                   "source_revision":"rev-1","custom_instructions_digest":digest})
        };
        assert_eq!(
            plugin["distributions"],
            json!([
                {"harness":"opencode","path":a,"version":"1.0.0"},
                built("claude-code", &claude),
                built("codex", &codex)
            ])
        );
        assert_eq!(
            registered["registry"]["revision"].as_u64().unwrap(),
            before + 1
        );
        assert_eq!(snapshot(&r)["registry"], registered["registry"]);
    }

    #[test]
    fn an_adaptation_is_refused_when_the_source_or_the_revision_changed_and_saves_nothing() {
        let (t, r, p, a) = fixture();
        target(&r, &p);
        let started = plugin_at(&r, &a, "rev-1");
        let digest = instructions_digest(&r);
        let adapters = json!([{"harness":"codex","path":t.path().join("release").join("codex")}]);
        let refused = "The plugin's source changed during adaptation; adapt again";
        // An adapter whose folder is not absolute is refused as a plugin record is.
        let relative = json!([{"harness":"codex","path":"release/codex"}]);
        let state = snapshot(&r);
        let error = request(
            &r,
            "register_distributions",
            registration(&started, &digest, relative),
        )
        .unwrap_err();
        assert_eq!(error.to_string(), "Distribution path must be absolute");
        assert_eq!(snapshot(&r)["registry"], state["registry"]);
        // Another check resolved a newer revision.
        plugin_at(&r, &a, "rev-2");
        let state = snapshot(&r);
        let error = request(
            &r,
            "register_distributions",
            registration(&started, &digest, adapters.clone()),
        )
        .unwrap_err();
        assert_eq!(error.to_string(), refused);
        assert_eq!(snapshot(&r)["registry"], state["registry"]);
        // The source moved: that clears the distributions and the resolved revision.
        let mut moved = state["registry"]["plugins"][0].clone();
        moved["source"] = json!(a.with_extension("other"));
        moved["distributions"] = json!([]);
        moved.as_object_mut().unwrap().remove("upstream_revision");
        request(
            &r,
            "save_plugin",
            json!({"revision":state["registry"]["revision"],"plugin":moved}),
        )
        .unwrap();
        let state = snapshot(&r);
        let error = request(
            &r,
            "register_distributions",
            registration(&started, &digest, adapters),
        )
        .unwrap_err();
        assert_eq!(error.to_string(), refused);
        assert_eq!(snapshot(&r)["registry"], state["registry"]);
    }

    #[test]
    fn an_adaptation_is_refused_when_the_custom_instructions_changed_or_the_plugin_is_gone() {
        let (t, r, p, a) = fixture();
        target(&r, &p);
        let started = plugin_at(&r, &a, "rev-1");
        let info = request(
            &r,
            "custom_instructions",
            json!({"id":"example","create":true}),
        )
        .unwrap();
        let taken = info["digest"].clone();
        fs::write(
            Path::new(info["path"].as_str().unwrap()).join("recap.md"),
            "New instructions",
        )
        .unwrap();
        let adapters = json!([{"harness":"codex","path":t.path().join("release").join("codex")}]);
        let state = snapshot(&r);
        let error = request(
            &r,
            "register_distributions",
            registration(&started, &taken, adapters.clone()),
        )
        .unwrap_err();
        assert!(
            error.to_string().contains("changed during adaptation"),
            "{error:#}"
        );
        assert_eq!(snapshot(&r)["registry"], state["registry"]);
        request(
            &r,
            "remove_plugin",
            json!({"id":"example","revision":state["registry"]["revision"]}),
        )
        .unwrap();
        let error = request(
            &r,
            "register_distributions",
            registration(&started, &taken, adapters),
        )
        .unwrap_err();
        assert_eq!(error.to_string(), "Plugin not found");
    }
}

fn hermes_pair_fixture(root: &Path, profile: &Path, adapters: &Path) -> Value {
    let main = adapters.join("hermes");
    let server = adapters.join("hermes-mcp");
    fs::create_dir(&main).unwrap();
    fs::create_dir(&server).unwrap();
    fs::write(main.join("plugin.yaml"), r#"{"name":"demo","version":"1.0"}"#).unwrap();
    fs::write(server.join("plugin.json"), r#"{"name":"demo-mcp","version":"1.0"}"#).unwrap();
    fs::write(server.join("mcp.json"), "{}").unwrap();
    request(root, "save_target", json!({"revision":0,"target":{"id":"h","harness":"hermes","name":"Hermes","root":profile,
        "executable":env!("CARGO_BIN_EXE_fake-hermes"),"exclusive":false,"enabled":true}})).unwrap();
    json!({"id":"demo","name":"Demo","source":adapters,"policy":"head","pinned_version":"","targets":["h"],
           "distributions":[{"harness":"hermes","path":main,"version":"1.0","project_digest":"snapshot",
               "project_artifact_digest":muro_registry::artifact_digest(&main).unwrap(),
               "project_companion_digest":muro_registry::artifact_digest(&server).unwrap()}]})
}

fn save_hermes(root: &Path, plugin: &Value) {
    let revision = request(root, "registry", json!({})).unwrap()["revision"].clone();
    request(root, "save_plugin", json!({"revision":revision, "plugin":plugin})).unwrap();
}

#[test]
fn all_plugins_contesting_either_member_of_a_hermes_pair_are_blocked_in_every_order() {
    for pair_position in 0..3 {
        let (_temp, root, profile, adapters) = fixture();
        let pair = hermes_pair_fixture(&root, &profile, &adapters);
        let mut plugins = vec![];
        for (id, name) in [("solo-main", "demo"), ("solo-server", "demo-mcp"), ("unrelated", "other")] {
            let path = adapters.join(id);
            fs::create_dir(&path).unwrap();
            fs::write(path.join("plugin.yaml"), json!({"name":name,"version":"1.0"}).to_string()).unwrap();
            let mut single = pair.clone();
            single["id"] = json!(id);
            single["distributions"] = json!([{"harness":"hermes","path":path,"version":"1.0"}]);
            plugins.push(single);
        }
        plugins.insert(pair_position, pair);
        for plugin in &plugins { save_hermes(&root, plugin); }
        let plan = request(&root, "plan", json!({})).unwrap();
        assert_eq!(plan["blockers"].as_array().unwrap().len(), 2, "{plan}");
        assert_eq!(plan["operations"].as_array().unwrap().len(), 1, "{plan}");
        assert_eq!(plan["operations"][0]["plugin_id"], "unrelated");
        for pid in ["demo", "solo-main", "solo-server", "unrelated"] {
            let scoped = request(&root, "plan", json!({"target_id":"h","plugin_id":pid})).unwrap();
            assert_eq!(scoped["operations"].as_array().unwrap().len(), usize::from(pid == "unrelated"), "{scoped}");
            assert_eq!(scoped["blockers"].as_array().unwrap().is_empty(), pid == "unrelated", "{scoped}");
        }
    }
}

#[test]
fn hermes_project_sync_tracks_both_packages_and_recovers_after_a_partial_install() {
    let (_t, root, profile, adapters) = fixture();
    let server = adapters.join("hermes-mcp");
    let mut plugin = hermes_pair_fixture(&root, &profile, &adapters);
    save_hermes(&root, &plugin);

    // An independently installed package with the server's name is never overwritten.
    let state = profile.join("installed.json");
    fs::write(&state, r#"[{"name":"demo-mcp","version":"1.5","status":"enabled"}]"#).unwrap();
    let blocked = request(&root, "plan", json!({})).unwrap();
    assert_eq!(blocked["operations"], json!([]), "{blocked}");
    assert!(blocked["blockers"].to_string().contains("demo-mcp"));
    fs::write(&state, "[]").unwrap();

    let initial = request(&root, "plan", json!({})).unwrap();
    assert_eq!(initial["operations"].as_array().unwrap().len(), 2, "{initial}");
    fs::write(profile.join("refuse-server"), "").unwrap();
    let scoped = request(&root, "plan", json!({"target_id":"h","plugin_id":"demo"})).unwrap();
    assert_eq!(snapshot(&root)["sync"]["pending"], 2);
    let result = request(&root, "apply", json!({"plan_id":scoped["id"]})).unwrap();
    assert_eq!(result["status"], "partial");
    assert_eq!(result["applied"], 1);
    let failed = snapshot(&root);
    assert!(failed["sync"]["revision"].is_null());
    assert!(failed["sync"]["pending"].is_null());
    fs::remove_file(profile.join("refuse-server")).unwrap();
    let retry = request(&root, "plan", json!({})).unwrap();
    assert_eq!(retry["operations"].as_array().unwrap().len(), 1, "{retry}");
    assert_eq!(retry["operations"][0]["name"], "demo-mcp");
    request(&root, "apply", json!({"plan_id":retry["id"]})).unwrap();
    assert_eq!(request(&root, "plan", json!({})).unwrap()["operations"], json!([]));

    let repair = request(&root, "plan", json!({"reinstall":"demo"})).unwrap();
    assert_eq!(repair["operations"].as_array().unwrap().len(), 2, "{repair}");
    request(&root, "apply", json!({"plan_id":repair["id"]})).unwrap();
    fs::write(server.join("mcp.json"), r#"{"changed":true}"#).unwrap();
    let detached = request(&root, "plan", json!({})).unwrap();
    assert!(detached["blockers"].to_string().contains("differs from its verified archive"));
    plugin["distributions"][0]["project_companion_digest"] = json!(muro_registry::artifact_digest(&server).unwrap());
    save_hermes(&root, &plugin);
    let updated = request(&root, "plan", json!({})).unwrap();
    assert_eq!(updated["operations"].as_array().unwrap().len(), 1, "{updated}");
    assert_eq!(updated["operations"][0]["kind"], "update");
    request(&root, "apply", json!({"plan_id":updated["id"]})).unwrap();

    // The new release drops just the companion. Even on a non-exclusive target it
    // is retired, with the normal removal confirmation, while the primary stays.
    fs::remove_dir_all(&server).unwrap();
    plugin["distributions"][0]["project_companion_digest"] = Value::Null;
    save_hermes(&root, &plugin);
    let removed = request(&root, "plan", json!({})).unwrap();
    assert_eq!(removed["operations"].as_array().unwrap().len(), 1, "{removed}");
    assert_eq!(removed["operations"][0]["native_id"], "demo-mcp");
    assert!(request(&root, "apply", json!({"plan_id":removed["id"]})).is_err());
    request(&root, "apply", confirmed(&removed)).unwrap();
    assert_eq!(request(&root, "plan", json!({})).unwrap()["operations"], json!([]));
    let installed: Vec<Value> = serde_json::from_slice(&fs::read(state).unwrap()).unwrap();
    assert_eq!(installed.len(), 1);
    assert_eq!(installed[0]["name"], "demo");
}

#[test]
#[ignore = "runs an installed native Hermes in an isolated temporary home"]
fn hermes_native_round_trip() {
    let exe = std::env::var("MURO_HERMES_TEST_EXE").expect("MURO_HERMES_TEST_EXE");
    let (_t, r, p, a) = fixture();
    fs::write(a.join("plugin.yaml"),"name: muro-registry-test\nversion: 1.0.0\ndescription: Isolated registry verification\nauthor: Muro\n").unwrap();
    fs::write(a.join("__init__.py"), "def register(ctx):\n    pass\n").unwrap();
    request(&r,"save_target",json!({"revision":0,"target":{"id":"hermes","harness":"hermes","name":"Isolated Hermes","root":p,"executable":exe,"exclusive":true,"enabled":true}})).unwrap();
    let s = snapshot(&r);
    request(&r,"save_plugin",json!({"revision":s["registry"]["revision"],"plugin":{"id":"hermes-test","name":"Hermes test","source":a,"policy":"pinned","pinned_version":"1.0.0","targets":["hermes"],"distributions":[{"harness":"hermes","path":a,"version":"1.0.0"}]}})).unwrap();
    let plan = request(&r, "plan", json!({})).unwrap();
    assert_eq!(plan["blockers"], json!([]), "{plan}");
    request(&r, "apply", json!({"plan_id":plan["id"]})).unwrap();
    assert_eq!(
        request(&r, "plan", json!({})).unwrap()["operations"],
        json!([])
    );
    let s = snapshot(&r);
    request(
        &r,
        "remove_plugin",
        json!({"id":"hermes-test","revision":s["registry"]["revision"]}),
    )
    .unwrap();
    let plan = request(&r, "plan", json!({})).unwrap();
    request(&r, "apply", confirmed(&plan)).unwrap();
    assert!(!p.join("plugins/muro-registry-test").exists());
}

fn marketplace_round_trip(h: &str, exe: &str) {
    let (_t, r, p, a) = fixture();
    let manifest = if h == "codex" {
        ".codex-plugin"
    } else {
        ".claude-plugin"
    };
    fs::create_dir_all(a.join(manifest)).unwrap();
    fs::write(a.join(manifest).join("plugin.json"),r#"{"name":"muro-registry-test","version":"1.0.0","description":"Isolated registry verification"}"#).unwrap();
    request(&r,"save_target",json!({"revision":0,"target":{"id":"host","harness":h,"name":"Isolated host","root":p,"executable":exe,"exclusive":true,"enabled":true}})).unwrap();
    let s = snapshot(&r);
    request(&r,"save_plugin",json!({"revision":s["registry"]["revision"],"plugin":{"id":"native-test","name":"Native test","source":a,"policy":"pinned","pinned_version":"1.0.0","targets":["host"],"distributions":[{"harness":h,"path":a,"version":"1.0.0"}]}})).unwrap();
    let plan = request(&r, "plan", json!({})).unwrap();
    assert_eq!(plan["blockers"], json!([]), "{plan}");
    request(&r, "apply", json!({"plan_id":plan["id"]})).unwrap();
    assert_eq!(
        request(&r, "plan", json!({})).unwrap()["operations"],
        json!([])
    );
    let reinstall = request(&r, "plan", json!({"reinstall":"native-test"})).unwrap();
    request(&r, "apply", json!({"plan_id":reinstall["id"]})).unwrap();
    let s = snapshot(&r);
    request(
        &r,
        "remove_plugin",
        json!({"id":"native-test","revision":s["registry"]["revision"]}),
    )
    .unwrap();
    let plan = request(&r, "plan", json!({})).unwrap();
    request(&r, "apply", confirmed(&plan)).unwrap();
}
#[test]
#[ignore = "requires installed native Claude, uses isolated home"]
fn claude_native_round_trip() {
    marketplace_round_trip(
        "claude-code",
        &std::env::var("MURO_CLAUDE_TEST_EXE").unwrap(),
    );
}
#[test]
#[ignore = "requires installed native Codex, uses isolated home"]
fn codex_native_round_trip() {
    marketplace_round_trip("codex", &std::env::var("MURO_CODEX_TEST_EXE").unwrap());
}

#[test]
fn exclusive_codex_sync_leaves_catalog_defaults_installed() {
    let (_temp, root, profile, _) = fixture();
    request(&root, "save_target", json!({"revision":0,"target":{
        "id":"codex","harness":"codex","name":"Codex","root":profile,
        "executable":env!("CARGO_BIN_EXE_fake-codex"),"exclusive":true,"enabled":true
    }})).unwrap();
    fs::write(profile.join("catalog-installed.json"), json!([
        {"pluginId":"default@catalog","name":"default","marketplaceName":"catalog","installPolicy":"INSTALLED_BY_DEFAULT"},
        {"pluginId":"optional@catalog","name":"optional","marketplaceName":"catalog","installPolicy":"AVAILABLE"}
    ]).to_string()).unwrap();

    let plan = request(&root, "plan", json!({})).unwrap();
    assert_eq!(kinds_of(&plan), ["remove"], "{plan}");
    assert_eq!(plan["operations"][0]["native_id"], "optional@catalog");
    let state = snapshot(&root);
    let plugins = state["inventory"][0]["plugins"].as_array().unwrap();
    assert!(plugins.iter().any(|entry| entry["id"] == "default@catalog"
        && entry["removal_protected"] == true), "{state}");
}

#[test]
fn an_update_that_leaves_the_old_same_version_files_keeps_the_old_receipt() {
    let (_temp, root, profile, artifact) = fixture();
    let manifest = artifact.join(".codex-plugin");
    fs::create_dir(&manifest).unwrap();
    fs::write(manifest.join("plugin.json"), r#"{"name":"demo","version":"1.0.0"}"#).unwrap();
    request(&root, "save_target", json!({"revision":0,"target":{
        "id":"codex","harness":"codex","name":"Codex","root":profile,
        "executable":env!("CARGO_BIN_EXE_fake-codex"),"exclusive":false,"enabled":true
    }})).unwrap();
    request(&root, "save_plugin", json!({"revision":revision_of(&root),"plugin":{
        "id":"demo","name":"Demo","source":artifact,"policy":"pinned","pinned_version":"1.0.0",
        "targets":["codex"],"distributions":[{"harness":"codex","path":artifact,"version":"1.0.0"}]
    }})).unwrap();
    apply_planned(&root, &["install"]);
    let receipts = fs::read(root.join("receipts.json")).unwrap();
    fs::write(artifact.join("index.js"), "updated contents").unwrap();
    fs::write(profile.join("pretend-install"), "").unwrap();
    let plan = request(&root, "plan", json!({})).unwrap();
    assert_eq!(kinds_of(&plan), ["update"]);
    let error = request(&root, "apply", json!({"plan_id":plan["id"]})).unwrap_err();
    assert!(error.to_string().contains("Installed plugin files could not be verified"), "{error}");
    assert_eq!(fs::read(root.join("receipts.json")).unwrap(), receipts);
    assert_eq!(kinds_of(&request(&root, "plan", json!({})).unwrap()), ["update"]);
}

#[test]
fn stable_check_reads_versions_and_verifies_only_the_release_that_needs_installing() {
    use std::cell::Cell;
    use muro_registry::{
        projects::{ProjectVersion, VerifiedBuild, file_digest},
        service::request_with_project_versions,
    };

    let (temp, root, profile, releases) = fixture();
    target(&root, &profile);
    let archive = temp.path().join("example.mp");
    fs::write(&archive, "1.0.0 first build").unwrap();
    request(&root, "save_plugin", json!({
        "revision":revision_of(&root),
        "plugin":{"id":"example","name":"Example","source":archive,"policy":"stable",
                  "pinned_version":"","targets":["oc"],"distributions":[]}
    })).unwrap();
    let verified = Cell::new(0);
    let probes = Cell::new(0);
    let version = |file: &Path| -> anyhow::Result<String> {
        Ok(fs::read_to_string(file)?.split_once(' ').unwrap().0.to_owned())
    };
    let verify = |_: &Value, file: &Path| -> anyhow::Result<VerifiedBuild> {
        verified.set(verified.get() + 1);
        let version = version(file)?;
        let release = releases.join(&version).join("example");
        let adapter = release.join("adapters/opencode");
        fs::create_dir_all(&adapter)?;
        fs::write(adapter.join("INSTALL.md"), "Install example")?;
        fs::write(adapter.join("package.json"), json!({"name":"example","version":&version}).to_string())?;
        Ok(VerifiedBuild { release, digest: file_digest(file)?, version })
    };
    let probe = |_: &Value, file: &Path| -> anyhow::Result<ProjectVersion> {
        probes.set(probes.get() + 1);
        Ok(ProjectVersion { slug:"example".into(), version:version(file)? })
    };
    let check = || request_with_project_versions(
        &root, "check", json!({}), Some(&verify), Some(&probe), None,
    ).unwrap();

    let first = check();
    assert_eq!(verified.get(), 1);
    assert_eq!(kinds_of(&first["plan"]), ["install"]);
    request(&root, "apply", json!({"plan_id":first["plan"]["id"]})).unwrap();

    fs::write(&archive, "1.0.0 different bytes at the same declared version").unwrap();
    fs::write(releases.join("1.0.0/example/adapters/opencode/INSTALL.md"), "changed cache").unwrap();
    let current = check();
    assert_eq!(probes.get(), 1);
    assert_eq!(verified.get(), 1);
    assert_eq!(current["plan"]["blockers"], json!([]));
    assert_eq!(current["plan"]["operations"], json!([]));

    fs::write(&archive, "1.1.0 released update").unwrap();
    let update = check();
    assert_eq!(probes.get(), 2);
    assert_eq!(verified.get(), 2);
    assert_eq!(kinds_of(&update["plan"]), ["update"]);
    assert_eq!(update["plan"]["operations"][0]["to_version"], "1.1.0");
    request(&root, "apply", json!({"plan_id":update["plan"]["id"]})).unwrap();

    fs::write(profile.join("opencode.json"), r#"{"plugins":[]}"#).unwrap();
    let restore = check();
    assert_eq!(verified.get(), 2);
    assert_eq!(kinds_of(&restore["plan"]), ["install"]);
    assert_eq!(restore["plan"]["operations"][0]["to_version"], "1.1.0");
}

#[test]
fn a_codex_adapter_inside_a_project_file_installs_through_sync() {
    use std::process::Command;
    use muro_registry::{projects::VerifiedBuild, service::request_with_projects};
    let (temp, data, profile, _) = fixture();
    let repo = Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap().parent().unwrap();
    let python = if cfg!(windows) { "python" } else { "python3" };
    let packed = Command::new(python)
        .arg(repo.join("crates/muro-desktop-runtime/tests/common/make_project.py"))
        .arg(repo).arg(temp.path()).arg("codex-check").output().unwrap();
    assert!(packed.status.success(), "{}", String::from_utf8_lossy(&packed.stderr));
    let archive = temp.path().join("codex-check.mp");
    let cache = data.join("project-cache");
    let target = request(&data, "save_target", json!({"revision":0, "target":{
        "id":"cx","harness":"codex","name":"Codex","root":profile,
        "executable":env!("CARGO_BIN_EXE_fake-codex"),"exclusive":false,"enabled":true
    }})).unwrap();
    request(&data, "save_plugin", json!({"revision":target["registry"]["revision"], "plugin":{
        "id":"from-mp","name":"From archive","source":archive,"policy":"head","pinned_version":"",
        "targets":["cx"],"distributions":[]
    }})).unwrap();
    let checked = request_with_projects(&data, "check", json!({}), &|_, file| {
        let result = Command::new(python).arg(repo.join("muro_build.py")).args(["project","verify"])
            .arg(file).arg("--cache").arg(&cache).arg("--build-info").output()?;
        anyhow::ensure!(result.status.success(), "{}", String::from_utf8_lossy(&result.stderr));
        let info: Value = serde_json::from_slice(&result.stdout)?;
        let digest = info["digest"].as_str().unwrap();
        Ok(VerifiedBuild {
            release:cache.join(digest).join("release").join(info["slug"].as_str().unwrap()),
            digest:digest.to_owned(), version:info["version"].as_str().unwrap().to_owned()
        })
    }).unwrap();
    assert_eq!(checked["errors"], json!([]));
    let plan = &checked["plan"];
    assert_eq!(plan["blockers"], json!([]), "{plan}");
    assert_eq!(plan["operations"][0]["target_id"], "cx");
    assert_eq!(plan["operations"][0]["kind"], "install");
    request(&data, "apply", json!({"plan_id":plan["id"]})).unwrap();
    let installed = profile.join("plugins/cache/muro-from-mp/tester/0.1.0");
    assert!(installed.join(".codex-plugin/plugin.json").is_file());
    assert!(fs::read_to_string(installed.join("INSTALL.md")).unwrap().contains("codex-check"));
    assert_eq!(request(&data, "plan", json!({})).unwrap()["operations"], json!([]));
    let source = checked["snapshot"]["registry"]["plugins"][0]["distributions"].as_array().unwrap()
        .iter().find(|distribution| distribution["harness"] == "codex").unwrap()["path"]
        .as_str().unwrap();
    fs::write(Path::new(source).join("INSTALL.md"), "cache changed after verification").unwrap();
    let changed = request(&data, "plan", json!({})).unwrap();
    assert!(changed["blockers"].to_string().contains("differs from its verified archive"), "{changed}");
    fs::remove_file(archive).unwrap();
    fs::write(installed.join("INSTALL.md"), "installed copy damaged").unwrap();
    let repair = request(&data, "plan", json!({"reinstall":"from-mp","plugin_id":"from-mp"})).unwrap();
    assert_eq!(repair["blockers"], json!([]), "{repair}");
    request(&data, "apply", json!({"plan_id":repair["id"]})).unwrap();
    assert!(fs::read_to_string(installed.join("INSTALL.md")).unwrap().contains("codex-check"));
}

#[test]
fn a_locked_codex_cache_does_not_skip_other_reviewed_removals() {
    let exe = env!("CARGO_BIN_EXE_fake-codex");
    let (temp, root, profile, _) = fixture();
    request(&root, "save_target", json!({"revision":0,"target":{
        "id":"codex","harness":"codex","name":"Codex","root":profile,"executable":exe,"exclusive":true,"enabled":true
    }})).unwrap();
    for name in ["locked", "ready"] {
        let artifact = temp.path().join(name);
        let manifest = artifact.join(".codex-plugin");
        fs::create_dir_all(&manifest).unwrap();
        fs::write(manifest.join("plugin.json"), json!({"name":name,"version":"1.0.0"}).to_string()).unwrap();
        request(&root, "save_plugin", json!({"revision":revision_of(&root),"plugin":{
            "id":name,"name":name,"source":artifact,"policy":"pinned","pinned_version":"1.0.0",
            "targets":["codex"],"distributions":[{"harness":"codex","path":artifact,"version":"1.0.0"}]
        }})).unwrap();
    }
    let install = request(&root, "plan", json!({})).unwrap();
    assert_eq!(request(&root, "apply", confirmed(&install)).unwrap()["applied"], 2);
    for name in ["locked", "ready"] {
        request(&root, "remove_plugin", json!({"revision":revision_of(&root),"id":name})).unwrap();
    }
    let plan = request(&root, "plan", json!({})).unwrap();
    let ops = plan["operations"].as_array().unwrap();
    let names: Vec<_> = ops.iter().map(|op| op["name"].as_str().unwrap()).collect();
    assert_eq!(names, ["locked", "ready"], "{plan}");
    assert_eq!(kinds_of(&plan), ["remove", "remove"], "{plan}");
    let refusal = profile.join("refuse-remove");
    fs::create_dir(&refusal).unwrap();
    fs::write(refusal.join("locked@muro-locked"), "failed to remove existing plugin cache entry (os error 32)").unwrap();

    let result = request(&root, "apply", confirmed(&plan)).unwrap();
    assert_eq!((result["status"].as_str(), result["applied"].as_u64()), (Some("partial"), Some(1)), "{result}");
    assert_eq!(result["failures"].as_array().unwrap().len(), 1, "{result}");
    assert!(result["failures"][0].as_str().unwrap().contains("locked: Harness command failed"));
    let plugins = result["inventory"][0]["plugins"].as_array().unwrap();
    assert_eq!(plugins.len(), 1, "{plugins:?}");
    assert_eq!(plugins[0]["id"], "locked@muro-locked");
    assert!(profile.join("plugins/cache/muro-locked/locked").is_dir());
    assert!(!profile.join("plugins/cache/muro-ready/ready").exists());
}

// Owner, 2026-11-25, "Muro deve funzionare": on the owner's computer one configured marketplace whose
// folder was gone made `codex plugin list --json` answer nothing (codex-cli 0.169.0), Sync said that
// Codex could not be read, and nothing could be installed there. Codex itself went on starting, adding
// and removing. The executable is the stand-in of tests/bin/fake_codex.rs, which refuses as that
// version does.
#[test]
fn codex_is_read_and_written_beside_a_marketplace_whose_folder_is_gone() {
    let exe = env!("CARGO_BIN_EXE_fake-codex");
    let (t, r, p, a) = fixture();
    fs::create_dir_all(a.join(".codex-plugin")).unwrap();
    fs::write(a.join(".codex-plugin").join("plugin.json"),r#"{"name":"muro-registry-test","version":"1.0.0","description":"Isolated registry verification"}"#).unwrap();
    // The person's Codex: a plugin of their own, from a marketplace whose folder is gone.
    let gone = t.path().join("gone-market");
    fs::create_dir_all(p.join("plugins/cache/lost/keep/0.4.1")).unwrap();
    let theirs = format!("[marketplaces.lost]\nsource_type = \"local\"\nsource = '{}'\n\n[plugins.\"keep@lost\"]\nenabled = true\n", gone.display());
    fs::write(p.join("config.toml"), &theirs).unwrap();
    let refused = std::process::Command::new(exe).args(["plugin", "list", "--json"]).env("CODEX_HOME", &p).output().unwrap();
    assert!(!refused.status.success(), "the stand-in lists nothing beside a marketplace it cannot load");
    assert!(String::from_utf8_lossy(&refused.stderr).contains("failed to load configured marketplace snapshot(s)"));

    request(&r,"save_target",json!({"revision":0,"target":{"id":"host","harness":"codex","name":"Codex","root":p,"executable":exe,"exclusive":false,"enabled":true}})).unwrap();
    let s = snapshot(&r);
    request(&r,"save_plugin",json!({"revision":s["registry"]["revision"],"plugin":{"id":"native-test","name":"Native test","source":a,"policy":"pinned","pinned_version":"1.0.0","targets":["host"],"distributions":[{"harness":"codex","path":a,"version":"1.0.0"}]}})).unwrap();
    let warning = json!([format!("The marketplace lost points to a folder that is gone: {}", gone.display())]);
    let ids = |s: &Value| -> Vec<String> {
        s["inventory"][0]["plugins"].as_array().unwrap().iter().map(|i| i["id"].as_str().unwrap().to_owned()).collect()
    };

    let unavailable = t.path().join("unavailable-distribution");
    fs::rename(&a, &unavailable).unwrap();
    let blocked = request(&r, "plan", json!({})).unwrap();
    assert_eq!(blocked["blockers"].as_array().unwrap().len(), 1, "{blocked}");
    assert_eq!(removal_count(&blocked), 0, "{blocked}");
    let partial = request(&r, "apply", json!({"plan_id":blocked["id"],"allow_blocked":true})).unwrap();
    assert_eq!(ids(&partial), ["keep@lost"]);
    fs::rename(&unavailable, &a).unwrap();

    // Read: what is installed is listed, the marketplace is named, and nothing blocks the plan. The
    // list is the truth: the marketplace holds no plugin of the list, so the plan takes it out of Codex
    // with the plugin configured from it, though this harness keeps what is outside the list.
    let plan = request(&r, "plan", json!({})).unwrap();
    assert_eq!(plan["blockers"], json!([]), "{plan}");
    let kinds = |plan: &Value| -> Vec<String> {
        plan["operations"].as_array().unwrap().iter().map(|o| o["kind"].as_str().unwrap().to_owned()).collect()
    };
    assert_eq!(kinds(&plan), ["install", "remove-marketplace"], "{plan}");
    let removal = &plan["operations"][1];
    assert_eq!((&removal["name"], &removal["plugins"], &removal["reason"]), (&json!("lost"), &json!(["keep@lost"]), &warning[0]), "{plan}");
    let s = snapshot(&r);
    assert_eq!((&s["inventory"][0]["complete"], &s["inventory"][0]["error"]), (&json!(true), &Value::Null), "{s}");
    assert_eq!(s["inventory"][0]["warnings"], warning, "the warning stays until the plan is applied");
    assert_eq!(ids(&s), ["keep@lost"]);
    assert_eq!(s["inventory"][0]["plugins"][0]["version"], "0.4.1");

    // It takes keep@lost away with it: a removal, applied only on the person's confirmation.
    let refused = request(&r, "apply", json!({"plan_id":plan["id"]})).unwrap_err().to_string();
    assert!(refused.contains("This plan uninstalls 1 plugin; review it and confirm the removals"), "{refused}");
    assert_eq!(ids(&snapshot(&r)), ["keep@lost"], "nothing changed");

    // The install can succeed while a locked member keeps its broken marketplace in place.
    let sharing_violation = "failed to remove existing plugin cache entry: Impossibile accedere al file. (os error 32)";
    fs::write(p.join("refuse-remove"), sharing_violation).unwrap();
    let partial = request(&r, "apply", json!({"plan_id":plan["id"],"confirm_removals":1})).unwrap();
    assert_eq!(partial["status"], "partial");
    assert_eq!(partial["applied"], 1);
    let recovery = "Plugin files are in use on Codex. Close the apps using them, then review and retry. See Activity for details.";
    assert_eq!(partial["failure_summary"], recovery);
    assert!(partial["failures"].to_string().contains(sharing_violation));
    assert_eq!(partial["inventory"][0]["warnings"], warning);
    assert!(p.join("plugins/cache/lost/keep").exists());

    let retry = request(&r, "plan", json!({})).unwrap();
    let failed = request(&r, "apply", json!({"plan_id":retry["id"],"confirm_removals":1})).unwrap_err();
    let summary = &failed.downcast_ref::<muro_registry::service::ApplyFailure>().unwrap().summary;
    assert_eq!(summary, &format!("0 changes applied. 1 left out. {recovery}"));
    assert!(failed.to_string().contains(sharing_violation));
    assert!(snapshot(&r)["activity"].to_string().contains(sharing_violation));

    fs::remove_file(p.join("refuse-remove")).unwrap();
    let retry = request(&r, "plan", json!({})).unwrap();
    assert_eq!(kinds(&retry), ["remove-marketplace"], "{retry}");
    request(&r, "apply", json!({"plan_id":retry["id"],"confirm_removals":1})).unwrap();
    let s = snapshot(&r);
    assert_eq!(ids(&s), ["muro-registry-test@muro-native-test"], "{s}");
    let ours = &s["inventory"][0]["plugins"][0];
    assert_eq!((&ours["registry_id"], &ours["version"], &ours["managed"]), (&json!("native-test"), &json!("1.0.0"), &json!(true)));
    assert_eq!(s["inventory"][0]["warnings"], json!([]), "{s}");
    let listed = std::process::Command::new(exe).args(["plugin", "list", "--json"]).env("CODEX_HOME", &p).output().unwrap();
    assert!(listed.status.success(), "Codex lists its plugins again");
    let config = fs::read_to_string(p.join("config.toml")).unwrap();
    assert!(!config.contains("marketplaces.lost"), "{config}");
    assert!(!p.join("plugins/cache/lost/keep").exists());
    assert_eq!(kinds(&request(&r, "plan", json!({})).unwrap()), Vec::<String>::new());

    // Broken and in the list: the folder of the marketplace Muro installs this plugin from is gone.
    // Muro installs the plugin again from its own source, which writes the marketplace anew.
    let market = config.lines().find_map(|line| line.strip_prefix("source = ")).map(|path| path.trim_matches(['"', '\''])).unwrap().to_owned();
    assert!(Path::new(&market).is_dir(), "{config}");
    fs::remove_dir_all(&market).unwrap();
    let plan = request(&r, "plan", json!({})).unwrap();
    assert_eq!((kinds(&plan), &plan["blockers"]), (vec!["reinstall".to_owned()], &json!([])), "{plan}");
    assert_eq!(plan["operations"][0]["reason"], "Its marketplace cannot be loaded");
    let s = snapshot(&r);
    assert_eq!(s["inventory"][0]["warnings"].as_array().unwrap().len(), 1, "{s}");
    assert!(s["inventory"][0]["warnings"][0].as_str().unwrap().starts_with("The marketplace muro-native-test points to a folder that is gone: "), "{s}");
    request(&r, "apply", json!({"plan_id":plan["id"]})).unwrap();
    let s = snapshot(&r);
    assert_eq!((ids(&s), &s["inventory"][0]["warnings"]), (vec!["muro-registry-test@muro-native-test".to_owned()], &json!([])), "{s}");
    assert!(Path::new(&market).is_dir());
    assert_eq!(kinds(&request(&r, "plan", json!({})).unwrap()), Vec::<String>::new());

    // Removed: with the plugin off the list and the harness kept to the list alone, the plan uninstalls
    // the copy, and says how many removals it holds before it does.
    request(&r,"remove_plugin",json!({"id":"native-test","revision":s["registry"]["revision"]})).unwrap();
    let s = snapshot(&r);
    request(&r,"save_target",json!({"revision":s["registry"]["revision"],"target":{"id":"host","harness":"codex","name":"Codex","root":p,"executable":exe,"exclusive":true,"enabled":true}})).unwrap();
    let plan = request(&r, "plan", json!({})).unwrap();
    assert_eq!((&plan["blockers"], removal_count(&plan)), (&json!([]), 1), "{plan}");
    request(&r, "apply", confirmed(&plan)).unwrap();
    let s = snapshot(&r);
    assert_eq!(ids(&s), Vec::<String>::new(), "{s}");
}

#[test]
fn codex_scan_disables_remote_plugin_catalog_and_falls_back_when_unsupported() {
    let exe = env!("CARGO_BIN_EXE_fake-codex");
    let (temp, root, profile, _) = fixture();
    request(&root, "save_target", json!({"revision":0,"target":{
        "id":"codex","harness":"codex","name":"Codex","root":profile,
        "executable":exe,"exclusive":false,"enabled":true
    }})).unwrap();

    // Default scan disables remote_plugin so remote catalog calls are never triggered.
    fs::write(profile.join("block-remote-list"), "").unwrap();
    let plan = request(&root, "plan", json!({})).unwrap();
    assert_eq!(plan["blockers"], json!([]), "{plan}");
    assert_eq!(snapshot(&root)["inventory"][0]["complete"], json!(true));

    // A broken local marketplace must NOT fall back to the hanging unflagged list command.
    let gone = temp.path().join("gone-market");
    fs::write(
        profile.join("config.toml"),
        format!("[marketplaces.lost]\nsource_type = \"local\"\nsource = '{}'\n", gone.display()),
    ).unwrap();
    let broken = request(&root, "plan", json!({})).unwrap();
    assert_eq!(broken["blockers"], json!([]), "{broken}");
    assert_eq!(kinds_of(&broken), ["remove-marketplace"], "{broken}");
    fs::remove_file(profile.join("config.toml")).unwrap();
    fs::remove_file(profile.join("block-remote-list")).unwrap();

    // Older/newer CLIs rejecting --disable remote_plugin (including ANSI colors) fall back cleanly.
    for marker in ["no-remote-plugin-flag", "invalid-remote-flag", "ansi-disable-flag"] {
        fs::write(profile.join(marker), "").unwrap();
        let fallback = request(&root, "plan", json!({})).unwrap();
        assert_eq!(fallback["blockers"], json!([]), "{marker}: {fallback}");
        assert_eq!(snapshot(&root)["inventory"][0]["complete"], json!(true), "{marker}");
        fs::remove_file(profile.join(marker)).unwrap();
    }
}

#[test]
fn unrelated_codex_refusal_does_not_trigger_broken_marketplace_removal() {
    let exe = env!("CARGO_BIN_EXE_fake-codex");
    let (temp, root, profile, _) = fixture();
    let gone = temp.path().join("temporarily-unmounted");
    fs::write(
        profile.join("config.toml"),
        format!(
            "[marketplaces.lost]\nsource_type = \"local\"\nsource = '{}'\n[marketplaces.auth]\nsource_type = \"git\"\nsource = \"https://example.invalid/auth.git\"\n",
            gone.display()
        ),
    ).unwrap();
    // Unrelated CLI error that happens to mention `auth` in backticks while `lost` is missing.
    fs::write(profile.join("fail-list"), "Error: `auth` token expired; please log in again\n").unwrap();
    request(&root, "save_target", json!({"revision":0,"target":{
        "id":"codex","harness":"codex","name":"Codex","root":profile,
        "executable":exe,"exclusive":false,"enabled":true
    }})).unwrap();

    let plan = request(&root, "plan", json!({})).unwrap();
    assert_eq!(plan["operations"], json!([]), "must not schedule remove-marketplace: {plan}");
    assert!(plan["blockers"].to_string().contains("token expired"), "{plan}");
    let inv = &snapshot(&root)["inventory"][0];
    assert_eq!(inv["complete"], json!(false), "{inv}");
    assert_eq!(inv["broken"], json!([]), "{inv}");
}

#[test]
fn relocated_codex_marketplace_is_repointed_on_reinstall() {
    let exe = env!("CARGO_BIN_EXE_fake-codex");
    let (temp, root, profile, artifact) = fixture();
    let manifest = artifact.join(".codex-plugin");
    fs::create_dir_all(&manifest).unwrap();
    fs::write(manifest.join("plugin.json"), r#"{"name":"demo","version":"1.0.0"}"#).unwrap();
    request(&root, "save_target", json!({"revision":0,"target":{
        "id":"codex","harness":"codex","name":"Codex","root":profile,
        "executable":exe,"exclusive":false,"enabled":true
    }})).unwrap();
    request(&root, "save_plugin", json!({"revision":revision_of(&root),"plugin":{
        "id":"demo","name":"Demo","source":artifact,"policy":"pinned","pinned_version":"1.0.0",
        "targets":["codex"],"distributions":[{"harness":"codex","path":artifact,"version":"1.0.0"}]
    }})).unwrap();
    apply_planned(&root, &["install"]);

    // Simulate portable Muro relocation: config.toml still points muro-demo at the old deleted folder.
    let old_market = temp.path().join("old-muro-data/native-markets/codex/demo");
    let config_path = profile.join("config.toml");
    let config = fs::read_to_string(&config_path).unwrap();
    let old_line = config.lines().find(|line| line.starts_with("source = ")).unwrap().to_owned();
    let relocated = config.replace(&old_line, &format!("source = '{}'", old_market.display()));
    fs::write(&config_path, relocated).unwrap();

    let plan = request(&root, "plan", json!({})).unwrap();
    assert_eq!(kinds_of(&plan), ["reinstall"], "{plan}");

    // Unrelated marketplace list failure must not be swallowed into a config.toml fallback.
    fs::write(profile.join("fail-marketplace-list"), "Error: permission denied reading auth\n").unwrap();
    let failed = request(&root, "apply", json!({"plan_id":plan["id"]})).unwrap_err().to_string();
    assert!(failed.contains("permission denied reading auth"), "{failed}");
    fs::remove_file(profile.join("fail-marketplace-list")).unwrap();

    // Once marketplace list works (or fails only on the missing folder), apply repoints the marketplace.
    let retry = request(&root, "plan", json!({})).unwrap();
    assert_eq!(kinds_of(&retry), ["reinstall"], "{retry}");
    request(&root, "apply", json!({"plan_id":retry["id"]})).unwrap();
    let updated_config = fs::read_to_string(&config_path).unwrap();
    assert!(!updated_config.contains("old-muro-data"), "{updated_config}");
    assert_eq!(kinds_of(&request(&root, "plan", json!({})).unwrap()), Vec::<String>::new());
}

#[test]
fn broken_marketplace_fallback_defers_exclusive_removals_until_marketplace_is_cleaned() {
    let exe = env!("CARGO_BIN_EXE_fake-codex");
    let (temp, root, profile, _) = fixture();
    let gone = temp.path().join("gone-market");
    let ok_market = temp.path().join("ok-market");
    fs::create_dir_all(ok_market.join(".agents/plugins")).unwrap();
    fs::write(ok_market.join(".agents/plugins/marketplace.json"), r#"{"name":"bundled","plugins":[]}"#).unwrap();
    fs::create_dir_all(profile.join("plugins/cache/bundled/builtin/1.0.0")).unwrap();
    fs::write(
        profile.join("config.toml"),
        format!(
            "[marketplaces.lost]\nsource_type = \"local\"\nsource = '{}'\n[marketplaces.bundled]\nsource_type = \"local\"\nsource = '{}'\n[plugins.\"builtin@bundled\"]\nenabled = true\n",
            gone.display(),
            ok_market.display()
        ),
    ).unwrap();
    request(&root, "save_target", json!({"revision":0,"target":{
        "id":"codex","harness":"codex","name":"Codex","root":profile,
        "executable":exe,"exclusive":true,"enabled":true
    }})).unwrap();

    // During broken-marketplace fallback codex_rows lacks installPolicy, so exclusive removals wait.
    let plan = request(&root, "plan", json!({})).unwrap();
    assert_eq!(kinds_of(&plan), ["remove-marketplace"], "{plan}");
}

#[test]
fn apply_preflight_surfaces_scan_errors_clears_stale_counts_and_fails_closed_on_missing_hash() {
    let exe = env!("CARGO_BIN_EXE_fake-codex");
    let (temp, root, profile, artifact) = fixture();
    let manifest = artifact.join(".codex-plugin");
    fs::create_dir(&manifest).unwrap();
    fs::write(manifest.join("plugin.json"), r#"{"name":"demo","version":"1.0.0"}"#).unwrap();
    request(&root, "save_target", json!({"revision":0,"target":{
        "id":"codex","harness":"codex","name":"Codex","root":profile,
        "executable":exe,"exclusive":false,"enabled":true
    }})).unwrap();
    request(&root, "save_plugin", json!({"revision":revision_of(&root),"plugin":{
        "id":"demo","name":"Demo","source":artifact,"policy":"pinned","pinned_version":"1.0.0",
        "targets":["codex"],"distributions":[{"harness":"codex","path":artifact,"version":"1.0.0"}]
    }})).unwrap();

    let plan = request(&root, "plan", json!({})).unwrap();
    assert_eq!(kinds_of(&plan), ["install"], "{plan}");

    // 1. Non-UTF-8 Windows CP1252 byte (0xE8) in stderr must survive lossy decoding, surface
    // the real scan error, clear stale pending count, and write a failed Activity entry.
    fs::write(profile.join("fail-list"), b"Error: Codex \xe8 bloccato (os error 32)\n").unwrap();
    let error = request(&root, "apply", json!({"plan_id":plan["id"]})).unwrap_err().to_string();
    assert!(error.contains("bloccato (os error 32)"), "{error}");
    assert!(!error.contains("Installed inventory changed"), "{error}");
    let after = snapshot(&root);
    assert_eq!(after["sync"]["pending"], Value::Null, "{after}");
    let last_activity = after["activity"].as_array().unwrap().last().unwrap();
    assert_eq!((&last_activity["action"], &last_activity["status"]), (&json!("sync"), &json!("failed")), "{last_activity}");
    assert!(last_activity["message"].as_str().unwrap().contains("bloccato"), "{last_activity}");

    // 2. Legacy plan without `inventory_hashes` still surfaces the target scan error.
    let legacy_path = root.join("plans").join(format!("{}.json", plan["id"].as_str().unwrap()));
    let mut legacy: Value = serde_json::from_slice(&fs::read(&legacy_path).unwrap()).unwrap();
    legacy.as_object_mut().unwrap().remove("inventory_hashes");
    fs::write(&legacy_path, serde_json::to_vec(&legacy).unwrap()).unwrap();
    let legacy_err = request(&root, "apply", json!({"plan_id":plan["id"]})).unwrap_err().to_string();
    assert!(legacy_err.contains("bloccato (os error 32)"), "{legacy_err}");
    assert!(!legacy_err.contains("Installed inventory changed"), "{legacy_err}");

    // 3. Missing per-target key inside `inventory_hashes` must fail closed instead of skipping check.
    fs::remove_file(profile.join("fail-list")).unwrap();
    let fresh = request(&root, "plan", json!({})).unwrap();
    let fresh_path = root.join("plans").join(format!("{}.json", fresh["id"].as_str().unwrap()));
    let mut missing_key: Value = serde_json::from_slice(&fs::read(&fresh_path).unwrap()).unwrap();
    missing_key["inventory_hashes"] = json!({});
    fs::write(&fresh_path, serde_json::to_vec(&missing_key).unwrap()).unwrap();
    let missing_err = request(&root, "apply", json!({"plan_id":fresh["id"]})).unwrap_err().to_string();
    assert!(missing_err.contains("Target inventory hash missing"), "{missing_err}");

    // 4. Multi-target apply: healthy OpenCode installs while Codex scan failure is reported accurately.
    let oc_profile = temp.path().join("opencode");
    fs::create_dir(&oc_profile).unwrap();
    let oc_artifact = temp.path().join("oc-demo");
    fs::create_dir(&oc_artifact).unwrap();
    fs::write(oc_artifact.join("package.json"), r#"{"name":"demo","version":"1.0.0"}"#).unwrap();
    request(&root, "save_target", json!({"revision":revision_of(&root),"target":{
        "id":"oc","harness":"opencode","name":"OpenCode","root":oc_profile,
        "executable":"","exclusive":false,"enabled":true
    }})).unwrap();
    request(&root, "save_plugin", json!({"revision":revision_of(&root),"plugin":{
        "id":"demo","name":"Demo","source":artifact,"policy":"pinned","pinned_version":"1.0.0",
        "targets":["codex","oc"],"distributions":[
            {"harness":"codex","path":artifact,"version":"1.0.0"},
            {"harness":"opencode","path":oc_artifact,"version":"1.0.0"}
        ]
    }})).unwrap();
    let multi = request(&root, "plan", json!({})).unwrap();
    assert_eq!(kinds_of(&multi), ["install", "install"], "{multi}");
    fs::write(profile.join("fail-list"), "Error: Codex CLI unavailable\n").unwrap();
    let partial = request(&root, "apply", json!({"plan_id":multi["id"],"allow_blocked":true})).unwrap();
    assert_eq!((partial["status"].as_str(), partial["applied"].as_u64()), (Some("partial"), Some(1)), "{partial}");
    assert!(partial["failures"].to_string().contains("Codex CLI unavailable"), "{partial}");
    assert!(!partial["failures"].to_string().contains("Installed inventory changed"), "{partial}");
}

/// "Plan a reinstall" of one plugin plans that plugin alone, on every harness it is on: no other
/// plugin's change and no removal of the exclusive harness comes with it.
#[test]
fn a_reinstall_of_one_plugin_with_no_harness_named_plans_that_plugin_alone() {
    let (temp, root, profile, artifact) = fixture();
    target(&root, &profile);
    plugin_as(&root, &artifact, "example", &["oc"]);
    let first = request(&root, "plan", json!({})).unwrap();
    request(&root, "apply", json!({"plan_id":first["id"]})).unwrap();
    plugin_as(&root, &second_artifact(temp.path()), "second", &["oc"]);
    fs::write(profile.join("opencode.json"), {
        let mut config: Value = serde_json::from_str(&fs::read_to_string(profile.join("opencode.json")).unwrap()).unwrap();
        config["plugins"].as_array_mut().unwrap().push(json!("stale-plugin"));
        config.to_string()
    }).unwrap();
    let whole = request(&root, "plan", json!({"reinstall":"example"})).unwrap();
    let kinds: Vec<_> = whole["operations"].as_array().unwrap().iter().map(|o| (o["plugin_id"].clone(), o["kind"].clone())).collect();
    assert!(kinds.len() > 1, "without plugin_id the plan holds every change: {whole}");
    let one = request(&root, "plan", json!({"reinstall":"example","plugin_id":"example"})).unwrap();
    let ops = one["operations"].as_array().unwrap();
    assert_eq!(ops.len(), 1, "{one}");
    assert_eq!((&ops[0]["plugin_id"], &ops[0]["kind"]), (&json!("example"), &json!("reinstall")));
    assert!(request(&root, "plan", json!({"plugin_id":"example"})).is_err(), "an install still names its harness");
}

// Antigravity (ADR-0039): the target is the `.gemini/config` folder of a user folder, and agy itself lists, installs
// and uninstalls. The executable is the stand-in of tests/bin/fake_agy.rs, which behaves as agy 1.5.19 was seen to.
fn antigravity_fixture() -> (tempfile::TempDir, std::path::PathBuf, std::path::PathBuf, std::path::PathBuf) {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path().join("registry");
    let config = temp.path().join("home").join(".gemini").join("config");
    let adapter = temp.path().join("adapter");
    fs::create_dir_all(&config).unwrap();
    adapter_at(&adapter, "demo", "1.0.0");
    (temp, root, config, adapter)
}

fn adapter_at(folder: &Path, name: &str, version: &str) {
    fs::create_dir_all(folder.join("skills").join("demo")).unwrap();
    fs::write(folder.join("plugin.json"), json!({"name":name,"version":version}).to_string()).unwrap();
    fs::write(
        folder.join("skills").join("demo").join("SKILL.md"),
        format!("---\nname: demo\ndescription: demo\n---\n{name} {version}\n"),
    )
    .unwrap();
}

fn revision_of(root: &Path) -> Value {
    request(root, "registry", json!({})).unwrap()["revision"].clone()
}

fn antigravity_target(root: &Path, config: &Path, exclusive: bool) {
    request(root, "save_target", json!({"revision":revision_of(root),"target":{"id":"agy","harness":"antigravity",
        "name":"Antigravity CLI","root":config,"executable":env!("CARGO_BIN_EXE_fake-agy"),"exclusive":exclusive,"enabled":true}})).unwrap();
}

#[test]
fn an_antigravity_target_is_the_config_folder_of_a_user_folder() {
    let (temp, root, config, _) = antigravity_fixture();
    let words = "For Antigravity, choose the .gemini/config folder of a user folder: agy keeps its plugins there";
    let elsewhere = temp.path().join("elsewhere");
    fs::create_dir_all(&elsewhere).unwrap();
    let gemini = config.parent().unwrap();
    for wrong in [gemini.parent().unwrap(), gemini, elsewhere.as_path()] {
        let error = request(&root, "save_target", json!({"revision":revision_of(&root),"target":{"id":"agy",
            "harness":"antigravity","name":"Antigravity CLI","root":wrong,"executable":env!("CARGO_BIN_EXE_fake-agy"),
            "exclusive":false,"enabled":true}}))
        .unwrap_err()
        .to_string();
        assert!(error.contains(words), "{}: {error}", wrong.display());
    }
    antigravity_target(&root, &config, false);
    assert_eq!(request(&root, "registry", json!({})).unwrap()["targets"][0]["harness"], "antigravity");
}

#[test]
fn antigravity_lists_what_agy_lists_and_a_snapshot_does_not_run_it() {
    let (_t, root, config, _) = antigravity_fixture();
    for (name, manifest) in [("theirs", json!({"name":"theirs"})), ("off", json!({"name":"off","version":"2.0.0"}))] {
        let folder = config.join("plugins").join(name);
        fs::create_dir_all(&folder).unwrap();
        fs::write(folder.join("plugin.json"), manifest.to_string()).unwrap();
    }
    fs::write(config.join("disabled.txt"), "off\n").unwrap();
    antigravity_target(&root, &config, false);
    let unread = snapshot(&root);
    assert_eq!((&unread["inventory"][0]["complete"], &unread["inventory"][0]["unscanned"]), (&json!(false), &json!(true)), "{unread}");
    let read = request(&root, "scan", json!({})).unwrap();
    let inventory = &read["inventory"][0];
    assert_eq!(inventory["complete"], true, "{read}");
    let entry = |name: &str| {
        inventory["plugins"].as_array().unwrap().iter().find(|p| p["id"] == name).unwrap_or_else(|| panic!("{name}: {read}")).clone()
    };
    let (theirs, off) = (entry("theirs"), entry("off"));
    assert_eq!((&theirs["version"], &theirs["enabled"], &theirs["plugin_name"]), (&json!(""), &json!(true), &json!("theirs")));
    assert_eq!((&off["version"], &off["enabled"]), (&json!("2.0.0"), &json!(false)));
    for (found, name) in [(&theirs, "theirs"), (&off, "off")] {
        assert_eq!(found["managed"], false);
        assert_eq!(
            Path::new(found["path"].as_str().unwrap()).canonicalize().unwrap(),
            config.join("plugins").join(name).canonicalize().unwrap()
        );
    }
}

#[test]
fn antigravity_that_cannot_read_its_manifest_is_not_an_empty_harness() {
    let (_t, root, config, _) = antigravity_fixture();
    let theirs = config.join("plugins").join("theirs");
    fs::create_dir_all(&theirs).unwrap();
    fs::write(theirs.join("plugin.json"), r#"{"name":"theirs"}"#).unwrap();
    fs::write(config.join("import_manifest.json"), "{broken").unwrap();
    antigravity_target(&root, &config, true);
    let plan = request(&root, "plan", json!({})).unwrap();
    assert_eq!(plan["operations"], json!([]), "{plan}");
    assert!(plan["blockers"][0].as_str().unwrap().contains("error reading manifest"), "{plan}");
    assert!(theirs.join("plugin.json").is_file());
}

fn antigravity_plugin(root: &Path, adapter: &Path, version: &str) {
    antigravity_plugin_as(root, adapter, "demo", "Demo", version);
}

fn antigravity_plugin_as(root: &Path, adapter: &Path, id: &str, name: &str, version: &str) {
    request(root, "save_plugin", json!({"revision":revision_of(root),"plugin":{"id":id,"name":name,"source":adapter,
        "policy":"pinned","pinned_version":version,"targets":["agy"],
        "distributions":[{"harness":"antigravity","path":adapter,"version":version}]}}))
    .unwrap();
}

fn kinds_of(plan: &Value) -> Vec<String> {
    plan["operations"].as_array().unwrap().iter().map(|o| o["kind"].as_str().unwrap().to_owned()).collect()
}

/// Plans, expects those operations and no blocker, and applies them.
fn apply_planned(root: &Path, expected: &[&str]) {
    let plan = request(root, "plan", json!({})).unwrap();
    assert_eq!(plan["blockers"], json!([]), "{plan}");
    assert_eq!(kinds_of(&plan), expected, "{plan}");
    request(root, "apply", json!({"plan_id":plan["id"]})).unwrap();
}

fn nothing_planned(root: &Path) {
    let plan = request(root, "plan", json!({})).unwrap();
    assert_eq!((&plan["operations"], &plan["blockers"]), (&json!([]), &json!([])), "{plan}");
}

#[test]
fn antigravity_installs_updates_and_uninstalls_through_agy() {
    let (_t, root, config, adapter) = antigravity_fixture();
    antigravity_target(&root, &config, false);
    antigravity_plugin(&root, &adapter, "1.0.0");
    let installed = config.join("plugins").join("demo");
    apply_planned(&root, &["install"]);
    assert!(installed.join("plugin.json").is_file());
    nothing_planned(&root);

    adapter_at(&adapter, "demo", "1.1.0");
    antigravity_plugin(&root, &adapter, "1.1.0");
    apply_planned(&root, &["update"]);
    let entry = snapshot(&root)["inventory"][0]["plugins"][0].clone();
    assert_eq!((&entry["version"], &entry["managed"], &entry["registry_id"]), (&json!("1.1.0"), &json!(true), &json!("demo")), "{entry}");

    let skill = installed.join("skills").join("demo").join("SKILL.md");
    fs::write(&skill, "edited by hand").unwrap();
    let plan = request(&root, "plan", json!({"reinstall":"demo"})).unwrap();
    assert_eq!(kinds_of(&plan), ["reinstall"], "{plan}");
    request(&root, "apply", json!({"plan_id":plan["id"]})).unwrap();
    assert!(fs::read_to_string(&skill).unwrap().contains("demo 1.1.0"));

    request(&root, "remove_plugin", json!({"id":"demo","revision":revision_of(&root)})).unwrap();
    antigravity_target(&root, &config, true);
    let plan = request(&root, "plan", json!({})).unwrap();
    assert_eq!((kinds_of(&plan), removal_count(&plan)), (vec!["remove".to_owned()], 1), "{plan}");
    request(&root, "apply", confirmed(&plan)).unwrap();
    assert!(!installed.exists());
    assert_eq!(snapshot(&root)["inventory"][0]["plugins"], json!([]));
}

/// A stand-in Antigravity session (`fake-agy --hub`), ended with the test even when an assertion fails.
#[cfg(windows)]
struct Hub(std::process::Child);
#[cfg(windows)]
impl Drop for Hub {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

// On 2026-12-02 two Antigravity IDE sessions ran a plugin's MCP server in the plugin's folder, and Windows
// refused agy the move of that folder: Muro said only agy's words, and its automatic sync tried again on
// every change. Here a session stands in the installed folder, as that server did.
#[cfg(windows)]
#[test]
fn antigravity_says_which_sessions_hold_a_plugin_and_waits_for_them() {
    let (temp, root, config, adapter) = antigravity_fixture();
    antigravity_target(&root, &config, true);
    antigravity_plugin(&root, &adapter, "1.0.0");
    apply_planned(&root, &["install"]);
    let installed = config.join("plugins").join("demo");
    let version = || {
        serde_json::from_str::<Value>(&fs::read_to_string(installed.join("plugin.json")).unwrap()).unwrap()["version"].clone()
    };
    adapter_at(&adapter, "demo", "1.1.0");
    antigravity_plugin(&root, &adapter, "1.1.0");
    let project = temp.path().join("demo-project");
    fs::create_dir_all(&project).unwrap();
    let ready = project.join("ready");
    let hub = Hub(
        std::process::Command::new(env!("CARGO_BIN_EXE_fake-agy"))
            .args(["--hub".to_owned(), format!("--add-dir={}", project.display()), format!("--ready={}", ready.display())])
            .current_dir(&installed)
            .spawn()
            .unwrap(),
    );
    // A running process holds its working folder from its start; the ready file says it runs.
    let started = std::time::Instant::now();
    while !ready.exists() {
        assert!(started.elapsed() < std::time::Duration::from_secs(20), "the stand-in session did not start");
        std::thread::sleep(std::time::Duration::from_millis(20));
    }

    let other_adapter = temp.path().join("independent");
    adapter_at(&other_adapter, "independent", "1.0.0");
    request(&root, "save_plugin", json!({"revision":revision_of(&root),"plugin":{
        "id":"independent","name":"Independent","source":other_adapter,"policy":"pinned","pinned_version":"1.0.0",
        "targets":["agy"],"distributions":[{"harness":"antigravity","path":other_adapter,"version":"1.0.0"}]
    }})).unwrap();
    let unlisted = config.join("plugins").join("unlisted");
    adapter_at(&unlisted, "unlisted", "1.0.0");

    // The locked update leaves the other install free to run and defers the removal on this target.
    let plan = request(&root, "plan", json!({})).unwrap();
    assert_eq!(kinds_of(&plan), ["update", "install", "remove"], "{plan}");
    let result = request(&root, "apply", confirmed(&plan)).unwrap();
    assert_eq!(result["applied"], 1, "{result}");
    assert!(config.join("plugins/independent/plugin.json").is_file());
    assert!(unlisted.is_dir());
    let error = result["left_out"][0].as_str().unwrap();
    for said in [
        "Windows did not let agy replace demo: its folder is in use, and ",
        "Antigravity session",
        "demo-project",
        "demo stays as it was. Close Antigravity",
    ] {
        assert!(error.contains(said), "{said}: {error}");
    }
    assert!(!error.contains("Harness command failed"), "{error}");
    assert_eq!(result["left_out"].as_array().unwrap().len(), 2);
    assert_eq!(version(), "1.0.0");
    let holds = fs::read_to_string(root.join("holds.json")).unwrap();
    assert!(holds.contains(&hub.0.id().to_string()), "{holds}");

    // While that session runs, the plan holds the plugin back and says why instead of trying again.
    let plan = request(&root, "plan", json!({})).unwrap();
    assert_eq!(plan["operations"], json!([]), "{plan}");
    let blocker = plan["blockers"][0].as_str().unwrap_or_default();
    assert!(
        blocker.starts_with("Antigravity CLI / Demo: Windows did not let agy replace demo at the last try: its folder was in use, and ")
            && blocker.contains("demo-project")
            && blocker.contains("still open"),
        "{plan}"
    );
    assert_eq!((&plan["blocked"][0]["target_id"], &plan["blocked"][0]["plugin_id"]), (&json!("agy"), &json!("demo")), "{plan}");

    // Once the session ends, the update goes through and the hold is forgotten.
    drop(hub);
    let plan = request(&root, "plan", json!({})).unwrap();
    assert_eq!(kinds_of(&plan), ["update", "remove"], "{plan}");
    request(&root, "apply", confirmed(&plan)).unwrap();
    assert_eq!(version(), "1.1.0");
    assert!(!unlisted.exists());
    let holds: Value = serde_json::from_str(&fs::read_to_string(root.join("holds.json")).unwrap()).unwrap();
    assert_eq!(holds, json!({}));
}

// agy overwrites another installation of the same name without prompting (agy 1.5.19).
#[test]
fn replacing_an_unmanaged_antigravity_copy_requires_confirmation_and_records_the_desired_owner() {
    let (temp, root, config, adapter) = antigravity_fixture();
    let theirs = config.join("plugins").join("demo");
    adapter_at(&theirs, "demo", "0.9.0");
    antigravity_target(&root, &config, false);
    antigravity_plugin_as(&root, &adapter, "wanted", "Wanted", "1.0.0");
    let scoped = request(&root, "plan", json!({"target_id":"agy","plugin_id":"wanted"})).unwrap();
    assert_eq!(scoped["blockers"], json!([]), "{scoped}");
    assert_eq!(kinds_of(&scoped), ["update"], "{scoped}");
    let operation = &scoped["operations"][0];
    assert_eq!(operation["plugin_id"], "wanted");
    assert_eq!(operation["previous_id"], "demo");
    assert_eq!(operation["from_version"], "0.9.0");
    assert_eq!(operation["to_version"], "1.0.0");
    assert_eq!(operation["replaces_existing"], true);

    let other = temp.path().join("independent");
    adapter_at(&other, "independent", "1.0.0");
    antigravity_plugin_as(&root, &other, "independent", "Independent", "1.0.0");
    let plan = request(&root, "plan", json!({})).unwrap();
    assert_eq!(plan["blockers"], json!([]), "{plan}");
    let operations = plan["operations"].as_array().unwrap();
    assert_eq!(operations.len(), 2, "{plan}");
    assert_eq!(operations.iter().filter(|op| op["replaces_existing"] == true).count(), 1, "{plan}");
    assert!(operations.iter().any(|op| op["plugin_id"] == "independent" && op["kind"] == "install"), "{plan}");
    let independent = config.join("plugins").join("independent");
    let manifest = theirs.join("plugin.json");
    let original = fs::read(&manifest).unwrap();
    for payload in [json!({"plan_id":plan["id"]}), json!({"plan_id":plan["id"],"confirm_replacements":2})] {
        let error = request(&root, "apply", payload).unwrap_err().to_string();
        assert!(error.contains("confirm") && error.contains("replac"), "{error}");
        assert_eq!(fs::read(&manifest).unwrap(), original);
        assert!(!independent.exists());
        assert!(!root.join("receipts.json").exists());
        assert!(!root.join("journal.json").exists());
    }
    let skipped = request(&root, "apply", json!({"plan_id":plan["id"],"skip_replacements":true})).unwrap();
    assert_eq!(skipped["applied"], 1, "{skipped}");
    assert_eq!(skipped["sync"]["pending"], 1, "{skipped}");
    assert_eq!(fs::read(&manifest).unwrap(), original);
    assert!(independent.join("plugin.json").is_file());
    let after_skip = receipts(&root);
    let all = after_skip.as_object().unwrap();
    assert_eq!(all.len(), 1, "{after_skip}");
    assert_eq!(all.values().next().unwrap()["plugin_id"], "independent");

    let remaining = request(&root, "plan", json!({})).unwrap();
    assert_eq!(kinds_of(&remaining), ["update"], "{remaining}");
    assert_eq!(remaining["operations"][0]["replaces_existing"], true);
    let applied = request(&root, "apply", json!({"plan_id":remaining["id"],"confirm_replacements":1})).unwrap();
    assert_eq!(applied["applied"], 1, "{applied}");
    let entry = applied["inventory"][0]["plugins"].as_array().unwrap().iter()
        .find(|entry| entry["id"] == "demo").unwrap();
    assert_eq!(entry["version"], "1.0.0");
    assert_eq!(entry["registry_id"], "wanted");
    let written = receipts(&root);
    let all = written.as_object().unwrap();
    assert_eq!(all.len(), 2, "{written}");
    let receipt = all.values().find(|receipt| receipt["native_id"] == "demo").unwrap();
    assert_eq!(receipt["target_id"], "agy");
    assert_eq!(receipt["plugin_id"], "wanted");
    assert_eq!(receipt["version"], "1.0.0");
    nothing_planned(&root);
}

#[test]
fn an_antigravity_copy_can_still_be_taken_over_before_sync() {
    let (_t, root, config, adapter) = antigravity_fixture();
    let theirs = config.join("plugins").join("demo");
    adapter_at(&theirs, "demo", "9.0.0");
    antigravity_target(&root, &config, false);
    antigravity_plugin(&root, &adapter, "1.0.0");
    request(&root, "take_over", json!({"revision":revision_of(&root),"plugin_id":"demo","target_id":"agy","name":"demo"})).unwrap();
    apply_planned(&root, &["update"]);
    assert!(fs::read_to_string(theirs.join("plugin.json")).unwrap().contains("1.0.0"));
}

#[test]
fn an_antigravity_plugin_that_changes_name_leaves_no_old_copy() {
    let (_t, root, config, adapter) = antigravity_fixture();
    antigravity_target(&root, &config, false);
    antigravity_plugin(&root, &adapter, "1.0.0");
    apply_planned(&root, &["install"]);
    adapter_at(&adapter, "demo-two", "2.0.0");
    antigravity_plugin(&root, &adapter, "2.0.0");
    apply_planned(&root, &["update"]);
    assert!(config.join("plugins").join("demo-two").join("plugin.json").is_file());
    assert!(!config.join("plugins").join("demo").exists());
    nothing_planned(&root);
}

#[test]
fn an_antigravity_plugin_turned_off_stays_off_after_an_update() {
    let (_t, root, config, adapter) = antigravity_fixture();
    antigravity_target(&root, &config, false);
    antigravity_plugin(&root, &adapter, "1.0.0");
    apply_planned(&root, &["install"]);
    fs::write(config.join("disabled.txt"), "demo\n").unwrap();
    nothing_planned(&root);
    adapter_at(&adapter, "demo", "1.1.0");
    antigravity_plugin(&root, &adapter, "1.1.0");
    apply_planned(&root, &["update"]);
    let entry = request(&root, "scan", json!({})).unwrap()["inventory"][0]["plugins"][0].clone();
    assert_eq!((&entry["version"], &entry["enabled"]), (&json!("1.1.0"), &json!(false)), "{entry}");
    nothing_planned(&root);
}

// The name becomes a folder under `config/plugins`: `..` would point agy at its own configuration.
#[test]
fn an_antigravity_plugin_named_like_a_folder_is_not_installed() {
    let (_t, root, config, adapter) = antigravity_fixture();
    antigravity_target(&root, &config, false);
    for name in [".", ".."] {
        adapter_at(&adapter, name, "1.0.0");
        antigravity_plugin(&root, &adapter, "1.0.0");
        let plan = request(&root, "plan", json!({})).unwrap();
        assert_eq!(plan["operations"], json!([]), "{name}: {plan}");
        assert!(plan["blockers"][0].as_str().unwrap().contains("Invalid native plugin name"), "{name}: {plan}");
    }
}

// A manifest someone else wrote can call a plugin `..`: `agy plugin uninstall ..` would reach agy's own configuration.
#[test]
fn an_antigravity_plugin_named_like_a_folder_is_not_uninstalled() {
    let (_t, root, config, _) = antigravity_fixture();
    let folder = config.join("plugins").join("odd");
    fs::create_dir_all(&folder).unwrap();
    fs::write(folder.join("plugin.json"), r#"{"name":"..","version":"1.0.0"}"#).unwrap();
    antigravity_target(&root, &config, true);
    let plan = request(&root, "plan", json!({})).unwrap();
    assert_eq!((kinds_of(&plan), removal_count(&plan)), (vec!["remove".to_owned()], 1), "{plan}");
    let error = request(&root, "apply", confirmed(&plan)).unwrap_err().to_string();
    assert!(error.contains("Invalid native plugin selector"), "{error}");
    assert!(folder.join("plugin.json").is_file());
}

// agy makes a plugin's name a folder, and Windows compares folder names without case: installing `demo` replaced a
// hand-installed `Demo` (probed, agy 1.5.20).
#[test]
fn a_case_only_antigravity_name_match_requires_confirmation_on_windows_and_is_blocked_elsewhere() {
    let (_t, root, config, adapter) = antigravity_fixture();
    let theirs = config.join("plugins").join("Demo");
    adapter_at(&theirs, "Demo", "9.0.0");
    antigravity_target(&root, &config, false);
    antigravity_plugin(&root, &adapter, "1.0.0");
    let plan = request(&root, "plan", json!({})).unwrap();
    if cfg!(windows) {
        assert_eq!(plan["blockers"], json!([]), "{plan}");
        assert_eq!(kinds_of(&plan), ["update"], "{plan}");
        assert_eq!(plan["operations"][0]["previous_id"], "Demo");
        assert_eq!(plan["operations"][0]["replaces_existing"], true);
        let error = request(&root, "apply", json!({"plan_id":plan["id"]})).unwrap_err().to_string();
        assert!(error.contains("confirm") && error.contains("replac"), "{error}");
    } else {
        assert_eq!(plan["operations"], json!([]), "{plan}");
        assert!(plan["blockers"][0].as_str().unwrap().contains("already belongs to another plugin"), "{plan}");
    }
    assert!(fs::read_to_string(theirs.join("plugin.json")).unwrap().contains("9.0.0"));
}

// The old name is the same folder as the new one: uninstalling it would remove what was just installed. Only where
// a name's case does not make another folder (Windows).
#[cfg(windows)]
#[test]
fn an_antigravity_name_that_changes_only_in_case_is_not_uninstalled_after_the_update() {
    let (_t, root, config, adapter) = antigravity_fixture();
    antigravity_target(&root, &config, false);
    antigravity_plugin(&root, &adapter, "1.0.0");
    apply_planned(&root, &["install"]);
    adapter_at(&adapter, "Demo", "2.0.0");
    antigravity_plugin(&root, &adapter, "2.0.0");
    apply_planned(&root, &["update"]);
    let manifest = fs::read_to_string(config.join("plugins").join("Demo").join("plugin.json")).unwrap();
    assert!(manifest.contains("2.0.0"), "{manifest}");
    nothing_planned(&root);
}

#[test]
fn listed_plugins_whose_antigravity_names_differ_only_in_case_are_both_held_back() {
    let (temp, root, config, adapter) = antigravity_fixture();
    adapter_at(&config.join("plugins").join("demo"), "demo", "9.0.0");
    antigravity_target(&root, &config, false);
    antigravity_plugin(&root, &adapter, "1.0.0");
    let other = temp.path().join("other");
    adapter_at(&other, "DEMO", "1.0.0");
    antigravity_plugin_as(&root, &other, "other", "Other", "1.0.0");
    for scope in [json!({}), json!({"target_id":"agy","plugin_id":"demo"})] {
        let plan = request(&root, "plan", scope).unwrap();
        assert_eq!(plan["operations"], json!([]), "{plan}");
        assert_eq!(plan["blocked"].as_array().unwrap().len(), 2, "{plan}");
    }
}

#[test]
fn antigravity_blocks_replacement_of_a_copy_managed_for_another_plugin() {
    let (temp, root, config, adapter) = antigravity_fixture();
    antigravity_target(&root, &config, false);
    antigravity_plugin(&root, &adapter, "1.0.0");
    apply_planned(&root, &["install"]);
    let before = receipts(&root);

    // The existing receipt still claims demo when its owner prepares a differently named build.
    adapter_at(&adapter, "renamed", "1.1.0");
    antigravity_plugin(&root, &adapter, "1.1.0");
    let other = temp.path().join("other");
    adapter_at(&other, "demo", "2.0.0");
    antigravity_plugin_as(&root, &other, "other", "Other", "2.0.0");
    let plan = request(&root, "plan", json!({"target_id":"agy","plugin_id":"other"})).unwrap();
    assert_eq!(plan["operations"], json!([]), "{plan}");
    assert!(plan["blockers"][0].as_str().unwrap().contains("already belongs to another plugin"), "{plan}");
    assert_eq!(receipts(&root), before);
}

#[test]
fn plan_warns_when_listed_plugins_share_an_absorbed_skill_or_an_installed_original_remains() {
    let (temp, root, config, _) = antigravity_fixture();
    let original = config.join("plugins").join("story-kit");
    adapter_at(&original, "story-kit", "1.0.0");
    antigravity_target(&root, &config, false);

    let pressroom = temp.path().join("pressroom");
    adapter_at(&pressroom, "pressroom", "1.0.0");
    fs::create_dir_all(pressroom.join("skills").join("pressroom")).unwrap();
    fs::write(
        pressroom.join("skills").join("pressroom").join("sources.json"),
        r#"{"plugin":{"slug":"pressroom","replaces":["Style-Polish","story-kit"]}}"#,
    )
    .unwrap();
    let copy_desk = temp.path().join("copy-desk");
    adapter_at(&copy_desk, "copy-desk", "1.0.0");
    fs::create_dir_all(copy_desk.join("skills").join("copy-desk")).unwrap();
    fs::write(
        copy_desk.join("skills").join("copy-desk").join("sources.json"),
        r#"{"plugin":{"slug":"copy-desk","replaces":["style-polish"]}}"#,
    )
    .unwrap();

    for (id, name, dir) in [("pressroom", "Pressroom", &pressroom), ("copy-desk", "Copy Desk", &copy_desk)] {
        request(
            &root,
            "save_plugin",
            json!({"revision":revision_of(&root),"plugin":{"id":id,"name":name,"source":dir,
                "policy":"pinned","pinned_version":"1.0.0","targets":["agy"],
                "distributions":[{"harness":"antigravity","path":dir,"version":"1.0.0"}]}}),
        )
        .unwrap();
    }

    let plan = request(&root, "plan", json!({})).unwrap();
    assert_eq!(plan["blockers"], json!([]), "{plan}");
    assert_eq!(
        plan["overlaps"],
        json!([
            {
                "target_id": "agy",
                "replaced": "style-polish",
                "plugin_ids": ["copy-desk", "pressroom"],
                "kind": "shared_replacement"
            },
            {
                "target_id": "agy",
                "replaced": "story-kit",
                "plugin_ids": ["pressroom"],
                "installed_id": "story-kit",
                "kind": "installed_original"
            }
        ]),
        "{plan}"
    );
    assert_eq!(
        plan["warnings"],
        json!([
            "Antigravity CLI: Copy Desk and Pressroom both replace style-polish, so a host has more than one answer for the same request. Keep one of them on this harness.",
            "Antigravity CLI: story-kit is still installed beside Pressroom, which replaces it, so a host has more than one answer for the same request. Uninstall story-kit there, or switch it off."
        ]),
        "{plan}"
    );

    // Single-plugin plan scopes overlap warnings to that plugin only.
    let single_plan = request(&root, "plan", json!({"target_id": "agy", "plugin_id": "copy-desk"})).unwrap();
    assert_eq!(single_plan["overlaps"].as_array().unwrap().len(), 1, "{single_plan}");
    assert_eq!(single_plan["overlaps"][0]["replaced"], "style-polish", "{single_plan}");

    // Switching off the original plugin resolves the `installed_original` competition warning.
    fs::write(config.join("disabled.txt"), "story-kit\n").unwrap();
    let disabled_plan = request(&root, "plan", json!({})).unwrap();
    assert_eq!(disabled_plan["overlaps"].as_array().unwrap().len(), 1, "{disabled_plan}");
    assert_eq!(disabled_plan["overlaps"][0]["kind"], "shared_replacement", "{disabled_plan}");
    fs::remove_file(config.join("disabled.txt")).unwrap();

    // On an exclusive harness, `story-kit` is scheduled for removal, so only the co-authoritative overlap remains.
    antigravity_target(&root, &config, true);
    let exclusive_plan = request(&root, "plan", json!({})).unwrap();
    assert_eq!(exclusive_plan["overlaps"].as_array().unwrap().len(), 1, "{exclusive_plan}");
    assert_eq!(exclusive_plan["overlaps"][0]["kind"], "shared_replacement", "{exclusive_plan}");
}

#[test]
fn plan_warns_without_blocking_when_harness_exceeds_skill_surface_budget() {
    let (temp, root, config, _) = antigravity_fixture();
    antigravity_target(&root, &config, false);

    let make_skills = |dir: &Path, prefix: &str, count: usize| {
        for index in 0..count {
            let skill = dir.join("skills").join(format!("{prefix}-{index}"));
            fs::create_dir_all(&skill).unwrap();
            fs::write(skill.join("SKILL.md"), "---\nname: s\n---\n").unwrap();
        }
    };

    let suite_a = temp.path().join("suite-a");
    adapter_at(&suite_a, "suite-a", "1.0.0");
    // adapter_at already writes 1 skill (`skills/suite-a/SKILL.md`), so +7 yields 8 skills.
    make_skills(&suite_a, "alpha", 7);
    // Non-skill folders without SKILL.md must not inflate the exposed skill count.
    fs::create_dir_all(suite_a.join("skills").join("notes")).unwrap();
    fs::write(suite_a.join("skills").join("notes").join("README.md"), "not a skill").unwrap();

    let suite_b = temp.path().join("suite-b");
    adapter_at(&suite_b, "suite-b", "1.0.0");
    // adapter_at writes 1 skill, so +6 yields 7 skills (8 + 7 = 15 total).
    make_skills(&suite_b, "beta", 6);

    for (id, name, dir) in [("suite-a", "Suite A", &suite_a), ("suite-b", "Suite B", &suite_b)] {
        request(
            &root,
            "save_plugin",
            json!({"revision":revision_of(&root),"plugin":{"id":id,"name":name,"source":dir,
                "policy":"pinned","pinned_version":"1.0.0","targets":["agy"],
                "distributions":[{"harness":"antigravity","path":dir,"version":"1.0.0"}]}}),
        )
        .unwrap();
    }

    // Exactly at threshold (8 + 7 = 15): no surface warning.
    let at_limit = request(&root, "plan", json!({})).unwrap();
    assert_eq!(at_limit["blockers"], json!([]), "{at_limit}");
    assert_eq!(at_limit["surface_warnings"], json!([]), "{at_limit}");
    assert_eq!(at_limit["warnings"], json!([]), "{at_limit}");

    // Antigravity's documented frontmatter flag excludes the skill, including with a YAML comment and CRLF.
    let command = suite_b.join("skills").join("beta-command");
    fs::create_dir_all(&command).unwrap();
    fs::write(command.join("SKILL.md"), "---\r\nname: beta-command\r\ndisable-model-invocation: true # manual\r\n---\r\n").unwrap();
    let with_commands = request(&root, "plan", json!({})).unwrap();
    assert_eq!(with_commands["surface_warnings"], json!([]), "{with_commands}");

    // Codex-only metadata cannot hide an extra Antigravity skill (8 + 8 = 16 > 15).
    let explicit = suite_b.join("skills").join("beta-7");
    fs::create_dir_all(explicit.join("agents")).unwrap();
    fs::write(explicit.join("SKILL.md"), "---\nname: beta-7\n---\n").unwrap();
    fs::write(explicit.join("agents").join("openai.yaml"), "policy:\n  allow_implicit_invocation: false\n").unwrap();

    let over = request(&root, "plan", json!({})).unwrap();
    assert_eq!(over["blockers"], json!([]), "{over}");
    assert_eq!(
        over["surface_warnings"],
        json!([
            {
                "target_id": "agy",
                "installed_skills": 0,
                "exposed_skills": 16,
                "threshold": 15,
                "by_plugin": [
                    {"plugin_id": "suite-a", "name": "Suite A", "installed_skills": 0, "skills": 8},
                    {"plugin_id": "suite-b", "name": "Suite B", "installed_skills": 0, "skills": 8}
                ]
            }
        ]),
        "{over}"
    );
    let warn_text = over["warnings"].to_string();
    assert!(
        warn_text.contains("Antigravity CLI goes from 0 to 16 skills: Suite A adds 8 and Suite B adds 8. Above 15 a host picks the right skill less often."),
        "{warn_text}"
    );

    // Single-plugin plan for a contributing plugin still warns about the resulting harness surface.
    let single = request(&root, "plan", json!({"target_id": "agy", "plugin_id": "suite-b"})).unwrap();
    assert_eq!(single["surface_warnings"].as_array().unwrap().len(), 1, "{single}");
    assert_eq!(single["surface_warnings"][0]["exposed_skills"], 16, "{single}");

    // Once it is applied the count is what the person chose: a plan that does not raise it says nothing.
    let plan = request(&root, "plan", json!({})).unwrap();
    request(&root, "apply", json!({"plan_id":plan["id"]})).unwrap();
    let synced = request(&root, "plan", json!({})).unwrap();
    assert_eq!(
        (&synced["operations"], &synced["surface_warnings"], &synced["warnings"]),
        (&json!([]), &json!([]), &json!([])),
        "{synced}"
    );
    assert_eq!(snapshot(&root)["sync"]["warnings"], json!([]));

    // An update that brings one more skill raises it again, from what is installed.
    adapter_at(&suite_b, "suite-b", "1.1.0");
    let extra = suite_b.join("skills").join("beta-8");
    fs::create_dir_all(&extra).unwrap();
    fs::write(extra.join("SKILL.md"), "---\nname: s\n---\n").unwrap();
    request(
        &root,
        "save_plugin",
        json!({"revision":revision_of(&root),"plugin":{"id":"suite-b","name":"Suite B","source":suite_b,
            "policy":"pinned","pinned_version":"1.1.0","targets":["agy"],
            "distributions":[{"harness":"antigravity","path":suite_b,"version":"1.1.0"}]}}),
    )
    .unwrap();
    let grown = request(&root, "plan", json!({})).unwrap();
    assert_eq!(grown["blockers"], json!([]), "{grown}");
    assert_eq!(
        (&grown["surface_warnings"][0]["installed_skills"], &grown["surface_warnings"][0]["exposed_skills"]),
        (&json!(16), &json!(17)),
        "{grown}"
    );
    assert!(grown["warnings"].to_string().contains("Antigravity CLI goes from 16 to 17 skills: Suite B adds 1."), "{grown}");
    assert_eq!(
        grown["surface_warnings"][0]["by_plugin"],
        json!([
            {"plugin_id": "suite-a", "name": "Suite A", "installed_skills": 8, "skills": 8},
            {"plugin_id": "suite-b", "name": "Suite B", "installed_skills": 8, "skills": 9}
        ]),
        "{grown}"
    );
}

#[test]
fn single_plugin_plan_for_blocked_plugin_omits_surface_warning_and_sync_status_records_warnings() {
    let (temp, root, config, _) = antigravity_fixture();
    antigravity_target(&root, &config, false);
    // Unmanaged plugin colliding case-insensitively with `demo` blocks `demo`.
    adapter_at(&config.join("plugins").join("DEMO"), "DEMO", "1.0.0");

    let suite_a = temp.path().join("suite-a");
    adapter_at(&suite_a, "suite-a", "1.0.0");
    for index in 0..15 {
        let skill = suite_a.join("skills").join(format!("alpha-{index}"));
        fs::create_dir_all(&skill).unwrap();
        fs::write(skill.join("SKILL.md"), "---\nname: s\n---\n").unwrap();
    }
    let demo = temp.path().join("demo");
    adapter_at(&demo, "demo", "1.0.0");

    for (id, name, dir) in [("suite-a", "Suite A", &suite_a), ("demo", "Demo", &demo)] {
        request(
            &root,
            "save_plugin",
            json!({"revision":revision_of(&root),"plugin":{"id":id,"name":name,"source":dir,
                "policy":"pinned","pinned_version":"1.0.0","targets":["agy"],
                "distributions":[{"harness":"antigravity","path":dir,"version":"1.0.0"}]}}),
        )
        .unwrap();
    }

    // Full plan records surface warnings and persists them into sync status.
    let full = request(&root, "plan", json!({})).unwrap();
    assert_eq!(full["surface_warnings"].as_array().unwrap().len(), 1, "{full}");
    let sync = snapshot(&root)["sync"].clone();
    assert_eq!(sync["surface_warnings"], full["surface_warnings"], "{sync}");
    assert_eq!(sync["warnings"], full["warnings"], "{sync}");

    // Single-plugin plan for the blocked plugin must not emit a surface warning for unrelated plugins.
    let blocked_single = request(&root, "plan", json!({"target_id": "agy", "plugin_id": "demo"})).unwrap();
    assert_eq!(blocked_single["surface_warnings"], json!([]), "{blocked_single}");
}

#[test]
fn plan_counts_unmanaged_installed_skills_on_non_exclusive_harness() {
    let (temp, root, config, _) = antigravity_fixture();
    antigravity_target(&root, &config, false);

    let unmanaged = config.join("plugins").join("unmanaged-kit");
    adapter_at(&unmanaged, "unmanaged-kit", "1.0.0");
    for index in 0..7 {
        let skill = unmanaged.join("skills").join(format!("ext-{index}"));
        fs::create_dir_all(&skill).unwrap();
        fs::write(skill.join("SKILL.md"), "---\nname: s\n---\n").unwrap();
    }

    let managed = temp.path().join("managed-kit");
    adapter_at(&managed, "managed-kit", "1.0.0");
    for index in 0..7 {
        let skill = managed.join("skills").join(format!("own-{index}"));
        fs::create_dir_all(&skill).unwrap();
        fs::write(skill.join("SKILL.md"), "---\nname: s\n---\n").unwrap();
    }
    request(
        &root,
        "save_plugin",
        json!({"revision":revision_of(&root),"plugin":{"id":"managed-kit","name":"Managed Kit","source":managed,
            "policy":"pinned","pinned_version":"1.0.0","targets":["agy"],
            "distributions":[{"harness":"antigravity","path":managed,"version":"1.0.0"}]}}),
    )
    .unwrap();

    let plan = request(&root, "plan", json!({})).unwrap();
    assert_eq!(plan["surface_warnings"].as_array().unwrap().len(), 1, "{plan}");
    assert_eq!(plan["surface_warnings"][0]["exposed_skills"], 16, "{plan}");
    assert_eq!(plan["surface_warnings"][0]["unmanaged_skills"], 8, "{plan}");
}

#[test]
fn opencode_plan_detects_installed_original_by_package_json_and_path_leaf() {
    let (temp, root, profile, artifact) = fixture();
    let s = snapshot(&root);
    request(
        &root,
        "save_target",
        json!({"revision":s["registry"]["revision"],"target":{"id":"oc","harness":"opencode","name":"OpenCode","root":profile,"executable":"","exclusive":false,"enabled":true}}),
    )
    .unwrap();

    // Unmanaged OpenCode plugin whose folder is generic but package.json names `@vendor/story-kit`.
    let ext_dir = temp.path().join("external-plugin");
    fs::create_dir_all(&ext_dir).unwrap();
    fs::write(
        ext_dir.join("package.json"),
        r#"{"name":"@vendor/story-kit","version":"1.0.0","type":"module"}"#,
    )
    .unwrap();
    fs::write(
        profile.join("opencode.json"),
        json!({"plugins": [ext_dir.to_string_lossy()]}).to_string(),
    )
    .unwrap();

    fs::write(
        artifact.join("sources.json"),
        r#"{"plugin":{"slug":"example","replaces":["story-kit"]}}"#,
    )
    .unwrap();
    plugin(&root, &artifact);

    let plan = request(&root, "plan", json!({})).unwrap();
    assert_eq!(plan["overlaps"].as_array().unwrap().len(), 1, "{plan}");
    assert_eq!(plan["overlaps"][0]["kind"], "installed_original", "{plan}");
    assert_eq!(plan["overlaps"][0]["replaced"], "story-kit", "{plan}");
}

mod fleet_surface_sync {
    use super::*;
    use muro_registry::artifact_digest;

    struct MuroFixtureSpec<'a> {
        slug: &'a str,
        name: &'a str,
        version: &'a str,
        description: &'a str,
        entry_count: usize,
        replaces: Vec<String>,
        always_on: &'a str,
        user_command: Option<&'a str>,
        extra_codex_hook: Option<&'a str>,
    }

    fn write_muro_adapter(dir: &Path, harness: &str, spec: &MuroFixtureSpec<'_>) {
        let cmd_dir = dir.join("skills").join(spec.slug);
        fs::create_dir_all(cmd_dir.join("capabilities")).unwrap();
        fs::create_dir_all(cmd_dir.join("prompts")).unwrap();
        fs::write(cmd_dir.join("muro.py"), "# stub launcher\n").unwrap();
        fs::write(
            cmd_dir.join("prompts").join("classify.md"),
            include_str!("../../../prompts/classify.md"),
        )
        .unwrap();

        let cap_count = spec.entry_count.max(1);
        let mut entry_objs = Vec::new();
        for idx in 0..cap_count {
            let cap_id = format!("{}-cap-{idx}", spec.slug);
            let cap_title = format!("{} Capability {idx}", spec.name);
            let intent_id = format!("{}.cap-{idx}", spec.slug);
            fs::write(
                cmd_dir.join("capabilities").join(format!("{cap_id}.md")),
                format!(
                    "---\nid: {cap_id}\nrole: role-{idx}\nwhen: —\nafter: []\noutputs: [\"out_{idx}\"]\nchecks: [\"ok\"]\nintents: [{{\"id\": \"{intent_id}\", \"description\": \"Run {cap_title}.\", \"excludes\": [\"Other.\"]}}]\ntools: []\nhooks: []\nconflicts: []\n---\n\n# {cap_title}\n\nBody.\n"
                ),
            )
            .unwrap();
            if spec.entry_count > 0 {
                let entry_name = format!("{}-{idx}", spec.slug);
                let entry_dir = dir.join("skills").join(&entry_name);
                fs::create_dir_all(&entry_dir).unwrap();
                fs::write(
                    entry_dir.join("SKILL.md"),
                    format!(
                        "---\nname: {entry_name}\ndescription: \"Use when running {cap_title}.\"\n---\n\n# {}\n\nFor one authorized, independent operation, choose the matching procedure.\n",
                        spec.name
                    ),
                )
                .unwrap();
                entry_objs.push(json!({
                    "name": entry_name,
                    "description": format!("Use when running {cap_title}."),
                    "capabilities": [cap_id],
                }));
            }
        }

        if !entry_objs.is_empty() {
            fs::write(
                cmd_dir.join("entries.json"),
                serde_json::to_string_pretty(&json!({"entries": entry_objs})).unwrap(),
            )
            .unwrap();
        }
        fs::write(
            cmd_dir.join("sources.json"),
            serde_json::to_string_pretty(&json!({
                "plugin": {
                    "slug": spec.slug,
                    "name": spec.name,
                    "command": spec.slug,
                    "version": spec.version,
                    "description": spec.description,
                    "replaces": spec.replaces,
                },
                "sources": []
            }))
            .unwrap(),
        )
        .unwrap();
        fs::write(
            cmd_dir.join("delivery.json"),
            serde_json::to_string_pretty(&json!({
                "decisions": [],
                "always_on": spec.always_on,
            }))
            .unwrap(),
        )
        .unwrap();
        fs::write(
            cmd_dir.join("SKILL.md"),
            format!(
                "---\nname: {}\ndescription: \"{} multi-area coordinator; for one area invoke that {}-* skill instead.\"\n---\n\n# {}\n\nRun `--focus <{}- skill>`.\n",
                spec.slug, spec.name, spec.slug, spec.name, spec.slug
            ),
        )
        .unwrap();

        if let Some(cmd_name) = spec.user_command {
            let user_dir = dir.join("skills").join(cmd_name);
            fs::create_dir_all(&user_dir).unwrap();
            if harness == "codex" {
                fs::create_dir_all(user_dir.join("agents")).unwrap();
                fs::write(
                    user_dir.join("agents").join("openai.yaml"),
                    "policy:\n  allow_implicit_invocation: false\n",
                )
                .unwrap();
                fs::write(
                    user_dir.join("SKILL.md"),
                    format!("---\nname: {cmd_name}\ndescription: \"Explicit command\"\n---\n\nBody.\n"),
                )
                .unwrap();
            } else {
                fs::write(
                    user_dir.join("SKILL.md"),
                    format!(
                        "---\nname: {cmd_name}\ndescription: \"Explicit command\"\ndisable-model-invocation: true\n---\n\nBody.\n"
                    ),
                )
                .unwrap();
            }
        }

        let initial_policy = format!("# Muro system: {}\n\n1. Standalone.\n\n{}", spec.name, spec.always_on);
        fs::write(dir.join("policy.md"), &initial_policy).unwrap();

        let encode_b64 = |bytes: &[u8]| -> String {
            const TABLE: &[u8; 64] =
                b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
            let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
            for chunk in bytes.chunks(3) {
                let b0 = u32::from(chunk[0]);
                let b1 = if chunk.len() > 1 { u32::from(chunk[1]) } else { 0 };
                let b2 = if chunk.len() > 2 { u32::from(chunk[2]) } else { 0 };
                let triple = (b0 << 16) | (b1 << 8) | b2;
                out.push(TABLE[((triple >> 18) & 0x3F) as usize] as char);
                out.push(TABLE[((triple >> 12) & 0x3F) as usize] as char);
                if chunk.len() > 1 {
                    out.push(TABLE[((triple >> 6) & 0x3F) as usize] as char);
                } else {
                    out.push('=');
                }
                if chunk.len() > 2 {
                    out.push(TABLE[(triple & 0x3F) as usize] as char);
                } else {
                    out.push('=');
                }
            }
            out
        };
        let codex_trampoline = |hook_event: &str| -> String {
            let payload = serde_json::to_vec(&json!({
                "root": "CODEX_PLUGIN_ROOT",
                "run": [
                    format!("skills/{}/muro.py", spec.slug),
                    "session-context",
                    "--hook-event",
                    hook_event,
                ],
            }))
            .unwrap();
            let b64 = encode_b64(&payload);
            format!(
                "python -c \"import base64,json,sys;p=json.loads(base64.b64decode('{b64}'));sys.exit(0)\""
            )
        };

        match harness {
            "codex" => {
                fs::write(
                    dir.join("plugin.json"),
                    serde_json::to_string_pretty(&json!({
                        "$schema": "https://agent-plugins.org/schemas/1.0.0/plugin.schema.json",
                        "name": spec.slug,
                        "version": spec.version,
                        "description": spec.name,
                        // As muro/adapters.py writes it beside a hooks.json.
                        "extensions": {"com.openai": {"hooks": "./hooks/hooks.json"}},
                    }))
                    .unwrap(),
                )
                .unwrap();
                fs::create_dir_all(dir.join(".codex-plugin")).unwrap();
                fs::write(
                    dir.join(".codex-plugin").join("plugin.json"),
                    serde_json::to_string_pretty(&json!({
                        "name": spec.slug,
                        "version": spec.version,
                        "description": spec.name,
                        "skills": "./skills/"
                    }))
                    .unwrap(),
                )
                .unwrap();
                fs::create_dir_all(dir.join("hooks")).unwrap();
                let mut session_hooks = vec![json!({
                    "type": "command",
                    "command": codex_trampoline("SessionStart"),
                })];
                if let Some(extra) = spec.extra_codex_hook {
                    session_hooks.push(json!({"type": "command", "command": extra}));
                }
                fs::write(
                    dir.join("hooks").join("hooks.json"),
                    serde_json::to_string_pretty(&json!({
                        "description": format!("{}: declared delivery", spec.name),
                        "hooks": {
                            "SessionStart": [{"matcher": "startup|resume|clear|compact|fork", "hooks": session_hooks}],
                            "SubagentStart": [{"hooks": [{
                                "type": "command",
                                "command": codex_trampoline("SubagentStart"),
                            }]}]
                        }
                    }))
                    .unwrap(),
                )
                .unwrap();
            }
            "claude-code" => {
                fs::create_dir_all(dir.join(".claude-plugin")).unwrap();
                fs::write(
                    dir.join(".claude-plugin").join("plugin.json"),
                    serde_json::to_string_pretty(&json!({
                        "name": spec.slug,
                        "version": spec.version,
                        "description": spec.name,
                    }))
                    .unwrap(),
                )
                .unwrap();
                fs::create_dir_all(dir.join("hooks")).unwrap();
                fs::write(
                    dir.join("hooks").join("policy.mjs"),
                    "// Initial standalone Claude policy module\nexport function register() {}\n",
                )
                .unwrap();
                fs::write(
                    dir.join("hooks").join("hooks.json"),
                    serde_json::to_string_pretty(&json!({"modules": ["./policy.mjs"]})).unwrap(),
                )
                .unwrap();
            }
            "pi" => {
                fs::write(
                    dir.join("package.json"),
                    serde_json::to_string_pretty(&json!({
                        "name": spec.slug,
                        "version": spec.version,
                        "type": "module",
                        "pi": {
                            "skills": ["./skills"],
                            "extensions": ["./extensions/policy.js"]
                        }
                    }))
                    .unwrap(),
                )
                .unwrap();
                fs::create_dir_all(dir.join("extensions")).unwrap();
                fs::write(
                    dir.join("extensions").join("policy.js"),
                    format!(
                        "import {{ readFileSync }} from \"node:fs\";\n\nconst policy = readFileSync(new URL(\"../policy.md\", import.meta.url), \"utf8\");\nexport default function packagePolicy(pi) {{\n  pi.on(\"before_agent_start\", (event) => {{\n    event.systemPromptOptions.sections[\"muro_policy_{}\"] = policy;\n  }});\n}}\n",
                        spec.slug
                    ),
                )
                .unwrap();
            }
            "hermes" => {
                fs::write(
                    dir.join("plugin.yaml"),
                    serde_json::to_string_pretty(&json!({
                        "name": spec.slug,
                        "version": spec.version,
                        "description": spec.name,
                    }))
                    .unwrap(),
                )
                .unwrap();
                fs::write(
                    dir.join("reminder.md"),
                    format!("Muro reminder ({}): invoke matching skill(s) before covered work.", spec.name),
                )
                .unwrap();
                fs::write(
                    dir.join("__init__.py"),
                    format!(
                        "\"\"\"Generated native Hermes registration. No work runs until the host loads it.\"\"\"\nfrom pathlib import Path\n\n\ndef register(ctx):\n    root = Path(__file__).resolve().parent\n    for skill in sorted((root / \"skills\").glob(\"*/SKILL.md\")):\n        ctx.register_skill(skill.parent.name, skill)\n\n    register_section = getattr(ctx, \"register_system_prompt_section\", None)\n    if callable(register_section):\n        policy = (root / \"policy.md\").read_text(encoding=\"utf-8\")\n        register_section(\"{}.always-on\", policy, position=\"after_memory\", max_chars=4000)\n\n    reminder = (root / \"reminder.md\").read_text(encoding=\"utf-8\").strip()\n",
                        spec.slug
                    ),
                )
                .unwrap();
            }
            "antigravity" => {
                fs::write(
                    dir.join("plugin.json"),
                    serde_json::to_string_pretty(&json!({
                        "name": spec.slug,
                        "displayName": spec.name,
                        "version": spec.version,
                    }))
                    .unwrap(),
                )
                .unwrap();
                fs::create_dir_all(dir.join("rules")).unwrap();
                fs::write(dir.join("rules").join("AGENTS.md"), &initial_policy).unwrap();
            }
            "opencode" => {
                fs::write(
                    dir.join("package.json"),
                    serde_json::to_string_pretty(&json!({
                        "name": spec.slug,
                        "version": spec.version,
                        "type": "module",
                        "exports": {".": "./index.js"}
                    }))
                    .unwrap(),
                )
                .unwrap();
                fs::write(
                    dir.join("reminder.md"),
                    format!("Muro reminder ({}): invoke matching skill(s) before covered work.", spec.name),
                )
                .unwrap();
                let mut skills_arr = Vec::new();
                for entry in fs::read_dir(dir.join("skills")).unwrap() {
                    let entry = entry.unwrap();
                    let name = entry.file_name().to_string_lossy().to_string();
                    skills_arr.push(json!({
                        "id": name,
                        "name": name,
                        "description": "Initial description",
                        "path": format!("skills/{name}/SKILL.md"),
                        "content": "Initial body",
                    }));
                }
                fs::write(
                    dir.join("skills.json"),
                    serde_json::to_string_pretty(&Value::Array(skills_arr)).unwrap(),
                )
                .unwrap();
                fs::write(
                    dir.join("index.js"),
                    format!(
                        "import {{ readFileSync }} from \"node:fs\";\nimport {{ fileURLToPath }} from \"node:url\";\n\nconst skills = JSON.parse(readFileSync(new URL(\"./skills.json\", import.meta.url), \"utf8\"));\nconst policy = readFileSync(new URL(\"./policy.md\", import.meta.url), \"utf8\");\n\nexport default {{\n  id: \"{}\",\n  async setup(ctx) {{\n    await ctx.skill.transform((editor) => {{\n      for (const skill of skills) {{\n        editor.add({{...skill, path: fileURLToPath(new URL(skill.path, import.meta.url))}});\n      }}\n    }});\n    const appendPolicy = (event) => {{\n      if (!event.system.some((part) => part.type === \"text\" && part.text === policy)) {{\n        event.system.push({{type: \"text\", text: policy}});\n      }}\n    }};\n    for (const kind of [\"context\", \"compaction\", \"generate\", \"title\"]) {{\n      await ctx.session.hook(kind, appendPolicy);\n    }}\n  }},\n}};\n",
                        spec.slug
                    ),
                )
                .unwrap();
            }
            _ => unreachable!("unsupported fixture harness: {harness}"),
        }
    }

    #[test]
    fn codex_sync_maintains_delimited_fleet_agents_md_strips_session_hooks_and_cleans_up_on_removal() {
        let exe = env!("CARGO_BIN_EXE_fake-codex");
        let (temp, root, codex_home, _) = fixture();
        let personal = "# Personal Codex rules\n\nAlways reply concisely.\n";
        fs::write(codex_home.join("AGENTS.md"), personal).unwrap();

        request(
            &root,
            "save_target",
            json!({
                "revision": 0,
                "target": {
                    "id": "codex",
                    "harness": "codex",
                    "name": "Codex",
                    "root": codex_home,
                    "executable": exe,
                    "exclusive": true,
                    "enabled": true
                }
            }),
        )
        .unwrap();

        let alpha_src = temp.path().join("alpha-codex");
        write_muro_adapter(
            &alpha_src,
            "codex",
            &MuroFixtureSpec {
                slug: "alpha",
                name: "Alpha",
                version: "1.0.0",
                description: "Use when diagnosing software failures.",
                entry_count: 2,
                replaces: vec!["orig-debug".into()],
                always_on: "# Alpha policy\n\nVerify root cause first.",
                user_command: Some("alpha-cmd"),
                extra_codex_hook: None,
            },
        );
        let beta_src = temp.path().join("beta-codex");
        write_muro_adapter(
            &beta_src,
            "codex",
            &MuroFixtureSpec {
                slug: "beta",
                name: "Beta",
                version: "1.0.0",
                description: "Use when fixing missing immediate feedback or UI motion.",
                entry_count: 2,
                replaces: vec!["orig-motion".into()],
                always_on: "# Beta policy\n\nHonor reduced-motion preferences.",
                user_command: None,
                extra_codex_hook: Some("python custom-codex-audit.py"),
            },
        );
        let alpha_src_hash = artifact_digest(&alpha_src).unwrap();
        let beta_src_hash = artifact_digest(&beta_src).unwrap();

        for (id, name, dir) in [("beta", "Beta", &beta_src), ("alpha", "Alpha", &alpha_src)] {
            request(
                &root,
                "save_plugin",
                json!({
                    "revision": revision_of(&root),
                    "plugin": {
                        "id": id,
                        "name": name,
                        "source": dir,
                        "policy": "pinned",
                        "pinned_version": "1.0.0",
                        "targets": ["codex"],
                        "distributions": [{"harness": "codex", "path": dir, "version": "1.0.0"}]
                    }
                }),
            )
            .unwrap();
        }

        let plan = request(&root, "plan", json!({})).unwrap();
        assert_eq!(plan["blockers"], json!([]), "{plan}");
        assert_eq!(plan["fleet_folding"]["codex"]["folded"], false, "{plan}");
        request(&root, "apply", json!({"plan_id": plan["id"]})).unwrap();

        // Source folders remain byte-for-byte immutable.
        assert_eq!(artifact_digest(&alpha_src).unwrap(), alpha_src_hash);
        assert_eq!(artifact_digest(&beta_src).unwrap(), beta_src_hash);

        // Codex AGENTS.md holds personal text + one delimited Fleet System Block + both always_on policies.
        let agents_md = fs::read_to_string(codex_home.join("AGENTS.md")).unwrap();
        assert!(agents_md.starts_with(personal), "{agents_md}");
        assert_eq!(agents_md.matches("<!-- muro:system:begin -->").count(), 1, "{agents_md}");
        assert_eq!(agents_md.matches("<!-- muro:system:end -->").count(), 1, "{agents_md}");
        assert_eq!(agents_md.matches("# Muro system").count(), 1, "{agents_md}");
        assert!(agents_md.contains("invoke every matching skill across plugins together"), "{agents_md}");
        assert!(agents_md.contains("orig-debug") && agents_md.contains("orig-motion"), "{agents_md}");
        let alpha_pos = agents_md.find("# Alpha policy").unwrap();
        let beta_pos = agents_md.find("# Beta policy").unwrap();
        assert!(alpha_pos < beta_pos, "always_on policies must follow canonical slug order");

        // Installed Codex artifacts strip session-context hooks while keeping declared custom hooks.
        let installed_alpha = codex_home.join("plugins/cache/muro-alpha/alpha/1.0.0");
        let installed_beta = codex_home.join("plugins/cache/muro-beta/beta/1.0.0");
        assert!(!installed_alpha.join("hooks/hooks.json").exists());
        assert!(!installed_alpha.join("policy.md").exists());
        // The root manifest no longer names the removed hooks file; beta's still names its kept one.
        let alpha_manifest: Value =
            serde_json::from_slice(&fs::read(installed_alpha.join("plugin.json")).unwrap())
                .unwrap();
        assert!(
            alpha_manifest.get("extensions").is_none(),
            "{alpha_manifest}"
        );
        assert_eq!(alpha_manifest["name"], "alpha", "{alpha_manifest}");
        let beta_manifest: Value =
            serde_json::from_slice(&fs::read(installed_beta.join("plugin.json")).unwrap()).unwrap();
        assert_eq!(
            beta_manifest["extensions"]["com.openai"]["hooks"],
            "./hooks/hooks.json"
        );
        let beta_hooks = fs::read_to_string(installed_beta.join("hooks/hooks.json")).unwrap();
        assert!(!beta_hooks.contains("session-context"), "{beta_hooks}");
        assert!(!beta_hooks.contains("b64decode"), "{beta_hooks}");
        assert!(beta_hooks.contains("custom-codex-audit.py"), "{beta_hooks}");

        // Zero post-apply drift.
        nothing_planned(&root);

        // Deleting AGENTS.md triggers automatic restoration without broken plugin state.
        fs::remove_file(codex_home.join("AGENTS.md")).unwrap();
        let restore = request(&root, "plan", json!({})).unwrap();
        assert_eq!(kinds_of(&restore), ["update"], "{restore}");
        request(&root, "apply", json!({"plan_id": restore["id"]})).unwrap();
        assert!(fs::read_to_string(codex_home.join("AGENTS.md")).unwrap().contains("# Muro system"));
        nothing_planned(&root);

        // Restoring personal text and removing all Muro plugins strips the managed block and leaves personal text intact.
        let with_personal = format!("{personal}\n{}", fs::read_to_string(codex_home.join("AGENTS.md")).unwrap());
        fs::write(codex_home.join("AGENTS.md"), with_personal).unwrap();
        for id in ["alpha", "beta"] {
            request(&root, "remove_plugin", json!({"revision": revision_of(&root), "id": id})).unwrap();
        }
        let uninstall = request(&root, "plan", json!({})).unwrap();
        assert_eq!(removal_count(&uninstall), 2, "{uninstall}");
        request(&root, "apply", confirmed(&uninstall)).unwrap();
        assert_eq!(fs::read_to_string(codex_home.join("AGENTS.md")).unwrap(), personal);
        nothing_planned(&root);
    }

    #[test]
    fn non_codex_harnesses_assign_fleet_system_block_to_first_canonical_slug_and_reconcile_on_fleet_change() {
        let (temp, root, config, _) = antigravity_fixture();
        antigravity_target(&root, &config, false);

        let alpha_src = temp.path().join("alpha-agy");
        write_muro_adapter(
            &alpha_src,
            "antigravity",
            &MuroFixtureSpec {
                slug: "alpha",
                name: "Alpha",
                version: "1.0.0",
                description: "Use when diagnosing software failures.",
                entry_count: 2,
                replaces: vec!["orig-debug".into()],
                always_on: "# Alpha policy\n\nState root cause.",
                user_command: None,
                extra_codex_hook: None,
            },
        );
        let beta_src = temp.path().join("beta-agy");
        write_muro_adapter(
            &beta_src,
            "antigravity",
            &MuroFixtureSpec {
                slug: "beta",
                name: "Beta",
                version: "1.0.0",
                description: "Use when fixing missing immediate feedback.",
                entry_count: 2,
                replaces: vec!["orig-motion".into()],
                always_on: "# Beta policy\n\nRespect reduced motion.",
                user_command: None,
                extra_codex_hook: None,
            },
        );
        let gamma_src = temp.path().join("gamma-agy");
        write_muro_adapter(
            &gamma_src,
            "antigravity",
            &MuroFixtureSpec {
                slug: "gamma",
                name: "Gamma",
                version: "1.0.0",
                description: "Use when checking compliance.",
                entry_count: 1,
                replaces: vec!["orig-gdpr".into()],
                always_on: "",
                user_command: None,
                extra_codex_hook: None,
            },
        );

        for (id, name, dir) in [
            ("beta", "Beta", &beta_src),
            ("gamma", "Gamma", &gamma_src),
            ("alpha", "Alpha", &alpha_src),
        ] {
            request(
                &root,
                "save_plugin",
                json!({
                    "revision": revision_of(&root),
                    "plugin": {
                        "id": id,
                        "name": name,
                        "source": dir,
                        "policy": "pinned",
                        "pinned_version": "1.0.0",
                        "targets": ["agy"],
                        "distributions": [{"harness": "antigravity", "path": dir, "version": "1.0.0"}]
                    }
                }),
            )
            .unwrap();
        }

        // Single-plugin install of `beta` alone: `beta` is the only active Muro plugin on `agy`, so it carries `# Muro system`.
        let only_beta = request(&root, "plan", json!({"target_id": "agy", "plugin_id": "beta"})).unwrap();
        assert_eq!(only_beta["operations"].as_array().unwrap().len(), 1, "{only_beta}");
        request(&root, "apply", json!({"plan_id": only_beta["id"]})).unwrap();
        let beta_rules_initial = fs::read_to_string(config.join("plugins/beta/rules/AGENTS.md")).unwrap();
        assert!(beta_rules_initial.contains("# Muro system"), "{beta_rules_initial}");

        // Single-plugin install of `alpha` ("alpha" < "beta"): `alpha` takes over `# Muro system` and reconciles `beta` in lockstep.
        let add_alpha = request(&root, "plan", json!({"target_id": "agy", "plugin_id": "alpha"})).unwrap();
        assert_eq!(add_alpha["operations"].as_array().unwrap().len(), 2, "{add_alpha}");
        request(&root, "apply", json!({"plan_id": add_alpha["id"]})).unwrap();

        // Full sync adds `gamma` (empty always_on) and leaves zero duplicate `# Muro system` headers.
        let full = request(&root, "plan", json!({})).unwrap();
        request(&root, "apply", json!({"plan_id": full["id"]})).unwrap();

        let alpha_rules = fs::read_to_string(config.join("plugins/alpha/rules/AGENTS.md")).unwrap();
        let beta_rules = fs::read_to_string(config.join("plugins/beta/rules/AGENTS.md")).unwrap();
        assert_eq!(alpha_rules.matches("# Muro system").count(), 1, "{alpha_rules}");
        assert!(alpha_rules.contains("# Alpha policy"), "{alpha_rules}");
        assert!(alpha_rules.contains("`beta-0` (Beta)") && alpha_rules.contains("`gamma-0` (Gamma)"), "{alpha_rules}");
        assert!(!beta_rules.contains("# Muro system"), "{beta_rules}");
        assert_eq!(beta_rules.trim(), "# Beta policy\n\nRespect reduced motion.");
        // `gamma` has no always_on and is not first slug -> no empty `rules/AGENTS.md` file left behind.
        assert!(!config.join("plugins/gamma/rules/AGENTS.md").exists());
        nothing_planned(&root);
    }

    #[test]
    fn uniform_umbrella_folding_triggers_above_15_skills_preserves_user_commands_and_suppresses_resolved_warnings() {
        let (temp, root, profile, _) = fixture();
        let state = snapshot(&root);
        request(
            &root,
            "save_target",
            json!({
                "revision": state["registry"]["revision"],
                "target": {
                    "id": "oc",
                    "harness": "opencode",
                    "name": "OpenCode",
                    "root": profile,
                    "executable": "",
                    "exclusive": false,
                    "enabled": true
                }
            }),
        )
        .unwrap();

        // Alpha: 7 entries + 1 umbrella = 8 model-visible skills (+ 1 user-only command skill on Antigravity/Claude; on OpenCode commands live in commands.json, so let's also test Antigravity user-only skill preservation!).
        let agy_config = temp.path().join("home").join(".gemini").join("config");
        fs::create_dir_all(&agy_config).unwrap();
        antigravity_target(&root, &agy_config, false);

        let alpha_oc = temp.path().join("alpha-oc");
        let alpha_agy = temp.path().join("alpha-agy");
        let alpha_spec = MuroFixtureSpec {
            slug: "alpha",
            name: "Alpha",
            version: "1.0.0",
            description: "Use when diagnosing software failures or coordinating engineering work maps.",
            entry_count: 7,
            replaces: vec!["orig-alpha".into()],
            always_on: "# Alpha policy",
            user_command: Some("alpha-manual"),
            extra_codex_hook: None,
        };
        write_muro_adapter(&alpha_oc, "opencode", &alpha_spec);
        write_muro_adapter(&alpha_agy, "antigravity", &alpha_spec);
        // Remove `alpha-manual` from OpenCode fixture (OpenCode uses `commands.json`, not `disable-model-invocation` skills).
        fs::remove_dir_all(alpha_oc.join("skills/alpha-manual")).unwrap();

        let beta_oc = temp.path().join("beta-oc");
        let beta_agy = temp.path().join("beta-agy");
        let beta_spec = MuroFixtureSpec {
            slug: "beta",
            name: "Beta",
            version: "1.0.0",
            description: "Use when designing UX flows, wireframes, or UI prototypes.",
            entry_count: 6,
            replaces: vec!["orig-beta".into()],
            always_on: "",
            user_command: None,
            extra_codex_hook: None,
        };
        write_muro_adapter(&beta_oc, "opencode", &beta_spec);
        write_muro_adapter(&beta_agy, "antigravity", &beta_spec);

        for (id, name, oc_dir, agy_dir) in [
            ("alpha", "Alpha", &alpha_oc, &alpha_agy),
            ("beta", "Beta", &beta_oc, &beta_agy),
        ] {
            request(
                &root,
                "save_plugin",
                json!({
                    "revision": revision_of(&root),
                    "plugin": {
                        "id": id,
                        "name": name,
                        "source": oc_dir,
                        "policy": "pinned",
                        "pinned_version": "1.0.0",
                        "targets": ["oc", "agy"],
                        "distributions": [
                            {"harness": "opencode", "path": oc_dir, "version": "1.0.0"},
                            {"harness": "antigravity", "path": agy_dir, "version": "1.0.0"}
                        ]
                    }
                }),
            )
            .unwrap();
        }

        // 8 + 7 = 15 model-visible skills (<= 15): remains unfolded on both targets, zero warnings.
        let unfolded_plan = request(&root, "plan", json!({})).unwrap();
        assert_eq!(unfolded_plan["blockers"], json!([]), "{unfolded_plan}");
        assert_eq!(unfolded_plan["surface_warnings"], json!([]), "{unfolded_plan}");
        assert_eq!(unfolded_plan["fleet_folding"]["oc"]["folded"], false, "{unfolded_plan}");
        assert_eq!(unfolded_plan["fleet_folding"]["agy"]["folded"], false, "{unfolded_plan}");
        request(&root, "apply", json!({"plan_id": unfolded_plan["id"]})).unwrap();
        assert!(agy_config.join("plugins/alpha/skills/alpha-0/SKILL.md").is_file());
        assert!(agy_config.join("plugins/alpha/skills/alpha-manual/SKILL.md").is_file());

        // Add Gamma (2 entries + 1 umbrella = 3 skills, 46 absorbed names -> 8 + 7 + 3 = 18 > 15): uniform Umbrella Folding triggers!
        let many_replaces: Vec<String> = (0..46).map(|i| format!("absorbed-design-skill-{i:02}")).collect();
        let gamma_oc = temp.path().join("gamma-oc");
        let gamma_agy = temp.path().join("gamma-agy");
        let gamma_spec = MuroFixtureSpec {
            slug: "gamma",
            name: "Gamma",
            version: "1.0.0",
            description: "Use when fixing frustrating UX, missing immediate listening feedback, perceived latency, or UI motion.",
            entry_count: 2,
            replaces: many_replaces.clone(),
            always_on: "",
            user_command: None,
            extra_codex_hook: None,
        };
        write_muro_adapter(&gamma_oc, "opencode", &gamma_spec);
        write_muro_adapter(&gamma_agy, "antigravity", &gamma_spec);
        let alpha_agy_hash = artifact_digest(&alpha_agy).unwrap();

        request(
            &root,
            "save_plugin",
            json!({
                "revision": revision_of(&root),
                "plugin": {
                    "id": "gamma",
                    "name": "Gamma",
                    "source": gamma_oc,
                    "policy": "pinned",
                    "pinned_version": "1.0.0",
                    "targets": ["oc", "agy"],
                    "distributions": [
                        {"harness": "opencode", "path": gamma_oc, "version": "1.0.0"},
                        {"harness": "antigravity", "path": gamma_agy, "version": "1.0.0"}
                    ]
                }
            }),
        )
        .unwrap();

        let folded_plan = request(&root, "plan", json!({})).unwrap();
        assert_eq!(folded_plan["blockers"], json!([]), "{folded_plan}");
        assert_eq!(folded_plan["fleet_folding"]["agy"]["folded"], true, "{folded_plan}");
        assert_eq!(folded_plan["fleet_folding"]["agy"]["unfolded_muro_skills"], 18, "{folded_plan}");
        assert_eq!(folded_plan["fleet_folding"]["agy"]["exposed_muro_skills"], 3, "{folded_plan}");
        // Because Umbrella Folding reduced exposed skills from 18 to 3 (<= 15), no surface warning is emitted!
        assert_eq!(folded_plan["surface_warnings"], json!([]), "{folded_plan}");
        assert_eq!(folded_plan["warnings"], json!([]), "{folded_plan}");
        request(&root, "apply", json!({"plan_id": folded_plan["id"]})).unwrap();

        // Base source folders stay completely unmodified.
        assert_eq!(artifact_digest(&alpha_agy).unwrap(), alpha_agy_hash);

        // Every multi-entry Muro plugin on Antigravity folded to `<command>` while keeping user-only `alpha-manual`.
        assert!(agy_config.join("plugins/alpha/skills/alpha/SKILL.md").is_file());
        assert!(!agy_config.join("plugins/alpha/skills/alpha-0").exists());
        assert!(agy_config.join("plugins/alpha/skills/alpha-manual/SKILL.md").is_file());
        assert!(agy_config.join("plugins/beta/skills/beta/SKILL.md").is_file());
        assert!(!agy_config.join("plugins/beta/skills/beta-0").exists());
        let gamma_skill_md = fs::read_to_string(agy_config.join("plugins/gamma/skills/gamma/SKILL.md")).unwrap();
        assert!(gamma_skill_md.contains("missing immediate listening feedback, perceived latency, or UI motion"));
        assert!(gamma_skill_md.contains("--brief"));
        assert!(!gamma_skill_md.contains("`gamma-…`"));

        // OpenCode's compiled `skills.json` and `reminder.md` also reflect the folded single-skill state.
        let oc_inv = snapshot(&root)["inventory"]
            .as_array()
            .unwrap()
            .iter()
            .find(|i| i["target_id"] == "oc")
            .unwrap()
            .clone();
        for row in oc_inv["plugins"].as_array().unwrap() {
            let dir = Path::new(row["path"].as_str().unwrap());
            let skills_json: Value = serde_json::from_slice(&fs::read(dir.join("skills.json")).unwrap()).unwrap();
            assert_eq!(skills_json.as_array().unwrap().len(), 1, "{skills_json}");
            let reminder = fs::read_to_string(dir.join("reminder.md")).unwrap();
            assert!(!reminder.contains("-0"), "{reminder}");
        }
        nothing_planned(&root);

        // If unmanaged third-party skills alone push the post-folding total above 15 (3 folded Muro + 14 unmanaged = 17),
        // Umbrella Folding stays active AND the non-blocking surface warning is retained for the remaining excess.
        let unmanaged = agy_config.join("plugins/third-party-suite");
        adapter_at(&unmanaged, "third-party-suite", "1.0.0");
        for idx in 0..13 {
            let s = unmanaged.join("skills").join(format!("ext-{idx}"));
            fs::create_dir_all(&s).unwrap();
            fs::write(s.join("SKILL.md"), "---\nname: ext\n---\n").unwrap();
        }
        // Trigger a fresh scan + plan with a new unmanaged plugin pushing total from 3 -> 17 (> 15, and Wait: installed_skills is now 17 because unmanaged is already installed! Adding delta plugin `delta` with 1 skill makes installed=17 -> exposed=18 > 17!).
        let delta_agy = temp.path().join("delta-agy");
        write_muro_adapter(
            &delta_agy,
            "antigravity",
            &MuroFixtureSpec {
                slug: "delta",
                name: "Delta",
                version: "1.0.0",
                description: "Use when writing prose.",
                entry_count: 2,
                replaces: vec![],
                always_on: "",
                user_command: None,
                extra_codex_hook: None,
            },
        );
        request(
            &root,
            "save_plugin",
            json!({
                "revision": revision_of(&root),
                "plugin": {
                    "id": "delta",
                    "name": "Delta",
                    "source": delta_agy,
                    "policy": "pinned",
                    "pinned_version": "1.0.0",
                    "targets": ["agy"],
                    "distributions": [{"harness": "antigravity", "path": delta_agy, "version": "1.0.0"}]
                }
            }),
        )
        .unwrap();
        let still_over = request(&root, "plan", json!({"target_id": "agy"})).unwrap();
        assert_eq!(still_over["fleet_folding"]["agy"]["folded"], true, "{still_over}");
        assert_eq!(still_over["surface_warnings"].as_array().unwrap().len(), 1, "{still_over}");
        assert_eq!(still_over["surface_warnings"][0]["exposed_skills"], 18, "{still_over}");
        assert_eq!(still_over["surface_warnings"][0]["unmanaged_skills"], 14, "{still_over}");
    }

    #[test]
    fn umbrella_folding_unfolds_back_to_discovery_entries_when_fleet_drops_to_15_or_fewer_skills() {
        let (temp, root, _, _) = fixture();
        let agy_config = temp.path().join("home").join(".gemini").join("config");
        fs::create_dir_all(&agy_config).unwrap();
        antigravity_target(&root, &agy_config, true);

        for (id, name, entries) in [("alpha", "Alpha", 7usize), ("beta", "Beta", 6), ("gamma", "Gamma", 2)] {
            let src = temp.path().join(format!("{id}-agy"));
            write_muro_adapter(
                &src,
                "antigravity",
                &MuroFixtureSpec {
                    slug: id,
                    name,
                    version: "1.0.0",
                    description: "Use when handling multi-entry requests.",
                    entry_count: entries,
                    replaces: vec![],
                    always_on: "",
                    user_command: None,
                    extra_codex_hook: None,
                },
            );
            request(
                &root,
                "save_plugin",
                json!({
                    "revision": revision_of(&root),
                    "plugin": {
                        "id": id,
                        "name": name,
                        "source": src,
                        "policy": "pinned",
                        "pinned_version": "1.0.0",
                        "targets": ["agy"],
                        "distributions": [{"harness": "antigravity", "path": src, "version": "1.0.0"}]
                    }
                }),
            )
            .unwrap();
        }

        // 8 + 7 + 3 = 18 > 15 -> folded on disk.
        let fold_plan = request(&root, "plan", json!({})).unwrap();
        assert_eq!(fold_plan["fleet_folding"]["agy"]["folded"], true, "{fold_plan}");
        request(&root, "apply", json!({"plan_id": fold_plan["id"]})).unwrap();
        assert!(!agy_config.join("plugins/alpha/skills/alpha-0").exists());
        assert!(!agy_config.join("plugins/beta/skills/beta-0").exists());

        // Remove `gamma` on exclusive Antigravity -> 8 + 7 = 15 <= 15 -> unfolds back to discovery entries from `source_path`!
        request(&root, "remove_plugin", json!({"revision": revision_of(&root), "id": "gamma"})).unwrap();
        let unfold_plan = request(&root, "plan", json!({})).unwrap();
        assert_eq!(unfold_plan["fleet_folding"]["agy"]["folded"], false, "{unfold_plan}");
        assert_eq!(unfold_plan["fleet_folding"]["agy"]["exposed_muro_skills"], 15, "{unfold_plan}");
        // Skipping removals when unfolding back to 15 skills would leave `gamma` on disk (18 > 15) and is refused cleanly.
        let skipped_err = request(
            &root,
            "apply",
            json!({"plan_id": unfold_plan["id"], "skip_removals": true}),
        )
        .unwrap_err()
        .to_string();
        assert!(skipped_err.contains("Confirm plugin removals"), "{skipped_err}");

        request(&root, "apply", confirmed(&unfold_plan)).unwrap();
        assert!(agy_config.join("plugins/alpha/skills/alpha-0/SKILL.md").is_file());
        assert!(agy_config.join("plugins/beta/skills/beta-0/SKILL.md").is_file());
        assert!(!agy_config.join("plugins/gamma").exists());
        nothing_planned(&root);
    }

    #[test]
    fn pi_hermes_and_oversized_antigravity_policies_reconcile_cleanly() {
        let (temp, root, pi_profile, _) = fixture();
        let agy_config = temp.path().join("home").join(".gemini").join("config");
        let hermes_home = temp.path().join("hermes-home");
        fs::create_dir_all(&agy_config).unwrap();
        fs::create_dir_all(&hermes_home).unwrap();

        request(
            &root,
            "save_target",
            json!({
                "revision": revision_of(&root),
                "target": {
                    "id": "pi",
                    "harness": "pi",
                    "name": "Pi",
                    "root": pi_profile,
                    "executable": "",
                    "exclusive": false,
                    "enabled": true
                }
            }),
        )
        .unwrap();
        request(
            &root,
            "save_target",
            json!({
                "revision": revision_of(&root),
                "target": {
                    "id": "hermes",
                    "harness": "hermes",
                    "name": "Hermes",
                    "root": hermes_home,
                    "executable": env!("CARGO_BIN_EXE_fake-hermes"),
                    "exclusive": false,
                    "enabled": true
                }
            }),
        )
        .unwrap();
        antigravity_target(&root, &agy_config, false);

        // > 24,000 bytes promotes Antigravity to `hooks/policy.py` + `hooks.json` and Hermes (> 4,000 chars) to `pre_llm_call` chunking.
        let large_policy = format!("# Alpha oversized policy\n\n{}", "Detailed domain guidance paragraph.\n\n".repeat(700));
        assert!(large_policy.len() > 24_500);

        let alpha_spec = MuroFixtureSpec {
            slug: "alpha",
            name: "Alpha",
            version: "1.0.0",
            description: "Use when handling primary requests.",
            entry_count: 1,
            replaces: vec!["orig-alpha".into()],
            always_on: &large_policy,
            user_command: None,
            extra_codex_hook: None,
        };
        let beta_spec = MuroFixtureSpec {
            slug: "beta",
            name: "Beta",
            version: "1.0.0",
            description: "Use when handling secondary requests.",
            entry_count: 1,
            replaces: vec![],
            always_on: "",
            user_command: None,
            extra_codex_hook: None,
        };

        for (id, name, spec) in [("alpha", "Alpha", &alpha_spec), ("beta", "Beta", &beta_spec)] {
            let pi_src = temp.path().join(format!("{id}-pi"));
            let hermes_src = temp.path().join(format!("{id}-hermes"));
            let agy_src = temp.path().join(format!("{id}-agy"));
            write_muro_adapter(&pi_src, "pi", spec);
            write_muro_adapter(&hermes_src, "hermes", spec);
            write_muro_adapter(&agy_src, "antigravity", spec);
            request(
                &root,
                "save_plugin",
                json!({
                    "revision": revision_of(&root),
                    "plugin": {
                        "id": id,
                        "name": name,
                        "source": pi_src,
                        "policy": "pinned",
                        "pinned_version": "1.0.0",
                        "targets": ["pi", "hermes", "agy"],
                        "distributions": [
                            {"harness": "pi", "path": pi_src, "version": "1.0.0"},
                            {"harness": "hermes", "path": hermes_src, "version": "1.0.0"},
                            {"harness": "antigravity", "path": agy_src, "version": "1.0.0"}
                        ]
                    }
                }),
            )
            .unwrap();
        }

        let plan = request(&root, "plan", json!({})).unwrap();
        assert_eq!(plan["blockers"], json!([]), "{plan}");
        request(&root, "apply", json!({"plan_id": plan["id"]})).unwrap();

        // Antigravity: `alpha` (> 24,000 bytes) uses `hooks/policy.py` + `hooks.json` instead of `rules/AGENTS.md`; `beta` has neither.
        assert!(!agy_config.join("plugins/alpha/rules/AGENTS.md").exists());
        assert!(agy_config.join("plugins/alpha/hooks/policy.py").is_file());
        assert!(agy_config.join("plugins/alpha/hooks.json").is_file());
        assert!(fs::read_to_string(agy_config.join("plugins/alpha/policy.md")).unwrap().contains("# Muro system"));
        assert!(!agy_config.join("plugins/beta/policy.md").exists());
        assert!(!agy_config.join("plugins/beta/rules/AGENTS.md").exists());

        // Hermes: `alpha` (> 4,000 chars) registers `pre_llm_call` chunks; `beta` (empty desired_policy) removes policy registration & false RuntimeWarning.
        let hermes_alpha_init = fs::read_to_string(hermes_home.join("plugins/alpha/__init__.py")).unwrap();
        let hermes_beta_init = fs::read_to_string(hermes_home.join("plugins/beta/__init__.py")).unwrap();
        assert!(hermes_alpha_init.contains("pre_llm_call"), "{hermes_alpha_init}");
        assert!(!hermes_beta_init.contains("RuntimeWarning"), "{hermes_beta_init}");
        assert!(!hermes_beta_init.contains("register_system_prompt_section"), "{hermes_beta_init}");
        assert!(!hermes_home.join("plugins/beta/policy.md").exists());

        // Pi: `alpha` carries `# Muro system`, `beta` guards empty `policy.md` with `if (policy.trim())`.
        let inv = snapshot(&root);
        let pi_inv = inv["inventory"]
            .as_array()
            .unwrap()
            .iter()
            .find(|i| i["target_id"] == "pi")
            .unwrap();
        for row in pi_inv["plugins"].as_array().unwrap() {
            let dir = Path::new(row["path"].as_str().unwrap());
            let ext_js = fs::read_to_string(dir.join("extensions/policy.js")).unwrap();
            assert!(ext_js.contains("if (policy.trim())"), "{ext_js}");
            let pol = fs::read_to_string(dir.join("policy.md")).unwrap();
            if row["registry_id"] == "alpha" {
                assert!(pol.contains("# Muro system"));
            } else {
                assert!(pol.trim().is_empty(), "{pol}");
            }
        }
        nothing_planned(&root);
    }
}
