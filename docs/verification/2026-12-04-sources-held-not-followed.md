# Sources without releases: held at a reviewed commit instead of following a head

Date: 2026-12-04. Decision record: ADR-0009, amendment of 2026-12-04. The packages are the six projects of
`docs/verification/2026-12-04-coordinator-live-jobs.md`, named by size as there (A 78 capabilities, B 28, C 19, D 18,
E 13, F 3). Each store's gate is the Muro its release workflow pins.

## What had been observed

Five packages were released on 2026-12-04; a sixth, B, was held because its build step stopped at two sources whose
upstream head had moved past the pin. Of the five, the release run of C failed at "Its sources are what their pins
say": one source followed the head of a repository that had two new commits, both in another part of it. The files C
selects, and their license, were byte-identical.

| Package | Sources | Pinned to a release | Held (`static`) | Following a head |
| --- | --- | --- | --- | --- |
| A | 4 | 2 | 1 | 1 |
| B | 11 | 3 | 0 | 8 |
| C | 7 | 3 | 2 | 2 |
| D | 4 | 4 | 0 | 0 |
| E | 7 | 6 | 0 | 1 |
| F | 1 | 1 | 0 | 0 |
| All | 34 | 19 | 3 | 12 |

The twelve come from eleven repositories (two sources of B share one). `git ls-remote --tags` finds no tag in ten of
them. Commits on the default branch from 2026-11-04 to 2026-12-04, counted on a shallow clone: 179, 178 and 39 for
three of the ten, from 0 to 3 for the other seven. The eleventh publishes releases; its newest is of 2026-08-14, 132
commits behind the pinned commit, with 28 of the selected files different, one of them a script the package runs
that the release does not have.

## First, the pins that were behind

Before anything else the three sources behind their upstream were moved by the re-pin procedure, with the diff read:

| Package | Source | Selected files that changed | What depended on them |
| --- | --- | --- | --- |
| B | first | one line of the skill file and three scripts | nothing in the capability's steps; the comparison is recorded in three `## Sources` sections |
| B | second | one row of one table | one sentence of another capability quoted the old row and now quotes the new one |
| C | one | none | nothing; one new upstream file outside the selection was read and excluded |

B was rebuilt from the network at the new pins: gate passes whole, where its build step stopped before; its
repository's tests 202 passed, where they ended 199 passed, 1 failed and 2 errors. A changed script was run from the
rebuilt package at a density of 8 and with its new direction option, and did what the upstream describes. C was rebuilt the same way: gate
passes, 24 tests pass. Both were released.

## Then, the twelve held

In each of the four packages every source with `pin: head` was given `pin: static` at the commit it already had, the
`## Sources` lines that named the mode were reworded, and the tests that record the mode were updated. Each project
was rebuilt from its own packaged inputs with no AI and no network (`muro project commit --packaged-inputs`), which
accepts the change because pin, selection and license are the same.

| Package | Sources held | Packaged source files that differ | Gate | Repository tests | Release run |
| --- | --- | --- | --- | --- | --- |
| A | 1 | 0 | passes | 54 passed | published |
| B | 8 | 0 | passes | 202 passed | published |
| C | 2 | 0 | passes | 24 passed | published |
| E | 1 | 0 | passes | 158 passed | published |

`muro baseline` on B after the change reports its eight as `frozen` and nothing as `behind`.

## The option in `muro init`

`tests/test_agentic.py` holds two new cases on a local upstream with no tag: with `static` the manifest carries
`pin: static` and the commit that is the upstream HEAD, and after one more upstream commit its check still passes
while the check of the same source scaffolded with `head` fails; with no option the refusal names `--static` first,
and two options together are refused. The command was also run by hand on such a repository: refused with no
option, `pin: static` written with `--static`, refused with `--static --head`, and `muro baseline` on the result
answers `frozen`.

Whole Python suite with the change (Linux, Python 3.13, this cloud session): no failure. It was run with a quiet
summary, so its counts are not recorded here; the suite counted 1,983 passed and 21 skipped before this change, which
adds two tests.

## Not executed

- No intake was run by a model with the new instructions: that an agent adding a source without releases now writes
  `pin: static` rests on the sentence in AGENTS.md and on the clause in the desktop's contract, read and not observed.
- The desktop app was not built or run. The one changed clause of its agent's contract is a string of the Rust
  runtime; the tests of that module were run (`cargo test -p muro-desktop-runtime --lib project_jobs`: 9 passed).
- Nothing was changed in `muro baseline`, `muro repin` or the desktop's Move pin for a held source: see the open
  points of the amendment.
- No live host session was run on the four rebuilt packages: no file a session reads at run time changed in A, C and
  E, and in B only the provenance lines of twelve capabilities.
- Packages D and F were not touched: every source of theirs is pinned to a release.
