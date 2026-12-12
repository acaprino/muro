<h1 align="center">
  <img src="docs/assets/branding/muro-logo.png" alt="Muro" width="640">
</h1>

<p align="center"><strong>Keep one plugin list across your coding agents.</strong></p>

<p align="center">
  <a href="https://github.com/acaprino/muro/releases/latest"><img alt="Latest release" src="https://img.shields.io/github/v/release/acaprino/muro?sort=date&amp;style=flat-square"></a>
  <a href="https://github.com/acaprino/muro/actions/workflows/verify.yml"><img alt="Verify" src="https://img.shields.io/github/actions/workflow/status/acaprino/muro/verify.yml?branch=develop&amp;style=flat-square&amp;label=verify"></a>
  <a href="https://github.com/acaprino/muro/actions/workflows/release.yml"><img alt="Release build" src="https://img.shields.io/github/actions/workflow/status/acaprino/muro/release.yml?branch=main&amp;style=flat-square&amp;label=release%20build"></a>
  <a href="LICENSE"><img alt="Apache-2.0 license" src="https://img.shields.io/github/license/acaprino/muro?style=flat-square"></a>
</p>

<p align="center">
  <a href="#quick-start">Quick start</a> ·
  <a href="#supported-harnesses">Harnesses</a> ·
  <a href="#build-a-plugin-package">Package factory</a> ·
  <a href="docs/desktop.md">Desktop guide</a> ·
  <a href="https://github.com/acaprino/muro/issues/new">Report a bug</a>
</p>

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/assets/screenshots/sync-changes-dark.png">
  <source media="(prefers-color-scheme: light)" srcset="docs/assets/screenshots/sync-changes-light.png">
  <img src="docs/assets/screenshots/sync-changes-light.png" alt="Muro's Sync view showing three pending plugin changes across Claude Code, Codex, and OpenCode.">
</picture>

<sub>Muro's Sync view with simulated installs, updates, and removals for the Aurora Atlas plugin list.</sub>

Muro is a Windows app for managing plugins across coding-agent harnesses. Choose which plugin belongs on each harness, then review the installs, updates, and removals Muro proposes. Its package factory can also turn a set of pinned skills and plugins into one package with host-native adapters.

- **Choose where each plugin goes.** Manage detected harnesses or add a custom installation. Track a stable release, a pinned version, or the latest commit for each source.
- **Review a sync before applying it.** Muro compares the desired list with installed plugins and shows the changes and their reasons. **Activity** records what happened.
- **Compose a plugin in Projects.** A portable `.mp` file carries source pins, licenses, and harmonization decisions. Inspect its decision graph, replay a documented example, export for a harness, or send the project to Sync.
- **Deliver the same package in native forms.** The factory validates the package catalog, pins, and licenses, then stages the adapters and an offline guide.
- **Check a store before publication.** The [store lab](docs/project-store.md#store-lab) runs the exported launchers, replays authored routes offline and saves a JSON report in GitHub Actions.

## Quick start

Download `Muro-<version>-setup.exe` for Windows x64, or extract `Muro-<version>-windows-x64.zip` and open `Muro.exe`. Keep the portable folder intact. Muro needs the WebView2 runtime and uses the coding-agent installations you already have. [Latest release](https://github.com/acaprino/muro/releases/latest)

1. In **Sync**, use **Add harness** to select a detected installation or enter its location.
2. Select **Add plugin**. Provide a repository URL, local folder, or `.mp` file and choose its target harnesses.
3. Select **Check now** to see the proposed changes. Review them and apply the changes you want.

A check immediately after a successful sync shows those harnesses as **In sync** when no work remains. For project files, start from **Projects → Open project file…** and use **Install via Sync…** to prefill the source. [Current desktop workflow](docs/desktop.md#the-window)

> [!NOTE]
> The current Settings page exposes Appearance. The tray, background worker, and registry keep running, and the registry has a CLI for operations outside the current window. [Runtime and storage](docs/desktop.md#runtime-and-storage) · [Desktop CLI](docs/desktop-cli.md)

## Supported harnesses

<table>
  <tr>
    <td align="center" valign="top" width="164">
      <br>
      <img src="docs/assets/branding/harnesses/claude-code.svg" height="52" alt=""><br>
      <strong>Claude Code</strong><br>
      <code>claude-code</code><br>
      <sub>Desktop &amp; factory</sub>
      <br><br>
    </td>
    <td align="center" valign="top" width="164">
      <br>
      <img src="docs/assets/branding/harnesses/codex.svg" height="52" alt=""><br>
      <strong>Codex</strong><br>
      <code>codex</code><br>
      <sub>Desktop &amp; factory</sub>
      <br><br>
    </td>
    <td align="center" valign="top" width="164">
      <br>
      <img src="docs/assets/branding/harnesses/opencode.svg" height="52" alt=""><br>
      <strong>OpenCode</strong><br>
      <code>opencode</code><br>
      <sub>Desktop &amp; factory</sub>
      <br><br>
    </td>
    <td align="center" valign="top" width="164">
      <br>
      <img src="docs/assets/branding/harnesses/pi.svg" height="52" alt=""><br>
      <strong>Pi</strong><br>
      <code>pi</code><br>
      <sub>Desktop &amp; factory</sub>
      <br><br>
    </td>
  </tr>
  <tr>
    <td align="center" valign="top" width="164">
      <br>
      <img src="docs/assets/branding/harnesses/hermes.png" height="52" alt=""><br>
      <strong>Hermes Agent</strong><br>
      <code>hermes</code><br>
      <sub>Desktop &amp; factory</sub>
      <br><br>
    </td>
    <td align="center" valign="top" width="164">
      <br>
      <img src="docs/assets/branding/harnesses/deepseek.svg" height="52" alt=""><br>
      <strong>DeepSeek Harness</strong><br>
      <code>deepseek</code><br>
      <sub>Desktop &amp; factory</sub>
      <br><br>
    </td>
    <td align="center" valign="top" width="164">
      <br>
      <img src="docs/assets/branding/harnesses/antigravity.svg" height="52" alt=""><br>
      <strong>Antigravity CLI</strong><br>
      <code>antigravity</code><br>
      <sub>Desktop &amp; factory</sub>
      <br><br>
    </td>
    <td align="center" valign="top" width="164">
      <br>
      <img src="docs/assets/branding/harnesses/vscode-copilot.png" height="52" alt=""><br>
      <strong>VS Code Copilot</strong><br>
      <code>vscode-copilot</code><br>
      <sub>Factory adapter</sub>
      <br><br>
    </td>
  </tr>
</table>

Muro manages DeepSeek bundles in the `tui` profile under `DSH_HOME`. Its native package commands require pnpm on PATH. [Tested harness versions](https://github.com/acaprino/mukade/blob/develop/docs/verification/harness-support.md)

Activation, hooks, and MCP delivery depend on the host. A built adapter includes an `INSTALL.md` for its host. The Codex adapter declares its hooks in the root manifest's `com.openai` extension, and Codex loads hooks declared there from 0.175.0: review them in `/hooks` after installing the complete plugin. [Delivery contract](docs/adr/ADR-0016-delivery-form-and-self-registering-releases.md) · [Live host runs](docs/verification/2026-11-12-all-hosts-live.md)

## Build a plugin package

The Python factory validates a source manifest and stages one release with a catalog, coordinator, adapters, notices, and `GUIDE.html`. The host AI classifies a request against the catalog and the runtime validates its route. [Fixture catalog](tests/fixtures/package/ROUTER.md) · [Routing design](docs/adr/ADR-0003-ai-owned-intent-classification.md)

From the repository root with Python 3.10+, validate the included fixture.

```bash
python muro_build.py --manifest tests/fixtures/package/sources.json --validate
```

A valid fixture prints `OK: capabilities and ROUTER.md valid`. For a real package, prepare its pinned sources and use `python -m muro build` with its manifest. The build uses Git to verify source pins. Open the staged `GUIDE.html` to explore its example paths, and follow the target adapter's `INSTALL.md` to test it in a harness. [Factory commands](docs/cli.md) · [Example package](tests/fixtures/package/)

The API runner validates intake and harmonization edits before applying them. A rejected attempt
leaves the original catalog available for the next try. On map completion, the coordinator refreshes
previously saved direct inputs from checked, unambiguous replacements and retires superseded values.

After changing a source, prompt or catalog, [verify the carried release](docs/project-store.md#store-lab).
The JSON report lists missing intent coverage and alternatives that could only be checked on the graph.
Review those gaps even when the lab passes. Use blind evaluations for model selection and real projects
for the final result. [Worked example and evidence](docs/verification/2026-12-12-store-lab.md)

### Context passed between tasks

Saved outputs reach later tasks through the consumer's `reads` declaration.
A capability also receives its own saved outputs, so a request to revise earlier work starts from it.
For material that also needs limited distribution within a single map, see
[restricted handoffs](docs/adr/ADR-0043-coordinator-transport-and-state.md).

## Documentation

| Task | Guide |
| --- | --- |
| Manage installed plugins or work with `.mp` files | [Desktop guide](docs/desktop.md) |
| Inspect or script the registry | [Desktop CLI](docs/desktop-cli.md) · [Example requests](examples/desktop/README.md) |
| Harmonize, challenge and verify a release | [Factory commands](docs/cli.md) · [Store lab](docs/project-store.md#store-lab) · [Research](docs/papers/README.md) |
| Understand packaging and routing decisions | [Architecture decisions](docs/adr/README.md) · [Functional requirements](docs/frd/README.md) |
| Build the desktop app from source | [Source setup](docs/desktop.md#run-from-source) |

## Contributing

Open issues with the harness, plugin source, and the relevant sync or build result. Work goes to `develop`. [Contributor instructions](AGENTS.md) · [Changelog](CHANGELOG.md)

## License

[Apache-2.0](LICENSE). See the [harness logo credits](docs/assets/branding/harnesses/README.md) for third-party marks.
