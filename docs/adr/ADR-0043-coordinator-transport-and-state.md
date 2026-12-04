---
adr_id: ADR-0043
version: 1
title: Structured coordinator calls and user-local workflow state
status: Proposed
author: Codex
scope:
  paths: [muro/adapters.py, muro/runtime.py, muro/mcp.py, muro/coordinator_server.py, muro/state_location.py, muro/native_policy.py, muro/hermes_adapter.py]
  modules: [muro.adapters, muro.runtime, muro.coordinator_server, muro.state_location]
  domains: [runtime, delivery]
governs_symbols: [state_directory, import_legacy_state, serve_tools, write_adapters]
depends_on: [ADR-0013, ADR-0033, ADR-0042]
created_from_task: project-clean-coordinator
proposed_on: 2026-12-03
accepted_on: null
---

# Project-local work, user-local coordinator state

A packaged capability exposes one MCP tool named `coordinate` on its plugin-specific coordinator server. It takes the project path, the action and its typed arguments. The CLI and MCP call the same runtime. Both accept the decision and step data directly. For a CLI that needs a file, use a unique temporary file outside the project and remove it after the call.

The default location for workflow state is the user's local application data on Windows or XDG state directory on other platforms. The lookup key includes the canonical project path, the filesystem identity of the directory and the plugin slug. In a Git checkout it also uses the nearest `.git` entry's filesystem identity and a digest of its Git-file contents or of the local config's URL declarations. Changing these declarations selects a separate state directory. Commits and branch switches keep the same key. Pi and OpenCode read the same key in-process.

The coordinator imports existing project-local workflow state on first use and retains the original directory. If a legacy writer exited while holding its lock, `unlock --token` can recover the lock before the next import. Profile state from the unpublished path-only prototype stays in place. Its path alone cannot establish which checkout created it.

A package containing only session policy needs no coordinator server. A skills-only install uses the CLI fallback.

For a package with capabilities, the build reads the selected runtime's integer `COORDINATOR_PROTOCOL` declaration and checks that its transport and state modules are present before registering the tool. A package with an older runtime override must update that override or use the factory runtime.

Claude Code, OpenCode, Codex, Antigravity, Pi, Hermes and VS Code Copilot share one acceptance criterion. Using a plugin creates zero coordination files in the consumer project, including hidden files. Each native client must demonstrate both a direct request and a workflow resumed in a fresh session. The resumed workflow keeps its map ID and previously submitted evidence. Compare the project tree before and after each run, including ignored paths. For cross-host resume, use the same project path, user state location, plugin slug and compatible catalog digest.

Discovery returns short descriptions, with routing details available on focus. The selected capability body travels in the tool result. To quantify token savings, compare MCP and CLI runs on the same host, model, task and plugin version, recording input and output tokens for each.
