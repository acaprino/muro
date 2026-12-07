//! Lightweight stdlib filesystem watcher for continuous realtime sync: hashes metadata of
//! enabled harness configuration roots and tracked `.mp` project files without extra crate
//! dependencies or registry writer locks.
use serde_json::Value;
use std::{
    collections::{BTreeMap, BTreeSet, hash_map::DefaultHasher},
    fs,
    hash::{Hash, Hasher},
    path::{Path, PathBuf},
    time::UNIX_EPOCH,
};

/// Subdirectories inside a harness configuration root whose direct entries reflect plugin changes.
const WATCHED_SUBDIRS: [&str; 5] = ["plugins", "skills", "extensions", "marketplaces", "cache"];

// Claude writes history, project state and model caches inside its configuration root during chats.
const CLAUDE_PLUGIN_PATHS: &[&str] = &["plugins", "skills", "settings.json", "settings.local.json"];

fn fingerprint_harnesses(registry: &Value) -> u64 {
    let roots: BTreeSet<_> = registry["targets"].as_array().into_iter().flatten()
        .filter(|target| target["enabled"] == true)
        .filter_map(|target| {
            let root = target["root"].as_str().filter(|path| !path.is_empty())?;
            Some((Path::new(root), target["harness"] == "claude-code"))
        })
        .collect();
    let mut hasher = DefaultHasher::new();
    for (root, claude) in roots {
        root.hash(&mut hasher);
        hash_entry(root, &mut hasher, true, claude.then_some(CLAUDE_PLUGIN_PATHS));
    }
    hasher.finish()
}

fn archive_path(plugin: &Value, registry: &Value) -> Option<PathBuf> {
    if let Some(project_id) = plugin["project"].as_str()
        && let Some(path) = muro_registry::projects::listed_path(registry, project_id)
    {
        return Some(PathBuf::from(path));
    }
    if let Some(source) = plugin["source"].as_str() {
        let path = Path::new(source);
        if (path.is_absolute() || (!source.contains("://") && !source.contains('#')))
            && path.extension().is_some_and(|ext| ext.eq_ignore_ascii_case("mp"))
        {
            if let Some(rest) = source.strip_prefix("~/").or_else(|| source.strip_prefix("~\\")) {
                let home = std::env::var_os(if cfg!(windows) { "USERPROFILE" } else { "HOME" });
                if let Some(home) = home.filter(|home| !home.is_empty()) {
                    return Some(PathBuf::from(home).join(rest.trim_start_matches(['/', '\\'])));
                }
            }
            return Some(path.to_path_buf());
        }
    }
    // The local archive's revision is its digest. Remote archive paths point into Muro's checkout.
    let resolved = &plugin["resolved_project"];
    if resolved["digest"].is_string() && plugin["upstream_revision"] == resolved["digest"] {
        return resolved["path"].as_str().map(PathBuf::from);
    }
    None
}

/// Computes a lightweight metadata fingerprint over the watched files and directories.
fn fingerprint_paths<'a>(paths: impl IntoIterator<Item = &'a Path>) -> u64 {
    let mut hasher = DefaultHasher::new();
    for path in paths {
        path.hash(&mut hasher);
        hash_entry(path, &mut hasher, true, None);
    }
    hasher.finish()
}

/// Tracks changes from the owner's projects separately from writes a sync makes to harnesses.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Fingerprint {
    projects: BTreeMap<String, u64>,
    pub harnesses: u64,
}

impl Fingerprint {
    /// Plugins whose tracked local archive needs to be resolved again.
    pub fn changed_projects(&self, before: &Self) -> Vec<&str> {
        self.projects.iter()
            .filter(|(id, stamp)| before.projects.get(*id) != Some(*stamp))
            .map(|(id, _)| id.as_str())
            .collect()
    }

    /// Keep a failed archive dirty for the next retry. Changes during the check are
    /// observed separately because this is the fingerprint sampled before the check.
    pub fn acknowledge(&mut self, before: Option<&Self>, errors: &Value) -> bool {
        let mut retry = false;
        for id in errors.as_array().into_iter().flatten().filter_map(|e| e["plugin_id"].as_str()) {
            if self.projects.contains_key(id) {
                retry = true;
                if let Some(stamp) = before.and_then(|old| old.projects.get(id)) {
                    if self.projects.get(id) != Some(stamp) {
                        self.projects.insert(id.to_owned(), *stamp);
                        continue;
                    }
                }
                // A failed full check should retry even if this file's metadata was unchanged.
                self.projects.remove(id);
            }
        }
        retry
    }

    /// Reads the metadata of the local paths selected by the registry.
    pub fn from_registry(registry: &Value) -> Self {
        let projects = registry["plugins"].as_array().into_iter().flatten()
            .filter_map(|plugin| Some((plugin["id"].as_str()?.to_owned(), archive_path(plugin, registry)?)))
            .map(|(id, path)| (id, fingerprint_paths([path.as_path()])))
            .collect();
        Self {
            projects,
            harnesses: fingerprint_harnesses(registry),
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

fn session_database(name: &str) -> bool {
    matches!(Path::new(name).extension().and_then(|ext| ext.to_str()),
        Some("sqlite" | "sqlite-wal" | "sqlite-shm" | "sqlite-journal"))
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
    if let Ok(created) = meta.created() {
        created.hash(hasher);
    }
}

fn hash_entry(path: &Path, hasher: &mut DefaultHasher, descend_subdirs: bool, only: Option<&[&str]>) {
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
            // Root session databases change during normal agent use. Plugin configuration is
            // read from the manifests and configuration files that the watcher still observes.
            (!should_skip(&name)
                && !(descend_subdirs && session_database(&name))
                && only.is_none_or(|entries| entries.contains(&name.as_str())))
                .then(|| (name, entry.path()))
        })
        .collect();
    names.sort_by(|a, b| a.0.cmp(&b.0));
    for (name, child) in names {
        name.hash(hasher);
        if let Ok(child_meta) = fs::metadata(&child) {
            if descend_subdirs && child_meta.is_dir() && WATCHED_SUBDIRS.contains(&name.as_str()) {
                hash_entry(&child, hasher, false, None);
            } else {
                hash_meta(&child_meta, hasher);
            }
        }
    }
}
