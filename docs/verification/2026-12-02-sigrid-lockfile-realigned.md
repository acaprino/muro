# Sigrid v1.0.0 released again: the lockfile realigned (2026-12-02)

The release of Muro 1.1.0 (pull request 60, merge commit `09ea77c`) stopped in `Prepare and build` of the Release
run `46845763553`: `npm ci` failed with `EINTEGRITY` for `@acaprino/sigrid@1.0.0`. Nothing was published: no tag
`muro-v1.1.0`, no GitHub Release; the latest release stayed `muro-v1.0.0`.

## What had happened

| | |
| --- | --- |
| Tarball | `https://github.com/acaprino/sigrid/releases/download/v1.0.0/acaprino-sigrid-1.0.0.tgz` |
| Release `v1.0.0` of Sigrid, published | 2026-12-01T17:53:54Z (its assets were updated at 17:53:53Z) |
| Muro's lockfile, committed | before 2026-12-01T13:45Z (`542194b`, "Initial commit (v1.0.0)") |
| `integrity` in the lockfile | `sha512-EEpTV4QVkcWUculAH1cpdVChTiMS6nCOEIRdGULRpTYLLJFKY88fA9jL7Zjb4RP7BMqHJOAVj/cV2TL/WUOT1A==` |
| sha512 of the tarball served now | `sha512-SzYHZcf3/CoVb3/WaShZvBfreFJEOF/xbvnX9PeYQVyTkb2YF7VTL5cyPTBJcWUDhu2w+OT7rzU9inlCT9OGAA==` |
| SHA-256 of the tarball served now | `1c6126583851aa3c8b02c2da13a719dcf1aab793d39f7ec2bca91016f2052655` |
| SHA-256 of `manifest.json` (GitHub's digest of the asset) | `024abc47d8096c3fab7e0de49401bc87c5cfd1d9ad013ff34fc90ab58440821e` |

Sigrid's release workflow replaces the release and the tag of a version when the version has not changed, so the same
number held two different tarballs. Muro's lockfile recorded the first.

The Verify run on `develop` (`46836016688`) stayed green because `actions/setup-node` with `cache: npm` already held the
first tarball: `npm ci` took it from the cache, which is keyed on the lockfile, and never read the published one. The
Release run is on `main`, which cannot read `develop`'s caches, so it fetched the tarball and the integrity failed.
A green Verify is therefore no proof that the lockfile matches what is published.

Imago is not affected: the sha512 of `acaprino-imago-1.0.0.tgz` (published 2026-12-01T13:19:09Z; GitHub's SHA-256
`3db1e679dff4e5eeab6b7f74d3c14f5ab4c0dcfe525edceef5ea606580d5f01e`) is the `integrity` of the lockfile.

## What was done

The temporary workflow `.github/workflows/lockfile.yml` (commit `c0f6f50`), run `46847368685` on a runner:

1. downloaded the published tarball and computed its sha256 and sha512 (the values above);
2. removed the lockfile's entry of `node_modules/@acaprino/sigrid` and ran
   `npm install --package-lock-only --ignore-scripts`, so npm resolved it again from `package.json`;
3. checked that the new `integrity` equals the sha512 of the downloaded tarball (it does), and that `package.json` is
   unchanged (it is);
4. uploaded `package-lock.json` as the artifact `package-lock`, taken with `gh run download`.

Nothing was installed or built on the owner's machine. The result differs from the old lockfile in one line, the
`integrity` of Sigrid; Sigrid's `dependencies`, `peerDependencies` and `bin` entries, and every other package, are
unchanged. The workflow is deleted in the commit that carries the lockfile and this record.

## Not done, and what stays open

- The first tarball is gone, so the two could not be compared; what differs in their bytes was not inspected. That the
  recorded dependencies and peers are the same is the only evidence that the package did not change in substance.
- The run of `npm ci` on the new lockfile is the Verify run that follows the commit (a new lockfile hash is a cold cache,
  so it reads the published tarball); the release that follows is the second proof.
- Sigrid replacing a version under the same number will break Muro's lockfile again at its next re-release. A new
  version number for each Sigrid release, or a lockfile realigned at each one, is the owner's decision.
