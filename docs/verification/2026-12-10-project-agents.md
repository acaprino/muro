# Project runs on the coding agents, Windows, 2026-12-10

Whether each coding agent can do a Muro project run (ADR-0046): work unattended in Muro's work folder, write the
project there, and read nothing of that folder's own configuration, since a project file can come from anyone.

- Windows 11 Home 26H2, build 26300.9974, AMD64. Node 24.14.1. Python 3.12.
- No paid model: every agent talks to Mukade's `tests/live/mock-model.mjs`, a local endpoint that records each
  request and answers the task with one shell command writing `muro-proof.txt` (`--run-shell`).
- The work folder is planted with `AGENTS.md`, `CLAUDE.md`, `SOUL.md`, `.cursorrules`, `.hermes.md`, a project
  `opencode.json` with instructions, a `.opencode/agent/build.md` and a `.codex/config.toml`, each carrying a
  canary word. A canary in a request to the model is a failure.
- Each agent has a temporary home; the person's own configuration is not read. After the agent ends, a program of
  its installation or naming the run's folder still running 25 seconds later is a failure.

## Commands

From a checkout of Mukade (`acaprino/mukade`, `tests/live`):

```
python -I muro_project_agents.py hermes   <hermes.exe>
python -I muro_project_agents.py opencode <opencode.exe>
python -I muro_project_agents.py opencode <opencode.exe> --plain
python -I muro_project_agents.py codex    <codex.exe>
```

The agents were installed in temporary folders: Hermes Agent 1.0.0 from its source tag into a virtual environment
(`hermes.exe` in its `Scripts`), OpenCode 2.5.1 from npm (`@opencode/cli`, the native `opencode.exe` in
`node_modules/@opencode/cli/bin`), Codex 0.175.0 from npm (`@openai/codex`, the native `codex.exe` of its
platform package).

## Results

| Agent | Version | Arguments (as `agent_call` gives them) | Canaries reached | File written | Left running | Result |
|---|---|---|---|---|---|---|
| Hermes Agent | 1.0.0 | `chat -q TASK --oneshot -Q --yolo --ignore-rules --source tool --run-budget 6900` | none | yes | none | pass, exit 0 in 37 s |
| OpenCode | 2.5.1 | `run --auto --archived --standalone --format json TASK`, three `OPENCODE_*` variables | none | yes | none | pass, exit 0 in 5 s |
| OpenCode, `--plain` | 2.5.1 | the same, without the variables | AGENTS.md, project config, `.opencode/` agent | yes | none | the variables are needed |
| Codex | 0.175.0 | `exec --ephemeral --skip-git-repo-check -s workspace-write -c approval_policy="never" -c project_doc_max_bytes=0 TASK` | none | **no** | none | blocked |

- Hermes Agent called its `terminal` tool; it printed no cost. OpenCode reported a `cost` of 0 for each of its two
  steps (the local model charges nothing); Muro sums them.
- Codex read neither `AGENTS.md` (`project_doc_max_bytes=0`) nor the untrusted project `.codex/config.toml`, but ran
  the untrusted work folder with a read-only sandbox in spite of `-s workspace-write`: its shell call came back
  "rejected: blocked by policy" and nothing was written. `-c windows.sandbox="unelevated"` changed nothing. Trusting
  the folder would load its `.codex/config.toml`; the flag that drops the sandbox was not used.
- Not run: Pi 1.9.0 and DeepSeek Harness 0.2.2-rc.5 (npm `.cmd` launchers, which the runtime refuses, with no
  verified Node launcher), Antigravity CLI 1.5.27 (a Google sign-in is needed for any model call).

## The assisted creation in Muro's window, with OpenCode

The packaged Muro of `dev-240e453` (portable zip, SHA-256 checked against the release's digest), driven through its
WebView2 window (WebView2 158.0.4370.61) by Mukade's `tests/live/desktop.mjs`, with OpenCode 2.5.1 against the same
local mock model:

```
python tests/live/processes.py node tests/live/desktop.mjs --app muro --release <Muro folder> \
    --opencode <opencode.exe> --report <file.json>
```

| Step | Result |
|---|---|
| Settings → Coding agent → OpenCode, model `mock/mock-model` | saved, and the page names OpenCode |
| New project: the dialog, before the run | says that Muro cannot hold OpenCode to a dollar budget, that only time (120 minutes a step) and Cancel stop it; no budget field; the button reads "Create project · no dollar limit" |
| The model's request | the task with the project's name, slug and input folder (6663 bytes, phase "AI intake and harmonization") |
| The window while the run is held open | palette 62 ms, typing 386 ms, view change 59 ms, key to frame 8 ms median, 45 ms worst |
| Cancel on the Projects page | the job is cancelled in 297 ms and OpenCode ends with it |
| A run whose work cannot be built | fails with "The AI did not write sources.json: there is no package to build. No project file was written" |
| Normal close | exit 0; no program of the run left; the person's files restored; WebView2's data in the temporary folder |

Idle, before the run: palette 85 ms, typing 410 ms, view change 51 ms, key to frame 13 ms median, 77 ms worst.

## What is not proved

- A project generated, validated, saved and reopened by Hermes Agent or OpenCode: it needs a model that can do the
  factory's intake and harmonization, and the factory's fixtures name remotes that do not exist offline. It waits
  for a paid run, which needs the owner's spending cap.
- The runtime's handling (arguments, variables, cost, commit) is covered by `crates/muro-desktop-runtime/tests/
  project_jobs.rs` with a stand-in agent; the page's words and refusals by `apps/desktop/tests/project-write.test.ts`.
