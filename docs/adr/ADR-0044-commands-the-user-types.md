---
adr_id: ADR-0044
version: 1
title: Commands the user types, a delivery form the harmonizing AI declares
status: Proposed
author: Claude Code
scope:
  paths: [muro/commands.py, muro/delivery.py, muro/adapters.py, muro/native_policy.py, muro/release.py, muro/cli.py, muro/guide.py, prompts/delivery.md, prompts/intake.md, prompts/harmonizer.md, prompts/review.md, crates/muro-registry/src/service.rs, apps/desktop/src/types.ts, apps/desktop/src/pages/project/data.ts, apps/desktop/src/pages/project/Details.tsx, tests/test_commands.py, tests/fixtures/package/delivery.json]
  modules: [muro.commands, muro.delivery, muro.adapters, muro.native_policy, muro.release, muro.cli, muro.guide]
  domains: [delivery, adapters, discovery, sync]
governs_symbols: [shape_errors, name_errors, body, install_note, command_file, COMMAND_SKILL_HOSTS, write_pi_adapter, write_opencode_adapter, user_only_skill, artifact_skills]
depends_on: [ADR-0001, ADR-0002, ADR-0014, ADR-0016, ADR-0017, ADR-0037, ADR-0042]
created_from_task: plugin-commands
proposed_on: 2026-12-05
accepted_on: null
---

# ADR-0044: Commands the user types, a delivery form the harmonizing AI declares

Date: 2026-12-05. Status: Proposed. Implemented on `develop` at the owner's request; the decisions are the
owner's, and this text is not separately approved.

## Context

The owner, 2026-12-05: "oggi muro non sa generare comandi, ma dovrebbe". A plugin Muro builds exposed one
command the user could type, `/<command>` (ADR-0001 INV-003); its discovery entries are hidden from the
slash menu (ADR-0014), and the slash commands an absorbed source shipped were never carried (ADR-0002
RA-004): their work became an intent of a capability (ADR-0016, decision 1). A user who typed `/review`
before installing a package could type nothing for that work after it. On 2026-11-27 the owner had already
named commands among what a harmonization generates ("ogni skill, ogni comando, plugin nuovo che viene
generato da questa armonizzazione", ADR-0037); no form produced one.

Asked what a command is, the owner chose "Decisi dall'AI": a new delivery form decided by the harmonizing
AI, starting from the commands the sources ship and adding one where it helps, each starting the same
coordinator. Asked which hosts carry one, the owner chose the hosts with a verified native form, the
others skipping it with the reason in `INSTALL.md`.

How each host lets a plugin ship a command the user types, and keep it from the model, was read in each
host's documentation, source or installed files:
`docs/verification/2026-12-05-host-command-forms.md`.

## Decision

1. **A seventh form, `command`.** A decision with form `command` records what a source's own command
   became; its `targets` are the capabilities that do its work. The commands are declared in
   `delivery.json` as `commands`: `name`, `description`, `task`, `capabilities`, `reason`, and an optional
   `argument_hint`. A command no source shipped is declared without a decision; its `reason` says why. The
   form and every field are the AI's (`prompts/delivery.md`, "Commands the user types").
2. **Python checks shape and names, never a choice** (`muro/commands.py`). Exact keys; one line of at most
   1,024 characters for a description; nonempty task and reason; no text a host rewrites in the description
   or the task (`$` followed by a digit, `@`, `{` or `ARGUMENTS`, or ``!` ``: Pi 1.4.0 turned "$5" into
   nothing); a hint of one line of at most 80 characters; known, unique capabilities; one declared command starts all the targets of each `command`
   decision. Names are kebab-case, start with `<plugin command>-`, which
   keeps them from every host's built-in command and from the umbrella skill, and never repeat an entry's
   name, checked where the plugin and the entries are read together: `--validate` and the build.
   The commands are part of the delivery document, which already enters the catalog digest.
3. **A command is a shortcut, never a second path.** Its body, written by the build from the data, hands the
   command's task and the words typed after it to the package's umbrella skill, with the command's
   capabilities in `--focus`; that skill classifies and runs the request like any other.
4. **Each host's own form, and only where it is verified.**
   - Claude Code: a skill with `disable-model-invocation: true`, `argument-hint` and the umbrella skill's
     pre-approval of the launcher, typed `/<plugin>:<name>`; `$ARGUMENTS` is substituted.
   - Codex: a skill with `agents/openai.yaml` `policy: allow_implicit_invocation: false`, typed
     `$<plugin>:<name>` or picked in `/skills`. The model is not offered it; Codex does not lock it out.
     No placeholder: the user's words stay their own message.
   - VS Code Copilot: a skill with `disable-model-invocation: true`, typed `/<name>`; no placeholder.
   - Pi: a prompt template in `prompts/`, listed in `pi.prompts` only when the package has commands
     (with a `pi` manifest Pi loads only what it lists); `$ARGUMENTS` is substituted.
   - OpenCode: registered with `ctx.command.transform` when the host offers it; its `execute` sends the
     text with the words substituted by the plugin itself. Without the API, or when it fails, the plugin
     warns once and its skills, policy and servers register as before.
   - Hermes and Antigravity: none. A Hermes plugin command runs Python and reaches the model only with a
     grant in the user's configuration, and every Hermes skill is offered to the model; Antigravity
     plugins have no commands, and its user-only skill key is undocumented and unproven on a plugin skill.
     A skill the model could pick would compete with the coordinator. `INSTALL.md` names the commands and
     the reason.
5. **Every surface says it.** `INSTALL.md` lists each command with what the user types and the evidence
   level; the release guide lists them; the desktop app counts and labels the form; the registry does not
   count a skill the model is not offered among the exposed skills of a harness (ADR-0042's budget).

This amends ADR-0001 INV-003 and ADR-0002 RA-004: a package may expose the commands its delivery document
declares, each prefixed with the package's command, so no collision across sources or hosts follows. It
amends ADR-0016 decision 1: a source's command is an intent and may also be a `command`. Discovery entries
stay hidden (ADR-0014). The rest of those records stands.

## Consequences

- A package without `commands` builds as before: no skill folder, no `prompts` key on Pi, no command code
  on OpenCode.
- Per session: nothing on Claude Code, Codex, VS Code and Pi until the user types a command; on OpenCode,
  the registration at start. A typed command costs one skill invocation more than the same request in
  words, because it hands over to the umbrella skill.
- `prompts/intake.md`, `harmonizer.md` and `review.md` treat a source's typed commands as evidence, review
  them with the whole catalog and re-examine them. The word stays apart from a source's command-line
  program (a shell step or a `package-tool`) and from the server review's fate `command`.

## Not done

- One session was run live, on Claude Code 2.1.337: the typed command reached the umbrella skill with the
  words after it (`docs/verification/2026-12-05-host-command-forms.md`). That the model is not offered it
  rests on the documentation. Codex, VS Code Copilot, Pi and OpenCode were not run.
- No real package declares commands: each gets them at its next harmonization.
- VS Code's copy-in adapter is not turned into an agent plugin, which has a native commands folder.
- The research found that VS Code's Copilot harness may not read the always-on instructions where Muro
  copies them; that is a separate question.
