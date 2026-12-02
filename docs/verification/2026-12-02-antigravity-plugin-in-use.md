# Antigravity: a plugin that an open session holds, said by Muro and waited for

Date: 2026-12-02. Host: Windows 11, the owner's own machine. Branch: not yet pushed. Nothing was built or run
by cargo here (AGENTS.md): the code and its tests wait for the Tests workflow.

## What happened (seen live)

The desktop Sync dialog failed its apply with agy's own words, and nothing else:

`Harness command failed: Error: failed to copy plugin: moving the installed plugin C:\Users\…\.gemini\config\plugins\<plugin> aside: rename … .install-2216294680/previous: The process cannot access the file because it is being used by another process.`

The automatic sync tried the same operation again on every change of the watched folders. The owner: "ma deve
essere muro a farmele sapere queste cose, non tu!".

| What | Result |
|---|---|
| who held `plugins\<plugin>` | two Python processes, the MCP server the plugin declares, working folder `plugins\<plugin>` (psutil) |
| their parents | two `agy.exe --hub --hub-port=… --app_data_dir=antigravity --add-dir=<project>` started by Antigravity IDE |
| Antigravity plugins with an `mcp_config.json` | that plugin only |
| `Get-CimInstance Win32_Process -Filter "Name='agy.exe'"` as `sessions()` runs it | `[{"ProcessId":17836,"CommandLine":"…agy.exe --hub … --add-dir=d:\\Projects\\<project A>"},{"ProcessId":17928,…"--add-dir=d:\\Projects\\<project B>"}]` |
| `tasklist /FO CSV /NH /FI "IMAGENAME eq agy.exe"` as `running()` runs it | `"agy.exe","17836",…` and `"agy.exe","17928",…` (the memory column is localized, not read) |
| the Antigravity target's `executable` in the owner's registry | `…\Microsoft\WinGet\Links\agy.EXE`: image name `agy.EXE`, matched without case by WMI and by `running()` |

## What changed

- `native::install` (Antigravity): agy's refusal to move the installed copy aside, matched on agy's own words
  ("moving the installed plugin … aside"), not the reason Windows appends, which is localized, becomes
  `native::InUse` with the open agy sessions and the projects they were started on. Every other error is unchanged.
- `apply`: the error says why, that the plugin stays as it was, how many other changes of the apply did not run, and
  to close Antigravity; with sessions, the plugin and their process ids go to `holds.json` of the data folder.
- `plan`: while one recorded session runs, the plugin's operation is a blocker plus a `blocked` entry
  ("… at the last try: its folder was in use, and 2 Antigravity sessions are still open (<project A>, <project B>).
  Close Antigravity, then apply again."); the automatic sync (`allow_blocked`) applies the rest and stops trying it.
  A successful operation of the plugin forgets its hold.
- The desktop makes a new plan after a failed apply (`useSync.tsx`, `settle`), so "apply again now" applies the others.

## Tests (written, not run here)

- `native.rs`: the message in each case, agy's words as the only sign of the refusal, projects and image names.
- `tests/service.rs` (Windows only), `antigravity_says_which_sessions_hold_a_plugin_and_waits_for_them`: a stand-in
  session (`fake-agy --hub`) runs in the installed folder; the update fails with the message, the next plan holds it,
  and once the session ends the update goes through and the hold is gone. `fake-agy` now moves the installed copy
  aside before it copies, as agy does.

## Not executed

- `cargo test` (the Tests workflow on windows-latest runs it), and no live apply of the new code against Antigravity.
- An `agy plugin uninstall` of a plugin in use: its wording was never seen, so it is not recognised.
- When Antigravity closes, nothing starts a sync at once: the next check (its interval or a folder change) or a
  manual apply does.
- A holder that outlives its agy session (an MCP server left running) gets the message without a hold, and the
  automatic sync tries again.
