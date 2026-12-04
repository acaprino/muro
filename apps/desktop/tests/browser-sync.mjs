// The Sync page on Sigrid (plan R1, Task 2), on the fake transport (fake-transport.js): the note for each state of the sync, the table, its cells and its column
// heads, Check now, Review and Apply all, the review sheet (what is not ready, removals confirmed or left out, a failed apply, a plan refused because the registry
// moved under it), the status row and the palette, the arrows in the table, and the page at 1100, 500 and 250px. A port of the Imago window's tests/browser-sync.mjs
// and of the removal tests of its browser-harness.mjs (commit 5e33a82). What the plugin dialog, the harness inspector and the plugins outside the list do is tested
// with them (browser-sync-dialogs.mjs, browser-sync-harness.mjs); here only that a row and a column head open them.
//   node apps/desktop/tests/browser-sync.mjs        (MURO_UI_PORT moves the dev server off 1422; MURO_ONLY=<words> runs the tests whose name holds them)
import assert from 'node:assert/strict';
import { mkdir } from 'node:fs/promises';
import { open } from './browser-helper.mjs';

const shots = 'apps/desktop/tests/artifacts';
await mkdir(shots, { recursive: true });
const done = [], failed = [];
/** Every test runs, whatever the others did: a failure is listed at the end, and fails the run. */
async function test(name, scenario, options, body) {
  if (process.env.MURO_ONLY && !name.includes(process.env.MURO_ONLY)) return;
  const app = await open(scenario, options);
  app.page.setDefaultTimeout(10000);
  try { await body(app); done.push(name); }
  catch (error) { failed.push(`${name}: ${String(error.message).split(/\r?\n/).slice(0, 3).join(' | ')}`); }
  finally { await app.close().catch(error => failed.push(`${name}: ${error.message}`)); }
}

// ---------- where things are ----------
const content = page => page.locator('main[data-slot="app-shell-content"]');
const status = page => page.locator('[data-slot="app-shell-status"]');
/** The note on top of the page, its title and its sentence; `data-kind` is the state it says (words.ts `NoteKind`). */
const note = page => page.locator('#sync-state');
const noteTitle = page => page.locator('#sync-state-title');
const noteText = page => page.locator('#sync-state-text');
const kind = page => note(page).getAttribute('data-kind');
const titled = (page, text) => page.waitForFunction(t => document.querySelector('#sync-state-title')?.textContent === t, text);
/** In sync is said by the chip of the status row alone: the page draws no note then. */
const inSync = page => status(page).getByText('In sync', { exact: true });
const synced = async page => { await inSync(page).first().waitFor(); await note(page).waitFor({ state: 'detached' }); };
/** The action bar, in the frame's action region; its one solid button is `data-variant="default"`. */
const bar = page => page.locator('[data-slot="app-shell-actions"]');
const barLabels = page => bar(page).locator('button').evaluateAll(buttons => buttons.map(b => b.textContent.trim()));
const solid = page => bar(page).locator('button[data-variant="default"]');
const checkNow = page => bar(page).getByRole('button', { name: 'Check now', exact: true });
const barButton = (page, name) => bar(page).getByRole('button', { name, exact: true });
/** The table: a row per plugin (its name is a button), a column head per harness (its name is a button). */
const rows = page => page.locator('#rows tr');
const row = (page, name) => rows(page).filter({ has: page.getByRole('button', { name, exact: true }) });
const cells = (page, name) => row(page, name).locator('td');
const head = (page, name) => page.locator('#sync-table th').filter({ has: page.getByRole('button', { name, exact: true }) });
/** The review sheet: Sigrid's dialog holding the sheet's content; its buttons are in the dialog's footer (the dialog's own × is named Close too). */
const sheet = page => page.locator('[data-slot="dialog-content"]').filter({ has: page.locator('[data-review-sheet]') });
const sheetFoot = page => sheet(page).locator('[data-slot="dialog-footer"]');
const sheetTitle = page => sheet(page).locator('[data-slot="dialog-title"]').textContent();
/** A dialog, a drawer or the docked inspector, whichever another file draws. */
const surface = page => page.locator('[data-slot="dialog-content"], [data-slot="sheet-content"], [data-slot="inspector"]:not([hidden])');
const notice = (page, text) => page.locator('[data-toasts]').getByText(text, { exact: true });
const actions = async app => (await app.calls()).map(c => c.action);
const callsOf = async (app, action) => (await app.calls()).filter(c => c.action === action);
const count = async (app, action) => (await callsOf(app, action)).length;
/** The words of the focused element as drawn (`innerText`: a waiting button keeps its other label in the DOM, hidden). */
const focusedText = page => page.evaluate(() => document.activeElement?.innerText?.trim() ?? null);
const focusOn = (page, text) => page.waitForFunction(t => document.activeElement?.innerText?.trim() === t, text);
/** The bar holds these buttons, once the requests that changed it are over. */
const barIs = (page, labels) => page.waitForFunction(l => [...document.querySelectorAll('[data-slot="app-shell-actions"] button')].map(b => b.innerText.trim()).join('|') === l.join('|'), labels);
/** The window has read the registry once: the status row says when it was last checked. */
const ready = page => status(page).getByText(/Last check/).waitFor();
/** Nothing about the sync runs: no busy button in the bar, and the note says neither checking nor applying. */
const settled = page => page.waitForFunction(() => {
  const n = document.querySelector('#sync-state');
  return !document.querySelector('[data-slot="app-shell-actions"] [aria-busy="true"]') && (!n || !['checking', 'applying'].includes(n.getAttribute('data-kind')));
});
/** Check now, and wait for what it found. */
async function check(app) {
  const before = await count(app, 'check');
  await checkNow(app.page).click();
  await app.page.waitForFunction(n => window.calls.filter(c => c.action === 'check').length > n, before);
  await settled(app.page);
}
const sideways = page => page.evaluate(() => {
  const doc = document.documentElement.scrollWidth - window.innerWidth;
  const table = document.querySelector('[data-slot="table-container"]');
  return Math.max(doc, table ? table.scrollWidth - table.clientWidth : 0);
});
/** Plugin names whose button text was clipped by truncation. */
const clippedPlugins = page => page.evaluate(() => [...document.querySelectorAll('[data-row-button]')].filter(b => {
  const span = b.querySelector('[data-slot="text"]') ?? b;
  return span.scrollWidth > span.clientWidth + 1;
}).map(b => b.textContent.trim()));
/** The buttons of `selector` that are drawn past an edge of the window, by their words. */
const outside = (page, selector) => page.evaluate(s => [...document.querySelectorAll(s)].filter(e => {
  const r = e.getBoundingClientRect();
  return r.width > 0 && (r.left < -0.5 || r.right > window.innerWidth + 0.5);
}).map(e => e.textContent.trim()), selector);

// ---------- the note, Check now and the action bar ----------
await test('the note before and after a check: opening the page checks nothing, Check now leads, then Review and Apply all', 'changes', {}, async app => {
  const { page } = app;
  await ready(page);
  await titled(page, 'Not checked yet');
  assert.equal(await kind(page), 'not-checked');
  assert.equal(await noteText(page).textContent(), 'Check now to compare your list with what is installed and to look for new versions. Nothing changes until you apply.');
  assert.match(await status(page).textContent(), /Last check never · Last sync never · Continuous scan off/, 'the times are in the status row, said once');
  assert.doesNotMatch(await note(page).textContent(), /Last check/, 'the note does not repeat them');
  assert.deepEqual(await barLabels(page), ['Check now'], 'only Check now before a check');
  assert.deepEqual(await solid(page).allTextContents(), ['Check now'], 'and it is what to do next');
  assert.deepEqual((await actions(app)).filter(a => a === 'plan' || a === 'check'), [], 'opening the page checks nothing');
  await page.screenshot({ path: shots + '/sync-not-checked.png' });
  await check(app);
  assert.equal(await noteTitle(page).textContent(), '1 change ready to apply');
  assert.equal(await noteText(page).textContent(), '1 update. Nothing changes until you apply.');
  assert.doesNotMatch(await status(page).textContent(), /waiting/, 'on Sync the status row does not repeat the note');
  assert.match(await status(page).textContent(), /Last check\s*today.*Continuous scan off/);
  assert.deepEqual(await barLabels(page), ['Check now', 'Review', 'Apply all 1 change']);
  assert.deepEqual(await solid(page).allTextContents(), ['Apply all 1 change'], 'one solid button');
  const c = cells(page, 'Package');
  assert.match(await c.nth(0).textContent(), /github\.com\/example\/p1/, 'the source under the name');
  assert.equal(await c.nth(1).textContent(), 'v2', 'the latest version; the default policy is not repeated on every row');
  await c.nth(2).getByRole('button', { name: 'Update 1 → 2 · Package on Codex isolated test', exact: true }).waitFor();
  await head(page, 'Codex isolated test').getByText('1 change waiting', { exact: true }).waitFor();
  await page.screenshot({ path: shots + '/sync-dark.png' });
});

await test('a harness column says how many changes wait there; its inspector syncs that harness alone, and its plan is not the note\'s', 'two-harnesses', {}, async app => {
  const { page } = app;
  await ready(page);
  await check(app);
  assert.equal(await noteTitle(page).textContent(), '2 changes ready to apply');
  assert.equal(await page.locator('#sync-table thead').getByText('1 change waiting', { exact: true }).count(), 2, 'each column says it');
  assert.equal(await page.locator('#sync-table thead').getByRole('button', { name: /^Sync / }).count(), 0, 'and offers no sync of its own');
  await head(page, 'Codex isolated test').getByRole('button', { name: 'Codex isolated test', exact: true }).click();
  const own = page.locator('[data-inspector-form]:not([hidden])').getByRole('button', { name: 'Sync 1 change', exact: true });
  await own.click();
  await sheet(page).waitFor();
  assert.equal(await sheetTitle(page), 'Sync Codex isolated test');
  assert.deepEqual((await app.calls()).at(-1), { action: 'plan', payload: { target_id: 't1' } });
  assert.equal(await sheet(page).locator('[data-operation]').count(), 1, 'the sheet lists only this harness');
  await sheet(page).getByText('Only the changes of this harness. Nothing changes until you apply.').waitFor();
  await page.keyboard.press('Escape');
  await sheet(page).waitFor({ state: 'detached' });
  assert.equal(await noteTitle(page).textContent(), '2 changes ready to apply', 'a one-harness plan is not the plan of the note');
  await barButton(page, 'Apply all 2 changes').waitFor();
  await focusOn(page, 'Sync 1 change');
  assert.equal(await page.evaluate(() => !!document.activeElement?.closest('[data-inspector-form]')), true, 'focus goes back to where the sheet was opened');
});

await test('Apply all asks for a fresh plan, applies it at once when it is what the note showed, and plans again', 'changes', {}, async app => {
  const { page } = app;
  await ready(page);
  await check(app);
  const before = (await app.calls()).length;
  await barButton(page, 'Apply all 1 change').click();
  await synced(page);
  const after = (await app.calls()).slice(before);
  assert.deepEqual(after.map(c => c.action), ['plan', 'apply', 'plan'], 'a fresh plan, the apply, then the plan the note reads');
  assert.deepEqual(after[0].payload, {}, 'a whole plan');
  assert.deepEqual(Object.keys(after[1].payload), ['plan_id'], 'no allow_blocked without blockers, no removal to confirm');
  assert.equal(after[1].payload.plan_id, 'plan-2', 'the fresh plan, not the one of the check');
  assert.equal(await sheet(page).count(), 0, 'nothing to review: it was the plan the note showed');
  assert.equal(await cells(page, 'Package').nth(2).textContent(), '2', 'the cell shows the installed version');
  await head(page, 'Codex isolated test').getByText('In sync', { exact: true }).waitFor();
  await notice(page, '1 change applied.').waitFor();
  assert.match(await status(page).textContent(), /Last sync\s*today/);
  await barIs(page, ['Check now']);
  assert.equal(await solid(page).count(), 0, 'in sync, nothing leads');
});

await test('a background sync supersedes a window plan without changing the registry revision', 'changes', {}, async app => {
  const { page } = app;
  await ready(page);
  await app.flags({ observePlans: true });
  await check(app);
  await titled(page, '1 change ready to apply');
  await page.evaluate(async () => { await window.behind.sync(); window.shown(); });
  await synced(page);
  assert.equal(await cells(page, 'Package').nth(2).textContent(), '2');
  assert.deepEqual(await barLabels(page), ['Check now']);
  assert.equal(await count(app, 'plan'), 0, 'the window read the worker plan');
});

// ---------- the states of the note ----------
await test('with blockers Apply all opens the review sheet, which says what is not ready; its Apply sends allow_blocked and the notice counts what was left out', 'changes', {}, async app => {
  const { page } = app;
  await ready(page);
  await app.flags({ blockPlan: true });
  await check(app);
  assert.equal(await noteText(page).textContent(), '1 update · 1 item not ready yet. Nothing changes until you apply.');
  await barButton(page, 'Apply all 1 change').click();
  await sheet(page).waitFor();
  assert.equal(await sheetTitle(page), 'Review changes');
  await sheet(page).getByRole('heading', { name: 'Not ready yet' }).waitFor();
  await sheet(page).getByText('Codex isolated test: Inventory incomplete', { exact: true }).waitFor();
  await sheet(page).getByText('It is left out of this sync.', { exact: true }).waitFor();
  const update = sheet(page).locator('[data-operation="update"]');
  assert.match(await update.textContent(), /Package/);
  assert.match(await update.textContent(), /1 → 2 · New version/, 'the versions and the reason, in plain words');
  assert.equal((await actions(app)).includes('apply'), false, 'nothing is applied before the sheet\'s Apply');
  await focusOn(page, 'Apply 1 change');
  await page.screenshot({ path: shots + '/sync-review.png' });
  await sheetFoot(page).getByRole('button', { name: 'Apply 1 change', exact: true }).click();
  await sheet(page).waitFor({ state: 'detached' });
  const apply = await callsOf(app, 'apply');
  assert.equal(apply.length, 1);
  assert.equal(apply[0].payload.allow_blocked, true);
  await notice(page, '1 change applied. 1 left out.').waitFor();
  await titled(page, 'Some plugins are not ready');
});

await test('an activation warning the check brings: one note with the sync note, titled by what is at stake, a sentence for one and a list for several, and the review sheet says it before the apply', 'changes', {}, async app => {
  const { page } = app;
  const surface = 'Codex isolated test goes from 14 to 16 skills: Package adds 2. Above 15 a host picks the right skill less often. Sync fewer plugins to a harness, or harmonize a package into fewer, wider entries.';
  const overlap = 'Codex isolated test: Package and Notes both replace style-polish, so a host has more than one answer for the same request. Keep one of them on this harness.';
  const warning = page.locator('#plan-warnings');
  await ready(page);
  await check(app);
  assert.equal(await warning.count(), 0, 'a plan that makes nothing worse has no warning: the page does not say that it works');
  await app.flags({ planWarnings: [surface] });
  await check(app);
  await warning.waitFor();
  assert.equal(await warning.getAttribute('data-tone'), 'warning');
  assert.match(await warning.locator('[data-slot="note-title"]').textContent(), /^Warning:\s*A host may pick the wrong skill$/, 'the title says what is at stake, after the tone\'s word, and counts nothing');
  assert.equal(await warning.locator('[data-slot="note-description"]').innerText(), surface, 'one warning is the note\'s sentence, in the service\'s words');
  assert.equal(await warning.locator('li').count(), 0, 'and not a list of one');
  assert.equal(await warning.getAttribute('role'), null, 'not an alert, which would be read again at each return to the page');
  assert.equal(await warning.evaluate(n => n.closest('[aria-live]')?.getAttribute('aria-live')), 'polite', 'the live region of the page tells it as it comes');
  assert.equal(await note(page).evaluate(n => n.closest('[aria-live]')?.contains(document.querySelector('h1'))), true, 'a region that was there before the notes: the page\'s head and they are in it');
  assert.equal(await page.locator('#sync-state [aria-live], #plan-warnings [aria-live]').count(), 0, 'and nothing inside it switches the telling off');
  const gaps = await page.evaluate(() => {
    const box = s => document.querySelector(s).getBoundingClientRect();
    const state = box('#sync-state'), plan = box('#plan-warnings'), card = document.querySelector('#sync-table').closest('[data-slot="card"]').getBoundingClientRect();
    return { between: Math.round(plan.top - state.bottom), after: Math.round(card.top - plan.bottom) };
  });
  assert.ok(gaps.between < gaps.after, `the two notes stand closer to each other than to the table (${gaps.between} < ${gaps.after})`);
  await page.screenshot({ path: shots + '/sync-warning.png' });
  await barButton(page, 'Review').click();
  await sheet(page).waitFor();
  const section = sheet(page).getByRole('region', { name: 'A host may pick the wrong skill' });
  await section.getByText(surface, { exact: true }).waitFor();
  assert.equal(await section.getByText(surface, { exact: true }).getAttribute('data-variant'), 'body', 'in the text of the sheet, not in its small print');
  await sheetFoot(page).getByRole('button', { name: 'Cancel', exact: true }).click();
  await sheet(page).waitFor({ state: 'detached' });
  await app.flags({ planWarnings: [overlap, surface] });
  await check(app);
  await warning.locator('li').nth(1).waitFor();
  assert.deepEqual(await warning.locator('li').allInnerTexts(), [overlap, surface], 'several warnings are a list under the same title');
  assert.equal(await warning.locator('[data-slot="note-description"]').count(), 0);
  await app.flags({ planWarnings: [] });
  await check(app);
  await warning.waitFor({ state: 'detached' });
});

await test('a plan with nothing ready: the note says what is not ready, Review leads to a sheet with no Apply', 'unlisted', {}, async app => {
  const { page } = app;
  await ready(page);
  await app.flags({ blockPlan: true });
  await check(app);
  assert.equal(await kind(page), 'blocked');
  assert.equal(await noteTitle(page).textContent(), 'Some plugins are not ready');
  assert.equal(await noteText(page).textContent(), 'Codex isolated test: Inventory incomplete. Muro leaves them out until they are fixed.');
  assert.deepEqual(await barLabels(page), ['Check now', 'Review']);
  assert.deepEqual(await solid(page).allTextContents(), ['Check now']);
  await barButton(page, 'Review').click();
  await sheet(page).getByRole('heading', { name: 'Not ready yet' }).waitFor();
  assert.equal(await sheetFoot(page).getByRole('button', { name: /^Apply/ }).count(), 0, 'nothing ready: no Apply');
  await sheet(page).getByText('No change is ready to apply.', { exact: true }).waitFor();
  await sheetFoot(page).getByRole('button', { name: 'Close', exact: true }).click();
  await sheet(page).waitFor({ state: 'detached' });
  assert.equal((await actions(app)).includes('apply'), false);
});

await test('a plugin with no version for a harness: its cell and its column say it is not available there, and the note never says in sync', 'projects', {}, async app => {
  const { page } = app;
  await ready(page);
  const c = cells(page, 'commit-helper');
  assert.equal(await c.nth(2).textContent(), '2.1.0', 'installed where it has a build');
  assert.equal(await c.nth(3).textContent(), 'Not available');
  await head(page, 'Codex').getByText('1 plugin not available', { exact: true }).waitFor();
  // Nothing of this list was checked yet: the column does not claim to be in sync before a check.
  await head(page, 'Claude Code').getByText('Not checked', { exact: true }).waitFor();
  await check(app);
  await head(page, 'Claude Code').getByText('In sync', { exact: true }).waitFor();
  assert.equal(await kind(page), 'blocked');
  assert.match(await noteText(page).textContent(), /^Codex \/ commit-helper: no build for this harness/);
  assert.equal(await inSync(page).count(), 0);
});

await test('a harness that cannot be read is never in sync: the note names it, the column says so and its cells are unknown', 'changes', {}, async app => {
  const { page } = app;
  await ready(page);
  await app.flags({ unreadable: true });
  await check(app);
  assert.equal(await kind(page), 'unreadable');
  assert.equal(await noteTitle(page).textContent(), 'Codex isolated test cannot be read');
  assert.equal(await inSync(page).count(), 0);
  assert.deepEqual(await solid(page).allTextContents(), ['Check now'], 'checking again is what to do');
  await head(page, 'Codex isolated test').getByText('Cannot be read', { exact: true }).waitFor();
  assert.equal(await cells(page, 'Package').nth(2).textContent(), 'Unknown');
  await page.screenshot({ path: shots + '/sync-unreadable.png' });
});

// Owner, 2026-11-25, "Muro deve funzionare": one marketplace of Codex whose folder was gone made the whole harness read as "cannot be read". And, the same day, "mi sarei
// aspettato lo rimuovesse, non essendo in lista": the list is the truth, so the plan takes the broken marketplace out of the harness, whatever the harness does with the rest.
await test('a harness that holds a marketplace it cannot load is read all the same; the plan takes the marketplace out, and after the apply everything is in sync', 'changes', {}, async app => {
  const { page } = app;
  await ready(page);
  await app.flags({ brokenMarketplace: true });
  await check(app);
  assert.equal(await kind(page), 'changes', 'the harness was read: its changes are ready');
  assert.equal(await noteText(page).textContent(), '1 update, 1 broken marketplace. Nothing changes until you apply.');
  assert.equal(await content(page).getByText('cannot be read').count(), 0);
  assert.equal(await head(page, 'Codex isolated test').getByText('Cannot be read', { exact: true }).count(), 0);
  const warning = page.locator('#harness-warnings');
  await warning.waitFor();
  const said = await warning.textContent();
  for (const words of ['Codex isolated test holds an entry that cannot be loaded', 'Codex isolated test: The marketplace old-notes points to a folder that is gone: D:/Projects/gone/old-notes', 'The next sync repairs it']) {
    assert.ok(said.includes(words), `${words}: ${said}`);
  }
  await page.screenshot({ path: shots + '/sync-broken-marketplace.png' });
  // Apply all never takes it out unseen: the sheet says what goes.
  await barButton(page, 'Apply all 2 changes').click();
  await sheet(page).waitFor();
  const removal = await sheet(page).locator('[data-operation="remove-marketplace"]').textContent();
  for (const words of ['Remove', 'The broken marketplace old-notes', 'The marketplace old-notes points to a folder that is gone: D:/Projects/gone/old-notes', 'With it: notes@old-notes']) {
    assert.ok(removal.includes(words), `${words}: ${removal}`);
  }
  assert.equal((await actions(app)).includes('apply'), false, 'nothing is applied before the sheet\'s Apply');
  await page.screenshot({ path: shots + '/sync-broken-marketplace-review.png' });
  // It takes notes@old-notes away: a removal, confirmed here as any other (never by the background sync).
  await sheetFoot(page).getByRole('button', { name: 'Apply and uninstall 1 plugin', exact: true }).click();
  await sheet(page).waitFor({ state: 'detached' });
  await notice(page, '2 changes applied.').waitFor();
  await synced(page);
  assert.equal(await warning.count(), 0, 'repaired: the warning is gone');
  await head(page, 'Codex isolated test').getByText('In sync', { exact: true }).waitFor();
});

await test('a source the check could not resolve is listed with the service\'s words, and the plan stays', 'changes', {}, async app => {
  const { page } = app;
  await ready(page);
  await app.flags({ checkErrors: true });
  await check(app);
  await note(page).getByText(/Package: Source unreachable: could not resolve the release/).waitFor();
  assert.equal(await content(page).getByText('1 source could not be checked', { exact: true }).count(), 0, 'counted once, in the sentence of the note');
  assert.equal(await noteTitle(page).textContent(), '1 change ready to apply', 'the plan stays');
  assert.match(await noteText(page).textContent(), /1 source could not be checked/);
});

await test('with nothing to apply, a source that could not be resolved replaces "in sync"; the next check that resolves it takes the list away', 'unlisted', {}, async app => {
  const { page } = app;
  await ready(page);
  await app.flags({ checkErrors: true });
  await check(app);
  assert.equal(await kind(page), 'sources');
  assert.equal(await noteTitle(page).textContent(), '1 source could not be checked');
  assert.equal(await noteText(page).textContent(), 'Muro could not resolve it, so it cannot say it is up to date. Check again when it answers.');
  assert.equal(await inSync(page).count(), 0);
  assert.deepEqual(await solid(page).allTextContents(), ['Check now']);
  assert.match(await note(page).textContent(), /Package: Source unreachable/, 'the note lists the source');
  await app.flags({ checkErrors: false });
  await check(app);
  await synced(page);
  assert.equal(await content(page).getByText('Source unreachable').count(), 0, 'the list is of the last check');
});

await test('a check this window did not make: the note says what the service recorded, a column that cannot show where says to check, and Apply all with a removal opens the sheet', 'recorded-unseen', {}, async app => {
  const { page } = app;
  await ready(page);
  await titled(page, '1 change ready to apply');
  await head(page, 'Codex isolated test').getByText('Check to see the changes', { exact: true }).waitFor();
  assert.deepEqual(await barLabels(page), ['Check now', 'Review', 'Apply all 1 change']);
  assert.equal(await count(app, 'plan'), 0, 'the record is read, no plan is made');
  await barButton(page, 'Apply all 1 change').click();
  await sheet(page).waitFor();
  await sheetFoot(page).getByRole('button', { name: 'Apply and uninstall 1 plugin', exact: true }).waitFor();
  assert.equal(await sheetFoot(page).getByRole('button', { name: 'Apply without uninstalling' }).count(), 0, 'a plan of removals only has nothing to apply without them');
  await sheet(page).getByText('1 plugin will be uninstalled.', { exact: true }).waitFor();
  await focusOn(page, 'Cancel');
  assert.equal((await actions(app)).includes('apply'), false, 'looking is not applying');
  await page.keyboard.press('Escape');
  await sheet(page).waitFor({ state: 'detached' });
  assert.equal((await actions(app)).includes('apply'), false);
});

// ---------- removals (ADR-0029) ----------
// The plan of the scenario `removals`: 1 install, 1 uninstall and 1 record whose files are gone.
await test('Apply all on a plan with removals opens the sheet and applies nothing; Apply without uninstalling applies the install and leaves the removals', 'removals', {}, async app => {
  const { page } = app;
  await ready(page);
  await check(app);
  assert.equal(await noteText(page).textContent(), '1 install, 2 removals. Nothing changes until you apply.');
  await barButton(page, 'Apply all 3 changes').click();
  await sheet(page).waitFor();
  await sheetFoot(page).getByRole('button', { name: 'Apply, uninstall 1 and clear 1 without files', exact: true }).waitFor();
  assert.equal((await actions(app)).includes('apply'), false, 'Apply all asked for a fresh plan and applied nothing');
  await sheet(page).locator('[data-operation="install"]').getByText('Install', { exact: true }).waitFor();
  assert.equal(await sheet(page).locator('[data-operation="remove"]').count(), 2);
  assert.match(await sheet(page).locator('[data-operation="remove"]').filter({ hasText: 'ghost' }).textContent(), /files missing/);
  await sheet(page).getByText('1 plugin will be uninstalled and 1 record without files cleared.', { exact: true }).waitFor();
  await focusOn(page, 'Cancel');
  await page.screenshot({ path: shots + '/sync-removals-review.png' });
  await sheetFoot(page).getByRole('button', { name: 'Apply without uninstalling', exact: true }).click();
  await sheet(page).waitFor({ state: 'detached' });
  const sent = (await callsOf(app, 'apply')).at(-1).payload;
  assert.deepEqual(Object.keys(sent).sort(), ['plan_id', 'skip_removals']);
  assert.equal(sent.skip_removals, true);
  await notice(page, '1 change applied. 2 removals left out.').waitFor();
  await titled(page, '2 changes ready to apply');
});

await test('the main button of a review with removals confirms their number and removes them', 'removals', {}, async app => {
  const { page } = app;
  await ready(page);
  await check(app);
  await barButton(page, 'Apply all 3 changes').click();
  await sheetFoot(page).getByRole('button', { name: 'Apply, uninstall 1 and clear 1 without files', exact: true }).click();
  await sheet(page).waitFor({ state: 'detached' });
  const sent = (await callsOf(app, 'apply')).at(-1).payload;
  assert.deepEqual(Object.keys(sent).sort(), ['confirm_removals', 'plan_id']);
  assert.equal(sent.confirm_removals, 2, 'the number of removals of the plan');
  await notice(page, '3 changes applied.').waitFor();
  await synced(page);
});

// ---------- an apply that runs, fails or is refused ----------
await test('a check and an apply say that they run; a sheet that applies cannot be dismissed', 'changes', {}, async app => {
  const { page } = app;
  await ready(page);
  await app.flags({ checkDelay: 600 });
  await checkNow(page).click();
  await titled(page, 'Checking sources and harnesses…');
  await page.locator('#sync-state-text').filter({ hasText: /^Checking source 1 of \d+ · .+/ }).waitFor();
  assert.equal(await checkNow(page).getAttribute('aria-busy'), 'true');
  assert.doesNotMatch(await status(page).textContent(), /Checking/, 'the note says it, the status row does not repeat it');
  assert.equal(await focusedText(page), 'Check now', 'the button keeps the focus while it waits');
  await settled(page);
  assert.equal(await noteTitle(page).textContent(), '1 change ready to apply');
  assert.equal(await focusedText(page), 'Check now');
  await app.flags({ checkDelay: 0, blockPlan: true, applyDelay: 800 });
  await barButton(page, 'Apply all 1 change').click();
  await sheetFoot(page).getByRole('button', { name: 'Apply 1 change', exact: true }).click();
  const busy = sheetFoot(page).getByRole('button', { name: 'Applying 1 change…', exact: true });
  await busy.waitFor();
  assert.equal(await busy.getAttribute('aria-busy'), 'true');
  await titled(page, 'Applying 1 change…');
  await sheetFoot(page).getByRole('button', { name: 'Continue in background' }).click();
  await sheet(page).waitFor({ state: 'detached' });
  await notice(page, '1 change applied. 1 left out.').waitFor();
});

await test('a failed apply keeps the sheet open with the error in it, reads the registry and the plan again, and can try again', 'changes', {}, async app => {
  const { page } = app;
  await ready(page);
  await app.flags({ blockPlan: true, rejectApply: true });
  await check(app);
  await barButton(page, 'Apply all 1 change').click();
  const apply = sheetFoot(page).getByRole('button', { name: 'Apply 1 change', exact: true });
  await apply.click();
  await sheet(page).getByRole('alert').filter({ hasText: 'The harness refused the change' }).waitFor();
  assert.deepEqual((await actions(app)).slice(-3), ['apply', 'snapshot', 'plan'], 'the registry and the plan are read again after a refusal');
  assert.equal(await apply.getAttribute('aria-busy'), null, 'the sheet can try again');
  assert.equal(await page.evaluate(() => !!document.activeElement?.closest('[data-slot="dialog-content"]')), true, 'focus stays in the sheet');
  assert.equal(await page.locator('[data-toasts]').getByText(/did not complete/).count(), 0, 'the error is the sheet\'s: no notice over its buttons');
  await app.flags({ rejectApply: false });
  await apply.click();
  await sheet(page).waitFor({ state: 'detached' });
  const sent = await callsOf(app, 'apply');
  assert.equal(sent.length, 2);
  assert.equal(sent[1].payload.plan_id, 'plan-3', 'the second try sends the plan made after the refusal');
  await notice(page, '1 change applied. 1 left out.').waitFor();
});

await test('a plan made before the registry moved under the window is refused, made again and shown, and the next Apply sends the new one', 'changes', {}, async app => {
  const { page } = app;
  await ready(page);
  await check(app);
  await barButton(page, 'Review').click();
  await sheet(page).waitFor();
  const first = (await callsOf(app, 'plan')).length;
  // The background worker or the tray saves the registry: the window is not told.
  await page.evaluate(() => window.behind.bump());
  const apply = sheetFoot(page).getByRole('button', { name: 'Apply 1 change', exact: true });
  const before = (await app.calls()).length;
  await apply.click();
  await sheet(page).getByRole('alert').filter({ hasText: 'Registry revision changed' }).waitFor();
  const refused = (await app.calls()).slice(before);
  assert.deepEqual(refused.map(c => c.action), ['apply', 'snapshot', 'plan'], 'nothing applied in part: the registry and the plan are read again');
  assert.equal(refused[0].payload.plan_id, `plan-${first + 1}`, 'the refused plan is the one the sheet showed');
  const again = (await app.calls()).length;
  await apply.click();
  await sheet(page).waitFor({ state: 'detached' });
  await synced(page);
  const after = (await app.calls()).slice(again);
  assert.deepEqual(after.map(c => c.action), ['apply', 'plan']);
  assert.equal(after[0].payload.plan_id, `plan-${first + 2}`, 'the plan made after the refusal');
  await notice(page, '1 change applied.').waitFor();
});

await test('a refused harness review refreshes the same harness and applies only that harness', 'two-harnesses', {}, async app => {
  const { page } = app;
  await ready(page);
  await check(app);
  await head(page, 'Codex isolated test').getByRole('button', { name: 'Codex isolated test', exact: true }).click();
  await page.locator('[data-inspector-form]:not([hidden])').getByRole('button', { name: 'Sync 1 change', exact: true }).click();
  const apply = sheetFoot(page).getByRole('button', { name: 'Apply 1 change', exact: true });
  await page.evaluate(() => window.behind.bump());
  await apply.click();
  await sheet(page).getByRole('alert').filter({ hasText: 'Registry revision changed' }).waitFor();
  assert.equal(await sheetTitle(page), 'Sync Codex isolated test');
  assert.deepEqual((await callsOf(app, 'plan')).at(-1).payload, { target_id: 't1' });
  await apply.click();
  await sheet(page).waitFor({ state: 'detached' });
  await titled(page, '1 change ready to apply');
  const applied = await callsOf(app, 'apply');
  assert.notEqual(applied[0].payload.plan_id, applied[1].payload.plan_id);
});

// ---------- the table ----------
await test('the table: a row per plugin with its source, version and policy, a cell per harness, a column head per harness; the arrows move between the rows', 'demo', {}, async app => {
  const { page } = app;
  await ready(page);
  await check(app);
  assert.equal(await rows(page).count(), 5);
  const m = cells(page, 'Sample');
  assert.match(await m.nth(0).textContent(), /github\.com\/owner\/sample/);
  assert.equal(await m.nth(0).locator('[title="Sample"]').count(), 1, 'the whole name in its title');
  assert.equal(await m.nth(1).textContent(), 'v0.4.0', 'the default policy is not repeated');
  await m.nth(2).getByRole('button', { name: 'Update 0.3.0 → 0.4.0 · Sample on Claude Code', exact: true }).waitFor();
  assert.equal(await m.nth(3).textContent(), '0.4.0');
  const t = cells(page, 'test-runner');
  assert.match(await t.nth(1).textContent(), /Pinned version/);
  await t.nth(4).getByRole('button', { name: 'Install 1.0.4 · test-runner on OpenCode', exact: true }).waitFor();
  assert.equal(await cells(page, 'docs-writer').nth(4).textContent(), 'Not available');
  const s = cells(page, 'sql-companion');
  assert.equal(await s.nth(1).textContent(), 'Not checkedLatest commit', 'no version yet, on the latest commit');
  assert.equal(await s.nth(2).textContent(), '–Not selected', 'a quiet dash, and the words for a screen reader');
  // The removal of a plugin outside the list is said where it is seen, not as the column's own change.
  await head(page, 'Claude Code').getByText('1 change waiting', { exact: true }).waitFor();
  await head(page, 'Claude Code').getByText('1 removal outside your list', { exact: true }).waitFor();
  await head(page, 'Codex').getByText('In sync', { exact: true }).waitFor();
  await head(page, 'OpenCode').getByText('1 change waiting', { exact: true }).waitFor();
  await head(page, 'OpenCode').getByText('1 plugin not available', { exact: true }).waitFor();
  assert.equal(await noteText(page).textContent(), '1 install, 1 update, 1 removal · 1 item not ready yet. Nothing changes until you apply.');
  // The rows are one tab stop, and the arrows move between them.
  const name = n => page.locator('#rows').getByRole('button', { name: n, exact: true });
  assert.equal(await page.locator('#rows [data-row-button][tabindex="0"]').count(), 1);
  await name('Sample').focus();
  await page.keyboard.press('ArrowDown');
  assert.equal(await focusedText(page), 'commit-helper');
  await page.keyboard.press('End');
  assert.equal(await focusedText(page), 'sql-companion');
  await page.keyboard.press('ArrowDown');
  assert.equal(await focusedText(page), 'sql-companion', 'the last row stays the last');
  await page.keyboard.press('Home');
  assert.equal(await focusedText(page), 'Sample');
  await page.keyboard.press('ArrowUp');
  assert.equal(await focusedText(page), 'Sample');
  await page.keyboard.press('ArrowDown');
  assert.equal(await name('commit-helper').getAttribute('tabindex'), '0', 'the tab stop follows the focus');
  assert.equal(await name('Sample').getAttribute('tabindex'), '-1');
  await page.screenshot({ path: shots + '/sync-table.png' });
});

await test('a row opens its plugin and gives the focus back to it; a column head opens its harness', 'changes', {}, async app => {
  const { page } = app;
  await ready(page);
  await page.locator('#rows').getByRole('button', { name: 'Package', exact: true }).click();
  await surface(page).first().waitFor();
  await page.keyboard.press('Escape');
  await page.locator('[data-slot="dialog-content"], [data-slot="sheet-content"]').first().waitFor({ state: 'detached' });
  await focusOn(page, 'Package');
  await head(page, 'Codex isolated test').getByRole('button', { name: 'Codex isolated test', exact: true }).click();
  await surface(page).first().waitFor();
  assert.deepEqual((await actions(app)).filter(a => a === 'plan' || a === 'check' || a === 'apply'), [], 'opening asks for no plan');
});

// ---------- an empty registry ----------
await test('no harness is managed: the page says so where the note would be, with Add harness', 'first-run', {}, async app => {
  const { page } = app;
  await ready(page);
  await content(page).getByText('No harness is managed', { exact: true }).waitFor();
  assert.equal(await content(page).getByRole('button', { name: 'Add harness', exact: true }).count(), 1, 'once on the page');
  assert.equal(await page.locator('#sync-table').count(), 0);
  assert.equal(await note(page).count(), 0);
  assert.deepEqual(await barLabels(page), ['Check now']);
  await content(page).getByRole('button', { name: 'Add harness', exact: true }).click();
  await page.locator('[data-slot="dialog-content"], [data-slot="sheet-content"]').first().waitFor();
});

await test('an empty list says so where the table would be, with Add plugin once', 'default', {}, async app => {
  const { page } = app;
  await ready(page);
  await content(page).getByText('Your list is empty', { exact: true }).waitFor();
  assert.equal(await content(page).getByRole('button', { name: 'Add plugin', exact: true }).count(), 1);
  assert.equal(await content(page).getByRole('button', { name: 'Add harness', exact: true }).count(), 1);
  await titled(page, 'Not checked yet');
});

// ---------- the palette ----------
await test('Check now in the command palette checks from another page, and the status row says what it found', 'changes', {}, async app => {
  const { page } = app;
  await ready(page);
  await page.locator('[data-slot="toolbar-tab"]').filter({ hasText: /^Projects$/ }).click();
  await page.keyboard.press('Control+k');
  const option = page.locator('[data-slot="command-palette"]').getByRole('option').filter({ hasText: 'Check now' });
  await option.waitFor();
  assert.notEqual(await option.getAttribute('aria-disabled'), 'true', 'it is there and works');
  await option.click();
  await page.waitForFunction(() => window.calls.some(c => c.action === 'check'));
  await status(page).getByText('1 change waiting', { exact: true }).waitFor();
  assert.match(await status(page).textContent(), /Last check\s*today/);
});

// ---------- narrow windows ----------
for (const width of [1100, 860, 500]) {
  await test(`at ${width}px nothing scrolls sideways, plugin names stay readable, with the sheet open too, and every button of the bar and the sheet is in the window`, 'demo', { viewport: { width, height: 900 } }, async app => {
    const { page } = app;
    await ready(page);
    await check(app);
    assert.ok(await sideways(page) <= 1, `the page or table scrolls ${await sideways(page)}px sideways`);
    assert.deepEqual(await clippedPlugins(page), [], 'every plugin name stays readable');
    assert.deepEqual(await outside(page, '[data-slot="app-shell-actions"] button'), []);
    await barButton(page, 'Review').click();
    await sheet(page).waitFor();
    assert.ok(await sideways(page) <= 1, 'and with the sheet open');
    assert.deepEqual(await outside(page, '[data-slot="dialog-content"] button'), []);
    await page.screenshot({ path: `${shots}/sync-${width}.png` });
  });
}

await test('a window of 500 at 200% zoom (250): the action bar wraps inside the window, the primary action too, and the sheet fits', 'demo', { viewport: { width: 250, height: 700 } }, async app => {
  const { page } = app;
  await ready(page);
  await check(app);
  assert.ok(await sideways(page) <= 0, `the page scrolls ${await sideways(page)}px sideways`);
  await bar(page).getByRole('button', { name: /^Apply all/ }).waitFor();
  assert.deepEqual(await outside(page, '[data-slot="app-shell-actions"] button'), [], 'Check now, Review and Apply all are in the window');
  await barButton(page, 'Review').click();
  await sheet(page).waitFor();
  assert.ok(await sideways(page) <= 0);
  assert.deepEqual(await outside(page, '[data-slot="dialog-content"] button'), []);
  await page.screenshot({ path: shots + '/sync-250.png' });
});

if (failed.length) { console.error('FAILED:\n  ' + failed.join('\n  ')); process.exit(1); }
console.log('PASS: ' + done.join('; '));
