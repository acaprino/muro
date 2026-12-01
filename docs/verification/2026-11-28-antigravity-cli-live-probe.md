# Antigravity CLI (`agy`): a plugin probe run live

Date: 2026-11-28. Host: Windows 11, `agy` 1.5.19 (winget `Google.AntigravityCLI`), installed on the owner's
request ("fai le verifiche in locale"). Nothing of Muro was built or changed: the plugin was written by hand in
the shape an Antigravity adapter would take, to learn what the host does before the adapter is designed.

## The probe

A folder with:

- `plugin.json`: `name`, `displayName`, `version`, `description`, `author`;
- `skills/muro-probe/SKILL.md` and a file beside it;
- `rules/AGENTS.md`;
- `hooks.json` at the root: `SessionStart` and `PreInvocation`, each `python hooks/probe.py <event>`, which logs
  its cwd, environment and stdin keys and prints `injectSteps` with a `systemMessage`;
- `mcp_config.json` at the root: a stdio server `python ${PLUGIN_ROOT}/server.py literal-arg` with one tool that
  returns its argv, cwd and environment.

Every session ran from an empty folder in the scratchpad, `agy -p "<request>" --print-timeout 180s`, sample size
one each.

## Results

| What | Command or check | Result |
|---|---|---|
| Validation | `agy plugin validate <dir>` | passed; counts skills 1, rules 1, hooks 1, mcpServers 1; `agentPluginsSpec: false`; a note for the missing logo |
| Install from a folder | `agy plugin install <dir>` | copied to `~/.gemini/config/plugins/muro-probe`, enabled at once; `agy plugin list --json` lists every part |
| Second install | the same command again | "replaced existing installation" |
| Rule | asked for the rule word | answered from `rules/AGENTS.md` |
| Skill | asked for the probe word | the skill was used and its file beside `SKILL.md` read |
| `SessionStart` hook | asked for its word | its `systemMessage` reached the model; fired once per conversation, not again on `agy -c` |
| `PreInvocation` hook | asked for its word | reached the model; fires on every model call |
| Hook process | its log | cwd is the plugin folder; `PLUGIN_ROOT` and `PLUGIN_DATA` (`~/.gemini/antigravity-cli/plugin_data/<name>`) set; a relative `python hooks/probe.py` ran through `cmd /c` |
| MCP server | the tool called | `${PLUGIN_ROOT}` is expanded in `args` (forward slashes); cwd is the plugin folder; `PLUGIN_ROOT` and `PLUGIN_DATA` set |
| MCP permission in `-p` | the tool called | denied: headless mode cannot ask. Allowed only with `--settings '{"permissions":{"allow":["mcp(*)"]}}'`; `mcp(<server>)`, `mcp(<server>/<tool>)` and `mcp(<tool>)` were still denied |
| `agy mcp list` | | "No MCP servers configured.": it lists only the user's own servers, not a plugin's |
| Rule over 24,000 bytes | a 29,219-byte `rules/AGENTS.md` with a word at the end | `validate` warns "the content is cut by 5290 bytes"; the model had the first word and not the last |
| Session text over 24,000 bytes | a 29,211-byte `SessionStart` `systemMessage` with a word at the end | delivered whole; still there on the second turn (`agy -c`) |
| Uninstall | `agy plugin uninstall muro-probe` | the plugin folder is removed; `plugin_data/muro-probe` stays |
| Another home | `USERPROFILE=<folder> agy plugin install <dir>` | installed to `<folder>/.gemini/config/plugins/`; the owner's own home untouched. `HOME` alone is ignored on Windows |

## What follows for an adapter

- The native layout is enough: a root `plugin.json`, `skills/`, `rules/AGENTS.md`, `hooks.json` and
  `mcp_config.json` at the root. The install command is `agy plugin install <path of this folder>`.
- A policy up to 24,000 bytes can travel as `rules/AGENTS.md`; a longer one is cut there, and goes whole through a
  `SessionStart` hook instead.
- A packaged MCP server can name its files as `${PLUGIN_ROOT}/...`.

## A Muro release (after ADR-0039)

A release built by `build_release` from a copy of the test fixture `portable_project`, with two always-on sources and
a policy of about 23,700 bytes plus the Muro system section (so over 24,000 bytes), one declared server
(`python <package_root>/scripts/demo/server.py literal-arg`) and one `antigravity` wiring on `Stop`
(`python <package_root>/scripts/demo/mark.py from-muro`). Sample size one.

| What | Command or check | Result |
|---|---|---|
| Layout | the adapter folder | `plugin.json`, `skills/`, `hooks.json`, `hooks/policy.py`, `mcp_config.json`, `policy.md`, `INSTALL.md`; no `rules/` (the policy is over the limit) |
| Validation | `agy plugin validate <adapter>` | passed: skills 1, rules 0, hooks 1, mcpServers 1 |
| Install | `python -m muro install <adapter> --harness antigravity --home <scratch>` | `agy plugin install` ran with `USERPROFILE=<scratch>`; the plugin is in `<scratch>/.gemini/config/plugins/muro`; the owner's own home has none |
| Session | `USERPROFILE=<scratch> agy -p "<tail word, muro skills, probe_where>" --settings '{"permissions":{"allow":["mcp(*)"]}}'` from an empty folder | the policy's last line (`CLOUDBERRY`) reached the model through `SessionStart`; the skill `muro` listed; the server's tool returned its argv with `${PLUGIN_ROOT}` expanded and the plugin folder as cwd |
| `Stop` hook | the file the marker script writes | written: the trampoline ran under `cmd /c`, expanded `${PLUGIN_ROOT}` and passed `from-muro` as a literal argument |

The scratch home had no credentials copied into it, and the session still signed in.

## Not executed

- The interactive TUI, `/plugin`, `/hooks` and the permission prompt of an MCP tool there.
- `PreToolUse`, `PostToolUse` and `PostInvocation` hooks; a hook timeout.
- The coordinator's own two-step workflow (classification, plan, step, checks) on `agy`.
- The Antigravity 2.0 app and the IDE, which keep their data in other folders.
- Linux and macOS.
