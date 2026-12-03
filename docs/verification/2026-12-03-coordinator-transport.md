# Coordinator transport and project state

Tests exercise the stdio MCP handshake, tool discovery, catalog selection, submission and resume. A plan confirmed through MCP resumes through the CLI with the same map ID. The migration test imports a legacy map into the user profile. Direct output recorded through one packaged launcher is visible through the others. Each fresh consumer project is checked for filesystem entries, including hidden files.

A second probe confirmed a map through the Claude Code package, resumed it with the installed Codex CLI launcher, and submitted evidence through the installed Antigravity MCP launcher. The project directory remained empty.

The seven adapter layouts were built and exercised against an isolated fixture. Native probes used sandbox profiles and the generated pressroom plugin:

| Host | Observed result |
| --- | --- |
| Claude Code | The native MCP health check reported the plugin coordinator connected. |
| Codex | The native marketplace accepted the plugin and the MCP inventory listed the enabled coordinator with its installed launcher. |
| Antigravity | The installer reported the skills, rules and coordinator server installed. The standalone MCP list returned no user-configured servers. |
| OpenCode | The isolated native client timed out at startup after its local transport reported EACCES. The generated registration and packaged launcher were exercised by tests. |
| Hermes | The native validator required a missing dependency and its download failed in the restricted environment. The companion package and its launcher were exercised by tests. |
| Pi and VS Code Copilot | Generated adapter and stdio transport checks only. |

These probes did not run interactive model sessions or measure token usage.

## Integration in the local develop checkout

The transport and state changes were transferred from the checkout used for the probes above. The integrated version also defaults an unfocused MCP lookup to the brief index, reads UTF-8 requests on stdio and disables Python bytecode writes in the packaged launcher for workspace-installed skills. Static checks parsed all 25 changed or added Python files and `git diff --check` passed. The earlier probes predate these adjustments.

Live acceptance remains open for all seven clients. For each client, compare a consumer project's complete tree before and after a direct request, including ignored and hidden files. In a separate run, submit a step, end the session and resume from a fresh session. Record the client and plugin versions, map ID, retained evidence and filesystem comparison. Repeat a resume across two clients against the same project and compatible catalog. Record comparable per-host MCP and CLI token counts before claiming a saving.

The review follow-up adds regression cases for a package carrying an older runtime, two local Git clones at the same path, an explicit null package server and recovery of a legacy lock with the original token. The in-process reminder test now uses a Git workspace with an origin. Static verification covered Python syntax, JavaScript reminder syntax and `git diff --check`. The new behavioral cases await CI execution.
