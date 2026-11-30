//! What Mukade finds on this computer, by the names Muro uses. Mukade is a program beside `muroctl`, the latest
//! release when Muro was built (`scripts/desktop_tools.py`): what it prints is the only thing Muro knows of it.
use anyhow::{Context, Result, ensure};
use muro_registry::HARNESSES;
use serde_json::{Value, json};

/// The form of `mukade harnesses --json` read here; `scripts/desktop_tools.py` refuses a Mukade with another.
const SCHEMA: &str = "mukade.harnesses/1";
/// Mukade's name and Muro's, where they differ.
const NAMES: [(&str, &str); 4] = [
    ("claude_code", "claude-code"),
    ("deepseek_harness", "deepseek"),
    ("antigravity_ide", "antigravity-ide"),
    ("vscode_copilot", "vscode-copilot"),
];

/// Mukade's name of a harness Muro names.
pub fn mukade_id(harness: &str) -> &str {
    NAMES.iter().find(|(_, muro)| *muro == harness).map_or(harness, |(mukade, _)| *mukade)
}

fn id(mukade: &str) -> &str {
    NAMES.iter().find(|(name, _)| *name == mukade).map_or(mukade, |(_, muro)| *muro)
}

/// The discovery records of what `mukade harnesses --json` printed. A harness that was not found has an empty
/// `executable`; a folder Mukade's catalog does not establish is null. Roots of sessions are not among them.
pub fn records(answer: &Value) -> Result<Vec<Value>> {
    ensure!(answer["schema"] == SCHEMA, "Mukade answers {}, Muro reads {SCHEMA}", answer["schema"]);
    answer["harnesses"].as_array().context("Mukade listed no harnesses")?.iter().map(record).collect()
}

fn record(found: &Value) -> Result<Value> {
    let harness = id(found["harness"].as_str().context("Mukade named no harness")?);
    Ok(json!({
        "harness":harness,"name":found["name"],"executable":found["executable"]["path"].as_str().unwrap_or(""),
        "version":found["version"],"available":found["version"].is_string(),
        "config_root":found["config"]["path"],"config_default":found["config"]["default"],
        // A harness a newer Mukade adds is found and not managed.
        "supported":HARNESSES.contains(&harness),
    }))
}
