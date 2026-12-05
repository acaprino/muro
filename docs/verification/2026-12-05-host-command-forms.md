# How each host lets a plugin ship a command the user types (2026-12-05)

Question: for a plugin a Muro release installs, what is the host's native way to ship a command the
user types (`/name words`) whose body is a prompt to the model, and that the model does not pick up on
its own? Read from each host's documentation, source code or installed files. While these were read,
nothing was run live: no model session, no install, no configuration change, and one command was executed,
`agy plugin validate` on a throwaway plugin in the session scratchpad. After the build was written, one
session was run on Claude Code: see the last section.

Installed versions on the owner's machine: Claude Code 2.1.337, Codex CLI 0.174.0, Pi 1.4.0
(`@earendil-works/pi-coding-agent`), OpenCode 2.2.5, Hermes Agent 0.23.1, Antigravity CLI (`agy`) 1.5.23,
VS Code 1.149.0.

## Summary

| Host | Native form | What the user types | Model kept out | Arguments | Evidence |
|---|---|---|---|---|---|
| Claude Code | `skills/<name>/SKILL.md` with `disable-model-invocation: true` | `/<plugin>:<name> words` | yes, and the description is not in context | `$ARGUMENTS` substituted | official docs |
| Codex | `skills/<name>/SKILL.md` with `agents/openai.yaml` `policy: allow_implicit_invocation: false` | `$<plugin>:<name>` or `/skills` | not offered to the model (the read tool has no visibility check) | none: the user's words stay their own message | source at `rust-v0.174.0`, a bundled skill on this machine |
| VS Code Copilot | `SKILL.md` with `disable-model-invocation: true`, copied to `~/.copilot/skills/<name>` | `/<name> words` | yes (not auto-loaded) | host appends "with these arguments: …" | official docs and source at 1.149.0 |
| Pi | prompt template `prompts/<name>.md`, listed in `package.json` `pi.prompts` | `/<name> words` | yes (templates are not in the system prompt) | `$ARGUMENTS`, `$@`, `$1`… | bundled docs and code of 1.4.0 |
| OpenCode | `ctx.command.transform(editor => editor.add({name, description, execute}))` in the plugin's JS | `/<name> words` | no tool runs a command (read in the binary) | the plugin substitutes them itself | opencode.ai docs, binary offsets of 2.2.5 |
| Hermes | none that sends a prompt: `ctx.register_command` runs Python and shows its text to the user | — | — | raw text to the handler | source at v0.23.1 |
| Antigravity | explicit-only plugin skill documented; adapter omitted pending argument handoff verification | `/<name>` in current docs | `disable-model-invocation: true` documented | unverified | Google plugin docs, `agy plugin validate`, vendor skill files |

## Claude Code

Pages: https://code.claude.com/docs/en/skills.md, https://code.claude.com/docs/en/plugins/components.md,
https://code.claude.com/docs/en/plugins/manifest-reference.md, https://code.claude.com/docs/en/plugins/create.md.

- A plugin skill `skills/<dir>/SKILL.md` is typed `/<plugin>:<dir>`; a plugin skill is user-typable by
  default (components, skills).
- `disable-model-invocation: true`: the skill stays typable, Claude does not load it on its own, and its
  description is not kept in context until invoked. `user-invocable: false` does the opposite (skills).
- `argument-hint` is shown during autocomplete; `$ARGUMENTS`, `$ARGUMENTS[N]`, `$N` and named arguments
  are substituted in a skill (skills).
- `${CLAUDE_PLUGIN_ROOT}` is substituted in skill content and in Bash rules of `allowed-tools` (skills,
  manifest reference).
- `commands/*.md` still work but "skills supersede them for new work" (components); "Prefer skills/ for
  new plugins" (manifest reference).
- `claude plugin validate <dir>` checks every skill, agent and command file (create).

## Codex CLI 0.174.0

Source paths are under `openai/codex@rust-v0.174.0/codex-rs/`.

- A plugin's `commands/*.md` are converted into skills only when the root `plugin.json` is not an Agent
  Plugins manifest (`core-plugins/src/store.rs:639-646`; `core-plugins/src/loader.rs:1081-1086`). Muro
  writes the Agent Plugins `$schema`, so no conversion happens. The conversion also drops a command whose
  body holds `$ARGUMENTS`, `$1`, `{{…}}`, `` !` `` or `@file` (`command_migration.rs:418-427`).
- Custom prompts (`~/.codex/prompts`) were removed: commit 48144a7, PR #16115 (2026-03-28), "Remove
  remaining custom prompt support"; `core/src/custom_prompts.rs` is absent at 0.120.0 and 0.174.0.
- Explicit-only skill: `skills/<name>/agents/openai.yaml` with `policy: allow_implicit_invocation: false`.
  The skill "is not injected into the model context by default, but can still be invoked explicitly via
  `$skill`" (`skills/src/assets/samples/skill-creator/references/openai_yaml.md:47-49`); it is
  `hidden_from_prompt()` (`ext/skills/src/provider/host.rs:170-172`) and left out of the skill-list tool
  (`ext/skills/src/tools/list.rs:95`, `catalog.rs:281-288`). The skill-read tool has no visibility check
  (`tools/read.rs`): the model is not offered the skill, it is not locked out.
- Example on this machine: `~/.codex/plugins/cache/openai-bundled/plan/0.42.0/skills/plan/agents/openai.yaml:5-6`.
- A plugin skill is named `<plugin>:<skill>` (`ext/skills/src/loader/namespace.rs:14-18`); the user types
  `$plugin:skill` or picks it in `/skills` (`skills/src/mentions.rs:41,226-228`).
- No argument substitution: the whole `SKILL.md` is injected and the user's typed text stays their own
  message (`ext/skills/src/fragments.rs:105-126`).

## VS Code 1.149.0, Copilot Chat

Docs paths are under `microsoft/vscode-docs@main/docs/`, source under `microsoft/vscode@1.149.0/`.

- `disable-model-invocation: true` in a `SKILL.md`: the skill is a slash command and is not auto-loaded
  (`agents/reference/agent-skills-reference.md:65-67`; `agent-customization/agent-skills.md:187-193`;
  `src/vs/workbench/contrib/chat/common/promptSyntax/service/promptsService.ts:447-456`). VS Code's own
  prompt-to-skill migration adds it (`agent-customization/migrate-customizations.md:207`).
- A skill in `~/.copilot/skills/<folder>` is invoked as `/<folder>` in both harnesses
  (`agent-skills-reference.md:28,31`).
- The shared slash menu also contains [customization commands](https://code.visualstudio.com/updates/v1_110/#_generate-customizations-with-slash-commands)
  such as `/create-skill`; a package prefix alone cannot prevent that collision.
- Typed text reaches the model as "Follow instructions in #<name> with these arguments: <text>"
  (`extensions/copilot/src/extension/prompts/node/panel/chatVariables.tsx:131-137`); nothing replaces
  `$ARGUMENTS`.
- `*.prompt.md` files run only in the Local harness, deprecated and removed by February 2027
  (`agent-customization/prompt-files.md:27`; `migrate-customizations.md:204`).
- Agent plugins have a native commands folder (`com.github.copilot/commands/*.md`, or `commands/`),
  typed `/plugin:command` (`src/vs/platform/agentPlugins/common/pluginParsers.ts:197-256`); Muro's VS Code
  adapter is copy-in, not a plugin, so it does not use it.
- Side finding, not acted on here: the Copilot harness "does not read custom agents and instructions
  stored in VS Code profile user data" (`migrate-customizations.md:222`), where Muro copies its always-on
  instructions file.

## Pi 1.4.0

Paths are under `%APPDATA%\npm\node_modules\@earendil-works\pi-coding-agent`.

- A package declares prompt templates with `"pi": {"prompts": [...]}` (`docs/packages.md:59-72`;
  `dist/core/package-manager.js:71`). With a `pi` manifest only the listed resource types load
  (`package-manager.js:1865-1871,1950-1952`): a `prompts/` folder that the manifest does not list is
  ignored.
- The file name is the command; frontmatter `description` (falls back to the first line) and
  `argument-hint` (`docs/prompt-templates.md:19-21`; `dist/core/prompt-templates.js:107-119`).
- Arguments: `$1`, `$@`/`$ARGUMENTS`, `${1:-default}`, `${@:N}` (`prompt-templates.md:38-49`;
  `prompt-templates.js:61-84`). Pi parses the words before substitution and joins them with a single
  space. Grouping quotes and original separators do not survive. No path variable.
- A template is `/name` in a shared namespace. The first template found wins with a collision warning
  (`dist/core/resource-loader.js:895-917`), and a built-in such as `/scoped-models` takes precedence in
  the interactive handler.
- Templates are not in the system prompt (`dist/core/system-prompt.js:68-114`) and expand only when the
  prompt starts with `/` (`dist/core/agent-session.js:1658-1662`): read in the code, not stated in the docs.
- Alternative: `disable-model-invocation: true` on a skill keeps `/skill:name` (`docs/skills.md:53,79`).

## OpenCode 2.2.5

- A V2 plugin adds a command with `ctx.command.transform(editor => editor.add({name, description?,
  execute(input)}))`; `input` is `{sessionID, prompt, delivery}` and the documented example sends text
  with `ctx.session.prompt({...prompt, sessionID, text, delivery})`
  (https://opencode.ai/docs/build/plugins/server/; binary offsets 177432852 and 181018878).
- The plugin substitutes arguments itself; the built-in `schedule` command does `.replaceAll("$ARGUMENTS",
  …)` (offset 181478303).
- The [prompt admission API](https://opencode.ai/docs/build/plugins/server/#prompt-admission) requires
  mention offsets to follow rewritten text. Plugin command dispatch through `ctx.session.prompt` uses
  that admission path.
- No namespace: the command map is keyed by name and the last `add` wins (https://opencode.ai/docs/commands/).
- No tool the model can call runs a command; commands run through `session.command`, called by the TUI and
  ACP clients (offsets 173893793, 176921530, 174222250).
- The plugin's own `commands/` folder: no source says it is discovered.

## Hermes Agent 0.23.1

Paths are under `%LOCALAPPDATA%\hermes\hermes-agent` (tag v0.23.1).

- `ctx.register_command(name, handler, description="", args_hint="", argument_mode=None)`
  (`hermes_cli/plugins_context.py:455-481`) runs Python and shows the returned text to the user; it does
  not go to the model (`cli.py:1287-1291`; `website/docs/developer-guide/plugins/index.md:1849-1851`).
- Reaching the model needs `ctx.inject_message`, which requires the user to set
  `plugins.entries.<id>.allow_gateway_injection: true` (`hermes_cli/plugins_injection.py:36-40`).
- Every plugin skill is `/<plugin>:<skill>`, and the model also sees it
  (`agent/prompt_builder.py:1189-1218,1376`; `tools/skills_tool.py:290-302`); no user-only marker was found.

## Antigravity CLI 1.5.23

- `agy plugin validate` on a throwaway plugin: `commands` "never loaded: plugins have no commands. Make
  each one a skill in skills/<name>/SKILL.md"; `workflows` "never loaded: plugins don't load Markdown
  workflows".
- `disable-model-invocation: true` appears in the vendor's own built-in skill
  (`~/.gemini/antigravity-cli/builtin/skills/native_swarm/SKILL.md:8`) and changelog 1.5.13 says that skill
  "is no longer offered to the agent, and `/swarm` works as before". The current [plugin docs](https://antigravity.google/docs/build-plugins/#skills)
  document that marker for plugin skills invoked as `/<name>`. The marker was not run on a plugin skill.
- A typed skill reaches the model as "The user has explicitly invoked the (%s) skill…" (a string in
  `agy.exe`); argument substitution is not stated.

## What this decides

Claude Code, Codex, VS Code, Pi and OpenCode have a form a release can write. Hermes requires a grant
in the user's configuration to send a prompt. Antigravity's documented explicit-only skill needs a
run that verifies the typed invocation and argument handoff before the adapter carries commands.

## Live run on Claude Code 2.1.337 (2026-12-05)

Sample: one session. What was built: the neutral fixture package (`tests/fixtures/package`, slug
`pressroom`), with its one command `pressroom-check`, copied with two local Git sources in place of its
remotes and built with `build_release` into a scratch folder.

- `claude plugin validate <adapter>`: passed. One warning, that the plugin has no icon, which every
  release has today.
- Session: in an empty project holding `draft.md` (three claims) and `sources.md`,
  `claude -p "/pressroom:pressroom-check draft.md" --plugin-dir <adapter> --permission-mode dontAsk
  --allowedTools "Skill,Read,mcp__pressroom-coordinator__coordinate" --output-format stream-json --verbose
  --max-budget-usd 1 --no-session-persistence --setting-sources project,local --strict-mcp-config
  --mcp-config <file naming the plugin's coordinator server> --model claude-sonnet-5-5`.
  `--strict-mcp-config` drops the servers a plugin registers, so the coordinator server was named in
  `--mcp-config` with the same name and command as the plugin's `.mcp.json`.
- The init event listed `pressroom:pressroom-check` among the slash commands and among the skills. The
  discovery entries were absent from it, as before.
- The typed command expanded with `$ARGUMENTS` replaced: the model's first call was the Skill tool on
  `pressroom:pressroom` with `--focus fact-check`, the command's task and `draft.md`. The coordinator then
  classified the request (one malformed decision, `status: matched`, refused by the runtime and corrected),
  returned `direct` on `fact-check`, and its outputs were recorded with `record --direct`. The answer gave
  each of the three claims a verdict, the 6.7 metres against the source's "about 5 metres" among them.
- Cost 0.27 dollars, 9 turns, no permission denial. The session folder it left under `~/.claude/projects/`
  was deleted.

After this session, review fixes gave the command skill the umbrella skill's `allowed-tools` line and
tightened the checks. The package was built again from the tree that was pushed and `claude plugin validate`
passed again; its plugin-directory checks, which concern a submission to the directory and not loading,
reported no README, no LICENSE and no icon in the adapter. No second session was run.

Not shown by this run: that the model is not offered the command. The init event lists it among the
skills, and the list the model reads is not in the transcript; the documentation says a skill with
`disable-model-invocation: true` is not given to the model. Codex, VS Code Copilot, Pi and OpenCode were not
run.
