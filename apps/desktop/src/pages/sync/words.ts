// The words and the small rules of the Sync state that more than one file uses: the headline of the sync note, the chip of the status row, the
// lines of times, what an apply sends and what it says afterwards. Pure (no React, no toolkit), so Node tests them (tests/sync-state.test.ts); the
// state that uses them is useSync.tsx. What a plan means for a cell or a harness is model.ts's; these only say it in words.
import type { ApplyProgress, Operation, Plan, Snapshot } from '../../types.ts';
import { appliedNotice, applyPayload, currentPlan, nextCheck, stamp, syncHeadline, uninstalls } from '../../model.ts';
import type { SyncHeadline } from '../../model.ts';
import { plural } from '../../words.ts';

/** Confirm the reviewed removals and replacements, or skip them and apply the rest. */
export type Choice = 'confirm' | 'skip';

/** The operations that run for the person's choice. */
export const executedOf = (plan: Plan, choice: Choice): Operation[] =>
  plan.operations.filter(o => choice === 'confirm' || (!uninstalls(o) && !o.replaces_existing));

/** What an apply of a plan sends and what it will run. */
export interface ApplyRequest {
  /** The body of `apply` (model.ts `applyPayload`): the plan, `allow_blocked` with blockers, `confirm_removals` equal to their number or `skip_removals`. */
  payload: Record<string, unknown>;
  /** What the note says while it runs. */
  progress: ApplyProgress;
}
/** The request for a plan, or null when it would run nothing (no operation is ready, or only removals and they are left out): such a plan is never sent. */
export function applyRequest(plan: Plan, choice: Choice): ApplyRequest | null {
  const executed = executedOf(plan, choice);
  if (!executed.length) return null;
  return { payload: applyPayload(plan, choice), progress: { total: executed.length, names: [...new Set(executed.map(o => o.name))].join(', ') } };
}

/** Count verified changes, and surface the first new failure. Activity lists them all. */
export function appliedMessage(plan: Plan, answer: Pick<Snapshot, 'applied' | 'skipped_removals' | 'skipped_replacements' | 'left_out' | 'failures'>): string {
  const skipped = answer.skipped_removals ?? 0, replacements = answer.skipped_replacements ?? 0;
  const left = answer.left_out?.length ?? 0;
  const applied = answer.applied ?? plan.operations.length - skipped - replacements;
  const [failure, ...otherFailures] = answer.failures ?? [];
  return [
    appliedNotice(applied, skipped),
    replacements ? `${plural(replacements, 'replacement')} left for review.` : '',
    left ? `${left} left out.` : '',
    failure,
    otherFailures.length ? 'See Activity for the other failures.' : '',
  ].filter(Boolean).join(' ');
}

/** Why the service planned an operation, in the words of the review sheet. Its three generic reasons are its own terms (desired distribution, artifact,
 * registry): they are said as the change they stand for. Any other reason (files missing, a marketplace that cannot be loaded) is already plain and stays. */
export function reasonOf(o: Operation): string {
  switch (o.reason) {
    case 'Missing desired distribution': return 'Not installed yet';
    case 'Not in desired registry for this target': return 'Not in your list for this harness';
    case 'Reconcile desired artifact':
      return o.kind === 'activate' ? 'Installed but switched off'
        : o.kind === 'reinstall' ? 'Installed again on request'
          : o.from_version && o.from_version !== o.to_version ? 'New version' : 'The build changed';
    default: return o.reason;
  }
}

/** What each operation kind is called in the list of what a check found. */
const CHANGE_WORDS: [string, string][] = [['install', 'install'], ['update', 'update'], ['replace', 'replacement'], ['reinstall', 'reinstall'], ['activate', 'activation'], ['remove', 'removal'], ['remove-marketplace', 'broken marketplace']];
/** One or two names as they are; more, the first and how many are left. */
export const nameList = (names: string[]): string => (names.length > 2 ? `${names[0]} and ${names.length - 1} more` : names.join(' and '));

export type NoteKind = 'applying' | 'checking' | SyncHeadline['kind'];
export type NoteTone = 'ok' | 'info' | 'warn';
/** The sync note: what the last check found, said once, and whether Check now is what to do next (`lead`: nothing else is offered, or what is offered cannot be trusted yet). */
export interface Note { kind: NoteKind; tone: NoteTone | null; title: string; text: string; lead: boolean }
const note = (kind: NoteKind, tone: NoteTone | null, title: string, text: string, lead = false): Note => ({ kind, tone, title, text, lead });

/** The note of the Sync page for what the window knows: the snapshot, the plan of this window (the page's own, which counts only for the snapshot's revision) and what it is doing now.
 * A harness that cannot be read and a source that could not be resolved are never in sync (model.ts `syncHeadline`): they take the place of "Everything is in sync". */
export function noteOf(snapshot: Snapshot, plan: Plan | null, doing: { checking: boolean; progress: ApplyProgress | null }): Note {
  if (doing.progress) return note('applying', 'info', `Applying ${plural(doing.progress.total, 'change')}…`, doing.progress.names);
  if (doing.checking) return note('checking', null, 'Checking sources and harnesses…', 'Reading what is installed and looking for new versions.');
  const h = syncHeadline(snapshot, plan);
  // A harness whose inventory cannot be read (`count` 0) is named; one that reads fine but holds a plugin whose instructions cannot be read is not blamed: the plugin is.
  const harnesses = h.unreadable.filter(u => !u.count).map(u => u.target.name);
  const broken = snapshot.registry.plugins.filter(p => h.unreadable.some(u => p.targets.includes(u.target.id))
    && snapshot.custom_instructions?.some(i => i.plugin_id === p.id && i.error)).map(p => p.name);
  const unreadable = !h.unreadable.length ? '' : harnesses.length ? `${nameList(harnesses)} cannot be read` : broken.length ? `The instructions of ${nameList(broken)} cannot be read` : 'A plugin cannot be read';
  const projectBit = h.projects ? `${plural(h.projects, 'plugin')} ${h.projects === 1 ? 'needs' : 'need'} attention` : '';
  switch (h.kind) {
    case 'no-harness':
      return note(h.kind, 'warn', 'No harness is managed', 'Muro needs at least one harness to install plugins into.');
    case 'not-checked':
      return note(h.kind, null, 'Not checked yet', 'Check now to compare your list with what is installed and to look for new versions. Nothing changes until you apply.', true);
    case 'changed':
      return note(h.kind, null, 'Your list changed since the last check', 'Check now to see what the change means for your harnesses. Nothing changes until you apply.', true);
    case 'installed':
      return note(h.kind, null, 'A plugin was installed since the last check', 'Check now to see whether the rest of your list is in sync. Nothing changes until you apply.', true);
    case 'changes': {
      const parts = CHANGE_WORDS.filter(([kind]) => h.byKind[kind]).map(([kind, word]) => plural(h.byKind[kind]!, word));
      const bits = [parts.join(', '), h.blockers ? `${plural(h.blockers, 'item')} not ready yet` : '', unreadable, h.errors ? `${plural(h.errors, 'source')} could not be checked` : '', projectBit].filter(Boolean);
      const title = h.byKind.replace === h.operations
        ? `${plural(h.operations, 'replacement')} to review`
        : `${plural(h.operations, 'change')} ready to apply`;
      const action = h.byKind.replace ? 'Review the installed and proposed versions before replacing a copy.' : 'Nothing changes until you apply.';
      return note(h.kind, 'info', title, `${bits.length ? `${bits.join(' · ')}. ` : ''}${action}`);
    }
    case 'unreadable':
      return note(h.kind, 'warn', unreadable, h.unreadable.some(u => !u.count)
        ? 'Muro could not read what is installed there, so it cannot say whether it is in sync. Check the harness settings, then check again.'
        : 'The custom instructions of a plugin on it could not be read, so it cannot say whether it is in sync. Check the plugin, then check again.', true);
    case 'sources': {
      const one = h.errors === 1;
      return note(h.kind, 'warn', `${plural(h.errors, 'source')} could not be checked`,
        `Muro could not resolve ${one ? 'it' : 'them'}, so it cannot say ${one ? 'it is' : 'they are'} up to date.${h.blockers ? ` ${plural(h.blockers, 'item')} not ready yet.` : ''} Check again when ${one ? 'it answers' : 'they answer'}.`, true);
    }
    case 'projects':
      return note(h.kind, 'warn', projectBit, `Their project file or update policy needs attention, so Muro cannot say ${h.projects === 1 ? 'it is' : 'they are'} up to date. The reason is in ${h.projects === 1 ? 'its cell' : 'their cells'}.${h.blockers ? ` ${plural(h.blockers, 'item')} not ready yet.` : ''}`, true);
    case 'blocked': {
      const b = currentPlan(snapshot, plan)?.blockers ?? [];
      return note(h.kind, 'warn', 'Some plugins are not ready', b.length
        ? `${b[0]}${b.length > 1 ? ` and ${b.length - 1} more` : ''}. Muro leaves them out until they are fixed.`
        : `${plural(h.blockers, 'item')} ${h.blockers === 1 ? 'is' : 'are'} not ready yet. Muro leaves them out until they are fixed.`, true);
    }
    case 'ok':
      return note(h.kind, 'ok', 'Everything is in sync', 'What is installed on your harnesses matches your list.');
  }
}

/** Whether the page draws the note. In sync is the state a list is meant to be in (the owner, 2026-12-04: a note is for what there is to do or to know, not for saying
 * that Muro works): it is the chip of the status row alone, and the page keeps its room for the table. */
export const noteShown = (n: Note): boolean => n.kind !== 'ok';

/** The title of the activation warnings, on the page and in the review sheet: what is at stake, in the person's words. Never a count, and never the word "warning", which the
 * note's tone already says (and reads first to a screen reader). */
export const WARNINGS_TITLE = 'A host may pick the wrong skill';

/** The kinds of the headline that say something is wrong (a harness, a source or a plugin that cannot be read or is not ready): the others are a step still to take. */
const WRONG: readonly SyncHeadline['kind'][] = ['blocked', 'unreadable', 'sources', 'projects'];

/** The chip of the status row: the state in a few words. `ok` only when in sync, `warn` only when something is wrong (`WRONG`); a step still to take (a check, changes to
 * apply, a first harness) is `info`, so the warning colour stays for what is wrong. With `named` the words name Sync first ("Sync: 3 changes waiting"): on the other pages
 * the row has nothing else that says what the chip is about; in sync the words already name it. */
export interface Chip { text: string; tone: 'ok' | 'info' | 'warn' }
export function chipOf(h: SyncHeadline, named = false): Chip {
  const text = {
    'no-harness': 'No harness',
    'not-checked': 'Not checked yet',
    changed: 'List changed',
    installed: 'Check the rest',
    changes: `${plural(h.operations, 'change')} waiting`,
    blocked: 'Needs attention',
    unreadable: h.unreadable.length && h.unreadable.every(u => u.count) ? 'A plugin cannot be read' : 'A harness cannot be read',
    sources: 'Sources not checked',
    projects: 'A plugin needs attention',
    ok: 'In sync',
  }[h.kind];
  const tone = h.kind === 'ok' ? 'ok' : WRONG.includes(h.kind) ? 'warn' : 'info';
  return { text: named && h.kind !== 'ok' ? `Sync: ${text[0]!.toLowerCase()}${text.slice(1)}` : text, tone };
}

/** The continuous scan in the status row: one name for it everywhere (Settings, the rule of the plugins outside the list, here), and what it does to them when it removes. */
const SCAN_ON = 'Continuous scan on', SCAN_REMOVES = 'Continuous scan on · removes unlisted plugins';

/** The status row's line: when the registry was last checked and whether the continuous scan is on, in the words of `timesLine` and of Settings. */
export function checkedLine(snapshot: Snapshot): string {
  const mode = nextCheck(snapshot);
  return `Last check ${stamp(snapshot.sync.last_check)}${mode ? ` · ${mode === 'continuous' ? SCAN_ON : SCAN_REMOVES}` : ''}`;
}
/** The line of the Sync page: the last check, the last sync, and whether the continuous scan is on or off. */
export function timesLine(snapshot: Snapshot): string {
  const mode = nextCheck(snapshot);
  const scan = !mode ? 'Continuous scan off' : mode === 'continuous' ? SCAN_ON : SCAN_REMOVES;
  return `Last check ${stamp(snapshot.sync.last_check)} · Last sync ${stamp(snapshot.sync.last_sync)} · ${scan}`;
}
