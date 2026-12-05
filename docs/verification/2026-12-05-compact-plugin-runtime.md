# Compact plugin runtime and skill entry

The factory staged MCoder 0.2.0 in a scratch directory using the pinned
inputs in its project file. From an unrelated working directory, the Codex
launcher returned the focused catalog and accepted an explicit `python-review`
selection as a direct step.

| MCoder release measurement | Published project | Staged rebuild |
| --- | ---: | ---: |
| Codex umbrella skill lines | 243 | 64 |
| Loose Muro Python files | 378 | 9 |
| Runtime archives | 0 | 8 |
| Bytes in the runtime and launchers | 6,340,977 | 687,096 |

Each archive contains 18 Python modules. The release-root launcher uses the
Claude Code adapter's archive. An exported skill starts from its local
archive. Each discovery entry uses the runtime of the umbrella skill.

## Executable checks

- The focused Python suite passed 57 tests. It exercised the default archive
  through the root launcher and the standalones, direct output recording,
  compound plan resumption across adapters, policy-only delivery, the tool
  server and Hermes reminder loading. Coverage was 100% for the archive
  writer and 89% for the three measured modules together.
- The neutral fixture passed validation and its offline source-pin check.
  The online MCoder source check reported a newer upstream HEAD for
  `claude-review`. The staged build verified the saved inputs from the project
  file against its existing receipts.
- Claude Code 2.1.337 ran one synthetic readiness check. The request named
  the file and the outcome. The host chose the discovery skill, read the
  packaged rules and the file, and completed the check. It used the CLI
  path under strict MCP configuration. The recorded cost was USD 0.17.
  The Python suite exercised the structured MCP transport separately.
- The general Python run recorded 1,990 passed, seven failed and nine skipped.
  Six repository-document checks were deselected under the repository's
  documentation rule. The subsequent factory and amendment run passed all 31
  tests after updating two assertions for the shorter generated skill and using
  pytest's default temporary-directory retention. The four amendment failures
  also reproduced on baseline `0602bc6` with the original retention setting,
  which reused paths while their coordinator state was still present. The
  remaining failure expects the older form list in the Review prompt. The
  working tree's concurrent command change adds the `command` form.

## Follow-up after code and concept review

The same MCoder project and pinned inputs were rebuilt offline before and after the
review fixes. The complete unpacked release went from 15,976,434 to 15,039,321
bytes. Eight standalone runtime archives remain. The full guide is in the release
root and each of the seven native skills. Removing it from the Hermes MCP companion
leaves eight guides (6,603,144 bytes). The rebuilt Codex Python entry has 38 lines.

Claude Code ran the same read-only empty-list Python review in fresh consumer
directories. Both sessions used Sonnet, project/local settings, `dontAsk`, strict
MCP configuration, the staged coordinator, and the same tool permissions.

- Before the fix the host selected the Python skill, read the classifier and
  attempted two plan calls. The shell denied its second command. It identified
  the division by zero but saved no review output.
- An initial native entry reached the right procedure but skipped its handoff.
  The revised entry identifies procedures that consume saved inputs and says
  how to record outputs. On the final run the host chose the same skill, read
  its saved inputs via CLI, opened the packaged Python review, identified the
  division by zero and recorded `python_review_report` through MCP.
  No plan was issued and the reviewed file was unchanged. The optional shell
  diagnostics were denied by the test permissions. The baseline and final
  runs cost USD 0.109 and 0.112 respectively. These individual runs measure
  behavior and do not establish a cost or latency improvement.
- On a separate staged fixture, Claude Code selected a readiness skill, read
  its capability and the supplied status file, and correctly returned HOLD
  with both supporting lines. It made no coordinator calls and wrote no state.

The regression tests replace the archive in a running generated Hermes hook,
resolve the absolute classification prompt from independently installed launchers,
exercise scoped saved inputs and refusal of a direct handoff during an active
map, and resume a mapped task from a different host. Package-owned classification
rules and runtime overrides retain their coordinated entry points.

The targeted packaging, activation and compatibility run passed 67 tests. The
final transport, routing and intent-check run passed 99 tests. These selections
overlap. The general CI suite was not run for this follow-up.

The neutral fixture passed validation and its offline source check. The real
project's online check still reported a newer HEAD for the pinned `claude-review`
source; the offline rebuild used the original pinned inputs.
