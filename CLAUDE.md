@AGENTS.md

For package work follow “After every intake, re-pin or harmonization” in
`AGENTS.md` and the [store lab procedure](docs/project-store.md#store-lab).
Report replay coverage and independent model or host evidence separately.

For UI work, read node_modules/@acaprino/imago/docs/design-file.md (the shell) and node_modules/@acaprino/sigrid/AGENTS.md and DESIGN.md, apply them and inspect the project files they reference.
Run `npx --no sigrid-check apps/desktop/src` and `npx --no imago-check` before you say UI work is done (see "Desktop UI ownership" in AGENTS.md and ADR-0031).
Every app of the suite has Sigrid's one look: never a component, class or stylesheet of Muro's own; a missing part is added to Sigrid (see "Desktop UI ownership" in AGENTS.md).


Never run `cargo` (build, test, clippy, check, run, doc), `tauri dev` or `tauri build` on this machine: Rust is built and tested on GitHub Actions only. See "Rust is built and tested on GitHub only" in AGENTS.md.

Never compile, build or lint on this machine (`cargo`, `tauri`, `tsc`, `vite build`, bundlers, `npm run build`, `npm run verify`,
`npm install` of a git dependency that runs `prepare`): GitHub Actions does it. Only an explicit request of the owner, in that
request, to build or test locally overrides this. See "Nothing is compiled on this machine" in AGENTS.md.
"This machine" is the owner's own computer, for Claude Code and Codex alike. In a cloud session (not the owner's computer)
compiling, building, linting and testing are allowed, `cargo` included; when in doubt, treat the session as local.

## Markdown documentation

Do not add, run, or require automated checks of the repository's Markdown documentation, including its formatting, links, contents, and consistency with code. Review documentation changes by reading them. Test executable behavior, including Markdown input or output where the product supports it.
