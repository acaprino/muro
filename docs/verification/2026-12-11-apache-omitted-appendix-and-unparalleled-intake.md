# Apache-2.0 omitted-appendix boilerplate gate and MUIUX 0.0.10 (`unparalleled-skillset`)

## 1. Factory license gate (`muro/sources.py`, ADR-0005 amendment)

Extended `_apache_template` and `copyright_notices` in `muro/sources.py` so an Apache-2.0 `LICENSE` file whose Sections 1–9 through `END OF TERMS AND CONDITIONS` are verbatim and whose filled boilerplate notice (`Copyright <year> <owner>` plus `Licensed under the Apache License, Version 2.0 ... limitations under the License.`) follows `END OF TERMS AND CONDITIONS` directly (without the two how-to instruction paragraphs under `APPENDIX: How to apply the Apache License to your work.`) restores the canonical appendix instructions and placeholder before comparing against `_APACHE_SHA`.

Tested against `Phantom-Con-Artist/unparalleled-skillset@48caf5d8`:
- Root `LICENSE` (`MIT`, `Copyright (c) 2026 Subhradeep Sarkar`): **passes** `_license_matches(..., "MIT")`.
- Nested `packages/color-intelligence/LICENSE` (`Copyright 2026 Color Engine Authors`): after restoring the omitted `APPENDIX:` instructions, `_APACHE_SHA` caught a real 1-word alteration in Section 8 ("Limitation of Liability": `consequential damages` replaced with `exemplary damages`). Under ADR-0005 INV-001, `packages/color-intelligence/**` remains rightly rejected by the gate and is declared in `omissions` of `muiux`.

### Factory commands and results

- `python -m pytest -q tests/test_apache_notice_gate.py tests/test_license_check.py tests/test_license_path_gate.py tests/test_license_section_gate.py` → `74 passed in 23.66s`.
- `python muro_build.py --manifest tests/fixtures/package/sources.json --validate` → `OK: capabilities and ROUTER.md valid`.
- `python muro_build.py --manifest tests/fixtures/package/sources.json --check-sources --offline-pins` → `OK: manifest pins and local sources valid; skipped remote fetch (--offline-pins)`.

## 2. MUIUX `0.0.10` (`D:\Projects\skill-stores\muiux\muiux.mp`)

Absorbed `Phantom-Con-Artist/unparalleled-skillset` (`48caf5d8e6766fb1799e4c2dca9cd0c50a671840`, `pin: static`, `MIT`) as 4 capabilities (`design-reasoning`, `bespoke-app-ui`, `bespoke-website`, `deterministic-design-audit`) under discovery entry `muiux-bespoke-craft` and 2 typed commands (`muiux-intent`, `muiux-audit`), growing MUIUX from 14 to 15 inputs, 10 to 11 discovery entries, and 37 to 41 capabilities with zero session-wide hooks or MCP servers.

- `python -m muro check-sources` (15 sources, `coverage=True`) → `OK: all sources and plugin identity valid`.
- `python -m muro validate` → `OK: capabilities and ROUTER.md valid`.
- `python -m muro project commit` + `python -m muro project verify D:\Projects\skill-stores\muiux\muiux.mp --build-info` → `{"verified": true, "digest": "a417173f2b1f51c5ebd93d11d3b3d31a09a7181b824de3a8154741481a07b500", "slug": "muiux", "version": "0.0.10"}`.
- `D:\Projects\skill-stores\muiux` store pytest suite against unpacked `muiux.mp`.

### Not executed

- Full remote `Verify` workflow in GitHub Actions (not pushed without owner request).
- Live host execution of the built `muiux` `0.0.10` adapters, routing/trigger LLM evaluation runs, and Playwright browser captures.
