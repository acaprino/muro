# Desktop UI: fixes after the general review (2026-12-04)

The owner asked for a general, critical review of the desktop UI and then for everything it found to be fixed. This
record says what changed, how it was checked and what was left.

## What changed

- **Forms whose confirm button could be out of the window.** Add input, Move pin, Remove input, Harmonize again,
  Release, Export, the record editor and Review changes open as Sigrid's side panel (`Dialog drawer`): the title and the
  buttons stay in place and the body scrolls.
- **First run.** With no harness the Sync page offers one solid step, **Add harness**, and neither Add plugin nor Check
  now. With a harness and an empty list the solid step is **Add plugin** and Check now is an outline.
- **Review.** The button that uninstalls is the destructive one, not the accent one.
- **Cost.** A button that starts an AI run says the most it may spend (`Harmonize · up to $5`,
  `Simulate · up to $0.50`).
- **Empty states.** Projects, Inputs, Records, Runs and Activity with a filter each offer their step.
- **Names.** `Continuous scan` everywhere (Settings section **Sync**, the status row, the rule of the plugins outside
  the list: `Uninstall at once, without asking`); a run that goes is `In progress`, said once on its card; both
  simulators are `Try a request` / `Simulate`; the plugin folds are `Updates, instructions and builds` and
  `Other actions`.
- **Words of the service.** The lines the registry writes in Activity (`crates/muro-registry/src/service.rs`), the
  phases of a run and the name of an adaptation are said in the person's words.
- **Status chip.** The warning colour only when something is wrong; a step still to take is plain; outside Sync the chip
  names Sync first.
- **Less to answer.** Add harness chooses the one harness found; New project starts with the author and the folder of
  the project changed last; a Save that is off says why; the configuration-folder help names only the chosen harness.
- The Version column of the Sync table no longer breaks its words; the request bar above the graph has a label in sight.

## How it was checked

- `npx tsc --noEmit`: no error. `npm test`: 225 tests, 225 pass (6 new: the cost label, the adaptation's name, the phase
  words, the new project's first values, the simulate label, the chip that names Sync).
- `npx --no sigrid-check apps/desktop/src`: 53 files, 0 errors, 0 warnings. `npx --no imago-check`: no findings in 69
  files.
- Rendered in Chromium on the repository's test page (`tests/browser-helper.mjs` with the fake transport): 24 screens at
  1440×900, 1100×620 and 620×800, dark and light, and the 16 changed ones at 320×700 and 720×450 (the 1440×900 window at
  200% zoom). At every size every footer button of every form is inside the window and nothing scrolls sideways.

## Left as it is

- The floating inspector still covers the action bar while it is open: the owner decided that it floats and never moves
  the table or the graph (`docs/ux-flows/UX-FLOWS.md`). Docking it beside the page is Sigrid's `Inspector`.
- The project's headings go H1, H3, H2: Sigrid's `Section` ties its size to its level.
- The project panel switch squeezes `Examples` at the panel's width; at its natural width `Runs` is cut by the panel
  edge, so the equal widths stay.
- At a short window (1100×620) the decision graph keeps about 100 px under the rebuild note: a height rule would be a
  size of Muro's own.
- A run shows no count of steps: the runtime reports none.

## Not executed

- The Rust build, tests and lint (the changed strings of `service.rs`): the Verify run on GitHub reads them.
- The real program in its window, a screen reader, the right-to-left mirror and another language.
