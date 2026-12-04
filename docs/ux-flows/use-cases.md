# Muro Desktop — Use Cases (Shipped Redesign, PR #59)

**Scope:** Aligned with the shipped Muro Desktop implementation across `crates/muro-registry`, `crates/muro-desktop-runtime`, `apps/desktop/src-tauri`, `apps/desktop/src`, `muro/project*.py`, and [ADR-0029](../adr/ADR-0029-confirmed-removals-and-sync-recovery.md), strictly built from `@acaprino/sigrid` primitives (`own-class: error`, zero custom CSS/classes) inside the suite window shell.

**Key architectural decisions reflected here:**
- **Continuous realtime sync + granular auto-apply toggles:** lightweight stdlib filesystem watcher (`crates/muro-desktop-runtime/src/watch.rs`, 4s poll, zero new Cargo crates) monitors enabled harness config roots and tracked `.mp` files, applying only the categories enabled in **Settings → Realtime sync** (`auto_install_update`, `auto_restore`, and opt-in `auto_remove_unlisted`).
- **Always-overlay right inspector (`OverlayInspector`):** non-modal right `Sheet` (`modal={false}`, `disablePointerDismissal`) for both `HarnessInspector` and `ProjectInspector`, so opening details never shifts or compresses the Sync table or the Decision graph at any width.
- **Dynamic AI coding agent selector:** **Settings → AI → Coding agent** is populated from configured harnesses (`snapshot.registry.targets`), keeping AI-capable harnesses (`claude-code`, `codex`) selectable and listing sync-only harnesses in a labeled secondary group.
- **Zero-AI exporter rebuild & live prompt simulation:** `muro_version` is stamped on commit and exposed in `info`/`summary`; `Rebuild (no AI)` is surfaced directly on Projects rows, the Workspace warning banner, and the Workspace action bar; `PromptSimulatorBar` stays always visible above `<GraphCanvas>`.

---

## UC-001: Refresh, Continuous Scan & Update Tracked Plugins & Projects (Sync)

| Field | Description |
| --- | --- |
| **ID** | `UC-001` |
| **Name** | Refresh, Continuous Scan and Update Tracked Plugins & Projects |
| **Actors** | Developer (User), Muro Desktop UI, Muro Background Watcher (`watch.rs` / `main.rs`), Muro Registry Service |
| **Preconditions** | At least one harness is configured in Muro; at least one plugin or `.mp` project is tracked in the registry. |
| **Main Flow** | 1. User opens Muro (lands on **Sync**, first tab in the window bar).<br>2. Status bar displays last check, last sync, and continuous scan state (`Continuous scan off` / `Continuous scan on` / `Continuous scan on · removes unlisted plugins`).<br>3. User clicks **Check now** (full check) or clicks the inline per-row refresh icon (`resolveOne`) next to a plugin's version (available in both wide `SyncTable` and narrow `SyncList`).<br>4. System resolves upstream sources, reloads local `.mp` archives (badged `.mp` with full monospace source paths), and reads harness inventories with live progress.<br>5. Background watcher (`POLL = 4s`) continuously hashes tracked `.mp` files and enabled harness folders (ignoring `.muro-plugin-writer.lock` and `.tmp*`); when **Continuous scan** is ON, local filesystem changes or flipping any auto-apply toggle ON trigger an immediate `sync_now` applying only enabled categories.<br>6. When manual changes wait, the single solid action updates to **Apply all N changes** alongside **Review**.<br>7. Applying with removals or blockers opens **Review Sheet** (focus on `Cancel`, offering `Apply without uninstalling` or explicit removal confirmation); safe changes apply immediately.<br>8. Completion updates the snapshot and records the outcome on **Activity**. |
| **Alternative Flows** | - **A1 (Single plugin inline refresh):** User clicks the `refresh` icon button on one plugin row (`resolveOne`); only that plugin is resolved and replanned in place, followed by a notice (`updated source detected` or `up to date`).<br>- **A2 (Local `.mp` rebuilt on disk with Continuous scan ON):** Watcher detects the `.mp` change within 4s and applies enabled categories automatically (`auto_install_update`, `auto_restore`, `auto_remove_unlisted`).<br>- **A3 (Tracked `.mp` missing a harness build):** Cell shows `Not built` with remediation pointing to **Projects → Rebuild (no AI)**.<br>- **A4 (Source unreachable or harness unreadable):** Sync note names the exact source/harness and remediation inline; ready items can still be applied.<br>- **A5 (Granular category disabled):** In `Settings → Realtime sync`, turning off `Install and update tracked plugins` or `Re-enable and restore missing files` leaves those categories pending for manual review while other enabled categories (such as `Remove unlisted plugins immediately`) still run automatically. |
| **Postconditions** | Registry snapshot and harness inventories are up to date; enabled auto-apply categories reconcile continuously within ~4s of local changes; manual changes apply cleanly with explicit feedback. |

---

## UC-002: Re-export / Rebuild a Project with the Current Muro Exporter (No AI, Free)

| Field | Description |
| --- | --- |
| **ID** | `UC-002` |
| **Name** | Re-export / Rebuild Project with Current Muro (No AI) |
| **Actors** | Developer (User), Muro Desktop UI, Muro Runtime (`rebuild_project`), Muro Factory CLI (`muro project rebuild`) |
| **Preconditions** | User has a built `.mp` project listed in **Projects** and wants to regenerate all harness adapters using the currently installed Muro version without changing inputs or spending AI budget. |
| **Main Flow** | 1. On commit (`muro/project_work.py`), Muro stamps `muro_version` into `project.json`; `project.info()` and `project.summary()` expose `built_with_muro`, `muro_version`, and `export_harnesses`.<br>2. On **Projects** and inside **Project Workspace**, `exporterUpgrade()` compares `built_with_muro` against installed `muro_version` and checks for missing harness builds (ignoring unbuilt projects with `export_harnesses: []`).<br>3. When an upgrade is available, Projects shows an `Exporter update` badge plus an inline **Rebuild (no AI)** button on the row, and Workspace shows a warning banner (`Built with Muro vX (installed: Muro vY)` or `No build for …`) with **Rebuild (no AI)**.<br>4. Even when up to date, **Rebuild (no AI)…** is promoted to the Workspace bottom action bar (and the Projects row `More` menu) instead of hidden under `More`.<br>5. Clicking **Rebuild (no AI)** opens the unified `RebuildDialog` confirmation detailing current vs installed Muro version, missing harnesses added, patch bump, and zero AI/cost.<br>6. User confirms **Rebuild (no AI)**; system runs `rebuild_project {id, digest}` locally.<br>7. On completion, the `.mp` archive is updated with the new `muro_version` and bumped patch version; if Continuous scan is ON and the project is tracked, Sync picks up the new `.mp` automatically within ~4s (or user clicks **Install via Sync…** / **More → Export to folder…**). |
| **Alternative Flows** | - **A1 (Unbuilt project):** `export_harnesses: []` suppresses false `Exporter update` badges and disables Rebuild with guidance to run **Harmonize again…**.<br>- **A2 (Another job is running):** `GatedButton` disables Rebuild with an inline reason naming the active job.<br>- **A3 (File changed on disk while open):** Digest mismatch is refused cleanly with error notice; reloading refreshes the digest.<br>- **A4 (Export folder copy only):** User opens **More → Export to folder…** (`extract_project`) to write an installable copy for a chosen harness. |
| **Postconditions** | `.mp` archive carries fresh builds generated by the current Muro exporter with zero AI cost, updated `muro_version`, and bumped patch version ready for Sync or Export. |

---

## UC-003: Check & Update a Project's Tracked Inputs (Free Pin Bump vs AI Re-harmonize)

| Field | Description |
| --- | --- |
| **ID** | `UC-003` |
| **Name** | Check & Update Project Inputs |
| **Actors** | Developer (User), Muro Desktop UI, Muro Runtime, Claude Code (only when files changed) |
| **Preconditions** | User has a `.mp` project open in **Workspace** with one or more pinned upstream inputs. |
| **Main Flow** | 1. Inside Workspace **Inputs** panel, user clicks **Move pin…** (or checks upstream updates via `project_updates`).<br>2. System resolves upstream releases/commits and shows whether inputs are up to date, behind, frozen (`static`), or drifted.<br>3. For outdated inputs, the dialog explains upfront that unchanged files update with no AI/cost while changed files run Claude Code within the configured USD budget.<br>4. User confirms; `JobCard` tracks live progress and log output.<br>5. On completion, Workspace reloads the updated `.mp` archive and offers **Install via Sync…** or **More → Export to folder…**. |
| **Alternative Flows** | - **A1 (AI agent is not Claude Code):** Dialog refuses AI project edits upfront and points to **Settings → AI → Coding agent** (where Claude Code is always kept reachable for budgeted project runs).<br>- **A2 (Sync-only harness selected in Settings → AI):** Settings lists sync-only harnesses in a labeled secondary group (`Sync only (not an AI engine yet)`) and notifies without saving if clicked. |
| **Postconditions** | Outdated inputs are updated to target pins and the rebuilt `.mp` archive is ready to sync. |

---

## UC-004: Manage Harnesses & Unlisted Plugins (Overlay Inspector + 3-Way Rule)

| Field | Description |
| --- | --- |
| **ID** | `UC-004` |
| **Name** | Manage Harnesses and Unlisted Plugins |
| **Actors** | Developer (User), Muro Desktop UI, Muro Registry Service, Background Watcher |
| **Preconditions** | User is on the **Sync** view. |
| **Main Flow** | 1. On wide screens, each harness column header in `SyncTable` is an explicit outline button (`target.name` + `sliders` icon) showing status and monospace `target.root` underneath; on narrow screens, `SyncList` lists each harness with its mono `target.root` and state.<br>2. Clicking any harness opens `HarnessInspector` inside `OverlayInspector` — a non-modal right `Sheet` (`modal={false}`, `disablePointerDismissal`) that floats over the right edge without shifting or compressing the table at any viewport width.<br>3. User can sync changes for that harness, pause syncing, edit configuration (`root`, `executable`, `exclusive`, MCP server), adopt installed plugins, or stop managing the harness (with confirmation).<br>4. Below the Sync table, the **Installed, not in your list** section (`Unlisted.tsx`) presents a 3-way radio rule (responsive horizontal/vertical via `useMedia(NARROW)`): **Leave alone**, **Uninstall, asking first**, and **Remove immediately in realtime**.<br>5. Choosing **Remove immediately in realtime** sets `exclusive: true` on harnesses, enables `auto_sync: true` and `auto_remove_unlisted: true`, and triggers the background watcher (`was_policy` edge trigger) to uninstall unlisted plugins immediately without waiting for manual confirmation (ADR-0029, 2026-11-30 amendment).<br>6. Switching back to **Leave alone** or **Uninstall, asking first** updates both harness `exclusive` flags and `auto_remove_unlisted: false`, staying synchronized with **Settings → Realtime sync**. |
| **Alternative Flows** | - **A1 (Dirty inspector guard):** Pressing `Escape` or clicking another harness while edits are unsaved asks once (`Discard changes?` / `Keep editing`).<br>- **A2 (Adopt unlisted plugin):** Clicking **Add to my list** on an unlisted row binds the installed copy to the registry (`adopt`) so it is no longer removed.<br>- **A3 (Harness with blockers):** Unlisted plugins on a harness that has blockers are marked `Kept until the harness is ready` and never removed until the plan is clear. |
| **Postconditions** | Harnesses are clearly discoverable and editable without layout shift; unlisted plugins follow the owner's exact 3-way policy across both Sync and Settings. |

---

## UC-005: Navigate Projects, Live Prompt Simulation & Settings Lifecycle

| Field | Description |
| --- | --- |
| **ID** | `UC-005` |
| **Name** | Navigate Projects, Live Prompt Simulation and Settings Lifecycle |
| **Actors** | Developer (User), Muro Desktop UI, Muro Runtime |
| **Preconditions** | User works across **Projects**, **Workspace**, **Activity**, and **Settings**. |
| **Main Flow** | 1. **Projects** lists tracked `.mp` archives with version, `· Muro <builtWith>`, monospace file path, counts, `Exporter update` warning badge, direct **Rebuild (no AI)** button when outdated, and `More` menu (`Rebuild (no AI)…`, `Remove from list…`, `Delete…`).<br>2. Opening a project enters **Workspace**: header displays project version + `· Muro <builtWith>`, proactive exporter upgrade banner when needed, left panel (`Inputs`, `Examples`, `Records`, `Runs`), and center **Decision graph**.<br>3. Directly above `<GraphCanvas>`, the always-visible **PromptSimulatorBar** lets the user type any prompt and press `Enter` (or click **Test activation**) from any left-panel tab to light and number activated capabilities on the graph immediately (sharing `usePromptSimulation` state with `ExamplesPanel`, with distinct `Cancel prompt test` / `Clear prompt test` controls).<br>4. Clicking any node, input, or documented example opens `ProjectInspector` inside the same always-overlay right `OverlayInspector` (`Sheet` `modal={false}`), never shifting or shrinking `<GraphCanvas>`.<br>5. Workspace action bar exposes 5 clear actions: `Add input…`, `Harmonize again…`, `Rebuild (no AI)…`, `More` (`Export to folder…`, `Release…`), and primary solid `Install via Sync…`.<br>6. **Settings** provides **Realtime sync** (`Continuous scan` + quiet card 3-toggle sublist), **AI** (dynamic `Coding agent` from configured harnesses, live agent model list, simulation budget/API), and **Appearance** (theme + Windows glass). |
| **Alternative Flows** | - **A1 (Empty graph):** When a project has zero capabilities, `PromptSimulatorBar` hides and the pane renders an `Empty` state.<br>- **A2 (Cancel live simulation):** Clicking `Cancel` (or switching tabs away from Projects) sends `cancel_simulation {run}` and stops waiting immediately. |
| **Postconditions** | Users can inspect, test prompt activation, rebuild with zero AI, sync continuously, and configure harnesses/AI agents with zero layout shift and clear AI vs zero-AI separation. |
