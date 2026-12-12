# Desktop dependencies for Muro 0.0.12

The [first Windows build](https://github.com/acaprino/muro/actions/runs/48970575114)
stopped when Vite resolved the imports in Imago 0.0.5. Its preset imported
`colorTheme` from Sigrid 0.0.33, which no longer exported that symbol.
No tag or release was published.

The [suite update](https://github.com/acaprino/muro/actions/runs/48970858262)
at `40be98b` moved both the JavaScript package and the native Imago shell to
0.0.7 and the Sigrid package to 0.0.34. The shell resolves to
`e4980dd5a248d9df569400f6a9a9bb5f1654f260`.

| Published asset | SHA-256 |
| --- | --- |
| [Imago 0.0.7](https://github.com/acaprino/imago/releases/tag/v0.0.7) · `acaprino-imago-0.0.7.tgz` | `04c08abd5a8aa8369f3e0ad8b0303d62810cccea7fcddf0435f4f17ea730ab44` |
| [Sigrid 0.0.34](https://github.com/acaprino/sigrid/releases/tag/v0.0.34) · `manifest.json` | `9213735e5a012dcc5af805cdc933bb02b791337747602490b2e7f370b81d9aa6` |
| Sigrid · `acaprino-sigrid-0.0.34.tgz` | `edb595a7be88c6100bd3c00252fe97491fee13655d428d4dcdc2c1212870e63f` |

The downloaded files matched GitHub's digests. Both tarballs also matched
the SHA-512 entries in the npm lockfile. Sigrid's manifest and package
matched the published checksum list.

In an isolated cloud checkout, `npm ci` and `npm run build` completed.
Vite reported a chunk size warning. `sigrid-check` reported no errors or
warnings in 53 files and `imago-check` found no issues in 69 files.
Windows packaging and native window tests run separately in the release workflow.
