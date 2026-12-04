# Whole jobs in live host sessions: what the coordinator answered, before and after

Date: 2026-12-04. Host: Claude Code 2.1.336, headless (`claude -p`, `--plugin-dir <adapter>`, stream JSON), one
session at a time per project folder, model named with `--model`. Engine before: `develop` at `a8f81fd`. Engine
after: the branch of this record. Decision record: ADR-0043, amendment of 2026-12-04.

The packages are six projects built with Muro, each rebuilt twice from its own `.mp` file with no AI and no network
(`muro project commit --packaged-inputs`), once with each engine. They are named here by size only.

| Package | Capabilities | Entries |
| --- | --- | --- |
| A | 78 | 11 |
| B | 28 | 8 |
| C | 19 | 7 |
| D | 18 | 6 |
| E | 13 | 6 |
| F | 3 | 3 |

## What had been observed (2026-12-03, engines of the packages' own releases)

Single requests and whole jobs with a simulated user, on two models. Across 114 coordinator calls recorded in the
whole jobs:

- a catalog answer of 73,747 characters for three areas of package A was refused by the host as over its limit and
  saved to a file, which the model then read in part; three models produced three different plans for one request;
- `Output values must be nonempty strings` four times (an output sent as an object), `Invalid payload for step`
  twice (the step data sent as JSON text), `KeyError: 'project'` twice, launcher usage errors twice;
- `must judge exactly its declared conditional prerequisites` from both models on one request, for a capability
  selected alone whose prerequisite did not apply;
- `--amend needs an active map` twice, for a refinement sent after the last step;
- the smaller model loaded a skill and then did a short task by hand ("the file has 11 lines").

Claude Code appends to a refused call "This tool's input schema was not in your prompt when you called it": it
loads a plugin tool's schema on first use, so the first calls are written from the skill's text.

## Size of a catalog answer

Characters of the `coordinate` answer to `plan` (task of one character), before and after.

| Package | Index, before | Index, after | One area, before (min to max) | One area, after | Every area, before | Every area, after |
| --- | --- | --- | --- | --- | --- | --- |
| A | 9,385 | 9,902 | 15,207 to 34,711 | 12,963 to 25,211 | 188,439 | 109,483 |
| B | 7,752 | 8,269 | 10,638 to 15,997 | 10,268 to 14,605 | 58,194 | 46,539 |
| C | 4,695 | 5,212 | 5,483 to 9,917 | 5,802 to 9,519 | 24,283 | 20,524 |
| D | 4,037 | 4,554 | 6,675 to 10,590 | 6,500 to 8,924 | 24,911 | 19,054 |
| E | 4,230 | 4,747 | 4,871 to 10,614 | 5,023 to 8,878 | 21,976 | 16,512 |
| F | 2,342 | 2,859 | 2,882 to 4,789 | 3,059 to 4,543 | 4,789 | 4,543 |

Package A, the three areas of the refused answer: 73,330 before, 40,306 after. Four areas (setup, research, strategy,
videos): 80,166 before, 47,429 after. An index answer grows by 517 characters, the arguments of the next call.
Every area of package A at once is still over what the host keeps inline; no request observed needed that.

## Single requests on the smaller model (`--model sonnet`)

Eight requests in which sessions of 2026-12-03 had skipped the coordinator or had a call refused, each run twice
with each engine, stopped at the accepted plan. A row counts a session that invoked a skill of the package and
ended without submitting a decision.

| Engine | Sessions | No decision submitted | Refused plan calls |
| --- | --- | --- | --- |
| Before | 16 | 9 | 3 |
| After | 16 | 0 | 0 |

One of the nine is not a skipped coordinator: the request names a file that is not in the project, and the
session asked for it before planning. With the engine after, both runs of that request planned first.

## Whole jobs with a simulated user (`--model sonnet`)

The first message is the task; a second model, holding only a persona, answers what the session asks until the
work is delivered. Five jobs, one run per engine.

| Job | Engine | Calls by tool / by launcher | Refused calls | Ended |
| --- | --- | --- | --- | --- |
| Audit of a small repository (C) | Before | 0 / 3 | 0 | map completed |
| | After | 6 / 0 | 0 | map completed |
| Fix of one function (E) | Before | 5 / 0 | 2: missing outputs, an output sent as an object | direct result recorded at the third try |
| | After | 3 / 0 | 0 | direct result recorded |
| Page that explains a login flow (F) | Before | 7 / 0 | 2: `KeyError: 'project'`, an output sent as an object | map completed |
| | After | 6 / 0 | 0 | map completed |
| Validation of a feature, then a refinement (D) | Before | 0 / 5 | 0 | map completed |
| | After | 13 / 0 | 2, both in the refinement turn | both maps completed |

A fifth job, on package A with its media vendors replaced by local stand-ins that return labelled placeholder
files: a new video ad from the competitors' ads to the rendered file. The session named the same three areas with
both engines.

| Engine | Catalog answer | Refused calls | Plan | Ended |
| --- | --- | --- | --- | --- |
| Before | 73,652 characters, refused by the host and saved to a file | 2: unknown arguments, the catalog over the limit | 5 steps: brand, product, competitors' ads, campaign plan, ad video | map left open at its checks |
| After | kept inline | 0 before the plan; `complete` refused once for a check recorded as failing | 7 steps: the same, with the script and the storyboard before the ad video | map open, with the failing check reported to the user |

With the engine after, the session reported to the user that the clips were placeholders and that the check of
the finished ad had failed, which is what the stand-ins returned. Cost reported by the host: 2.47 dollars before,
3.24 after, for two more steps.

With the engine before, two of the four jobs above used the launcher from a shell instead of the tool. With the engine
after, all four used the tool. The two refusals after are state errors with a stated remedy that the session then
applied: the amendment of a completed map, then a preserved step that the new plan did not select. The second
message now names the new plan (added after this run).

## Tests

`tests/test_host_session_fixes.py` covers each correction on the neutral fixture, through the stdio tool where the
transport matters. Whole suite on the branch: 1,983 passed, 21 skipped (Linux, Python 3.13, this cloud session).
`python muro_build.py --manifest tests/fixtures/package/sources.json --validate` and the same with
`--check-sources --offline-pins`: OK.

## Not executed

- No other host. Codex, Antigravity, OpenCode, Pi, Hermes and VS Code Copilot were not installed in this session:
  for them only the generated files and the stdio tool were exercised by the tests.
- One run per whole job and two per single request: the counts show direction, not rates.
- No real media vendor was called: the video job proves the route and the handoffs, not a rendered ad.
- The larger model was not rerun after the change; before it, it had not skipped the coordinator.
- No blind routing eval was rerun: it reads the whole catalog, which did not change. The area view was exercised
  only by the live sessions above.
- Token counts were not compared; the table of sizes is in characters.
