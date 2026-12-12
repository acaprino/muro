# Changelog

One section per release, newest first: `## <version>` and what changed for whoever uses the app. The section of the
version the files hold is the release's notes on GitHub; the pull request into main is refused without it.

## 0.0.13

- When a later request revises a result that a capability saved before, the coordinator hands that result back to the capability. `map.md` no longer shows a restricted result, and a result made only of empty JSON values is refused whichever way it is sent.
- When Sync removes Muro's session hooks from a Codex plugin, it also removes the manifest entry that pointed at them, so Codex never loads a plugin that names a missing hooks file.
- The Codex install notes of exported plugins say that their hooks need Codex 0.175.0 or later.

## 0.0.12

- Before a plugin store publishes a project, Muro now starts the packaged launchers and replays the project's example routes offline. The GitHub Actions report shows which intents still need an example.
- A rejected source import or catalog edit in the API runner leaves the original catalog intact, so you can retry it.
- The coordinator shares saved results only with steps that declare they use them. A completed workflow replaces outdated results with verified ones or retires them. Authors can also limit who receives a sensitive result within the same workflow.
- Codex can discover session and subagent hooks in newly exported plugins. You still control whether to trust them.
- The desktop app pairs Imago 0.0.7 with Sigrid 0.0.34 for the window frame and themes.

## 0.0.11

- The factory license gate accepts Apache-2.0 `LICENSE` files whose filled copyright notice follows `END OF TERMS AND CONDITIONS` directly without the `APPENDIX:` instruction heading, while still failing closed on any altered license term.
- Releases now use `v<version>` tags consistently across the suite.

## 0.0.10

- A project can be made and changed with Hermes Agent or OpenCode, besides Claude Code. Before the run starts, Muro says that it cannot hold them to a dollar budget: only the time limit and Cancel stop them.
- Muro manages DeepSeek Harness bundles, keeping a disabled bundle disabled and your other settings when it updates them.
- The activity trail shows the phases a job goes through.
- Settings say which coding agents can make a project and which one is held to a budget.

## 0.0.9

- Avoid stalls when managing Codex plugins and improve native scans, sync preflight, and file watching.
- Enlarged the harness logos and arranged the README's supported harnesses in a multi-row grid.

## 0.0.8

- Listed each supported harness in the README with its logo, harness ID, and availability for desktop plugin management and package adapters.

## 0.0.7

- Updated the README with the current Sync workflow and light and dark screenshots using a simulated plugin list.
- Updated the desktop toolkit dependency to Sigrid 0.0.30.

## 0.0.6

- Added Fleet Surface sync, Umbrella Folding, and symptom-trigger rules, counting sibling capture separately from zero load.
- Updated the desktop app to Imago 0.0.5 and Sigrid 0.0.25, adding animation and sound controls in Settings.

## 0.0.5

- Sync checks declared stable versions before preparing plugin files. Editing a project archive at the same version allows export and unrelated removals. When an installation needs a damaged cached adapter, Muro restores it from the verified archive.
- Sync discovers the shared native builds of repositories such as Sigrid for Claude Code, Codex, Antigravity and OpenCode. Claude Code session writes are excluded from the refresh watcher.
- Reconnect a moved `.mp` from Projects and keep its existing Sync selection.
- The review identifies Antigravity replacements. Codex continues independent removals when Windows locks a plugin folder, and Sync notices identify the affected harnesses.
- The desktop includes Sigrid 0.0.23.

## 0.0.4

Desktop app:

- Apply closes the review immediately and continues in the background. Progress and the result are visible when you switch pages.
- If an install or reinstall plan becomes stale, Muro prepares a fresh review for the same plugin or harness and asks you to confirm it.
- Checking a plugin for updates reports the source result before refreshing the full sync plan. Keyboard focus returns to the page after you confirm Apply, even when it finishes quickly.

Factory and project stores:

- Generated coordinators keep their state and evidence in the current Git checkout, including the worktree assigned to an isolated task.
- Project-store checks verify the pinned source copies carried in the project archive and can authenticate private sources where the workflow needs them.

## 0.0.3

Desktop app:

- A project's details count the commands a package ships among what its sources became (form **Command**).
- Sync no longer counts against a harness's number of skills a skill the harness keeps out of the model's choices, such
  as the skill behind a command.

Factory:

- A package can ship commands the user types. The harmonizing AI declares them in `commands` of `delivery.json`, and a
  decision with the form `command` records what a source's own command became. Claude Code, Codex, VS Code Copilot, Pi
  and OpenCode each get their own form of the command, which the model is not offered; Hermes and Antigravity get none,
  and each `INSTALL.md` says what to type or why there is nothing.
- A command is refused when its description or task holds text a host rewrites (argument or variable syntax, a shell
  block, an `@` reference) or control characters, and when its name would shadow a command the host has.
- A generated plugin is much smaller: each standalone skill carries the runtime as one archive, `muro-runtime.zip`,
  instead of the factory's loose files. On a real package the runtime and launchers went from 6.3 MB to 0.7 MB.
- A focused skill links to the packaged procedure of an independent operation, so the host does it without a plan:
  it reads saved inputs with the `inputs` action and saves a required handoff with `record --direct`. Work with
  prerequisites, several operations, an active map or a resumption still goes through the coordinator, whose main skill
  gives every call and its arguments.

Not executed before this release: the program in its real window (the release build tries it and publishes nothing when
it fails); a typed command on Codex, VS Code Copilot, Pi and OpenCode (their forms were read, not run); and the
generated skill as merged from the compact runtime and the live host fixes, which were each run in Claude Code on their
own but not together.

## 0.0.2

Desktop app:

- The buttons of a form are always in reach. Add input, Move pin, Remove input, Harmonize again, Release, Export, the
  record editor and Review changes open as a side panel: the title and the buttons stay in place and the content
  scrolls, at any window size.
- A first run shows one step: **Add harness**, then **Add plugin**. Add plugin and Check now are not offered before a
  harness exists.
- In the review of a sync, the button that uninstalls plugins is the red one, no longer the main one.
- A button that starts an AI run says the most it may spend: `Harmonize · up to $5`, `Create project · up to $5`,
  `Simulate · up to $0.50`.
- Empty lists offer their next step: New project…, Add input…, Add record…, Harmonize again…, and Show all in Activity
  when a filter hides everything.
- One name for one thing. The background watcher is **Continuous scan** everywhere, and its settings are under
  **Sync**; the rule that removes plugins outside your list by itself is **Uninstall at once, without asking**. The
  request field above the decision graph and the one in the Examples panel are both **Try a request** with **Simulate**.
  In a plugin's panel, **Advanced** is now **Updates, instructions and builds** and **More** is **Other actions**.
- Activity and the card of a run say what happened in plain words, and an AI adaptation is called by the names of its
  plugin and its harness.
- The status row uses the warning colour only when something is wrong; a step still to take is neutral. On the other
  pages the chip names Sync (`Sync: 3 changes waiting`). In sync is said by the chip alone: the Sync page no longer
  shows a green note over the table.
- Activation warnings say what is at stake, which plugins cause it and what to do. The warning about a harness's number
  of skills is said once, and only when the changes to apply raise it.
- Add harness chooses the harness it found when there is only one. New project starts with the author and the folder of
  the project you changed last. A Save that is off says why.
- The window stays responsive while a background check or sync runs.
- The Version column of the Sync table no longer breaks its values over two lines.
- **Move pin** works for an input held at a reviewed commit: Check for updates fills the field with the latest commit of
  its upstream, and an empty field is refused, because nothing moves a held input by itself.

Factory:

- A source whose upstream publishes no release is held at the commit that was read and moves only by a reviewed
  re-pin: `muro init` and `muro absorb` take `--static`. More than one of `--release`, `--static` and `--head` is
  refused. A source follows its upstream commit by commit only when you ask for it with `--head`.
- `muro baseline` says of a held source whether its upstream is still at the held commit, and names the upstream's
  commit when it is not. `muro repin <id> --to <full commit>` moves a held source there and keeps it held.
- In a generated plugin, every answer of the coordinator carries the arguments of the call that follows it, and a call
  with a missing or unknown argument says what to pass.
- Harmonization and intake ask of every check whether a task can lack what it examines, and declare the condition; the
  refusal of an undeclared `not-applicable` says what to record instead.

Not executed before this release: the program in its real window (the release build tries it and publishes nothing when
it fails), a screen reader, and a right-to-left layout.

## 0.0.1

- The numbering starts again from 0.0.1: the earlier releases (1.x) were withdrawn and their downloads are gone.
- Desktop rebuilds now accept MIT licenses headed `The MIT License (MIT)`, including those with an `All rights reserved.` notice. Exports retain the original license files.
