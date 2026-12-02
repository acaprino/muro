//! The plugins a harness did not let Muro replace because one of its running sessions had their folder in
//! use (`native::InUse`), and the sessions Muro waits for. While one of them runs, a plan holds the
//! plugin's operation back as a blocker instead of trying it again: an automatic sync then applies the
//! rest and says why that one waits (the owner, 2026-12-02: "deve essere muro a farmele sapere queste
//! cose"). The record lives in `holds.json` of the data folder, by target and plugin.
use crate::{native, storage::*};
use anyhow::Result;
use serde_json::{Value, json};
use std::{
    collections::{BTreeMap, BTreeSet},
    path::Path,
};

const FILE: &str = "holds.json";

fn key(target_id: &str, plugin_id: &str) -> String {
    format!("{target_id}/{plugin_id}")
}

/// Every hold recorded; none when the file is missing.
pub fn read(root: &Path) -> Result<Value> {
    optional(&root.join(FILE))
}

/// Records that `op`'s plugin is in use on its target by the sessions `busy` names. With no session
/// there is nothing to wait for, and nothing is recorded.
pub fn record(root: &Path, op: &Value, busy: &native::InUse) -> Result<()> {
    if busy.sessions.is_empty() || busy.image.is_empty() {
        return Ok(());
    }
    let (tid, pid) = (str_field(op, "target_id")?, str_field(op, "plugin_id")?);
    let mut holds = read(root)?;
    if !holds.is_object() {
        holds = json!({});
    }
    let sessions: Vec<Value> = busy
        .sessions
        .iter()
        .map(|s| json!({"pid":s.pid,"projects":s.projects}))
        .collect();
    holds[key(tid, pid)] = json!({"target_id":tid,"plugin_id":pid,"plugin":busy.plugin,
        "image":busy.image,"sessions":sessions});
    write(&root.join(FILE), &holds)
}

/// Forgets the hold of `op`'s plugin on its target once an operation of it went through.
pub fn release(root: &Path, op: &Value) -> Result<()> {
    let path = root.join(FILE);
    let (Some(tid), Some(pid)) = (op["target_id"].as_str(), op["plugin_id"].as_str()) else {
        return Ok(());
    };
    if !path.exists() {
        return Ok(());
    }
    let mut holds = read(root)?;
    if holds.as_object_mut().and_then(|h| h.remove(&key(tid, pid))).is_some() {
        write(&path, &holds)?;
    }
    Ok(())
}

/// The plugins held on the target `target_id` now, each `(plugin_id, reason)`: those recorded with a
/// session that is still running. Windows is asked only when the target has a hold.
pub fn live(holds: &Value, target_id: &str) -> Vec<(String, String)> {
    let mut running: BTreeMap<String, BTreeSet<u32>> = BTreeMap::new();
    let mut held = vec![];
    for hold in holds.as_object().into_iter().flat_map(|h| h.values()) {
        let (Some(plugin_id), Some(plugin), Some(image)) =
            (hold["plugin_id"].as_str(), hold["plugin"].as_str(), hold["image"].as_str())
        else {
            continue;
        };
        if hold["target_id"] != target_id {
            continue;
        }
        let alive = running
            .entry(image.to_owned())
            .or_insert_with(|| native::running(image));
        let sessions: Vec<native::Session> = hold["sessions"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|s| {
                let pid = u32::try_from(s["pid"].as_u64()?).ok()?;
                let projects = s["projects"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .filter_map(Value::as_str)
                    .map(String::from)
                    .collect();
                alive.contains(&pid).then_some(native::Session { pid, projects })
            })
            .collect();
        if !sessions.is_empty() {
            held.push((plugin_id.to_owned(), native::held(plugin, &sessions)));
        }
    }
    held
}
