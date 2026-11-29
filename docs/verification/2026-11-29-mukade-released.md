# Mukade is its latest release, never a build of it

Owner's rule of 2026-11-29, recorded in ADR-0023 and in `AGENTS.md` ("Releasing").

## Before

- `muroctl.exe` linked the crate `mukade` at commit `98e9faa`, 18 commits past `v0.5.3`, and Muro compiled a `mukade.exe` of its
  own with the commands `muro-discover` and `muro-resolve`.
- The installed Muro 0.11.11 had in `tools` the `mukade.exe` of release 0.6.0 (SHA-256 `35050456…6f19233`, the release's
  own) and not the one in its `SHA256.json` (`85b31c6a…cf53c84`). Who put it there is not known. That program, run here,
  refuses both commands: `unknown harness "claude-code"`, `unknown option --cache`. So on that install Add harness and
  every run that starts Claude Code or Codex through Muro fail. Nothing was changed in the install.

## What was run

| what | where | result |
|---|---|---|
| Mukade, branch `harnesses-json` (`harnesses --json`): its Verify run | Actions, acaprino/mukade run 46276088268 | passed on Windows, Linux and the frontend |
| `tests/test_desktop_tools.py` | this machine | 19 passed |
| `scripts/desktop_tools.py --only-mukade` on the latest release of the day, 0.6.0 | this machine | refused, as it must: "Mukade v0.6.0 does not answer `harnesses --json`"; nothing written |
| `cargo fetch` without `--locked` | Actions, run 46276917060 | `Cargo.lock` loses `mukade` and the 10 crates only it used (SQLite among them); no version changes |
| Muro's Rust tests with Mukade compiled from `harnesses-json` by a throwaway workflow | Actions, run 46277002735 | 4 failed: no Mukade beside the test programs, which cargo now puts in `target/debug/build/<package>/<hash>/out` |
| the same, once a debug build looks in `target/debug/tools` (`cli::bundled_tool`) | Actions, run 46277858248 | 322 passed, 0 failed, 4 ignored |
| `muroctl request discover` with that Mukade, both runs | Actions | the 7 harnesses, under Muro's names, with their configuration folders |
| the whole Tests run on the branch, with release 0.6.0 as the latest | Actions, run 46278687282 | `tests` passed; in `desktop` the shell, frontend, type, Sigrid, Imago and browser checks passed, the Mukade step failed and the Rust tests were skipped; `program` failed in Build. Both failures are "Mukade v0.6.0 does not answer `harnesses --json`" |

## Not executed

- The build of Muro with a published Mukade that has `harnesses --json`: there is none until Mukade's next release.
  Until then `build-release.bat` and the `desktop` and `program` jobs of Tests stop at the staging of Mukade.
- A machine with the coding agents installed: the runner has none, so a found executable and a version are covered by
  Mukade's own test and by the unit test of the records.
