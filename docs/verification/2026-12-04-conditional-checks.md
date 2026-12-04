# Checks that may not apply: the question in the prompts, and what a reading of six packages declared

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

| Package | Checks | With a condition, before | Read | Declared now |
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

Each package was rebuilt from its own project file with no AI and no network and put through the gate of the Muro
its store pins (verify, identity, validate, build), then its repository's tests. A: gate passes, 54 tests pass. E:
gate passes, 158 pass after the test that records the conditions of one capability took the new one. B: verify,
identity and validate pass; the build step stops at a source whose upstream head moved past its pin, and the tests
end 199 passed, 1 failed, 2 errors, on the rebuilt file as on the file before it.

## Does the prompt find them? One blind review per prompt

Two reviews of package E as it was before the ten conditions, each by a model that was told nothing of this reading,
one prepared with the review prompt before and one with the prompt after, were started and had not ended when this
record was first committed. Their results are added here by the commit that follows.

## Tests

`tests/test_check_scope.py` holds the refusal to its new text. The targeted modules (check scope, relations study, natural use, semantic activation, host session fixes, audit,
AI routing): 130 passed. The whole suite was running when this record was first committed; its result is added by the
commit that follows. `python
muro_build.py --manifest tests/fixtures/package/sources.json --validate`: OK. No test reads the three prompts for
the new sentences: they were reviewed by reading.

## Not executed

- No intake and no harmonization was run with the new prompts: the conditions of the ten checks were declared by the
  reading above, and what the prompts obtain from a model is shown only by the one review per prompt.
- No live host session was run after this change. The acceptance of `not-applicable` is shown on the runtime with a
  written decision; that a host records it in the right case, and not to skip a check it owes, was not observed.
- Packages C, D and F were read and not rebuilt: nothing changed in them.
- The six stores still run the engine their workflows pin; the refusal's new text reaches them when they are rebuilt
  with this one.
