# Moved projects and Antigravity Sync

The running desktop app retained the old path of a moved `.mp`. Reopening that project from its
new path was refused. Removing the old Sync entry left its Antigravity copy installed with no
registry owner. The next sync blocked both the replacement and removal of that copy.

The project regression moves an archive after installing it, runs a source check, then reopens it
at the new path. It checks the missing-file state, the project identity, both kinds of Sync source
reference and the existing installation receipt. The Antigravity regressions cover a reviewed
replacement, continuing with other changes, competing claims and confirmation counts.

## Verification

- The new Sync test failed before the UI change because Apply could skip review of a replacement.
  It passes with the model and ownership tests. The three targeted Node suites passed 91 tests.
- Sigrid 0.0.12 reported zero findings in 53 files. Imago 0.0.1 reported zero findings in 69 files.
  Both checkers ran from their pinned sources because the npm packages were absent locally.
- Rustfmt parsed the seven changed Rust files. The Rust tests, TypeScript type check and desktop
  screenshots await GitHub Actions. The installed desktop build and the active harness profiles
  were used for read-only diagnosis.
