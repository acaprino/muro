# UX Flows — Muro Desktop (Aligned with PR #59)

Master UX documentation aligned with the shipped Muro Desktop implementation (`PR #59`), consolidating use cases, screen map, Mermaid flow/state/sequence diagrams, and clickable lo-fi HTML wireframes.

## Master Screen Map
- [Master Screen Map](diagrams/screen-map.md)
- [All Diagrams Index](diagrams/INDEX.md)
- [Use Cases (PR #59)](use-cases.md)
- [Interactive Hi-Fi Prototype](muro-desktop-prototype.html)

## Screen Inventory

| Screen | Purpose | Wireframe | Use Cases |
| --- | --- | --- | --- |
| Sync (Main Entry) | Daily hub: status bar (`Continuous scan` state), `Check now`, upgraded `SyncTable` / narrow `SyncList` (outline harness headers with mono config roots, mono plugin sources, `.mp` badges, inline per-row refresh), single primary `Apply all N changes` | [sync.html](wireframes/sync.html) | UC-001, UC-004 |
| Sync — Review & Apply | Safe confirmation sheet grouped by harness before installing/updating/removing (focus on `Cancel` when removals exist) | [sync-review.html](wireframes/sync-review.html) | UC-001 |
| Sync Completed | Post-apply feedback & link to Activity log | [sync-done.html](wireframes/sync-done.html) | UC-001 |
| Plugin Detail Drawer | Plugin targets, source policy, custom instructions, and AI adaptation | [plugin-detail.html](wireframes/plugin-detail.html) | UC-001, UC-002 |
| Harness Inspector (Always-Overlay) | Non-modal right `Sheet` (`OverlayInspector`) floating over Sync without shifting layout: status, per-harness sync, config fields, MCP server, installed list, stop managing | [harness-inspector.html](wireframes/harness-inspector.html) | UC-004 |
| Sync — Installed, not in your list | Inline section on Sync with responsive 3-way radio (`Leave alone`, `Uninstall, asking first`, `Uninstall at once, without asking`) synchronized with Settings, plus `Add to my list` | [sync-unlisted.html](wireframes/sync-unlisted.html) | UC-004 |
| Projects List | `.mp` project list showing plugin version, `· Muro <builtWith>`, monospace path, `Exporter update` badge, direct row `Rebuild (no AI)` CTA, and `More` menu | [projects.html](wireframes/projects.html) | UC-002, UC-005 |
| Project Workspace | Header with `· Muro <builtWith>`, proactive exporter upgrade banner, left panel (`Inputs`, `Examples`, `Records`, `Runs`), always-visible `PromptSimulatorBar` above `<GraphCanvas>`, always-overlay `ProjectInspector`, and 5-button action bar (`Rebuild (no AI)…` promoted out of `More`) | [project-workspace.html](wireframes/project-workspace.html) | UC-002, UC-003, UC-005 |
| Rebuild (No AI) Dialog | Shared `RebuildDialog` confirmation used by both Projects list and Workspace: shows current vs installed Muro version, missing harnesses added, patch bump, zero AI/cost | [project-rebuild.html](wireframes/project-rebuild.html) | UC-002 |
| Rebuild Complete Handoff | Post-rebuild transition to Sync (automatic within ~4s if Continuous scan is ON) or Export to folder | [project-rebuild-done.html](wireframes/project-rebuild-done.html) | UC-002, UC-003 |
| Update Project Inputs | Upstream pin checks and free-pin vs Claude Code AI update dialog | [project-inputs-update.html](wireframes/project-inputs-update.html) | UC-003 |
| Export to Folder | Pick harness & destination folder (`extract_project`) | [project-export.html](wireframes/project-export.html) | UC-002, UC-005 |
| Activity Log | Unified Sync (including continuous `Automatic sync` / `Background check`) and Project/AI run history | [activity.html](wireframes/activity.html) | UC-001, UC-003, UC-005 |
| Settings | **Sync** (`Continuous scan` + quiet card 3-toggle sublist incl. `Uninstall plugins outside your list`), **AI** (dynamic `Coding agent` from configured harnesses + sync-only secondary group, agent models, budget/API), **Appearance** (theme & Windows glass) | [settings.html](wireframes/settings.html) | UC-001, UC-003, UC-004, UC-005 |

## Use Case Diagrams

### UC-001: Refresh, Continuous Scan & Update Tracked Plugins & Projects
- Flow: [flow.md](diagrams/uc-001-refresh-sync/flow.md)
- States: [states.md](diagrams/uc-001-refresh-sync/states.md)
- Sequence: [sequence.md](diagrams/uc-001-refresh-sync/sequence.md)

### UC-002: Re-export / Rebuild Project with Current Muro (No AI)
- Flow: [flow.md](diagrams/uc-002-rebuild-no-ai/flow.md)
- States: [states.md](diagrams/uc-002-rebuild-no-ai/states.md)
- Sequence: [sequence.md](diagrams/uc-002-rebuild-no-ai/sequence.md)

### UC-003: Check & Update Project Inputs
- Flow: [flow.md](diagrams/uc-003-update-inputs/flow.md)
- States: [states.md](diagrams/uc-003-update-inputs/states.md)
- Sequence: [sequence.md](diagrams/uc-003-update-inputs/sequence.md)

### UC-004: Manage Harnesses & Unlisted Plugins
- Flow: [flow.md](diagrams/uc-004-harnesses-unlisted/flow.md)
- States: [states.md](diagrams/uc-004-harnesses-unlisted/states.md)
- Sequence: [sequence.md](diagrams/uc-004-harnesses-unlisted/sequence.md)

### UC-005: Navigate Projects, Live Prompt Simulation & Settings Lifecycle
- Flow: [flow.md](diagrams/uc-005-projects-lifecycle/flow.md)
- States: [states.md](diagrams/uc-005-projects-lifecycle/states.md)
- Sequence: [sequence.md](diagrams/uc-005-projects-lifecycle/sequence.md)

## Clickable Prototype Links

| From Screen | Element | To Screen |
| --- | --- | --- |
| `sync.html` | `[Apply all 3 changes]` / `[Review]` | `sync-done.html` / `sync-review.html` |
| `sync.html` | Outline harness header (`Claude Code` + root path) | `harness-inspector.html` |
| `sync.html` | Unlisted section link (`Installed, not in your list (2)`) | `sync-unlisted.html` |
| `sync.html` | Plugin row title (`dreamdiver` + `.mp` badge) | `plugin-detail.html` |
| `sync.html` | Not-built cell remediation (`Open in Projects → Rebuild (no AI)`) | `project-rebuild.html` |
| `sync-unlisted.html` | 3-way radio (`Uninstall at once, without asking`) / Settings link | `settings.html` / `sync.html` |
| `harness-inspector.html` | `[Sync 2 changes]` / `[Close]` | `sync-review.html` / `sync.html` |
| `projects.html` | Row `[Rebuild (no AI)]` / Project name | `project-rebuild.html` / `project-workspace.html` |
| `project-workspace.html` | Banner or Action Bar `[Rebuild (no AI)… ]` | `project-rebuild.html` |
| `project-workspace.html` | `PromptSimulatorBar` (`Try a request`, `Simulate · up to $…`) | Lights graph & opens `ProjectInspector` overlay |
| `project-workspace.html` | `[Install via Sync…]` / `More → Export to folder…` | `sync.html` / `project-export.html` |
| `project-rebuild.html` | `[Rebuild (no AI)]` confirm | `project-rebuild-done.html` |
| `settings.html` | `Continuous scan` + 3 auto-apply toggles / `Coding agent` | Synchronized with `sync.html` & `sync-unlisted.html` |

## Navigation Patterns (Shipped)

- **Primary Tab Bar:** Consistent 4-view order (`Sync | Projects | Activity | Settings`).
- **Always-Overlay Right Inspector (`OverlayInspector`):** Both `HarnessInspector` and `ProjectInspector` render in a non-modal right `Sheet` (`modal={false}`, `disablePointerDismissal`), keeping the underlying Sync table and Decision graph interactive and completely stationary across every viewport width.
- **Continuous Realtime Sync + Granular Control:** Replaced the interval dropdown in Settings with a 4s stdlib filesystem watcher (`watch.rs`) and a 3-toggle sublist (`Install and update tracked plugins`, `Re-enable and restore missing files`, `Remove unlisted plugins immediately`). Enabling any toggle while Continuous scan is already ON triggers an immediate sync (`main.rs`).
- **Dynamic AI Engine Discovery:** `Settings → AI → Coding agent` builds its options dynamically from configured harnesses, keeping AI-capable engines selectable (`claude-code`, `codex`) and labeling sync-only harnesses in a secondary group.
- **Zero-AI Rebuild Prominence & Live Prompt Testing:** `Rebuild (no AI)` is surfaced directly on outdated Projects rows, Workspace warning banners, and the Workspace action bar; `PromptSimulatorBar` stays always visible above `<GraphCanvas>`.

## Resolved Decisions (Previously Open Questions — Shipped in PR #59)

1. **Runtime metadata for exporter version check (`UC-002`):** **Resolved.** `muro/project_work.py` stamps `muro_version` into `project.json` on commit; `muro/project.py` exposes `built_with_muro`, `muro_version`, and `export_harnesses` in both `info()` and `summary()`.
2. **Sync desktop wide vs narrow presentation (`UC-001` / `UC-004`):** **Resolved.** Wide screens keep `SyncTable` upgraded with clickable outline harness headers, monospace config roots, monospace source paths, `.mp` badges, and inline `resolveOne` refresh; narrow screens (`<860px`) use `SyncList` with matching root paths, `.mp` badges, and `controlSide="end"` inline refresh.
3. **Overlay inspector & Sync completion (`UC-001` / `UC-004` / `UC-005`):** **Resolved.** Inspectors always float as a non-modal right overlay (`OverlayInspector`); Sync keeps its status/note header and Review sheet pattern, while Activity logs every manual and continuous sync outcome.
4. **Projects list metadata (`UC-005`):** **Resolved.** Projects list displays instant local metadata (`version`, `· Muro <builtWith>`, `Exporter update` badge, direct `Rebuild (no AI)`) without hitting Git on tab open; upstream input checks remain on-demand.
