<h1 align="center">
  <img src="docs/assets/branding/muro-logo.png" alt="Muro" width="800">
</h1>

<p align="center"><strong>One plugin list for all your coding agents</strong></p>

<p align="center">Harness manager · Plugin sync · One plugin, every harness · Plugin updater · Skill harmonizer</p>

<p align="center">
  <a href="#what-muro-does">Features</a> ·
  <a href="#install">Install</a> ·
  <a href="#usage-examples">Usage</a> ·
  <a href="#supported-harnesses">Harnesses</a> ·
  <a href="#build-your-own-package">Build a package</a> ·
  <a href="#contributing">Contributing</a>
</p>

---

Muro is a Windows desktop app that looks after the coding agents on your computer: Claude Code, Codex, OpenCode, Pi, Hermes Agent and Antigravity CLI. You keep one list of the plugins you want and the harnesses each one goes on. Muro installs them, removes what you no longer want and keeps everything up to date.

The same plugin goes on every harness. When a plugin has no build for one of your harnesses, Muro adapts it to that harness with AI and validates the result, and every package its factory builds comes out in the native form of each harness at once. [One plugin on every harness](#one-plugin-on-every-harness) shows how.

The same engine is a harmonizer. Muro's factory absorbs pinned skills and plugins from several sources into one package with its own catalog, coordinator and release for every harness. [Muro as a harmonizer](#muro-as-a-harmonizer) shows what such a package is.

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/assets/screenshots/sync-changes-dark.png">
  <img src="docs/assets/screenshots/sync-changes-light.png" alt="Muro's Sync page after a check: plugins are rows, harnesses are columns, and three changes are ready to apply. One plugin is updated from 0.3.0 to 0.4.0 on Claude Code, test-runner is installed on OpenCode, and old-snippets, which is not in the list, is removed from Claude Code. docs-writer has no version for OpenCode yet.">
</picture>

<sub>Screenshots use demo data. This one follows your GitHub theme: Muro has a dark and a light theme.</sub>

## What Muro does

Muro is one window with four tabs: **Projects**, **Sync**, **Activity** and **Settings**.

### Projects

A project is one `.mp` file that holds a unified plugin and everything behind it: the plugins and skills it absorbs, at their pinned commits with their licenses, the choices made and why, the history and the prompts. Muro ships none: **Open project file…** adds yours. A project page has four views: **Inputs** (what goes in, pinned to what, and what each part became), **Examples** (the simulator), **Records** (the decision records) and **Runs** (the history of harmonizations), beside the decision graph. From it you make a project (**New project…**), add or remove an input, move a pin, write your own instructions and harmonize again: each is an AI run by Claude Code on your computer, one at a time, with a card that follows it and a Cancel (there is none while the project is being saved). A run stops after 120 minutes, and your own Claude Code settings load into it, so a small budget can run out before it ends. You also edit the project's details and its decision records by hand, and delete a project. **Install via Sync…** opens the plugin in Sync with its project file as the source. **Export to folder…** saves a copy for one harness. Decision review is still in development. The simulator shows which branch of the plugin's decision graph a request activates, and in what order: a documented example runs no AI, and a request you type is classified by the AI through a coding agent on your computer (Claude Code or Codex) or an OpenAI-compatible API, as **Settings → AI** says, and the page tells you what it may cost before the first one. See [Projects in the desktop guide](docs/desktop.md#projects).

### Harness manager

Muro finds the coding agents installed on this computer and manages the ones you pick, in the first run or later with **Add harness**. A harness is a column of the Sync table. For each one Muro knows where its plugin configuration lives, which program runs it and what is installed.

- **Add harness** lists every agent detected through [Mukade](https://github.com/acaprino/mukade) and also takes one by hand.
- A column header opens the harness in the panel at the right: its configuration folder and executable, **Keep this harness in sync** (off pauses it), the rule for plugins outside your list on this harness, and **Installed here**, which shows plugins outside your list too; **Add to my list** imports one. **Stop managing** removes the column and leaves the plugins installed.

<img src="docs/assets/screenshots/harness.png" alt="The panel of the Claude Code harness at the right of the Sync page: name, configuration folder, executable, Keep this harness in sync, Always uninstall plugins that are not in my list, and what is installed there, with old-snippets marked as not in the list and an Add to my list button." width="880">

### Plugin sync

Your list says which plugin goes on which harness. The strip at the top of **Sync** is the state of all of it, and it is always visible: when it was last checked, when it was last synced, and how many changes are waiting. **Check now** compares the list with what is actually installed and lists every change (install, update, remove) with its reason, before anything happens.

- Nothing changes until you press **Apply all N changes**. Muro first checks that your list, the inventories and the prepared builds are still the ones it compared; if they are not, or if something is not ready, it opens **Review** instead.
- A plugin that is not ready (no build for one of its harnesses, or a harness that cannot be read) does not stop the rest: **Review** lists it under **Not ready yet** and applies what is ready. On a harness with such a problem nothing is uninstalled.
- If an Antigravity session holds a plugin folder, Sync applies the other ready installs and updates, then retries the deferred update. Activity names changes that failed or were deferred. Codex plugins marked as installed by default stay installed.
- Across multiple Muro plugins on the same harness, Sync compiles one shared **Muro system** block (delivered in a delimited section of `<CODEX_HOME>/AGENTS.md` on Codex without redundant session hooks, and on the first active Muro plugin on the other harnesses) and uniformly folds multi-entry Muro plugins to their single coordinator skill whenever unfolded model-visible skills exceed 15 ([ADR-0045](docs/adr/ADR-0045-fleet-surface-sync-and-symptom-triggers.md)).
- A check right after a sync finds nothing to do.

<img src="docs/assets/screenshots/sync-in-sync.png" alt="Sync page after a sync: the status row says In sync beside the last check and last sync times, each harness column says In sync, and every plugin's installed version is ticked in its harness column." width="880">

<img src="docs/assets/screenshots/review.png" alt="The Review changes sheet: one plugin is updated on Claude Code, old-snippets is removed from it, test-runner is installed on OpenCode, and docs-writer is listed under Not ready yet because OpenCode has no version of it." width="880">

### Background

Muro can stay in the notification area and keep your harnesses in line without a window.

- **Start Muro when Windows starts** (Settings → Background) starts it in the notification area, with no window. Closing the window leaves Muro there unless you turn off **Keep running when the window is closed**; **Quit Muro** in the tray menu ends it, after the sync in progress.
- At start and at every interval (one hour by default), Muro resolves your sources and checks every managed harness. Between those checks it resolves changed local projects. **Automatic sync** applies the enabled categories. Removals on harnesses set for removal wait for your confirmation by default. **Remove unlisted plugins immediately** opts into automatic removal. With **Automatic sync** paused, Muro keeps checking.
- The tray menu has **Open Muro**, **Sync now**, **Pause automatic sync** and **Quit Muro**.
- **Activity** lists what Muro did, newest first, with the AI run that is running, and filters for Sync, AI runs and Problems.

<img src="docs/assets/screenshots/settings.png" alt="Settings: Sync, Background, Appearance, AI adaptation and Maintenance, each with its controls, saved as you change them." width="880">

<img src="docs/assets/screenshots/activity.png" alt="Activity: an AI adaptation of docs-writer for OpenCode is running, with a Cancel button, above the checks and syncs Muro did and a check that failed." width="880">

### Plugin updater

Every plugin follows an update policy: latest stable release, a pinned version or the latest commit. **Check now** reads every plugin's source, records the upstream version and revision, and takes the native build the source publishes for each harness; **Check for updates** in a plugin's dialog does the same for that one plugin. Sync then installs the new version.

- A repository marketplace can point to one folder that contains native builds for several harnesses. The [desktop reference](docs/desktop.md#registry-workflow) describes how Muro finds each build.
- The *Version* column shows what the source offers (for a pinned plugin, its pinned version), and each harness cell shows what is installed there, or the change that is waiting, such as **Update 0.3.0 → 0.4.0**.
- **Plan a reinstall**, under **More** in a plugin's panel, puts back the last verified build, not whatever the source holds today.
- **Settings → Maintenance** verifies the stored builds and deletes the ones nothing uses.

### AI adaptation

A plugin with no version for one of its harnesses (its source ships none for that harness) shows **Not available** in that cell (its tooltip says why, once a check gave the reason), and **Adapt again** there once its custom instructions changed since it was adapted (**Instructions not applied** when its build there was never adapted with them). A plugin the current plan holds back shows **Not ready** with the reason, and a harness column that no check of the current list has read asks for a check instead of saying it is in sync. **Adapt with AI**, under **More** in the plugin's panel, has Claude Code rebuild it for that harness with Muro's factory, and the factory validates the result before Muro records it. You set a maximum budget in dollars; Claude Code checks it between turns. Your own Markdown instructions for the plugin go in with the source. Sync installs the new build like any other.

<img src="docs/assets/screenshots/adapt.png" alt="Adapt with AI dialog for docs-writer: OpenCode, the harness without a build, is preselected, with a maximum budget of 2 dollars." width="880">

### Theme

Muro has one look, with a dark and a light theme that follow your system. **Settings → Appearance** sets System, Light or Dark, and Muro remembers it.

## Install

Download Muro from the [releases](https://github.com/acaprino/muro/releases), tagged `muro-v<version>`:

- `Muro-<version>-setup.exe` installs Muro.
- `Muro-<version>-windows-x64.zip` is the portable folder: unzip it and open `Muro.exe`. Your list stays in `data/` beside it, so move the whole folder, not just the program.

Muro runs on Windows with the WebView2 runtime. It brings its own Git, curl, Python and factory. The coding agents and their accounts are yours: Muro installs none of them. Opening the app installs no plugin either; only a sync you apply does, or automatic sync once you turn it on.

To build Muro from source, see [desktop setup](docs/desktop.md#run-from-source).

## First steps

The first time Muro opens, and until it manages a harness, three steps take the place of the tabs.

1. **Pick the agents Muro manages.** Muro lists the coding agents it found, with the folder where each keeps its plugin configuration (for OpenCode the folder of `opencode.json`, for Pi the folder of `settings.json`). Nothing is ticked for you.

   <img src="docs/assets/screenshots/first-run-1.png" alt="First run, step 1 of 3: Which coding agents does Muro manage? Claude Code is ticked and Codex is not, each with its configuration folder, and a Continue button." width="880">

2. **Keep what is installed.** The plugins already on those harnesses become your list; untick the ones you do not want.

   <img src="docs/assets/screenshots/first-run-2.png" alt="First run, step 2 of 3: Start from what is installed. commit-helper, installed on Claude Code, is ticked, with Back and Continue buttons." width="880">

3. **Keep them in sync by itself?** Two switches: automatic sync, and start with Windows. Both are offered on; turn off what you do not want, then **Finish**.

   <img src="docs/assets/screenshots/first-run-3.png" alt="First run, step 3 of 3: Keep them in sync by itself? Automatic sync and Start Muro when Windows starts, both on, with Back and Finish buttons." width="880">

Then, on **Sync**, **Add plugin**: give its source (a repository, a local folder or a `.mp` file) and tick the harnesses it goes on. For sources without a project file, Muro finds each harness's plugin where that harness looks for it (its manifest or its marketplace at the root, or `adapters/<harness>` in a Muro build), and a Muro build published in a folder of its repository is found from the repository's address alone, as in `https://github.com/<owner>/<repository>`; for any other plugin in a folder of its repository, add `#folder` to the address. Press **Check now**, read the strip, and press **Apply all**.

## Usage examples

### One plugin on every harness

1. **Add plugin**, give its source, tick Claude Code, Codex and OpenCode under **Install on**, then **Add plugin**.
2. **Check now**: Muro records the upstream version and the native build for each harness.
3. Read the strip, then **Apply all**.

### Install or export from a Muro project file

1. In **Sync → Add plugin**, use **Choose .mp file…** or paste a repository URL. For a repository, Muro reads the archive at the selected Git revision. To select a specific file, append `#folder/plugin.mp` or `#plugin.mp`.
2. Under **Install on**, select the harnesses you want. Use **Check source** to see the included and missing variants before adding. The same information is available in the saved plugin's details. Apply the ready changes in **Sync** to install them.
3. For a shareable copy, choose **Export to folder…** in the plugin or project, select one harness and a destination. The new harness folder contains its `INSTALL.md`.

### Keep everything up to date

- **Check now** looks for a newer version of every plugin under its update policy. The **Needs action** filter shows the plugins with a change waiting, and **Review** lists every update before **Apply all** installs them.
- Saving a tracked local `.mp` triggers a background check, including while automatic installation is paused.
- Or turn on **Settings → Background → Automatic sync** and choose how often it runs. Each run checks every plugin for updates and applies the changes.

### A plugin on a harness it was not made for

In the demo, `docs-writer` has a build for Claude Code only. Ticked for OpenCode too, its OpenCode cell shows **Not available**.

1. Open the plugin, then **Other actions → Adapt with AI**. The harness without a build is preselected; set the maximum budget.
2. Follow the job in **Activity**. When it succeeds, the cell shows the new version.
3. **Apply all** installs it.

Adaptation runs the coding agent chosen under **Settings → AI** (today it needs Claude Code for its budget), on your computer with its own credentials, and has a real inference cost. The budget the dialog starts from is the one in Settings.

### Remove what you did not choose

Under **Installed, not in your list**, choose **Uninstall, asking first** to review removals before they run. The review button names how many plugins it uninstalls. **Apply without uninstalling** applies the other changes. **Uninstall at once, without asking** lets the continuous scan remove them by itself on the harnesses set to uninstall. A harness can use its own rule. To keep an installed plugin, press **Add to my list** beside it.

### Your own instructions for a plugin

Open the plugin, then **Other actions → Open instructions folder**, and write Markdown notes there. Press **Reload files** under **Custom instructions**, then **Other actions → Adapt with AI** again for each harness listed under *Instructions changed*. The AI decides whether each note becomes session guidance, a capability or a hook, and records why. See [custom instructions](docs/custom-instructions.md).

### From the command line

Everything the app does is a request to `muroctl`, in the `tools` folder of the portable app:

```powershell
.\tools\muroctl.exe request snapshot     # your list, what is installed, the activity
.\tools\muroctl.exe request scan         # read the plugins of every harness again
.\tools\muroctl.exe request check        # resolve the sources, then the changes a sync would make
.\tools\muroctl.exe request plan         # the changes a sync would make, without resolving the sources
.\tools\muroctl.exe request apply --input .\apply.json   # {"plan_id": "<the id plan returned>"}
.\tools\mukade.exe harnesses             # the coding agents found on this computer
```

[Desktop CLI reference](docs/desktop-cli.md) · [Example requests](examples/desktop/README.md) · [The desktop app in detail](docs/desktop.md) · [Design record](docs/adr/ADR-0023-global-desktop-registry.md)

### Muro as a harmonizer

A harmonized package is what the factory makes of several pinned sources, skills and plugins: **one package** with one catalog of capabilities, one coordinator and a release for every supported harness. Overlapping skills are merged and their conflicts resolved, and each capability states what it produces and which checks prove it. At run time the host AI classifies each request by meaning, Python validates the plan, and the steps run one capability at a time, each handing its outputs to the next. The package stands in for the skills it absorbed: they are not installed beside it.

<img src="docs/assets/screenshots/package-guide.png" alt="A package's offline guide with one example path selected: a landing page with scroll animations goes through Visual Direction, Motion Principles and GSAP ScrollTrigger Implementation, with the outputs each step hands to the next." width="880">

<sub>`GUIDE.html`, the offline guide in every release of a package, with one example path selected.</sub>

- **Its catalog.** `ROUTER.md` has one row per capability: its role, its stack constraint, its prerequisites, its outputs and its intents. Each file under `capabilities/` holds one procedure with its checks, tools and sources.
- **Its guide.** Every release carries `GUIDE.html`, an offline page that opens on the decision graph. The reviewed examples are its paths, and the catalog, the source pins and the commands open on demand.
- **How a request is routed.** The host AI chooses capability and intent pairs by meaning, never by keyword. A request can take one step, several steps in order, the same capability twice, or nothing at all.

This repository holds no package. The factory's tests use an invented one, [`tests/fixtures/package/`](tests/fixtures/package/): a small publishing workflow of eight capabilities from two sources. Its sources are remotes that do not exist, so it validates and is never fetched or built:

```sh
python muro_build.py --manifest tests/fixtures/package/sources.json --validate
```

| You ask | The package runs |
| --- | --- |
| Check the facts in draft.md against the report it cites | `fact-check` |
| Plan a new story about river restoration, decide how it moves while scrolling and build it in our project, which uses GSAP | `story-brief` → `pacing-spec` → `scroll-build-gsap` |
| Extract the text of manuscript.pdf, then convert chapter-3.docx to EPUB | `manuscript-files` twice: extraction, then conversion |
| Book a venue for the launch party | Nothing: no capability matches, and the coordinator stops |

These are the four [reviewed examples](tests/fixtures/package/guide-examples.json) of the fixture. A package can also carry a session policy, made from its sources' own words or from its owner's Markdown instructions; the fixture's is [one owner file](tests/fixtures/package/custom-instructions/plain-words.md). The complete adapter loads the policy through the host's system or developer channel, before any skill is chosen. Before it, every plugin with a skill adds a **Muro system** section of its own: its skills with what each covers, and the rule to use them also inside a larger task and on every later change ([ADR-0037](docs/adr/ADR-0037-natural-use.md)).

**Install a package.** A package is released from its own repository. Unzip its release and follow `INSTALL.md` in the adapter folder of your harness ([Supported harnesses](#supported-harnesses)). Then ask in plain words, or run the package's own command. To make a package, see [Build your own package](#build-your-own-package).

[Browse the catalog](tests/fixtures/package/ROUTER.md) · [Read the capabilities](tests/fixtures/package/capabilities/) · [See the source manifest](tests/fixtures/package/sources.json) · [Delivery decisions](tests/fixtures/package/delivery.json)

## Supported harnesses

| Harness | Desktop app | Package adapter | Native session instructions | Declared source command hooks | Declared MCP servers |
| --- | --- | --- | --- | --- | --- |
| <img src="docs/assets/branding/harnesses/claude-code.svg" width="24" alt=""> **[Claude Code](https://code.claude.com/docs/en/plugins/mods/reference)** | Yes | `adapters/claude-code/` | `prompt.compose` system section | Supported | `.mcp.json` of the plugin |
| <img src="docs/assets/branding/harnesses/codex.svg" width="24" alt=""> **[Codex](https://developers.openai.com/codex/hooks/)** | Yes | `adapters/codex/` | Developer context on session and subagent start | Supported | `mcp.json` of the plugin |
| <img src="docs/assets/branding/harnesses/opencode.svg" width="24" alt=""> **[OpenCode](https://opencode.ai/)** | Yes | `adapters/opencode/` | System parts via the V2 package plugin API | — | `mcp.transform` in the package plugin |
| <img src="docs/assets/branding/harnesses/pi.svg" width="24" alt=""> **[Pi](https://pi.dev/)** | Yes | `adapters/pi/` | Named system section via a package extension | — | `registerMcpServer` in a package extension |
| <img src="docs/assets/branding/harnesses/hermes.png" width="24" alt=""> **[Hermes Agent](https://github.com/NousResearch/hermes-agent)** | Yes | `adapters/hermes/` | Registered system prompt section up to 4,000 characters; a longer policy goes whole through `pre_llm_call` | — | A second, portable package: `adapters/hermes-mcp/` |
| **[Antigravity CLI](https://antigravity.google/docs/plugins?tab=cli)** (`agy`) | Yes | `adapters/antigravity/` | The plugin's `rules/AGENTS.md` up to 24,000 bytes; a longer policy goes whole through a `SessionStart` hook | Supported | `mcp_config.json` of the plugin |

The desktop app also finds DeepSeek, which has no plugin adapter yet. For Antigravity the harness's folder is the `.gemini\config` folder of a user folder ([desktop guide](docs/desktop.md)). Each package adapter is a native adapter in the generated release; its `INSTALL.md` covers the host API, installation and activation limits.

Installing the **complete adapter** lets the harness load the session instructions, the active hooks and the MCP servers declared in `delivery.json`, subject to the host's permissions and trust settings. A source that ships its own MCP server is absorbed with it: the server starts from the files packaged at the pinned commit ([ADR-0030](docs/adr/ADR-0030-absorbed-mcp-servers.md)). A session reached the server's tool on Claude Code, Pi and OpenCode; Codex lists it; Hermes accepts the portable package and no Hermes session was run. See the [live runs](docs/verification/2026-11-21-absorbed-mcp-servers.md). A package can also declare commands the user types, each a shortcut that hands a fixed request to the coordinator: Claude Code, Codex, VS Code Copilot, Pi and OpenCode carry them in a form the model is not offered, and each `INSTALL.md` says what to type, or why its host has none. The earlier Claude Code handoff ran live. The revised handoff and the other four forms have no live run ([ADR-0044](docs/adr/ADR-0044-commands-the-user-types.md), [host forms](docs/verification/2026-12-05-host-command-forms.md)). For on-demand capabilities, the standalone `skills/<command>/` directory includes its launcher, catalog, prompts, helpers, notices and offline guide. Keep the directory intact and install any discovery entries alongside it.

Each adapter's `INSTALL.md` ends with the host's own install command. The Claude Code and Codex adapters are their own marketplace (`claude plugin marketplace add <adapter>`, `codex plugin marketplace add <adapter>`); Pi uses `pi install <adapter>`; OpenCode lists the adapter under `plugins` in `opencode.json`; Antigravity uses `agy plugin install <adapter>`. On Claude Code, Pi, OpenCode and Antigravity the declared session instructions are active with no further step. Codex runs a plugin's hooks only after you trust them once in `/hooks`. See the [live activation runs](docs/verification/2026-11-12-policy-active-by-default-live.md).

A package built with Muro completed a two-step workflow in live runs on **Claude Code, Codex, OpenCode, and Pi**. Hermes prompt registration was exercised through its real plugin API. See the [live harness runs](docs/verification/2026-11-12-all-hosts-live.md) and the [native policy checks](docs/verification/2026-11-12-native-policy-delivery.md) for the scope of each test.

[Harness logo sources](docs/assets/branding/harnesses/README.md)

## How the harmonizer works

| Phase | What happens |
| --- | --- |
| **Intake** | Muro exports the verified source selection. The host AI reads it, extracts supported intents, constraints and tools, and records what each part should become. |
| **Harmonization** | The host AI studies how the sources stand to each other and links those that work together, resolves overlaps and conflicts, defines variants and dependencies, and reviews delivery decisions across the whole package. |
| **Build** | Muro verifies pins, licenses, the catalog and examples, then packages the runtime, host adapters, notices and offline guide. |
| **Runtime** | The host AI interprets the request and chooses capability and intent pairs. Python validates that decision against the task, stack and catalog, expands declared prerequisites, and hands off one capability at a time. |

Intake sets the package scope. The host AI owns the meaning of intents and judges whether a conditional prerequisite applies. Output handoffs describe data flow independently of prerequisites. A package can expose **on-demand capabilities**, supply **session instructions**, or register **declared hooks**. The host AI records why each delivery form fits, and Muro emits the validated declarations. A package can also ship session policy alone with a header-only router and reviewed `no_match` guide examples.

[AI-owned routing](docs/adr/ADR-0003-ai-owned-intent-classification.md) · [Data flow and prerequisites](docs/adr/ADR-0012-data-flow-and-conditional-prerequisites.md) · [Delivery contract](docs/adr/ADR-0016-delivery-form-and-self-registering-releases.md)

<details>
<summary>Runtime protocol and evidence</summary>

A focused skill links to the packaged procedures it can perform independently. The host chooses the intent, follows the original instructions and runs the applicable checks. A capability with declared reads can fetch its saved inputs with `inputs --capability <id> --project <path>`. Required output handoffs use `record --direct`. An independent task can otherwise finish in the conversation.

Work with prerequisites, stack constraints, multiple operations, an active map or a request to resume follows the main skill's coordinated workflow. A project with custom classification rules or a runtime override uses that workflow throughout. The first compact plan returns `classification_rules`, the absolute path to the installed rules.

The factory runtime ships as `muro-runtime.zip` beside each independently installable launcher. The release-root launcher uses the copy in the Claude Code adapter. A project with its own `muro/` runtime retains its directory layout.

1. `plan --task "..." --project <path>` returns the classification context. The host AI copies `task`, `stack_tokens`, and `catalog_digest` into the decision and authors `status`, `selections`, `reason`, and `questions`, plus any declared `needs` judgments. Repeated capabilities can carry a distinct `step_id` such as `office-files#1`.
2. The host passes its decision as the `payload` of the coordinator’s `plan` tool call. The same runtime also accepts `--classification-json` or stdin through the CLI. Use `--brief` for the index and `--compact --focus <ids>` to read selected capabilities in full; a discovery entry's name in `--focus` stands for all its capabilities, so the first call can name every area the result needs. The selection is sized to the result the user wants, not to the words of the request ([ADR-0037](docs/adr/ADR-0037-natural-use.md)). `direct` returns one step, `confirm` returns an ordered plan to approve with `--confirm`, and `no_match` or `needs_clarification` stops execution. When the user asked for the work to be done, `--confirm` goes on the classification call itself and the result is the first step. A capability in focus through an entry's name lists its tools by name; what it uses each for comes with its step, and before that when `--focus` names the capability. Every answer carries the arguments of the tool call that follows it (`submit_arguments`), and a catalog answer names in `needs_to_judge` the capabilities whose selection carries a `needs` judgment ([ADR-0043](docs/adr/ADR-0043-coordinator-transport-and-state.md), amendment of 2026-12-04).
3. Submit outputs and checks with the returned `step --project <path> --map-id <id> --capability <step> --step-json <json>` arguments. A step answers only the checks its result lists: those its capability declares for the intent chosen for that step (`intent_checks`). A check recorded on the wrong step is rejected, and `not-applicable` is accepted only for a check with a declared condition (`check_conditions`, [ADR-0018](docs/adr/ADR-0018-checks-scoped-to-the-step-intent.md)). An output handed over as an object or a list is recorded as its JSON text. The runtime also accepts separate `record`, `check`, and `complete` calls. The coordinator holds a tokened writer lock during state changes. Use `unlock --token <token>` to recover after a crash.
4. Use `resume --project <path>` to continue the saved decision. When the user changes the request, classify it again and use `plan --amend`. By default the steps run again. The host may pass `--preserve-completed <steps>` for work it has checked against the revised request. For example, a change to a site's animation can reuse an approved page outline, while a change to its audience and offer requires a new outline. Confirmation replaces the saved map. Use `--new` to start a separate task.

Capabilities hand outputs over through their `## Output handoff` sections using the step's recorded outputs. The coordinator keeps its metadata in the current worktree's Git metadata or in system temp for a directory without Git. Set `MURO_STATE_HOME` to an absolute user-writable directory outside the project to override its location. Work in the current checkout unless the user explicitly requests isolation. For that request, reuse the Git worktree assigned to the task. If a new one is needed, use the host's native Git worktree tool when available, or `git worktree add` otherwise. Keep disposable files in system temp for the duration of the task. Helpers resolve under the package root. `python muro.py session-context` prints the Muro system section and the declared policy for inspection. Policy changes invalidate earlier decisions through the catalog digest.

[Classification prompt](prompts/classify.md) · [Output ownership and writer lock](docs/adr/ADR-0004-output-owners-conflicts-and-map-writer-lock.md) · [Runtime lifecycle](docs/adr/ADR-0013-runtime-lifecycle-discovery-and-factory-isolation.md)

</details>

## Build your own package

The factory needs **Python 3.10+** and **Git**. Building verifies the pinned sources, so it needs network access. From the repository root, validate and build a package, where `<package>` is its directory:

```sh
python muro_build.py --manifest <package>/sources.json --validate
python muro_build.py --manifest <package>/sources.json --build
```

The release lands in `<package>/dist/<slug>/`; when a build is already there, pass `--out <fresh-directory>`. Open its `GUIDE.html` and choose an example under **Percorsi** (Paths), or load it in Claude Code for one session:

```sh
claude --plugin-dir <package>/dist/<slug>/adapters/claude-code
```

Run the package's command and ask for something its catalog covers. For another host, open the `INSTALL.md` in its adapter directory.

<details>
<summary>Inspect what the harness receives</summary>

```sh
python <package>/dist/<slug>/muro.py plan --task "<a request the catalog covers>" --project .
```

`classification-required` returns the task context, catalog, and instructions the host AI uses to choose a route. With a valid selection, the launcher returns either a single step or a plan to confirm.

</details>

### The factory command line

The same operations are subcommands of one CLI: `python -m muro validate --manifest tests/fixtures/package/sources.json`, or install the `muro` command with `pip install -e .` from this checkout (editable; the factory's prompts sit beside the package). `muro --help` lists every command, including two the flag interface does not have: `review` prepares a host-AI re-examination of the package's recorded decisions against its pinned sources, and `baseline` reports, read-only, which source pins are behind their upstream ([ADR-0021](docs/adr/ADR-0021-factory-cli-executable.md)). `repin` moves one pin with no AI when the files its intake read are the same at the new commit and nothing new was added upstream, and says why the AI must move it otherwise ([ADR-0040](docs/adr/ADR-0040-runs-that-spend-nothing.md)).

The factory can also run its AI-owned steps itself ([ADR-0022](docs/adr/ADR-0022-agentic-cli-mcp-and-absorb.md)): `muro mcp` serves the operations to an MCP host (add it to Claude Code or Codex and the host AI drives intake, harmonization and review through its own tools), `muro agent` runs the same steps through an OpenAI-compatible endpoint (API key from an environment variable, never an argument), and `muro absorb <repo-url> <dir> --harness <h> --home <path>` takes one skill from a repository link to an installed plugin in one command: scaffold (`muro init`), intake, harmonization, build, then `muro install`, which executes the built adapter's own INSTALL.md against the harness home you name.

The full command reference, with every command, parameter, exit code and worked example, is [docs/cli.md](docs/cli.md).

### A package of your own

Start with the layout below (the fixture in `tests/fixtures/package/` is a small complete one) and give the new package its own identity and source selection. Each package can supply its own prompts or runtime, with Muro's factory defaults available out of the box.

| File | What it holds |
| --- | --- |
| `sources.json` | Package identity, source pins, licenses, selected paths, exclusions, runtime dependency notes, and intake goals. Optional `intake_only_paths` name selected files the generated plugin does not need at run time: they are read at intake and not shipped in the release. `omissions` (`{paths, reason}`) explain each file the selected files name and the plugin does not need; `media_paths` declare the images, fonts and other binary files that travel ([ADR-0026](docs/adr/ADR-0026-source-coverage-evidence-at-intake.md), [ADR-0027](docs/adr/ADR-0027-declared-binary-media.md)) |
| `capabilities/*.md` | Intents and exclusions, procedures, outputs, checks, tools, hooks, and relationships. With more than one intent, `intent_checks` says which checks each intent answers; `check_conditions` gives the case in which a conditional check applies ([ADR-0018](docs/adr/ADR-0018-checks-scoped-to-the-step-intent.md)) |
| `ROUTER.md` | Catalog index with one row per capability and the harmonization record |
| `guide-examples.json` | Reviewed requests with explicit decisions that the guide validates and illustrates |
| `entries.json` | Optional discovery skills that point into the same catalog. Each entry's `absorbs` names the originals from `plugin.replaces` it stands in for, written into its description by the build ([ADR-0019](docs/adr/ADR-0019-absorbed-originals-named-at-discovery.md)) |
| `delivery.json` | Optional delivery decisions, session text, hook declarations, the MCP servers a source ships ([ADR-0030](docs/adr/ADR-0030-absorbed-mcp-servers.md)) and the commands the user types ([ADR-0044](docs/adr/ADR-0044-commands-the-user-types.md)) |
| `custom-instructions/**/*.md` | Your own instructions in free Markdown; the host AI decides their form and scope during harmonization |
| `eval-cases.json` | Optional routing examples. Each case names the expected status and ordered capabilities. Add `expect.selections` to score intents, repeated steps and conditional prerequisites. Use `alternatives` for additional complete routes the request allows. |

1. **Prepare intake.** Run `muro intake <source-id>` with the new manifest. Give the host AI the prompt and evidence under `.muro/factory/intake/<source-id>/` beside the manifest. The evidence includes `coverage.json`: what the source holds outside your selection and which of it the selected files name, so the AI can complete `selected_paths` before it writes a capability ([ADR-0026](docs/adr/ADR-0026-source-coverage-evidence-at-intake.md)).
2. **Harmonize.** Run `muro harmonize` and give the host AI the context under `.muro/factory/harmonization/`. Review the resulting catalog, rationale, and examples.
3. **Verify and build.** Run `muro validate`, `muro check-sources`, and `muro build` separately with `--manifest <path-to-sources.json>` each time. The release lands in `dist/<slug>/` beside the manifest unless you supply `--out`.
4. **Keep it honest over time.** `muro baseline` says which pins fell behind their upstream (exit 1 when one did), and `muro review` prepares the host-AI re-examination of the recorded decisions before you re-pin or re-harmonize. Both change nothing by themselves. `muro repin` moves a pin by itself only when nothing its intake read changed.

Every step also works through the legacy flags (`python muro_build.py --manifest … --validate`).

[Intake prompt](prompts/intake.md) · [Harmonizer prompt](prompts/harmonizer.md) · [Delivery prompt](prompts/delivery.md) · [Review prompt](prompts/review.md) · [Factory and package boundary](docs/adr/ADR-0011-factory-separate-from-its-packages.md)

### Add your own instructions

Create `custom-instructions/` beside your package's `sources.json` and add any
UTF-8 `.md` files, including subfolders. No frontmatter or special filenames are
required. For example, a file can ask for short progress updates while waiting,
making important changes or deciding autonomously.

1. Write or edit your Markdown files.
2. Prepare the AI handoff: `python muro_build.py --manifest <package>/sources.json --harmonize`.
3. Ask your host AI to read `.muro/factory/harmonization/PROMPT.md` beside that manifest and apply its resulting delivery/catalog changes to the package. The preparation includes an exact snapshot of your Markdown. **The command prepares evidence; the host LLM performs the harmonization.**
4. Validate and build into a fresh directory using the commands below, then install the resulting complete adapter following its `INSTALL.md`.

```sh
python muro_build.py --manifest <package>/sources.json --validate
python muro_build.py --manifest <package>/sources.json --check-sources
python muro_build.py --manifest <package>/sources.json --build --out .scratch/custom-instructions-release
```

The AI chooses whether each part becomes permanent system/developer guidance,
an on-demand capability or a supported hook, and records its reasons and any
coexistence changes. Filenames and ordering never decide precedence. Adding,
editing, renaming or removing files requires another harmonization; validation
refuses delivery tied to older inputs. Original files stay untouched in your
source package. A release carries only originals that its runtime needs.

See the [complete user guide](docs/custom-instructions.md) for the desktop path,
removal, verification and delivery metadata, and
[ADR-0024](docs/adr/ADR-0024-custom-instructions-markdown.md) for the decision. A rule delivered as session
policy needs the complete native adapter; invoking a skill alone does not
activate permanent instructions.

<details>
<summary>Source pins, licenses, and runtime dependencies</summary>

Each source records a full commit SHA. `pin: release` ties it to a published tag, `pin: static` holds a reviewed commit, which is how an upstream without releases or tags is pinned, and `pin: head` follows an upstream commit by commit, so each of its commits stops the check until the pin is moved. Re-pinning calls for a review of the selected paths and license notices.

The source gate accepts MIT and Apache-2.0, checks selected paths for nested licenses and SPDX conflicts, and ships applicable licenses and notices. A declared `license_path` covers its own subtree. A source that bundles third-party code in a prebuilt file declares the file listing those notices in `notice_paths`; it ships with the source and the aggregated notice points at it. Images, fonts and other binary files are refused unless the source declares them in `media_paths`, which the intake does after reading how the source licenses them; the gate does not read those rights. A file that the selected files name must be selected or explained in `omissions`, or the check and the build fail.

Upstream code stays inert during intake and build. If a selected capability needs a missing runtime tool, the host checks permissions, reports the official source and install location, uses the narrowest workable scope, and verifies the tool before continuing. Active hooks must have an explicit delivery declaration. Hook commands use literal argv, and Windows batch shims require declaring the executable and script directly.

[Pin policy](docs/adr/ADR-0009-pin-mode-per-source.md) · [Apache notices](docs/adr/ADR-0005-apache-appendix-notice-in-license-gate.md) · [License scope](docs/adr/ADR-0006-license-file-inside-the-source-folder.md) · [Bundled third-party notices](docs/adr/ADR-0025-declared-third-party-notices.md) · [Runtime dependencies](docs/adr/ADR-0007-capabilities-install-missing-runtime-dependencies.md)

</details>

## Ecosystem

| Project | What it does |
| --- | --- |
| **[Shinatama](https://github.com/acaprino/shinatama)** | Run multiple coding-agent harnesses in tiled terminals from a local-first desktop workspace. |
| **[Mukade](https://github.com/acaprino/mukade)** | Browse, export, and move coding-agent sessions between harnesses with a CLI, terminal UI, and Rust library. Muro uses it to find harnesses. |

## Contributing

See [AGENTS.md](AGENTS.md) for repository conventions. [Architecture decisions](docs/adr/README.md), the [functional requirements](docs/frd/README.md), and [verification records](docs/verification/) explain how the desktop app, the factory and the adapters fit together.

Muro's tests run in GitHub Actions, in the Verify workflow (`.github/verify.json` lists its checks), on every push to and pull request to `develop` (and by hand on any branch), in one job on Linux. The whole Python suite runs there: no test names a package, and the tests that need one use the fixture in `tests/fixtures/package/`. A package has its tests, its source check and its build in its own repository, so a problem of a package cannot fail Verify or block a release of Muro. Locally, run the tests of what you changed:

```sh
python -m pytest -q tests/test_<area>.py
python muro_build.py --manifest tests/fixtures/package/sources.json --validate
cargo test -p muro-registry -p muro-desktop-runtime
npm test
npx tsc --noEmit
```

The checks that drive the real executable, `native-shell.mjs` and `.github/scripts/desktop-smoke.ps1`, run in the release, on the program it publishes: see [the desktop app in detail](docs/desktop.md#verification).

For source and packaging changes, also run `--check-sources` with a real package's manifest and stage a fresh release with `--build --out <fresh-directory>`. Use `--check-sources --offline-pins` to check manifest pins and local repositories offline. For changes to the routing prompt or catalog, use `--prepare-eval` and score the host AI's decisions with `--score-eval <decisions.json>`.

The screenshots in this README come from `node apps/desktop/tests/screenshots.mjs`, which uses demo data; `MURO_GUIDE=<a release's GUIDE.html>` adds that release's guide. Since the window moved to React on Sigrid the script draws only the Projects list and the project workspace, and it has not been run on the React window yet: the pictures of Sync, the review sheet, the harness panel, Settings, Activity, Adapt with AI and the first run are those of the earlier window, and stay as they are until those pages return ([the desktop app in detail](docs/desktop.md#the-window)). A release is the pull request develop → main, merged only when the Verify run on develop's tip is green: the release workflow builds, starts the program it built on a real window (the checks above), and publishes only when they pass; it does not run the tests again. Every merge of `develop` into `main` publishes a Muro release. A package is released from its own repository, by its own workflow.

[Routing verification](docs/verification/2026-11-09-ai-owned-routing.md) · [Guide verification](docs/verification/2026-11-10-release-html-guide.md) · [Routing eval and development principles](docs/adr/ADR-0015-design-principles-from-first-real-use.md)

## License

[Apache-2.0](LICENSE).
