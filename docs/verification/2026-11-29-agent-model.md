# The model of the coding agent is chosen, and a run that fails says why (2026-11-29)

The owner, on Muro 0.11.10: a free-text request ended with "Claude Code stopped: You've hit your Fable limit · resets
Dec 6, 2am (Europe/Rome). Switch to another model…", "ancora non funziona", "e quindi non funziona nemmeno un intake
nuovo, update di plugin, intake o armonizzazioni". Then: "deve interrogare l'harness per elencare modelli e far
selezionare", "e in caso non va dare output per capire perché".

## The cause, as far as it was found

Claude Code 2.1.332 on this machine, one run at a time, `~/.claude/settings.json` with `model: opus`. No command line of
Muro named a model.

| Time | Line | Model it started on | Result |
|---|---|---|---|
| 11:54:56 | the simulation's flags (`--setting-sources project,local`), no `--model`, "Reply with the word ok." | `claude-fable-5-2` | exit 1, `is_error`, 429, "You've hit your Fable limit…" |
| 11:55:01 | the same with `--model sonnet` | `claude-sonnet-5-5` | `ok` |
| 11:55:06 | `--setting-sources user`, as an AI job has it, no `--model`, the same request | `claude-opus-5-5` | `ok` |
| 11:55:11 | `--model not-a-model` | `not-a-model` | exit 1, the reason in `result`, and `[claude-code:unrecognized_model] {…}` on stderr |
| 11:56:01 | the simulation's flags with `--model default` | `claude-opus-5-5` | `ok` |
| 12:00 to 12:01 | the line of 11:54:56 again, with the environment of then and with a clean one | `claude-opus-5-5` | `ok` |

The same line started on two models six minutes apart, with nothing changed in Muro. Why Claude Code's own choice moved
was not found (the environment is ruled out: both gave Opus at 12:01). What is established is that it moves, so a run that
names no model is not Muro's to predict.

An intake, an update or a harmonization was not reproduced as failing: their flags started on Opus and answered, with a
one-line request only, and this installation had no `data/jobs`. They named no model either, and one that failed said
only "failed (exit code: 1); see output.log".

A second fault found on the way: when Claude Code failed and printed anything on stderr, the window showed the stderr in
place of the reason (the `not-a-model` row would have shown `[claude-code:unrecognized_model] {…}`).

## The change

- `settings.ai.harness_model`; every launch of a coding agent names it (`models::model_args`): simulation (both agents),
  adaptation, new project and the five changes of a project.
- Action `models {harness}`: the agent's own list. Claude Code answers `initialize` on a stream-json session (14 models
  listed, exit 0, no model called, with the request from a file as the runtime sends it); Codex 0.169.0 answers
  `codex debug models` (12, of which 10 with `visibility: "list"`).
- Settings → AI → Agent model: the list, or the agent's words when it gives none, with Ask again and a typed name.
- Errors: the agent's reason first with the model it started on, then how the process ended and its stderr; "The agent
  gave no answer" is followed by what it said; a job's message has the agent's words, or the end of what the step printed.
- The dialogs that start an AI run and the card of the run say the model.

## The real request, with a model

The owner's own request on the installed project file (0.5.1, a prompt of 82,621 characters), the installed factory
(0.11.10), the runtime's Claude Code line rebuilt by hand with `--model`, budget 0.5 USD, one run each:

| Model | Result | Cost | `simulate-check` |
|---|---|---|---|
| `sonnet` (`claude-sonnet-5-5`) | success, one turn, 9.9 s | 0.1247 USD | `valid: true`, `selected`, four steps |
| `opus` (`claude-opus-5-5`) | success, one turn, 12.2 s | 0.2479 USD | `valid: true`, `selected`, the same four steps |

No session folder of these runs was left under `~/.claude/projects/`.

## Run on this machine

- `node --experimental-strip-types --test apps/desktop/tests/*.test.ts`: 210 passed.
- `npx --no sigrid-check apps/desktop/src`: 0 errors. `npx --no imago-check`: no findings.

## Tests run 46257906004 (a0874aa, develop)

`tests` and `program` passed; in `desktop` the Rust tests, the unit tests, `tsc`, the build, Sigrid's and Imago's rules
and the photographs passed. One browser test failed, the new "Settings lists the models…" of `browser-shell.mjs`: it read
the list without waiting for it to open, as the other tests do. The test was changed; the page was not. The photographs
of Settings (both schemes, 620 to 1440) and of the list that cannot be read were looked at.

## The changed runtime, run

`muroctl.exe` of that run's `muro-desktop` artifact, on a scratch data folder with a copy of this machine's registry
(saved by 0.11.10, with no `harness_model`: it reads as empty), one request at a time:

| Request | Result |
|---|---|
| `models claude-code` | 14 models, 2.5 s |
| `models codex` | 10 models, 1.8 s |
| `models hermes` | "The AI harness must be claude-code or codex" |
| `simulate`, the owner's request, `harness_model` `not-a-model` | "Claude Code stopped on not-a-model: There's an issue with the selected model (not-a-model)…", then `exit code: 1` and the stderr |
| the same, `sonnet` | `valid: true`, four steps, on `claude-sonnet-5-5`, 0.162 USD, 17.8 s |
| the same, `opus` | `valid: true`, eight steps, on `claude-opus-5-5`, 0.319 USD, 18.0 s |
| `settings` with `harness` `codex` alone | `harness_model` empty again |

## Not executed

- No Codex simulation, and no real intake, update or harmonization with a chosen model: their arguments are checked by
  the Rust tests with a stand-in agent.
- The browser test as changed waits for the Tests run of its own commit.
