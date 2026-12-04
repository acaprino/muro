# Checks that may not apply: the question in the prompts, what a reading declared and what a review then found

Date: 2026-12-04. Engine before: the branch at `079c3dc`. Engine after: the branch of this record. Decision record:
ADR-0018, amendment of 2026-12-04. The packages are the six projects of
`docs/verification/2026-12-04-coordinator-live-jobs.md`, named by size as there (A 78 capabilities, B 28, C 19, D 18,
E 13, F 3).

## What had been observed

In the whole jobs of that record a host recorded `not-applicable` on two checks of package A and had the call
refused: `declares no condition, so it applies to every … step`. Both checks state their premise in their own
sentence (a file "already held" the answer; "every entry" of one kind "that was shown or used") and declare nothing
in `check_conditions`. The capability of the first declares a condition for another of its checks, on the same
premise turned round.

## The reading

Every check of the six packages was read with its capability: frontmatter, `## Checks`, and the steps of the body
the check rests on. No script judged a check; one listed the checks with no declared condition and their sentences.

| Package | Checks | With a condition, before | Read | Declared from the reading |
| --- | --- | --- | --- | --- |
| A | 352 | 111 | 241 | 6 |
| B | 163 | 31 | 132 | 1 |
| C | 65 | 18 | 47 | 0 |
| D | 42 | 4 | 38 | 0 |
| E | 65 | 18 | 47 | 3 |
| F | 13 | 1 | 12 | 0 |
| All | 700 | 183 | 517 | 10 |

The ten: a saved profile handed back, a saved list handed back, partial entries of a library, paid placements, a
statement that markup is missing, a secret saved in a file (A); a pinned section, whose twin for another stack
already declared the case (B); a reviewer that failed, a file that already existed, a conversion that lost something
(E). Seven belong to a capability with one intent. Each condition is the check's own premise in the words of its
capability's body; no sentence of `## Checks`, no step and no tool changed.

Left without a condition, by judgment:

- checks that a multi-intent capability already scopes to the intent they belong to, including two whose sentence
  ends "not applicable to a … request": the step of the other intent is never asked them;
- checks that say what holds when the thing is absent ("or the report says…", "otherwise … not-tested"), and
  checks that a thing did not happen ("no file was overwritten");
- checks on what every task of the capability produces, also where the set they list can be empty (a final message
  that lists every ruling);
- one check on frames of motion in package B, whose sibling declares "the interface has an animation": every run of
  its capture also writes a console file the check asks to be empty, so its subject exists without motion, and a test
  of that package records its two conditions.

## Each of the ten, recorded `not-applicable`

For each check the capability was planned in a map on the package's release, before and after, and its step's
checks were recorded with that one `not-applicable` (`record_check`; the decision is a fixture, no model). A
capability that alone runs directly was planned with a second, unrelated step, since only a mapped step records
checks.

| Package | Before | After |
| --- | --- | --- |
| A, six checks | 6 refused | 6 accepted |
| B, one check | refused | accepted |
| E, three checks | 3 refused | 3 accepted |
| E, the five from the review below | 5 refused | 5 accepted |

Each package was rebuilt from its own project file with no AI and no network and put through the gate of the Muro
its store pins (verify, identity, validate, build), then its repository's tests. A: gate passes, 54 tests pass. E:
gate passes, 158 pass after the tests that record the conditions of two capabilities took the new ones. B: verify,
identity and validate pass; the build step stops at a source whose upstream head moved past its pin, and the tests
end 199 passed, 1 failed, 2 errors, on the rebuilt file as on the file before it.

## Does the prompt find them? One blind review per prompt

Package E as it was before its three conditions was prepared for review twice (`muro review`), with the review prompt
before and with the prompt after; the two prepared prompts differ in the new item alone (313,863 and 314,638
characters). Each was given to a model in a fresh context, told to do the review the file describes and nothing of
this reading. One run per prompt.

| Review prompt | Findings | On a check that may not apply | Of the three declared from the reading |
| --- | --- | --- | --- |
| Before | 62 under 12 items | 0 | 0 |
| After | 60 under 13 items | 7 under the new item | 3 |

The review with the prompt before proposed one condition, for a check it wanted added to another intent's scope; it
named none of the three. The review with the prompt after found the three and four places more, none of which the
reading had declared. Three of them: two search checks of a capability whose intent also changes its source switches, a check on a command's
output where one operation runs no command, and two checks on tasks that rest on the premise another check of the
same capability already declares (a run stopped before any task). Each was checked against the body and declared:
five checks, refused before and accepted after like the others. The fourth asked to split a check in two, as it also
asked for one of the five; a split changes the text of a check and was not taken.

So the reading above is not complete for the other five packages: it looked for a premise in the sentence. The two
prompts and the review item now say to read each check against every operation the intent's description names
(added after this review). Fifteen conditions are declared in all: A 6, B 1, E 8.

The other items differ between the two runs as two readings do (Coverage 4 and 1, Substance 7 and 4): one run each
shows the new item at work, not a rate.

## Tests

`tests/test_check_scope.py` holds the refusal to its new text. Whole suite on the branch: 1,983 passed, 21 skipped
(Linux, Python 3.13, this cloud session), run before the last sentences on an intent's operations were added to the
prompts; the modules that read the prompts were run again after them. `python muro_build.py --manifest
tests/fixtures/package/sources.json --validate`: OK. No test reads the three prompts for the new sentences: they
were reviewed by reading.

## Not executed

- No intake and no harmonization was run with the new prompts: what they obtain from a model is shown only by the
  one review per prompt, on one package.
- Packages A, B, C, D and F were not reviewed with the new item. A review of each is what finds the checks whose
  premise lies in the intent; the prepared prompt of the largest is several times the one read here.
- No live host session was run after this change. The acceptance of `not-applicable` is shown on the runtime with a
  written decision; that a host records it in the right case, and not to skip a check it owes, was not observed.
- Packages C, D and F were read and not rebuilt: the reading declared nothing in them.
- The six stores still run the engine their workflows pin; the refusal's new text reaches them when they are rebuilt
  with this one.
