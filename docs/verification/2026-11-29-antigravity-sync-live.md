# Sync on Antigravity CLI (`agy`): the desktop service run live

Date: 2026-11-29. Host: Windows 11. The code is the branch `antigravity-sync`; the program is the artifact
`muro-desktop` of Tests run 46260755731 (commit d75794c, built by CI, not on this machine). Nothing of the owner's own
`agy` setup was used: `agy` was given a scratch user folder through `USERPROFILE` and `HOME`, and
`agy plugin list --json` on the owner's own home answered `[]` before and after.

## What `agy` does (probed in scratch homes, agy 1.5.19)

| What | Result |
|---|---|
| `plugin list --json` | an array of `{name, enabled, version?, source, path, skills...}`; `[]` when empty; `version` is absent when the manifest has none |
| `plugin install <dir>` | copies the folder byte for byte to `<home>/.gemini/config/plugins/<name>`; a path with a space or an `@` works |
| install over an existing name | replaces it silently, exit 0, whoever put it there |
| install over a disabled plugin | stays disabled |
| install of a folder without `plugin.json`, without `name`, or missing | exit 1, reason on stderr |
| `plugin uninstall <name>` | exit 0 always, also for a name that is not there |
| `config/import_manifest.json` not JSON | `list` exits 1: `Error: error reading manifest: ...` |
| home that does not exist | `list` answers `[]`, exit 0 |
| `.muro-plugin-writer.lock` in `.gemini/config` | ignored by `agy` |
| install `demo` where `Demo` is installed (1.5.20) | replaces it: one folder, `demo`; `uninstall Demo` removes it |
| a hand-made folder whose manifest names another plugin (1.5.20) | listed under the folder's name |
| `plugin import gemini`, then `uninstall` (1.5.20) | listed with source `gemini-cli` under `config/plugins`; the uninstall removes that copy only, the extension in `~/.gemini/extensions` stays |

## The run (agy 1.5.20, one run)

`tools\muroctl.exe --data <scratch> request ...`, with two releases (0.1.0 and 0.2.0) of a throwaway package built
by `build_release` as `tests/conftest.py` builds `portable_project`.

| Step | Result |
|---|---|
| `save_target` with the user folder as root | refused: "For Antigravity, choose the .gemini/config folder of a user folder: agy keeps its plugins there" |
| plan, apply, plan | `install`; `agy plugin list` shows `livedemo` 0.1.0, enabled; the second plan is empty |
| the plugin at 0.2.0 | `update`; `agy` lists 0.2.0 |
| `agy plugin disable`, then 0.1.0 | `update`; `agy` lists 0.1.0, still disabled; the next plan is empty |
| a file of the copy edited, `plan {"reinstall"}` | `reinstall`; the file is restored |
| plugin removed from the list, target exclusive | `remove`; apply without `confirm_removals` is refused; with it, `agy` lists nothing and the folder is gone |
| a copy of the same name installed by `agy` itself, then the plugin added | no operation; blocker "native installation livedemo already belongs to another plugin"; the copy stays 0.2.0 |

## CI

Rust and frontend tests were run on GitHub Actions only, each task's tests red first and then green (the branch's
temporary workflow, removed before the merge). The whole `Tests` workflow had one completed run on the branch before
the merge, 46260755731 on d75794c, and it failed in the desktop job: a browser test that already failed on the base
commit (fixed on develop by d251360) and one screenshot stopped by a Vite dev-server error. The owner asked to merge
before the run on the final tip finished; its result is the `Tests` run of the push to develop.

## Not executed

- The window itself against a real Antigravity (its screens are in the Tests screenshots, on the fake transport).
- A session of the model after Sync installed a plugin (the same `agy plugin install` was run live on 2026-11-28,
  docs/verification/2026-11-28-antigravity-cli-live-probe.md).
- A `.gemini/config` shared with the Antigravity app, and plugins brought in by `agy plugin import claude`.
- Linux and macOS.
