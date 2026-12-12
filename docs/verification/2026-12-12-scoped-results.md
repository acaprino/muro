# Scoped handoffs and Codex policy registration

A native input request previously filtered saved values while a planned request
received the complete saved dictionary. The same producer and consumer now
return the same declared keys. The regression test also covers a new map,
its resumption and a producer with limited distribution in the same map.
The direct receipt contains only the submitted values. Empty JSON containers
fail before persistence whether submitted as objects or strings.

On Codex CLI 0.177.3 two unmodified bundles together exposed 18 skills,
three responding MCP servers and zero hooks in an isolated home. Setting
`extensions.com.openai.hooks` on both root manifests produced four discoverable
hooks with the same servers. All four were untrusted. Discovery grants no
approval. The older 0.172.0-alpha.2 client did not recognize this extension.
The native hook payload tests execute the session and subagent commands against
a fixture. They make no model call.

The neutral fixture passed validation and offline pin verification. 143 targeted
Python tests passed across runtime, Codex policy, coordinator transport, store lab,
amendment, audit, host sessions, delivery and native installation.

Correction of 2026-12-12, read in the Codex source: the sentence above that the
older 0.172.0-alpha.2 client "did not recognize this extension" is not what that
client does. Its manifest parser (`codex-rs/core-plugins/src/agent_plugin_manifest.rs`
at `rust-v0.172.0-alpha.2`) already reads `extensions.com.openai.hooks`, but its
plugin loader (`codex-rs/core-plugins/src/loader.rs`) returns no hooks for any
plugin with a root Agent Plugins manifest, declared or not. The loader is the
same at `rust-v0.174.0`, the last release before 0.175.0; at `rust-v0.175.0` it
loads the hooks the extension declares. So zero hooks on that client is the
expected result, and the adapters' `INSTALL.md` now says that Codex releases
before 0.175.0 load no hooks from such a plugin. That boundary was read, not run.
