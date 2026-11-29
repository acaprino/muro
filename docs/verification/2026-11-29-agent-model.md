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

## Not executed

- The Rust of this change (compiled, linted and tested on GitHub Actions only), `tsc`, the browser tests and the
  photographs: they wait for the Tests run of the pushed branch.
- No simulation through the changed runtime, no Codex simulation, and no real intake, update or harmonization.
