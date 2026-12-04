# Desktop release dependencies (2026-12-04)

The previous Muro release stopped because the Sigrid `v1.0.0` tarball returned HTTP 404. Imago `v1.0.2` declares Sigrid `^0.0.2` as a peer. Muro pins the published Sigrid `v0.0.2` tarball and Imago `v1.0.2` for both JavaScript and the native shell.

- Sigrid `v0.0.2` manifest SHA-256 is `2c9dc485410615cd7f505d09ecb4d002fd9ab2bcb6f45454d952c253174c6ec1`. [Sigrid release](https://github.com/acaprino/sigrid/releases/tag/v0.0.2)
- Imago `v1.0.2` tarball SHA-256 is `dc77c8cae91ada19cdb5d3c436751ba94d41d4fc228eb3b9a682e12ac8e7c779`. [Imago release](https://github.com/acaprino/imago/releases/tag/v1.0.2)

GitHub Actions regenerated both lockfiles. The SHA-512 entries in `package-lock.json` match both downloaded tarballs. Cargo resolves the native shell to `1ae0d0a780c12eb489291de73da498c267eff5af`. [Lockfile run](https://github.com/acaprino/muro/actions/runs/47288757232)
