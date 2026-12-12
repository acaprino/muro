# Handoff scope and Codex hook fixes

Follow-up to [scoped handoffs and Codex policy registration](2026-12-12-scoped-results.md), after an
adversarial verification of that change confirmed six defects. All results below come from the neutral
fixture and invented test packages. No live host ran.

## What changed

1. **A capability receives its own saved outputs again.** `Capability.receives(key)` is true for a key in
   `reads` or in `outputs`, and `Coordinator._inputs_for` uses it for saved values and for a restricted
   producer's outputs inside a map. The rule covers direct steps, map steps, resume and the native
   `inputs` action. Listing an own output in `reads` is still refused, and the message now says that it is
   implicit. At map completion, a reusable output now refreshes its existing saved key whether or not
   another capability reads it. The saved keys a map may refresh are read as stored, so a value that an
   earlier runtime accepted without content is replaced by the checked result instead of being dropped.
   A reusable output comes from one producer, is not instance-qualified, has at least one passing check
   and has no failed or untested check. A superseded output that is not reusable
   is still removed. The store lab walk checks restrictions through the same `receives` rule. For a later
   instance of a restricted producer it accepts the earlier instance's results present (checked against
   the recorded value) or absent, because the carried runtime answers and one from 0.0.12 withholds them.
   On the native path, step 1 of the generated `SKILL.md` now also has the host call `inputs` to revise a
   result the same procedure saved before, not only for a link marked **load saved inputs first**.
2. **Empty values.** `runtime.has_content` replaces the regex. A value with only whitespace has no content.
   For JSON, `null` and an empty string are empty, and a list or object counts only if a nested value has
   content. The check runs without recursion. Numbers, booleans and non-JSON text count as content. It
   applies to text and structured outputs before anything is recorded, and to saved direct values when
   they are handed out. `record --direct` and map completion keep the stored keys.
3. **Restricted values in `map.md`.** A restricted producer's outputs appear in `map.md` as
   `(restricted: passed only to its declared readers)`. `state.json` keeps the values, and nothing reads
   `map.md` back. `prompts/intake.md` now tells capability bodies to read earlier outputs only from
   `recorded_outputs` and treats `map.md` as the progress record. `prompts/harmonizer.md` states the
   self-read rule. Generated `SKILL.md` text and the Muro system section never told the host to read
   outputs from `map.md`, so they did not change.
4. **Codex.** The `INSTALL.md` Install section of every Codex adapter that registers hooks now says that
   the root `plugin.json` declares them in its `com.openai` extension. It says they were discovered live
   on Codex CLI 0.177.3 and listed for review in `/hooks`, but not trusted or run there, and that Codex
   releases before 0.175.0 load no hooks from a plugin with a root manifest. The channel note names the
   same extension and refers to Install. The statement lives once, in `delivery.CODEX_HOOKS_DECLARED`. "Open `/hooks` … trust this plugin's hooks" is unchanged. A new
   test writes the adapters again from a release's own files, with nothing to register, and checks that
   the root manifest then has no `extensions` pointer, no `hooks/` and no hook wording.
5. **Docs.** ADR-0043 has a dated amendment for the self-read, refresh, content and `map.md` rules.
   ADR-0012 has a dated amendment note saying that `reads` also scopes handoffs and that its "never a
   prerequisite" rule still holds. The `capabilities/*.md` bullet in `AGENTS.md` names this scope and
   `restricted_handoff`. The README section moved under "Build a plugin package" and states the self-read
   rule, and its Codex sentence moved to the harness paragraph. It says that Codex loads hooks declared
   in that extension from 0.175.0, not that it reads the extension from then. `CHANGELOG.md` is
   unchanged because 0.0.12 is already tagged and no section exists for an unreleased version.
6. **Store lab.** `tests/test_store_lab.py` runs `_walk` in process through `runtime_main` on a copy of
   the neutral fixture. In that copy, `story-brief` restricts its outputs, `pacing-spec` reads two of them
   and `scroll-build-gsap` reads none. The walk passes. When the runtime catalog drops the restriction
   while the lab material keeps it, the walk stops with "Restricted output reached an undeclared reader".

## Where the 0.175.0 boundary comes from

This boundary comes from reading the Codex source with `curl` and a sparse clone. It was not run.

- At `rust-v0.172.0-alpha.2`, `rust-v0.173.0` and `rust-v0.174.0`,
  `codex-rs/core-plugins/src/agent_plugin_manifest.rs` already reads `extensions.com.openai`. At those
  tags, however, `codex-rs/core-plugins/src/loader.rs` returns `(Vec::new(), Vec::new())` as the hook
  sources of any plugin whose manifest format is `AgentPlugin`.
- At `rust-v0.175.0` the loader calls `load_plugin_hooks(..., loaded_manifest.format)`. That function
  loads the declared `Paths`, and only a legacy plugin falls back to `hooks/hooks.json`. The parser also
  clears hooks that a `.codex-plugin` overlay would add to a root manifest without its own extension.
- Version 0.174.0 is the last release before 0.175.0, and no 0.174.x patch tag exists. The record of the
  morning said that 0.172.0-alpha.2 "did not recognize this extension". A dated correction has been
  added there.

## Review pass

An independent review of this change reported six findings. All six were confirmed and fixed.

- **Refresh of a value saved without content.** `_finish` had read the filtered values, so a key whose
  stored value an earlier runtime accepted (`'{"points": []}'`) could not be refreshed and was deleted when
  another key changed. `Coordinator._saved_outputs` now returns the stored values, and `_direct_outputs`
  filters them with `has_content` only for handing out. `record --direct` and `_finish` use the stored
  values. A new test saves such a value, runs a passing map and checks that the reader then gets the
  checked value.
- **Self-read on the native path.** The `SKILL.md` step 1 now covers revising a result the same
  procedure saved before. The link markers did not change. A test checks the wording and that a producer
  without `reads` still has no marker.
- **Restricted self-read in a map.** A new test repeats a restricted `story-brief` with `fact-check` and
  `pacing-spec` after it. The second instance receives the first instance's results, the non-reader
  receives none, and the reader receives only the keys it reads.
- **Lab against a carried 0.0.12 runtime.** `_walk` now accepts a later instance of a restricted producer
  without its earlier instance's results. A test runs the walk with the current runtime and with
  `_inputs_for` replaced by the 0.0.12 code, and both pass.
- **Codex evidence wording.** On 0.177.3, hooks were only discovered (untrusted), so
  `CODEX_HOOKS_DECLARED` and item 4 above say that, and the Codex policy test refuses "run live".
- **README.** The README now says that Codex loads hooks declared in the extension from 0.175.0.

Each new test was checked against the defect it guards. Restoring the filtered read in `_finish` failed
only the refresh test. Replacing `cap.receives(key)` with `key in cap.reads` in the map branch of
`_inputs_for` failed only the restricted self-read test, and runtime, store lab and transport tests
otherwise passed. Removing the new lab branch failed only the 0.0.12 case of the lab test.

## Commands and results

Environment: Python 3.13, run in a cloud session.

| Command | Result |
| --- | --- |
| `python3 -m pytest -q -p no:cacheprovider` on these 32 files: runtime, coordinator transport, Codex policy, store lab, amend preservation, audit p0/p1/p2/host, host session fixes, lessons, delivery, native install, reharmonization, check scope, relations study, semantic activation, absorbed names, original policy wording, Claude policy, policy binding, credentials, MCP servers, package server delivery, fixture package, MCP client, natural use, project store, AI routing, blind eval ids, eval intents and release guide | 761 passed, 2 skipped (after the review pass) |
| `python3 -m pytest -q -p no:cacheprovider` on muro, native policy, regressions, live host fixes, final review, VS Code Copilot, Antigravity, Hermes policy, discovery entries, commands, fleet surface and policy-only tests, all of which render adapters | 178 passed, 4 skipped |
| The first pass's runtime tests run against the previous `muro/runtime.py` and `muro/core.py` in a scratch copy | 16 failed: the self-read, refresh, `map.md` and content cases, plus the updated scoped-context test. The guard test, in which a non-reader gets nothing, passed both before and after the change |
| `python3 muro_build.py --manifest tests/fixtures/package/sources.json --validate` | `OK: capabilities and ROUTER.md valid` |
| `python3 muro_build.py --manifest tests/fixtures/package/sources.json --check-sources --offline-pins` | `OK: manifest pins and local sources valid; skipped remote fetch (--offline-pins)` |
| `ruff check` (0.16.9, no repository config) on the changed Python files | Same findings as `HEAD` apart from line numbers. All of them were already present |
| `mypy --ignore-missing-imports` (2.3.1) on the five changed modules | 61 findings at `HEAD` and 61 after. All of them were already present |

## Codex fleet strip (Rust)

Since the Codex adapter names its hooks file in the root Agent Plugins manifest
(`extensions.com.openai.hooks`), the fleet derivation that strips Muro session-context hooks
(`strip_codex_session_hooks` in `crates/muro-registry/src/fleet.rs`) also removes that pointer when it
deletes `hooks/hooks.json`. Emptied `com.openai` and `extensions` objects are removed. The pointer is kept
when other hooks remain, a manifest without it is left byte-identical, a missing root manifest is not
created, and a linked or non-regular `plugin.json` is refused. `.codex-plugin/plugin.json` carries no
hooks key and is unchanged.

| Command | Result |
| --- | --- |
| `cargo test --locked -p muro-registry -- --test-threads=1` | unit 86, instructions 4, projects 17, service 106 passed; 0 failed |
| The same tests with the pointer removal disabled | the new strip tests and the strengthened service test fail |
| `cargo clippy -p muro-registry --all-targets` (Linux target) | no warning on changed lines |

In the default parallel run, `tests/service` failed a different handful of tests on each run with
`os error 11`, the sandbox's limit on spawning processes; on one thread everything passed.

## What was not run

- No live host ran: Claude Code, Codex, Pi, OpenCode, Hermes, Antigravity, VS Code Copilot and DeepSeek
  were all left out. The Codex boundary was read in the source and not run on 0.174.0 or 0.175.0. No
  hook declared in the extension was trusted or run on any Codex release.
- The new `SKILL.md` step 1 wording was not run in a host. Whether a model calls `inputs` before revising
  a saved result is untested.
- The full Python suite and the Windows-target `cargo clippy` were not run here. They run in the Verify workflow.
- No store lab ran on a real project's carried release. The 0.0.12 case was simulated by replacing
  `_inputs_for` in the process.
