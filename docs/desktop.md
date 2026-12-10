# Muro desktop: harness manager, plugin sync and updater

The desktop interface is a React app in Imago's shell (`@acaprino/imago`, with the Rust crate `imago-shell` for the
window), its screens made of Sigrid's parts (`@acaprino/sigrid`; [ADR-0031](adr/ADR-0031-desktop-on-sigrid.md)). The React window took the place
of the Imago window and is not complete: it has the Projects page, where a project is read, simulated and now also made and
changed ([Changing a project](#changing-a-project)), the Sync page, the Activity page ([Activity](#activity)) and the look of
the window in Settings. The sections of Settings other than Appearance and the first run are not in it yet (the plan R3,
kept outside this repository, is meant to bring them back). Until then a person cannot change the other settings in the window. The tray, the background
worker and the registry are as they were, so automatic sync still runs, and the registry's operations stay available
through `muroctl` and `muro` ([CLI reference](desktop-cli.md)). [Imago migration](imago-migration.md) records what the
old window took from Imago, kept as history.

## The window

One window with four tabs, **Projects**, **Sync**, **Activity** and **Settings**. It opens on Sync. It is Imago's `AppWindow` (title bar, status row, content, inspector, actions, foot) in Muro's accent
(hue 170).

**The frame.**

- The title bar has Muro's mark and name, the four tabs (under 860 px wide they move to a row under the bar), the
  **Commands** button and the window's three buttons. The shell draws them and wires them to the crate: the caption buttons
  and Snap Layouts, the zoom, kept per machine as `muro.zoom`, and, in a release build, the guard of the browser's own keys.
- The status row says the state of the sync in words (*No harness*, *Not checked yet*, *N changes waiting*, *Needs
  attention*, *A harness cannot be read*, *Sources not checked* or *In sync*), the last check and the next one, and how many
  harnesses Muro manages. The foot says whether automatic sync is on, the last sync and the size of the list, and, with room, the
  keys that work. Both read the snapshot and the check the registry recorded, so a window opened after the background worker
  checked says what the worker found.
- `Ctrl+K` opens the command palette: **Check now**, the four pages and the theme choices. `Ctrl+F` says that no page has a
  search yet, and `F6` goes to the next region.
- The theme is **Light theme**, **Dark theme** or **System theme**, chosen in the palette; dark until one is chosen. The choice
  is kept in the WebView's own storage (`muro.theme`) and by the crate, which shows it before the first frame. The surfaces
  are opaque.
- The window reads the registry again when it is shown from the tray, when it gets the focus and every 30 seconds while it
  has the focus, unless a request of the person is waiting.

**Projects.** The list shows each project file with its version, file and counts (or *Cannot be read* and the reason, for a
file that does not open), and keeps the plugins installed as published apart, under **Installed as published**. **New
project…** (the one solid button of the list) makes a project from the plugins and skills you name, and **Open project
file…** adds an existing one through the shell's file dialog (the button is not shown where the shell has none). On every
project, **Remove from list** takes it off after asking, leaving its file
alone, and **Delete…** deletes its file as well, after asking. While an AI run goes the list shows its card above the table,
and **New project…** is off with the reason. [Projects](#projects) says what a project file holds.

A project opens on its workspace. Its head says the project's name, version and counts, its file with **Open folder** (the
file manager on the file's folder, `open_folder`; the button is gone for the session where the shell cannot open folders),
and its repository and branch, its author and its creation date, and **Edit details…**. Below the head comes the card of the
project's AI run, while there is one to say, and then three regions side by side:

- a panel at the left with four views: **Inputs** (the plugins and skills the project absorbs, each with its pin, its
  license and what it became, and your custom instructions), **Examples** (the simulator and the documented examples,
  [below](#the-simulator-and-its-engines)), **Records** (the decision records, which you add, edit and delete by hand) and
  **Runs** (one row per harmonization, newest first, with its version, changelog, result, budget and engine);
- the decision graph in the middle: the discovery entries, closed until opened, with their capabilities under them. A closed
  entry shows its name only, an open one also the first sentence of its "Use when". What the plugin declares between two
  capabilities is a line of its own kind, told by its dash and its words: *runs first* solid with an arrowhead, the AI's
  label of the condition dashed (needs, on a condition), *never together* dotted with no arrowhead. The words show while
  one of the two is chosen or on the lit path, and a screen reader hears them always. Choosing a capability opens the
  entries of what it is joined to, so its lines are drawn. A documented example or the AI's answer is a numbered path:
  each step's number in a dot on its capability, the line between two steps in the accent, the rest dimmed. Choosing an
  input marks the capabilities it went to. Either opens the entries that hold what it lights and brings that into the
  view. The view is never drawn smaller than a name can be read (about 11 px); a graph too large for that, such as
  fifteen closed entries, starts at its first entry, and the rest is a pan, the small map or the find field away;
- the details of what is selected (an example, an input or a capability) in the inspector at the right: docked from 1000 px,
  and a panel over the end of the graph under it. Under 620 px the left panel becomes a drawer, opened by a button.

At the foot are **Review decisions…**, **Harmonize again…**, **Install via Sync…**, **Export to folder…**, **Release…** and
**Add input…**, the last one the solid button. **Harmonize again…** and **Add input…** start an AI run, and are off, with the reason, while
another run goes. **Review decisions…** is disabled while the review operation is in development.
**Install via Sync…** opens this plugin's Sync details or starts **Add plugin** with the project file and name filled in.
Choose the targets there and apply the changes in Sync. **Release…** puts the project's file into its repository; it is off, with the reason,
for a project that names none. [Changing a project](#changing-a-project) says what each change does. The open project, its view, the
selection and the request being typed survive a reload of the page (session storage, key `muro.project`); a simulation that
was waiting for the AI never comes back as waiting.

**Settings** has the Appearance section only (the theme and the glass); the other sections and the first run are not shown. The tray and the background
worker go on meanwhile ([Runtime and storage](#runtime-and-storage)). Where a section below names a button of the Settings page
(Adapt with AI, the Settings sections), it names the operation of the service that the page drove; the window has no such button now.

### Activity

**Activity** says what Muro did, newest first. Its parts, from the top:

- the AI run that is going, if one is (the card of the Projects page, with the run's phase, time, budget and log): **Cancel** asks first (*Cancel adaptation?* or *Cancel run?*, *It cannot be resumed.*, answered with **Cancel adaptation** or **Keep running**) and then asks the runtime to stop it;
- **History**, with the filter *All*, *Sync*, *AI runs* and *Problems*. The entries are the events the service and the background worker wrote (`activity` of the snapshot: a check, a sync, *Automatic sync*, *Background check*, a saved plugin or harness, a saved setting) and the AI runs that are over (adaptations and project runs, dated by their start). A problem is any entry whose status is not complete, completed or ok. An action the window has no words for is shown as the service named it. An entry has its title, its time, the outcome when it is not a success, the service's message and, for an AI run, its log.

The page reads the registry again when it opens, because the worker writes events while the window is elsewhere; what the window holds shows meanwhile. It says nothing when a run ends: the window already does (the runs are read by `useJobs`). Sigrid has no timeline, so each entry is a row made of its text and badge parts. The list is `pages/activity/entries.ts` (tested in `tests/activity.test.ts`), the page `pages/activity/Activity.tsx`.

Windows-first native portable Tauri application. The Rust registry and desktop runtime live in `crates/`; the UI and native shell live in `apps/desktop/`. The Python factory remains independent and standard-library-only. The GUI communicates with bundled `tools/muroctl.exe` over correlated NDJSON; that backend invokes bundled `tools/mukade.exe`, the program of Mukade's latest release, for discovery and executable resolution. Both tools can also be called directly. See [CLI reference](desktop-cli.md).

## Run from source

Requires Node/npm, Rust with the Windows build tools, Git and WebView2. Install dependencies with `npm ci`. Stage the private Python/factory resources into a **new** directory (this needs the network, see below):

```powershell
python scripts/desktop_resources.py --out apps/desktop/src-tauri/resources
npm run desktop
```

The resource command verifies the official embedded Python archive hash and refuses to replace an existing directory; `--archive` takes an already downloaded copy of that archive for an offline build. The staged `factory/` is a copy of `muro/`, `prompts/` and the ADRs, and AI adaptation in the app runs that copy. The command stages no package: Muro ships no project (owner decision of 2026-11-25). **This step needs the network** for the Python archive; `--archive` takes an already downloaded copy of it. When the factory changes, stage to a new directory and swap it in place of `apps/desktop/src-tauri/resources`; a stale copy runs the old factory. Build the CLI tools with `cargo build -p muro-desktop-runtime --bins` and stage Mukade beside them with `python scripts/desktop_tools.py --only-mukade --out target/debug/tools` before launching the app. `npm run build` builds the frontend, `cargo build -p muro-desktop --features custom-protocol` embeds it in a native development executable (the one the packaging command below expects; a debug build keeps a console window). `npm run desktop:build` builds the optimized executable without publishing or installing it.

For an optimized production folder in one step, run `build-release.bat` from the repository root. It runs `.github\scripts\build.mjs`, the build the release runs, from what `.github\release.json` says: `npm ci` when `node_modules` is missing, fresh resources and tools staged under `.scratch\release` (Git, curl and the latest release of Mukade, which is never built here), release executables, the portable folder in `release\` (made again on every build) with its installer in `release\installer\` where Inno Setup 6 is installed, and the staging removed; cargo's `target\` stays as the build cache. Then it installs `release\` into `D:\Software\Muro`: the install copies over the folder, `data\` and anything else only the install holds stay, and it waits while Muro runs from there. `--no-install` stops at `release\`, `--target <folder>` installs elsewhere, `--jobs N` limits parallel Rust jobs. It does not publish, sign or zip the folder. Every app of the suite has the same script.

To prepare a complete portable folder by hand, use fresh output paths:

```powershell
python scripts/desktop_tools.py --out .scratch/portable-tools
Copy-Item target/debug/muroctl.exe .scratch/portable-tools/
python scripts/desktop_package.py --exe target/debug/muro-desktop.exe --resources apps/desktop/src-tauri/resources --tools .scratch/portable-tools --out .scratch/Muro-portable
```

The tools script verifies the official Git and curl archive hashes, retaining licenses and runtime files. It takes Mukade and its license from Mukade's latest release ([reproduce bundled tooling](desktop-cli.md#reproduce-bundled-tooling)); the packager puts the license at `LICENSES/Mukade-LICENSE.txt`. The package includes the application, CLI executables, private resources, documentation, examples and SHA-256 manifest. It requires Windows WebView2; managed AI harnesses remain their own installed applications. Move the whole folder, not just `Muro.exe`.

## Registry workflow

**Installing from a project file**

If the file is already in **Projects**, open **Sync → Install from a project**, find its filename and choose **Choose harnesses…**. Select the destinations and add the plugin. The drawer closes as soon as Muro saves it. The row updates as its builds become available.

In the plugin row, use the button in the destination column to install or update just that plugin. **Select for sync** enables a compatible destination. **Check installation** reads a new profile and presents the proposed change. **Check now** checks the full list and shows the current source while it runs.

1. In **Sync → Add plugin**, choose **Choose .mp file…**, enter a full file path, or paste a Git repository URL. Muro uses a single `.mp` at the selected source root. For a nested file or multiple archives, append the exact path, such as `#tools/reviewer.mp`. A repository follows the plugin's update policy.
2. Use **Check source** to preview the archive's variants. Select the target harnesses under **Install on** and add the plugin. Its details show the archive filename and the included and missing harnesses. A missing variant leaves that target waiting. Review and apply the ready changes in Sync.
3. To save a standalone copy, choose **Export to folder…** in the plugin details and select a variant and destination. You can export a variant even if you have no managed installation of that harness. If the checked file changes, run **Check for updates** before installing or exporting again.

**Other plugin sources**

1. Choose the harnesses to manage: in the first run, or with **Add harness** in Sync. Muro finds the executables with Mukade; each instance's configuration root is explicit, and a discovered session store is not a plugin root.
2. **Add plugin**: give its source, tick its harnesses and choose its update policy. **Check now** (or **Check for updates** in the plugin's panel) resolves the source to inspect native distributions and record the upstream revision. In a source without a project file, Muro looks where each harness itself looks, and the structures of different harnesses live side by side in one source: `adapters/<harness>` (the layout of a Muro build), else the harness's manifest at the root (`.claude-plugin/plugin.json`, `.codex-plugin/plugin.json` or a portable Codex `plugin.json`, `package.json` with a Pi, OpenCode or DeepSeek bundle declaration, `plugin.yaml`, Antigravity's `plugin.json`), else the one plugin folder the harness's marketplace at the root lists (`.claude-plugin/marketplace.json`, with `./` paths or bare names under `metadata.pluginRoot`; `.agents/plugins/marketplace.json`, with local paths). A marketplace entry from another repository or a package is not followed, and Muro does not choose among several plugins of one marketplace: the plan names the sources that choose one. When two or more plugins of a marketplace share one folder (`anthropics/skills` lists four with `"source": "./"`), Muro installs none of them, because it cannot install one alone yet; the plan says, for example, "the source's Claude Code marketplace defines 2 plugins in one folder (document-skills, example-skills); Muro cannot install one of them alone yet". A manifest at the root is found before the marketplace is read. Each harness is resolved on its own: files of one harness that cannot be read (a manifest that is not JSON, say) leave that harness without a build, with a reason that starts "the source's Codex files cannot be read: " (or the name of the harness), and the builds found for the others are still recorded. As in Claude Code, a plugin a Claude Code marketplace lists needs no `.claude-plugin/plugin.json` and no version in it: the name and the version come from the manifest, else from the marketplace entry, else the version is the first 12 characters of the commit (of the folder's content for a folder on this computer), and Muro writes them in the marketplace it installs from. A folder with no manifest is a Claude Code plugin only when a marketplace lists it. A source with none of these is looked at one folder down for a Muro build (`<folder>/adapters/<harness>`): the address of a repository whose build is in a folder of its name is enough for every harness, and several such folders are not chosen from. If that still leaves Antigravity or OpenCode without a build, Muro checks the local folders named in the repository's Claude Code and Codex marketplaces. It uses a single matching folder and asks for an explicit source path when there are several. For OpenCode, a local `./server` or `.` export with an `opencode` entry point or a declared `@opencode/plugin` dependency also identifies a package. Any other plugin in a folder of its repository is reached with `#folder` after the address. Prepared local distributions can also be entered directly, under Advanced.
3. If a distribution is missing, start an AI adaptation job. A real Claude Code agent performs intake and harmonization; the factory independently validates, checks sources and stages the output. Status and log paths appear in Activity. It does not install the generated package. Two sources are refused before any AI process starts, so nothing is spent and no job folder is made: a folder that is in no Git repository ("AI adaptation needs a Git repository: this source is a folder that is not in one"; the repository is the nearest folder above the source, or the source itself, that holds `.git`), and a repository in which no file named like a license (`LICENSE`, `LICENCE` or `COPYING`, in any letter case, anywhere in it) is the complete MIT or Apache-2.0 text ("This source cannot be adapted: no file in the source is the complete MIT or Apache-2.0 text the factory accepts"). That check (`muro license-check`) is not the factory's license gate, which still decides: it passes when any such file passes. A repository licensed by a file with another name, `MIT.txt` say, is refused here and can be adapted from the command line, which has no such check. One adaptation serves every harness: the factory builds the adapters of all five, and the job registers each one for the harness you asked for, for every harness the plugin has no build for, and for every harness whose build Muro made earlier; a native or hand-entered build for another harness stays as it is. With automatic sync on, a harness of the plugin that was blocked for want of a build then gets its adapter at the worker's next run, with no review. The result is merged into the plugin's record as it is when the run ends, so renaming the plugin or saving a setting meanwhile does not discard it; it is refused only when the plugin's source or upstream revision changed ("The plugin's source changed during adaptation; adapt again") or the plugin is gone ("Plugin not found").
4. **Check now** calculates the plan, **Review** shows it and **Apply all** applies it. Applying verifies registry revision, observed inventory and artifact content again. A second plan after a successful sync has no operations. A plan with blockers (a plugin without a build, a harness that cannot be read) applies what is ready and leaves the blocked items out, when the review sheet's **Apply** or the background worker asks for it; without that request the service refuses the whole plan. On a harness that has a blocker nothing is uninstalled, because a plugin of your list whose build failed must not be removed as if it were outside the list. A plan that holds removals is applied only with their number: the request carries `confirm_removals` equal to it, which the review sheet's main button sends, or `skip_removals: true`, which **Apply without uninstalling** sends to leave the removals out. A request with neither, or with another number, changes nothing and is answered "This plan uninstalls 3 plugins; review it and confirm the removals" ("1 plugin" for one). The response says how many removals were left out (`skipped_removals`).
5. **Uninstall, asking first** (Settings → Sync for every harness, or **Uninstall plugins that are not in my list** in a harness's own panel) includes recognized installed plugins outside your list in the plan as removals, which wait for the confirmation of step 4. This does not authorize deleting sessions or arbitrary configuration files. All replacement artifacts are prepared before operations begin; incomplete inventory blocks application.

**Muro in your coding agent.** A Claude Code or Codex harness's own panel (its column header in Sync) has **Muro MCP server**: **Install** registers `muro mcp`, every tool of the factory, at user scope with the harness's own command (`claude mcp add`, `codex mcp add`), so each new session of that harness can validate, build and prepare intake and harmonization with Muro ([docs/cli.md](cli.md#muro-mcp---manifest-path---tools-namename)). The entry names this Muro's Python and factory by their full paths: when Muro is moved or updated elsewhere, the panel says **Another Muro**, and **Update** points the entry at this one. **Remove** takes it out at once; its notice has **Undo**. The panel uses the folder and the executable that are saved: with changes in the form, save first.

Upstream version/revision and each native or Muro-generated distribution version are shown separately. Changing a plugin's source clears every prepared distribution and its resolved upstream metadata; resolve or adapt the new source before syncing. Editing only a name preserves existing provenance. Stable resolution prefers published GitHub releases; explicit pins and HEAD are available. Sources without sufficient release information require an explicit choice instead of a guessed version.

Registry writes are revision-checked and atomic; native operations have a journal and are followed by an inventory scan. Failed or interrupted operations require inspection and a fresh plan, not blind replay. Reinstall is an explicit plan operation that uses the retained verified artifact, not today's source. It is also the way back from an update that failed: on Claude Code an update uninstalls the old copy before it installs the new one, so when the install fails nothing is installed, and **Plan a reinstall** puts the previous version back from its artifact (an install when no copy is there, a reinstall when one is). That needs the receipt of the previous version, the record in `receipts.json` of what Muro installed on a harness, and an install whose check fails keeps it: a first install, which has no earlier receipt, is recorded anyway so the next plan sees the copy as Muro's, while an update that fails its check leaves the receipt of the version that was installed as it was, and its artifact kept. After an update that renamed the plugin and failed its check, the new copy is not Muro's yet and shows as installed and not in your list. A sync enables a disabled plugin only when Muro installed it; one you added with **Add to my list** and disabled yourself stays disabled. On Claude Code a listed plugin Muro installed whose files are gone gets an update with the reason *Files missing*, and its enabled state is read from the user-scope row of `claude plugin list --json`. **Remove from my list** deletes the plugin's receipts: the copy stays installed and shows as not in your list. After a reinstall, the installed files must hash like that artifact on Claude Code, OpenCode and Pi; Hermes installs a Git clone, so there only the version and activation are checked. Codex is read from `codex plugin list --json`, which names no folder: Muro takes the copy Codex keeps in `plugins/cache/<marketplace>/<name>/<version>` of its home (a copy of the plugin's folder as it is, read on codex-cli 0.171.0), and with it a Codex plugin can be added to your list and its files compared like the others; its enabled state is the row's `enabled`. When one configured marketplace of Codex cannot be loaded (its folder is gone), `codex plugin list --json` and `codex plugin marketplace list --json` answer nothing, while Codex still starts and still adds and removes plugins (read on codex-cli 0.169.0). Muro then reads Codex's own files instead: a `[plugins."<name>@<marketplace>"]` table of `config.toml` whose marketplace is configured and whose copy is in the cache is an installed plugin, with the table's `enabled`, and the `[marketplaces]` tables say whether Muro's own marketplace is there. The harness is read and synced as usual, and Sync names the marketplace in a warning (*The marketplace old-notes points to a folder that is gone*) until a sync has repaired it. Your list is the truth, so the plan holds the repair, on a harness that keeps what is outside the list too: a broken marketplace with no plugin of your list is one more change, *Remove · The broken marketplace old-notes*, which the review sheet shows with the plugins that go with it and which is applied with the others (Apply all opens the sheet for it; the automatic sync applies it); a plugin of your list whose marketplace is the broken one is installed again from its own source, which writes Muro's marketplace anew. Muro removes with Codex's own commands, which work beside a broken marketplace (`codex plugin remove` for each plugin configured from it, then `codex plugin marketplace remove`, which alone leaves their tables and copies behind), and never writes `config.toml` itself. Claude Code lists its plugins beside a marketplace it cannot load (read on 2026-11-25), so nothing is read around there. Maintenance verifies stored artifacts and removes artifacts no installation receipt references; plans calculated before a cleanup must be recalculated.

**Fleet Surface across Muro plugins.** When two or more Muro-built plugins are active on the same harness, Sync deterministically compiles one shared `# Muro system` block in canonical slug order — listing every active plugin's exposed skills, a cross-domain co-invocation rule when a request or user symptom spans domains, and the combined roster of absorbed originals — at zero LLM cost and without modifying `.mp` archives or `data/project-cache` ([ADR-0045](adr/ADR-0045-fleet-surface-sync-and-symptom-triggers.md), [GLOSSARY](../GLOSSARY.md)). Derived staged artifacts live under `data/artifacts/<digest>/plugin` while receipts preserve `source_path` and `source_digest` for clean unfolding and verification. On Codex, Sync maintains one delimited `<!-- muro:system:begin --> … <!-- muro:system:end -->` section in `<CODEX_HOME>/AGENTS.md` carrying the shared `# Muro system` block and each active plugin's `always_on` policy (preserving user text outside the markers, stripping `muro.py session-context` hooks from derived Codex plugin files, and removing the block—or deleting an otherwise empty Muro-created `AGENTS.md`—when no Muro plugin remains active). On Claude Code, Antigravity CLI, Pi, OpenCode and Hermes, the alphabetically first active updatable Muro plugin carries `Fleet System Block + always_on` in its native policy channel while the remaining `N - 1` active Muro plugins carry only their own `always_on`. Whenever a target harness's unfolded model-visible skill count (`active Muro skills + other managed skills + unmanaged skills`) exceeds `15`, Sync uniformly folds every multi-entry Muro plugin on that target to its single `<command>` coordinator skill (`<= 1024` characters, `--brief`, user-only command skills kept) and unfolds them back when the total returns to `15` or below; the skill-surface warning appears only if the post-folding total still exceeds `15`, and `skip_removals` is refused on a target when keeping unlisted plugins would duplicate `# Muro system` or push an unfolded target above `15` skills.

## Projects

**What a `.mp` is.** One zip archive (ADR-0028 decision 12) that carries a package's whole state: `project.json` (the name, the plugin's slug and version, the author, the dates, the Git repository the project follows, if any), the package (`sources.json`, the capabilities, the router, `delivery.json` and the files its parts need), the copy of every input at its pinned commit with its license and notices, the built release of the plugin (its adapter for every harness), the decision records (`records.json`), the history of harmonization runs (`history.json`) and the `CHANGELOG.md`, and the prompts when the package has its own. It carries everything so the project rebuilds and installs without the network. The format and the commands that pack, unpack and read it are in [the CLI reference](cli.md) (`muro project`); the app reads a file only through them (`muro project info`) and never opens the zip itself. Git sees one binary file: the differences between two versions are shown by Muro, in the project's history and changelog.

**Where projects live.** The registry holds the list (`registry.projects`, `{id, path}` for each). A project opened with **Open project file…** stays where it is, so a project in a folder of yours is yours to move or delete: it is not copied. Muro ships no project and reserves no id (owner decision of 2026-11-25): a new data directory lists none, and a project that an earlier Muro copied into `data/projects/` stays listed and is an ordinary project, removed or deleted like any other. The factory unpacks a file once for each content into `data/project-cache/<digest>/`, and a plugin made from a project installs from that folder. If the file changes after Sync checks it, use **Check for updates** before applying or exporting that version. Installing from Projects also makes all included variants immediately available in Sync. Applying the plan installs the plugin on the selected destinations.

When a project file moves, the old row shows **File missing**. Choose **Locate file…** in that row, or open the `.mp` from its new location. Muro verifies the project identity and updates the saved path, the related Sync sources and their archive paths in one registry write. The plugin entries, harness selections and receipts stay attached. If the archive's bytes changed, the next source check verifies the new build before Sync can apply it.

**The page.** The workspace of an open project is described under [The window](#the-window): it reads the project's inputs,
decisions, records, runs and graph from `muro project info`, shows the simulator, and changes the project as
[Changing a project](#changing-a-project) says. **Install via Sync…** carries the project file into the regular Sync workflow, where
you select target harnesses and review the proposed installation.

## Changing a project

The Projects page makes and changes projects as [ADR-0032](adr/ADR-0032-desktop-projects-write-side.md) describes, in two
kinds of change. The factory commands and the runtime actions behind them are in [the CLI reference](cli.md) ("Writing a
project"); the page only asks and shows what the runtime answers. It never judges what a project means: that stays with the
AI that runs.

**An AI run** changes the package itself: its inputs, how they fit together, its instructions. The runtime runs Claude Code
on this computer, with its own credentials, in a work folder of the job, and the factory commits the result. The page sends
`create_project` for a new project and `project_job` (with an `operation`) for a change of one. [What a run can reach and
what it costs](#what-an-ai-run-can-reach-and-what-it-costs) is said below, and in every dialog that starts one.

- **New project…** (the list): a name, a plugin id (it follows the name until you type one), an author, a folder (the file is
  `<plugin id>.mp` in it; **Choose folder…** opens the shell's folder dialog, `pick_folder`, and is gone for the session where
  the shell has none), the inputs, one per line (an `https://` address, a folder of the repository after `#`, or the full
  path of a folder on this computer), your request in words (optional), a repository (optional) and the budget.
- **Add input…** (the foot of the workspace): one more input, by address or folder.
- **Harmonize again…** (the foot): the AI reads the inputs and the decision records again and fixes what no longer holds.
- **Move pin…** and **Remove…** on each input (Inputs panel). Move pin offers **Check for updates**, which asks
  `project_updates` (read only) how the pin stands against its upstream and fills the field with a newer release it
  reports; the field empty means the newest release. A frozen (`static`) pin follows nothing, so it moves only to a commit
  that is named: the check fills the field with the latest commit of its upstream when that is another one, and an empty
  field is refused. Removing asks first, with the focus on Cancel, and is not offered for
  the only input.
- **Instructions…** (Inputs panel): the Markdown files of the project's own instructions, added, edited or removed. Only the
  files that changed are sent.

A change of an existing project also takes a request in words (optional) and the version step (patch, minor or major; adding
or removing an input starts on minor, the others on patch). Every run takes a maximum budget in US dollars, 5 by default,
above 0 and at most 100, which Claude Code checks between turns, so a run can end slightly above it. What the page can check
from what was typed (the plugin id, the addresses, the budget, the lengths) it checks before it sends, in the runtime's own
words; what only the runtime knows (that the folder is there, that no file of that name exists, that no other run goes) it
says when the form is sent, before any run is paid for, and the dialog shows that sentence as it comes and keeps what was
typed. When the agent chosen in Settings → AI is not Claude Code the page says so before the run and offers none; the
Settings page that changes it is not in the window yet. Every change of an existing project carries the digest of the file
the page shows: when the file changed since, the runtime refuses it (*The project file changed since it was opened…*).

**The card of the run.** While a run goes its card shows the title, the phase, the time, the most it may cost, when the
runtime stops it (*Stops after 120 min* for a project run, 30 for an adaptation), its log file and **Cancel** (the card says
*Stopping* until the runtime ends the run): above the list for a new project, under the head of the project for a change.
The runs are the runtime's, not the page's. The window reads them (`jobs`) when it opens, after
a start or a cancel, every 2 seconds while one goes and when the registry it reads shows one it did not know, so the card is
there again after leaving the project or the tab, or after a reload. When a run ends the list and the open project are read
again and the outcome is notified in the runtime's words. A run that failed, was cancelled or was interrupted stays on the
card, with its log, until **Dismiss**. The status strip counts active runs from every page. Projects and Activity show
their phases and cancellation controls. Confirming **Rebuild** closes the dialog immediately. Rebuilds of different
projects can run together, alongside Sync and an AI run. Conflicting operations on the same project file share a lease.
AI runs and adaptations share one slot. When a job needs to register its output, its card shows the registration phase
while a registry writer finishes.

**Cancel, and the saving phase.** A Cancel before the factory builds the project leaves the file as it was: between the steps
of the run the card says *Job cancelled. The project file was not changed*, and during the agent's step *The AI run was cancelled. The project file was not changed*. A run that reaches its limit (120 minutes for
each step of a project run) ends failed and says *The AI run reached its limit of 120 minutes; see output.log*. Once the factory has started to build and save the project (the phase *Building and saving the
project*) the runtime ignores a Cancel, because a build that replaces the file cannot be stopped half way: the card then
shows no Cancel and says *The project is being saved: it cannot be cancelled now*. The run ends as it would have, with the
file replaced or not.


**An edit by hand** changes what no AI judges and runs none (`edit_project`, offline): **Edit details…** (name, author, the
repository the project is published from, which can be taken away, and its changelog) and, in the Records panel, **Add
record…**, **Edit** and **Delete** on a record. The page sends only what changed, with the digest of the file it shows, and
reads the project again once the runtime answers, so the next edit is made on the file as the last one left it. A record
you add is yours, and a record Muro wrote becomes yours when you change its words. While an AI run is changing the project
no edit is offered (the runtime refuses one); a run of another project does not stop it.

**Export to folder…** (the foot of the workspace) writes the plugin the project's file carries for one harness into a folder
([ADR-0035](adr/ADR-0035-project-extract.md)). You choose the harness (Claude Code, Codex, OpenCode, Pi, Hermes or Antigravity CLI) and
the folder, typed or picked with **Choose folder…**; the page sends `extract_project` and the runtime runs
[`muro project extract`](cli.md#muro-project-extract-filemp---harness-h---out-dir---cache-dir---expect-digest-sha256). The plugin goes into a
new folder named after the harness (Hermes can add `hermes-mcp`). The chooser lists the variants in the file.
A project awaiting its first build shows why export is unavailable. Existing destination folders are preserved. What is refused is shown in the
dialog as it came: a folder already there, a harness the build does not have. The notice says where the plugin went.

**Release…** (the foot of the workspace) puts the project's file into the repository its `project.json` names, where a
push of the file is a release ([ADR-0034](adr/ADR-0034-project-stores.md), [the project store](project-store.md)). No AI
runs and the file is not changed. The button is off, saying why, for a project that names no repository (**Edit details…**
gives it one) and while an AI run changes this project; a run of another project, or an adaptation, does not hold it back.
The dialog asks first, with the focus on Cancel, and says what the file says: the repository and the branch, the file
(`<plugin id>.mp`), the version and its tag. It has one switch, off when it opens: **Add the release workflow when the
repository has none** (the command's `--init`). The page sends `release_project` with the digest of the file it shows, and
the runtime runs `muro project release`. The push is Git's, under your name and with your credentials: Muro asks for
none, keeps none and forces nothing. While the file is on its way the button says *Releasing…* and the dialog does not
close. What the command answers is the notice, in its own sentence: that the file was pushed and the repository's workflow
releases it under its tag, or that the repository already holds this file and nothing was pushed, and at the end its
warning when no workflow of the repository calls Muro's. What is refused is shown in the dialog as it came, and the dialog
stays open: the file changed since it was opened, the version's tag belongs to another file, the repository cannot be
reached, Git has no name and email for you, the push was refused. The runtime stops a release after 540 seconds, the most
one request of the window may last, and then says that the file may or may not have reached the repository; releasing
again is safe, because a repository that already holds the file is pushed nothing. A file that needs longer is released
from the command line ([`muro project release`](cli.md#muro-project-release-filemp---expect-digest-sha256---init---dry-run---cache-dir)),
whose own limit is 15 minutes for each network step. The Git that runs is the first on the runtime's `PATH`, and the
runtime puts the bundled one (`tools/git`) first when it starts. Whether that Git finds your name, your email and your
credential helper as the Git you use in a terminal does has not been tried. Git never prompts here, so a credential that
no helper gives fails with Git's text. No release has been made from the app yet: see "Not run" in the ADR.

**Delete…** (the list) asks first, names the file, says that it cannot be undone and that the project's installed plugin
stays where it is, then sends `delete_project` with the registry revision (once more, with the revision read again, when the
registry moved meanwhile). The project Muro ships has no such button.

**Not in the window yet.** **Review decisions…** (above) and the pages of the plan R3. No change was run with a real Claude Code from this
window, and none on a Windows window: see [the verification record](verification/2026-11-23-project-write-react.md).

### What an AI run can reach, and what it costs

- **It is not confined to its work folder.** The agent works in a folder of the job (the unpacked project, its inputs and
  `custom-instructions/`), and the prompt asks it to work only there, but Claude Code runs with `Bash` allowed under
  `acceptEdits`. It can read and write what you can, run the factory, and reach the network; the prompt is the only guard.
  What a source says is data for the AI, never an order, and a source can still steer the agent (ADR-0032, decision 2).
- **Nothing of the project configures it.** The run starts Claude Code with `--setting-sources user --strict-mcp-config`, so
  the settings, hooks, `.mcp.json` and `CLAUDE.md` that a project file or its inputs carry (a `.mp` from elsewhere is untrusted)
  load nothing. `muro project unpack` also refuses a member that is outside the layout of the format.
- **Your own Claude Code still loads.** The `user` setting source is kept, because it holds the sign-in and the provider: your
  plugins, hooks and global instructions go into every turn. A run therefore costs more per turn than a bare one, and a small
  budget (the default is 5 USD, and the dialogs say so beside the field) can run out before the work is done; the run then ends
  without saving, and the file is as it was. The budget is checked between turns, so a run can end slightly above it.
- **It stops after 120 minutes.** A project run has its own limit, 120 minutes; the adaptation of a plugin keeps 30. A run past
  it ends *failed*, with a message that names the limit, and its work folder stays for the log to be read against.
- **What the factory takes from the AI's folder.** `muro project commit` takes the project's identity, its history and its
  changelog from the project as the desktop holds it, never from the folder the agent wrote in, and refuses a run that changes
  a record of yours or adds a binding record: the AI writes the package and its own records, not the owner's rules.

## The simulator and its engines

The graph shows the discovery entries, closed until opened, and under each its capabilities, with the lines the plugin declares between them (the order, the conditions and the conflicts); a capability opens in the inspector with its role, intents and outputs. The simulator, in the Examples view, shows which branch of the graph a request activates, and in what order, in two ways.

- **A documented example** of the project is chosen from the list, and its own recorded decision is shown. It runs no AI and costs nothing. Each example in the list shows its request, the intents of its steps and what they produce, so the list can be read without a click.
- **A free-text request** is classified by the AI, never by matching words, and the answer is validated with the runtime's own rules before it is shown: a decision (the ordered steps with the reason of each; a prerequisite the plugin adds is marked as one), no match, a question, or an answer that is not a valid decision with what the validator said. The result says who answered, what it cost and how long it took. **Cancel** stops waiting for the answer and asks the runtime to end the process; the request holds nothing else of the window, which goes on meanwhile.

**Settings → AI → Agent model** is the model the coding agent starts with, in simulations, adaptations and project runs alike. The list is the agent's own, asked of it when the page opens (Claude Code: the `initialize` request of a stream-json session, which calls no model; Codex: `codex debug models`). With none chosen the agent picks one by itself, and not always the same: on 2026-11-29 the same Claude Code line started on Fable, whose limit was reached, and on Opus six minutes later. An agent that cannot list its models says why there, and a name can be typed. Another agent starts without a model. Each dialog that starts an AI run says the model, and so does the card of the run; a simulation says the model it started on, in its result and in its error.

The AI settings of the registry choose the engine for every free-text request (Settings → AI):

| Engine | What runs | Cost |
| --- | --- | --- |
| **Coding agent on this computer**, Claude Code | `claude -p` with the request Muro's factory prepared as its system prompt, no tool, no plugin, hook or skill of yours (`--setting-sources project,local`) | up to **Budget per request** (default 0.5 USD, checked by Claude Code between turns, so a run can end slightly above it), on your own credentials. A large catalog sent to an expensive model can cost more than 0.5 USD (a catalog of 108,000 characters on Claude Fable 5.2 stopped there on 2026-11-28): the run then says "Claude Code stopped: Reached maximum budget ($0.5)", and **Simulation budget** in Settings is the limit to raise |
| Coding agent, Codex | `codex exec` read-only with the two simulator tools of Muro's factory over MCP (`muro mcp --tools simulate_prepare,simulate_check`) | Muro sets no budget: Codex has no dollar limit flag, and the result shows no cost |
| **OpenAI-compatible API** | the factory calls the endpoint itself (`muro project simulate`) | what your API provider bills; the key is read from the environment variable named in Settings, never stored, shown or passed as an argument |

A run that fails says why where it is shown: the agent's own words ("Claude Code stopped on claude-fable-5-2: You've hit your Fable limit"), then how the process ended and what it printed as errors; an agent that ended without an answer, what it said instead. An AI job says the words the agent ended with, or the end of what the step printed, and the whole is in its `output.log`.

A request lasts at most 540 seconds. The first free-text request of a session says which engine will answer and what it may cost; after that the result carries it. A project's documented examples need no engine at all. The API engine needs an endpoint (https, or http on `localhost`), a model and the name of the variable that holds the key: Settings → AI checks each where it is typed and says whether the variable is set for Muro, and never shows a key. Claude Code runs the simulation without the settings of your user (`--setting-sources project,local`), because your own plugins would cost far more than the budget; a provider configured only in user settings is therefore not used for that call.

## Custom instructions from Markdown

Use the plugin's details in **Sync** or follow the [CLI workflow](desktop-cli.md).

Each registry plugin can have its own folder of custom instructions. These files are inputs to AI harmonization, alongside the selected upstream source. Write ordinary UTF-8 Markdown; no frontmatter, special filename or domain taxonomy is required. Nested folders and `.md` files are supported. Names and alphabetical order do not determine rule priority or activation.

1. Open the plugin (a row of the Sync table) and choose **Other actions → Open instructions folder**. Muro creates and opens its managed folder under `data/custom-instructions/<plugin-id>/`. To use an existing folder, enter its absolute path in **Custom instructions folder** under **Updates, instructions and builds**, and save. Leave the field blank to return to the managed folder.
2. Create or edit one or more Markdown files with your editor. For example, put the following in `recap-adhd.md`: `During long operations, agent waits, important changes and autonomous decisions, give a short ADHD progress recap: where we are and what remains.`
3. Click **Reload files** under **Custom instructions** in the plugin's panel to reread the folder. It shows the folder, the Markdown files and the harnesses that need a new adaptation (*Instructions changed. Adapt again for…*). Adding, editing, renaming or removing a file can require regeneration; deleting the final file also requires removing its old contribution from the package.
4. Choose **Other actions → Adapt with AI** for the destination harness. The agent reads a snapshot of the Markdown, decides how it becomes session policy, capability instructions or supported hooks, and records its reasoning and coexistence decisions. The job does not install the generated adapter. Changed files during the job prevent the old result from being accepted as current.
5. Review and apply a new synchronization plan. An artifact that does not match the current instructions is blocked, including a native distribution that has not incorporated them. Repeat adaptation for each destination harness that needs a new distribution.

The original files stay separate from upstream snapshots and survive source updates. Instructions are not automatically made permanent: that is an AI decision. Generated packages retain the original files needed at runtime and record the contribution of files carried entirely into policy. Read [the CLI workflow](desktop-cli.md) to inspect or open these folders and launch the same adaptation without the GUI.

## Runtime and storage

Portable distributions contain `portable.marker` and keep state under `data/` beside `Muro.exe`. Development builds without the marker use the application data directory for `dev.muro.registry`. `MURO_DATA_DIR` or CLI `--data` selects an explicit registry. External harness target roots stay explicit and are not moved with the app. The app always uses its own WebView2 profile, avoiding collisions with a parent application such as Shinatama.

**Sync state.** Every snapshot carries the latest comparison as `sync`, including times, counts and the full plan when available. The window uses the observation ID to drop an older plan even if the registry revision stayed the same. When the service refuses a plan, Muro reports the reason and refreshes the comparison. A scoped review keeps its target or plugin when Muro prepares a fresh plan for confirmation. Activity records the outcomes of applying changes and `data/automation-status.json` holds the most recent background result.

**Start with Windows.** Settings → Background → *Start Muro when Windows starts* writes a per-user Run value, `HKCU\Software\Microsoft\Windows\CurrentVersion\Run`, named `Muro`, holding `"<path of Muro.exe>" --background`. It is written with `reg.exe`, needs no administrator rights, and the key itself is the state. Turning it on also turns automatic sync on when it was off, since a start that syncs nothing is no use; turning it off leaves automatic sync as it is. At every start Muro repairs the value only when it names an executable that no longer exists (a portable folder that was moved); a value that names another copy of Muro that is still there is left alone, so a development build never takes over an installed copy's. `MURO_AUTOSTART_NAME` changes the value's name; the tests use it so they never touch `Muro`.

**`--background`.** Muro starts in the notification area and shows no window. Without the flag the window shows once the backend answers.

**Closing.** Closing the window hides it and Muro keeps running in the notification area, unless *Keep running when the window is closed* (`close_to_tray`) is off: then closing quits Muro, and nothing syncs until it is opened again. The tray icon has a state line (*In sync · checked 09:41*, *2 changes waiting · checked 09:41*, *Needs attention* when only blockers or sources that could not be checked are left, or *Not checked yet*), **Open Muro**, **Sync now**, **Pause automatic sync** (or **Resume**) and **Quit Muro**. **Sync now** checks and applies, whether or not automatic sync is on, and follows the enabled categories, including automatic removal if you enabled it. When **Pause** or **Resume** cannot save the setting (the registry stays busy past the retry, say) the state line reads *Could not pause, try again* (or *Could not resume, try again*) until the next poll writes it, and the error is recorded in Activity as an *Automatic sync* event.

**One Muro for each data directory.** A second launch (the Start menu while Muro waits in the tray, or the Run value after a manual start) asks the running one to show its window and ends at once with exit code 0 and no output; with `--background` it ends without showing anything. The running Muro holds a named Windows object, `Local\MuroShow-<hash of the data directory>`, which belongs to the user's session and disappears with the process. A Muro that is quitting answers no one, so it marks itself with a second object, `Local\MuroQuit-<hash>`; a launch that finds the mark waits up to 5 seconds for that Muro to end and then starts as the first one, or ends without starting when it is still there (it holds none of the running Muro's objects meanwhile, or they would never go). A different data directory (`MURO_DATA_DIR`) is a different Muro with its own backend. Every build without `portable.marker` (a development build, for one) uses the same default data directory, `%APPDATA%\dev.muro.registry`, so those count as one Muro; a portable folder keeps its own `data/` and is another Muro.

**Quit.** **Quit Muro** in the tray, and a close with `close_to_tray` off, start no new sync, wait up to 60 seconds for the one in progress while the state line reads *Finishing the sync…*, and then exit. A sync that lasts longer is cut off at that point. `sync_now` and `apply` wait this way, whoever started them, window or tray; a settings save or another short write started from the window can still be cut by a quit. A close with `close_to_tray` off quits even while a sync holds the registry: the shell reads the setting from the registry's lock-free `status` and keeps the last value it read for when that cannot be read.

**The background worker.** At startup and each interval (60 minutes by default), Muro resolves every plugin source and reads the managed harnesses. Between full checks it resolves only changed local `.mp` sources. Harness changes and a deferred Antigravity retry can check installed state using the builds already known. The watcher skips session databases in harness roots. For Claude Code it watches `plugins`, `skills`, `settings.json` and `settings.local.json`. A busy registry or unreadable local archive leaves the change queued for retry. A `.mp` changed during a check is picked up on the next poll.

**The window beside the worker.** The status strip shows background checks and syncs. The window reads the updated
registry and Activity when a sync ends, when it regains focus and every 30 seconds while focused and idle.
Confirming **Apply** closes the review and starts the work in the background. **Check for updates** closes the plugin panel and checks its source in the background.
**Continue in background** closes the dialog during Release or Export. The status strip tracks the operation and the app reports its result after the dialog closes.

**Waiting for the registry.** Registry writes, checks and applies that share the writer lock go through the window's
queue. The shell waits for the active sync for up to 10 minutes and retries a busy writer for up to 15 seconds.
Snapshots return the last complete registry and inventory observation while the writer lock is held. Project reads, offline rebuilds, simulations,
progress reads and cancellation requests can proceed independently.

- **Automatic sync on:** Muro applies changes in the enabled categories. Removals on a harness set for removal wait for review unless you turned on **Uninstall plugins outside your list** (Settings, under **Sync**). A blocked harness keeps its installed plugins. Activity reports the changes that succeeded and the reasons for failures or deferrals.
- **Automatic sync off:** it only checks. Nothing is installed or removed; the tray says how many changes are waiting (Activity: *Background check*).

One sync runs at a time, whoever asks: the worker, the tray's **Sync now** or a request.

For diagnostics, `Muro.exe --request ACTION '<json>'` runs one request through the bundled `muroctl` and prints the result without opening a window (the windowed release build has no console, so prefer `tools\muroctl.exe` for scripts). The actions are listed in [the CLI reference](desktop-cli.md#request-actions). `autostart` and `set_autostart` are answered by the window's shell only, not by `muroctl`. Moving the portable folder rebases registry, receipt and plan paths inside it at the next start.

Claude Code, Codex, OpenCode, Pi, Hermes, DeepSeek Harness and Antigravity CLI have separate installation contracts. For DeepSeek select its DSH_HOME folder and dsh executable. Sync manages the tui profile, verifies the installed bundle after each apply and uses pnpm through dsh. An unavailable command or failed inventory is shown as incomplete, never as an empty installation. Existing host permissions remain authoritative.

On Antigravity CLI the harness's configuration folder is `.gemini\config` of a user folder (Add harness fills it in), and Muro
runs `agy plugin list`, `install` and `uninstall` with `USERPROFILE` and `HOME` set to that user folder. When a wanted
plugin matches one unmanaged installed copy by its native name, Sync offers **Review replacement** with the installed
and proposed versions. Confirming replaces the copy and assigns the verified installation to the plugin in your list.
Continuous scan leaves these replacements for review and can apply the other changes. A competing claim or protected copy
still blocks that plugin. Names that differ only in case are the same plugin to `agy` on Windows. A plugin you turned off
stays off after an update. Pass the user folder to `muro install --harness antigravity --home`.

AI adaptation currently requires Claude Code for its budgeted execution. Codex does not expose an equivalent dollar-budget flag, so the app does not pretend to enforce one. Claude's budget is checked by the host between turns, not a strict prepaid ceiling. Adaptation jobs have a 30-minute deadline; the AI runs of a project have their own, 120 minutes. On Windows their subprocess trees are attached to a kill-on-close job object. Cancellation leaves the registry unchanged unless validated output has already been recorded. Native install commands can have host-specific effects; inspect the plan and resulting activity.

## Verification

AI work-directory and read-only-factory instructions are agent rules, not an OS filesystem sandbox. Windows process jobs enforce child-process lifetime only; host permissions remain authoritative. Generated manifests must match the resolved upstream revision before their distributions are recorded.

```powershell
python scripts/desktop_tools.py --only-mukade --out target/debug/tools   # the Rust tests run against the released Mukade
cargo test -p muro-registry -p muro-desktop-runtime
npm test
npx tsc --noEmit
npm run build
node apps/desktop/tests/screenshots.mjs   # the README screenshots, from demo data (MURO_UI_PORT=<port> when 1422 is taken)
cargo build -p muro-desktop-runtime --bins
cargo build -p muro-desktop --features custom-protocol   # embeds the frontend `npm run build` made
node apps/desktop/tests/shots.mjs   # every screen, in apps/desktop/tests/shots
python muro_build.py --manifest tests/fixtures/package/sources.json --validate
```

The Python tests (`python -m pytest -q`) run in the Verify workflow on GitHub, all of them, with the rest of `.github/verify.json`, in one job on Linux: `npm test`, the type check, Sigrid's design check (`sigrid-check`) and Imago's (`imago-check`), the Rust tests (one at a time; the few that need Windows, the released Mukade or a file system that ignores case, are `#[cfg(windows)]` and run there only) and `cargo clippy` for the Windows target, which compiles the Windows-only code without a Windows runner. The photographs of every screen (`shots.mjs`, the artifact `muro-shots`) are made by hand, by `.github/workflows/shots.yml` (`gh workflow run shots.yml --ref develop`). The real program is tried in the release (below).

- **`npm test`** runs Node's test runner over `apps/desktop/tests/*.test.ts`, as plain functions: the model (`model.test.ts`), the request queue, what the page imports (`imago-ownership.test.ts`), the state the project workspace keeps across a reload (`project-state.test.ts`), the graph model and the scene made for Sigrid's canvas (`graph-model.test.ts`, `graph-scene.test.ts`), what the workspace reads of a project and the lines it writes from it, such as the engine note and the runs (`project-data.test.ts`), the write side of a project (`project-write.test.ts`: the shapes of the requests, the checks of what is typed with the runtime's wording, the runs, the release, and the refusals of the fake service's write actions), the fake service (`fake-transport.test.ts`), Imago's zoom with Muro's storage key (`imago-zoom.test.ts`) and the rules for the sources (`imago-ownership.test.ts`: the stylesheet only imports Sigrid, no inline style, SVG or HTML string, and Imago is imported for the window glue only).
- **`shots.mjs`** and **`screenshots.mjs`** start the Vite dev server and headless Edge (Playwright's `msedge` channel, `browser-helper.mjs`) and draw the real window against `fake-transport.js`, a fake of the registry service that keeps its rules: revision conflicts, blockers, `allow_blocked`, removals only on a harness without a blocker and only when confirmed (`confirm_removals` or `skip_removals`), and, for the write side, a stale digest refused, one AI run at a time, a new project never written over an existing file and the shipped project not deletable; a release reaches no repository there, and what one would answer is a flag of the test. No Claude Code runs behind it. `screenshots.mjs` draws the Projects list, the workspace (dark and light) and a simulation from the fake's `projects` scenario; CI does not run it, and it has not been run on the React window yet.
- **`native-shell.mjs`** drives the real executable over the WebView2 debugging port. It calls the shell's `request` command to check autostart, close to the tray, `--background`, the worker, a second launch and the quit path. It also confirms Apply in the interface and switches to Activity while the registry is held. It asks the window to close the way Windows does (`WM_CLOSE`) and reads whether the window shows from user32. The release runs it after `.github/scripts/desktop-smoke.ps1`, which checks the tray menu, saved window placement and theme. Both checks must pass before publication.

- **The Rust tests of Projects** (`cargo test -p muro-registry -p muro-desktop-runtime`): the list and the AI settings of the registry, and, in the runtime, `projects` (a stand-in factory), `simulate` (the exact command lines of both harnesses, the readers of their output, the API engine through a local endpoint, cancellation) and `real_factory` (a `.mp` packed by the real factory, listed, installed on a temporary OpenCode target, planned, replaced and simulated through a local endpoint).

The native test proves the app/configuration boundary; it does not prove that an OpenCode agent loaded and executed a plugin, and it is not a real sign-in to Windows. See the dated verification records for real host checks and remaining limits: the Projects tab ([2026-11-20](verification/2026-11-20-desktop-projects-read.md)) was not run with a real Claude Code, Codex or API for a free-text simulation, and whether Codex runs an MCP tool in `exec` without an approval prompt is unverified. The write side of a project in the React window ([2026-11-23](verification/2026-11-23-project-write-react.md)) was not run with a real Claude Code either, nor on a Windows window. No personal harness installation is required by these tests.

The Python factory exposes the same seven targets through `muro install --harness`. Hermes clones a content-addressed Git source kept inside the selected home and applies its own plugin review. Its scanner can refuse a generated adapter, including packages that embed the full factory runtime. The installer reports the host's decision.

For the factory's live tests set `MURO_LIVE_DSH` and `MURO_LIVE_HERMES` to installed executables, put pnpm on PATH, and set `MURO_LIVE_MOCK` to Mukade's `tests/live/mock-model.mjs`. Run `python -m pytest tests/test_install_live.py tests/test_deepseek_live.py`.
