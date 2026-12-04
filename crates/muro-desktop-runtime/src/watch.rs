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

fn harness_paths(registry: &Value) -> Vec<PathBuf> {
    registry["targets"].as_array().into_iter().flatten()
        .filter(|target| target["enabled"] == true)
        .filter_map(|target| target["root"].as_str().filter(|path| !path.is_empty()))
        .map(PathBuf::from)
        .collect::<BTreeSet<_>>()
        .into_iter()
        .collect()
}

fn project_paths(registry: &Value) -> Vec<PathBuf> {
    let mut paths = BTreeSet::new();
    for project in registry["projects"].as_array().into_iter().flatten() {
        if let Some(path) = project["path"].as_str().filter(|s| !s.is_empty()) {
            paths.insert(PathBuf::from(path));
        }
    }
    for plugin in registry["plugins"].as_array().into_iter().flatten() {
        let resolved = &plugin["resolved_project"];
        // A local archive's revision is its digest. For a remote archive the
        // resolved path points into Muro's own checkout and is not a local input.
        if resolved["digest"].is_string() && plugin["upstream_revision"] == resolved["digest"]
            && let Some(path) = resolved["path"].as_str()
        {
            paths.insert(PathBuf::from(path));
        }
        if let Some(source) = plugin["source"].as_str() {
            let path = Path::new(source);
            if (path.is_absolute() || (!source.contains("://") && !source.contains('#')))
                && path.extension().is_some_and(|ext| ext.eq_ignore_ascii_case("mp"))
            {
                paths.insert(path.to_path_buf());
            }
        }
    }
    paths.into_iter().collect()
}

/// Computes a lightweight metadata fingerprint over the watched files and directories.
fn fingerprint_paths(paths: &[PathBuf]) -> u64 {
    let mut hasher = DefaultHasher::new();
    for path in paths {
        path.hash(&mut hasher);
        hash_entry(path, &mut hasher, true);
    }
    hasher.finish()
}

/// Tracks changes from the owner's projects separately from writes a sync makes to harnesses.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Fingerprint {
    pub projects: u64,
    pub harnesses: u64,
}

impl Fingerprint {
    /// Archive changes always need a check. Harness changes trigger a check during automatic sync.
    pub fn needs_check(self, before: Self, auto_sync: bool) -> bool {
        self.projects != before.projects || (auto_sync && self.harnesses != before.harnesses)
    }

    /// Reads the metadata of the local paths selected by the registry.
    pub fn from_registry(registry: &Value) -> Self {
        Self {
            projects: fingerprint_paths(&project_paths(registry)),
            harnesses: fingerprint_paths(&harness_paths(registry)),
        }
    }
}

/// Reads the registry without taking its writer lock and fingerprints the watched local paths.
pub fn fingerprint(data: &Path) -> Option<Fingerprint> {
    let registry = muro_registry::service::read_registry(data).ok()?;
    Some(Fingerprint::from_registry(&registry))
}

fn should_skip(name: &str) -> bool {
    name == ".muro-plugin-writer.lock" || name.starts_with(".tmp") || name.starts_with(".install-")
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
    // Hash filtered children so lock files and installation staging do not trigger rescans.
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
