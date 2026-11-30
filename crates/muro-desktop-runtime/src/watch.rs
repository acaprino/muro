//! Lightweight stdlib filesystem watcher for continuous realtime sync: hashes metadata of
//! enabled harness configuration roots and tracked `.mp` project files without extra crate
//! dependencies or registry writer locks.
use serde_json::Value;
use std::{
    collections::{BTreeSet, hash_map::DefaultHasher},
    fs,
    hash::{Hash, Hasher},
    path::{Path, PathBuf},
    time::UNIX_EPOCH,
};

/// Subdirectories inside a harness configuration root whose direct entries reflect plugin changes.
const WATCHED_SUBDIRS: [&str; 5] = ["plugins", "skills", "extensions", "marketplaces", "cache"];

/// Collects the local paths whose changes should trigger an immediate sync check:
/// enabled harness configuration roots, tracked `.mp` project files, and local plugin `.mp` files.
pub fn watch_targets(registry: &Value) -> Vec<PathBuf> {
    let mut paths = BTreeSet::new();
    for target in registry["targets"].as_array().into_iter().flatten() {
        if target["enabled"] == true
            && let Some(root) = target["root"].as_str().filter(|s| !s.is_empty())
        {
            paths.insert(PathBuf::from(root));
        }
    }
    for project in registry["projects"].as_array().into_iter().flatten() {
        if let Some(path) = project["path"].as_str().filter(|s| !s.is_empty()) {
            paths.insert(PathBuf::from(path));
        }
    }
    for plugin in registry["plugins"].as_array().into_iter().flatten() {
        for candidate in [
            plugin["source"].as_str(),
            plugin["resolved_project"]["path"].as_str(),
        ]
        .into_iter()
        .flatten()
        {
            let lower = candidate.to_ascii_lowercase();
            if lower.ends_with(".mp")
                && !lower.starts_with("http://")
                && !lower.starts_with("https://")
            {
                paths.insert(PathBuf::from(candidate));
            }
        }
    }
    paths.into_iter().collect()
}

/// Computes a lightweight metadata fingerprint over the watched files and directories.
pub fn fingerprint_paths(paths: &[PathBuf]) -> u64 {
    let mut hasher = DefaultHasher::new();
    for path in paths {
        path.hash(&mut hasher);
        hash_entry(path, &mut hasher, true);
    }
    hasher.finish()
}

/// Reads the registry without taking its writer lock and fingerprints all watched local paths.
pub fn fingerprint(data: &Path) -> Option<u64> {
    let registry = muro_registry::service::read_registry(data).ok()?;
    let paths = watch_targets(&registry);
    Some(fingerprint_paths(&paths))
}

fn should_skip(name: &str) -> bool {
    name == ".muro-plugin-writer.lock" || name.starts_with(".tmp")
}

fn hash_meta(meta: &fs::Metadata, hasher: &mut DefaultHasher) {
    meta.is_dir().hash(hasher);
    meta.len().hash(hasher);
    let nanos = meta
        .modified()
        .ok()
        .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
        .map_or(0_u128, |d| d.as_nanos());
    nanos.hash(hasher);
}

fn hash_entry(path: &Path, hasher: &mut DefaultHasher, descend_subdirs: bool) {
    let Ok(meta) = fs::metadata(path) else {
        0_u8.hash(hasher);
        return;
    };
    if !meta.is_dir() {
        1_u8.hash(hasher);
        hash_meta(&meta, hasher);
        return;
    }
    // For watched directories, hash filtered children rather than the directory's own mtime so
    // ignored lock/temp files (`.muro-plugin-writer.lock`, `.tmp*`) never trigger false rescans.
    2_u8.hash(hasher);
    let Ok(entries) = fs::read_dir(path) else {
        return;
    };
    let mut names: Vec<(String, PathBuf)> = entries
        .flatten()
        .filter_map(|entry| {
            let name = entry.file_name().to_string_lossy().into_owned();
            (!should_skip(&name)).then(|| (name, entry.path()))
        })
        .collect();
    names.sort_by(|a, b| a.0.cmp(&b.0));
    for (name, child) in names {
        name.hash(hasher);
        if let Ok(child_meta) = fs::metadata(&child) {
            if descend_subdirs && child_meta.is_dir() && WATCHED_SUBDIRS.contains(&name.as_str()) {
                hash_entry(&child, hasher, false);
            } else {
                hash_meta(&child_meta, hasher);
            }
        }
    }
}
