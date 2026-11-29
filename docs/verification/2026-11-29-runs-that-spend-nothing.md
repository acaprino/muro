# Runs of a project that spend nothing, and AI runs that say what they do (ADR-0040)

Date: 2026-11-29. Machine: a Claude Code cloud session (Linux), not the owner's computer: building and testing were
allowed there (AGENTS.md, "Nothing is compiled on this machine"). Nothing was installed on a harness, and nothing was
pushed to the package's repository.

## Why

The owner could not install a package on Antigravity CLI with Muro 0.12.0. Read on the package's public store
repository:

| What | Found |
|---|---|
| The released project file, 0.8.0 | built on 2026-11-28 at 10:23 UTC; `export_harnesses` claude-code, codex, hermes, opencode, pi |
| The Antigravity adapter (`muro/antigravity_adapter.py`) | commit 4ed8ef2, 2026-11-28 21:22 +0100, first in muro-v0.11.10 |
| Sync on the owner's screen | the Antigravity cell of the package: a dash ("not selected"), no reason |
| The same package built by this commit's factory, its head pins frozen as `static` in a scratch copy | `adapters/antigravity`: 18 skills, `rules/AGENTS.md` of 15,604 bytes, no hook, no server; `agy plugin validate` not run (no agy here) |
| `muro baseline` on the package | two `head` pins behind (one with its selected files unchanged, one with four selected files changed and new skills upstream), one release behind |
| The build with those pins | refused: "pinned commit … does not match remote HEAD …" |

So the file needed a rebuild, a rebuild needed both `head` pins moved, Move pin moved one per run, and Harmonize again
spent its budget before failing at the save, with no sign of progress (`--output-format json`).

## The mechanical re-pin on the real package (read-only, scratch copy)

| Input | `muro repin` | Why |
|---|---|---|
| the `head` input whose selected files are unchanged | `moved`; the commit rewritten in two capabilities and in the session policy of `delivery.json` | selected files, LICENSE and NOTICE identical; the upstream's changes were outside the selection, none added |
| the `head` input with changed files | `needs-ai` (exit 2) | four selected files changed; new files in three new skill folders outside the selection, never read |

New files under `excluded_paths` (an excluded `scripts/**`, `.github/**`) do not count: the intake judged them with
their folder.

## Commands and results

| Command | Result |
|---|---|
| `python -m pytest -q tests/test_repin.py` | 8 passed |
| `python -m pytest -q tests/test_repin.py tests/test_project_work.py tests/test_cli.py tests/test_agentic.py` | 114 passed |
| `python muro_build.py --manifest tests/fixtures/package/sources.json --validate` | OK |
| same, `--check-sources --offline-pins` | OK, remote fetch skipped |
| `cargo test -p muro-desktop-runtime --test project_jobs -- --test-threads=1` | 36 passed (8 new) |
| `cargo test -p muro-desktop-runtime -p muro-registry --no-fail-fast -- --test-threads=1` | all passed but `mcp_server` (3 of 4) and one registry test (`an_antigravity_name_that_changes_only_in_case_is_not_uninstalled_after_the_update`); neither file nor module was changed here: both depend on the machine (Claude Code's own config file; a file system that compares names with case) |
| `cargo test --test project_jobs` in parallel, on this commit and on its parent | "Registry is busy" in two or three tests per run, on both: a flake of parallel runs on Linux that predates this change; serially all pass |
| `npm test` | 215 passed (4 new) |
| `npx tsc --noEmit` | no error |
| `npx --no sigrid-check apps/desktop/src` | 52 files, 0 errors |
| `npx --no imago-check` | no findings in 78 files |
| `node apps/desktop/tests/browser-*.mjs`, each of the nine files | all passed, on Chromium (`executablePath` of the session's browser, a local change not committed): CI runs them on Edge |
| `node apps/desktop/tests/shots.mjs` | PASS: 168 photographs, none overflowing, with two new screens (`project-rebuild`, `project-move-pin`); looked at in both schemes at 1440, 860 and 620 px: the run card's "Now" line, the notice of missing builds with Rebuild, the Rebuild question, the line at the foot that says which actions cost nothing |

## CI

The `Tests` workflow on the push of 4e89bfe to develop, run 46290123225, success (2026-11-29, 17:32 to 17:51 UTC):
`tests` (Ubuntu: every Python test), `desktop` (Windows: Rust tests, frontend unit tests, type check, frontend build,
Sigrid and Imago rules, shell tests, the browser tests on Edge, the photographs of every screen) and `program`
(Windows: the build, the program, the program on a real window, closing and quitting).

## Not executed

- A real Claude Code run with `--output-format stream-json --verbose` driven by the desktop (the stand-in agent prints
  the same events; the simulator already runs Claude Code that way).
- A rebuild of the real package through the desktop: it still needs its changed `head` input moved by an AI run.
- The window on Windows against a real Antigravity CLI after a rebuild.

## After the code review (same day)

A review of the change found, and this commit fixes: a cancel during the input check ended the run as failed, not
cancelled; a Move pin of inputs already at their newest pin saved a new version with an empty changelog line (it now
stops, saving nothing); a mechanical re-pin could rewrite another source's identical tag on the same line (the session
policy is one JSON line) or a commit two sources share (both are now replaced only after a mention of the source, and
line endings are kept); "Not built" and the plan's rebuild advice were given for a harness Muro builds nothing for
(DeepSeek). Also: a failure without a result event no longer quotes the stream's JSON events, a rebuild is not called an
AI run, a moved release names the release it moved from, the tooltip of a store's plugin no longer sends the person to a
project they do not have, and the README names `repin`.

| Command | Result |
|---|---|
| `python -m pytest -q tests/test_repin.py tests/test_project_work.py tests/test_cli.py` | 91 passed (3 new) |
| `cargo test -p muro-desktop-runtime --test project_jobs -- --test-threads=1` | 38 passed (2 new: cancel during the check, nothing to move) |
| `cargo test -p muro-registry --lib` | 62 passed |
| `npm test`, `npx tsc --noEmit`, `sigrid-check`, `imago-check` | 216 passed; no error; 0 errors; no findings |
| `browser-sync.mjs`, `browser-write-ai.mjs`, `browser-workspace.mjs` on Chromium | passed |
