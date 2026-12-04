// One user request runs at a time. Full plans received directly count until a fresh service
// observation replaces them. A refused apply refreshes the same review scope before a retry.
import * as React from 'react';
import type { ApplyProgress, CheckError, CheckProgress, CheckResult, Plan, Review, Snapshot } from '../../types.ts';
import { displayedPlan, mustReview, planObservation, type CellStatus, type HeldPlan } from '../../model.ts';
import { message } from '../../words.ts';
import { useNotify } from '@acaprino/imago';
import { useRegistry } from '../../state/registry.tsx';
import { registryWrite, resolvePlugin } from './registryWrite.ts';
import { applyRequest, appliedMessage, type Choice } from './words.ts';

export interface ApplyOptions {
  /** `confirm` (the default) runs the removals of the plan, `skip` leaves them out and runs the rest. Only a plan with removals has a difference. */
  choice?: Choice;
}
type ReviewScope = Omit<Review, 'plan'>;
export interface ReviewOptions {
  /** Plan for this harness alone: the sheet shows only its changes, and the plan is not the one the note and the table read. */
  targetId?: string;
  /** A plan someone else made (a reinstall): shown as it is, with no request, and not the one the note and the table read. */
  plan?: Plan;
  /** The plugin that plan is for alone (a reinstall of one plugin): the sheet names it. */
  pluginId?: string;
}

export interface SyncApi {
  /** The latest whole plan for the current snapshot, including background observations. */
  plan: Plan | null;
  /** The registry revision `plan` was made for, or null with no plan. A plan counts only while the snapshot is at this revision. */
  planFor: number | null;
  /** The review sheet that is open, or null. A sheet is open exactly while this is not null. */
  review: Review | null;
  /** A check is running (resolving every source, then planning). */
  checking: boolean;
  /** Any request of the person's about the sync is running (a check, a plan for the sheet or for Apply all, an apply): while it is, another one does nothing. */
  busy: boolean;
  /** The id of the plan being applied, or null. The sheet of that plan is locked meanwhile (`closeReview` does nothing). */
  applying: string | null;
  /** What the apply under way runs: how many operations and the names of their plugins, for the note ("Applying 3 changes…"). */
  progress: ApplyProgress | null;
  /** The sources the last check could not resolve, with the service's words. Kept until the next check. */
  errors: CheckError[];
  /** Why the last request of the person's failed, or null: the sheet shows it in its own line. With no sheet open it is also a notice. Cleared by the next request. */
  error: string | null;
  /** Check now: resolves every source, then plans. The sources that failed are `errors`; the plan stays. Never rejects. */
  check(): Promise<void>;
  /** Asks for a whole plan; one already being made makes one more after it. Never rejects: a failure is `error` and a notice. */
  replan(): Promise<void>;
  /** Opens the review sheet on a fresh plan (the whole one, `targetId`'s alone) or on `plan` as it is. Review and "Sync N changes" ask for a fresh plan first: the sheet never shows an old one. */
  openReview(options?: ReviewOptions): Promise<void>;
  selectTarget(pluginId: string, targetId: string): Promise<void>;
  syncPlugin(pluginId: string, targetId: string, shown: CellStatus): Promise<void>;
  resolvingSources: readonly string[];
  resolveAdded(saved: Snapshot, pluginId: string): Promise<Snapshot>;
  /** Refreshes a single plugin's source (remote release or local .mp file) inline from its table row. */
  resolveOne(pluginId: string): Promise<void>;
  /** Closes the sheet. Does nothing while it applies: an apply is not left half-way. */
  closeReview(): void;
  /** Applies the plan of the open sheet (`review`). On success the sheet closes, the plan is made again and a notice says what was applied and what was left out. On a failure the sheet stays, with `error`. Never rejects. */
  apply(options?: ApplyOptions): Promise<void>;
  /** Apply all: a fresh plan, applied at once only when it is the plan the note showed and holds no blocker and no removal; otherwise the sheet opens, so nothing the person has not seen is applied. */
  applyAll(): Promise<void>;
  /** Takes a snapshot an action returned (a save, a removal): the registry's `adopt`, and a new plan when the revision moved and the plan held is not for it. `replan: false` takes it and plans nothing. */
  adopt(snapshot: Snapshot, options?: { replan?: boolean }): void;
}

const SyncContext = React.createContext<SyncApi | null>(null);
const CheckProgressContext = React.createContext<CheckProgress | null>(null);

export const useCheckProgress = () => React.useContext(CheckProgressContext);

export function SyncProvider({ children }: { children?: React.ReactNode }) {
  const registry = useRegistry();
  const { snapshot } = registry;
  const notify = useNotify();
  // What the callbacks read, so they stay the same from one render to the next.
  const send = React.useRef(registry.request);
  send.current = registry.request;
  const take = React.useRef(registry.adopt);
  take.current = registry.adopt;
  const say = React.useRef(notify);
  say.current = notify;
  const snapshotRef = React.useRef<Snapshot | null>(snapshot);
  snapshotRef.current = snapshot;

  const [heldPlan, setHeldPlan] = React.useState<HeldPlan | null>(null);
  const [review, setReview] = React.useState<Review | null>(null);
  const [checking, setChecking] = React.useState(false);
  const [resolvingSources, setResolvingSources] = React.useState<string[]>([]);
  const [checkProgress, setCheckProgress] = React.useState<CheckProgress | null>(null);
  const [busy, setBusy] = React.useState(false);
  const [progress, setProgress] = React.useState<ApplyProgress | null>(null);
  const [errors, setErrors] = React.useState<CheckError[]>([]);
  const [error, setError] = React.useState<string | null>(null);
  // The same state as the guards read it, without waiting for a render.
  const planRef = React.useRef<HeldPlan | null>(null);
  const reviewRef = React.useRef<Review | null>(null);
  const progressRef = React.useRef<ApplyProgress | null>(null);
  const working = React.useRef(false);
  // The revision the window last knew, whoever brought it: a mutation's snapshot here, the refresh's through the registry (the effect below).
  const seen = React.useRef<number | null>(null);
  // The plan being made: one at a time. `again`: asked for while it ran, so one more follows. `loud`: somebody who wants to hear of a failure asked.
  const planning = React.useRef<Promise<void> | null>(null);
  const again = React.useRef(false);
  const loud = React.useRef(false);

  React.useEffect(() => { if (snapshot) seen.current = snapshot.registry.revision; }, [snapshot]);

  const hold = React.useCallback((next: Plan | null, observation = planObservation(snapshotRef.current)) => {
    const held = next ? { plan: next, observation } : null;
    planRef.current = held;
    setHeldPlan(held);
  }, []);
  const show = React.useCallback((next: Review | null) => { reviewRef.current = next; setReview(next); }, []);
  const running = React.useCallback((next: ApplyProgress | null) => { progressRef.current = next; setProgress(next); }, []);

  // A failure: the sheet says it in its own line while it is open (the page behind a dialog cannot be seen), otherwise it is a notice.
  const report = React.useCallback((e: unknown) => {
    const text = message(e);
    setError(text);
    if (!reviewRef.current) say.current(`That did not complete: ${text}`, { kind: 'error' });
  }, []);

  /** One request of the person's at a time. Resolves with what `flow` returned, or undefined when another request was running or `flow` failed (and was reported). */
  const attempt = React.useCallback(async <T,>(flow: () => Promise<T>): Promise<T | undefined> => {
    if (working.current) return undefined;
    working.current = true;
    setBusy(true);
    setError(null);
    try { return await flow(); }
    catch (e) { report(e); return undefined; }
    finally { working.current = false; setBusy(false); }
  }, [report]);

  const refreshPlan = React.useCallback(async (): Promise<Plan> => {
    const observation = planObservation(snapshotRef.current);
    const fresh = await send.current<Plan>('plan');
    hold(fresh, observation);
    return fresh;
  }, [hold]);

  /** Where the window asks for a whole plan for its own sake (after a mutation, an apply or a failure; `replan`). A plan already being made makes one more after it, never two at once, and every asker
   * waits for the last. `quiet` asks for no word on a failure. */
  const make = React.useCallback((quiet: boolean): Promise<void> => {
    if (planning.current) {
      again.current = true;
      if (!quiet) loud.current = true;
      return planning.current;
    }
    loud.current = !quiet;
    // The guard is in place before anything runs, so even a request that fails at once finds it set and clears it.
    let release!: () => void;
    const guard = new Promise<void>(done => { release = done; });
    planning.current = guard;
    void (async () => {
      try {
        do {
          again.current = false;
          await refreshPlan();
        } while (again.current);
      } catch (e) { if (loud.current) report(e); }
      finally { planning.current = null; release(); }
    })();
    return guard;
  }, [refreshPlan, report]);

  const replan = React.useCallback((): Promise<void> => make(false), [make]);

  const adopt = React.useCallback((next: Snapshot, options?: { replan?: boolean }): void => {
    const before = seen.current;
    seen.current = next.registry.revision;
    snapshotRef.current = next;
    take.current(next);
    if (options?.replan === false || before === null || before === next.registry.revision || displayedPlan(next, planRef.current)) return;
    void make(false);
  }, [make]);

  const resolveAdded = React.useCallback(async (saved: Snapshot, pluginId: string): Promise<Snapshot> => {
    const showSnapshot = (snapshot: Snapshot) => adopt(snapshot, { replan: false });
    setResolvingSources(ids => [...ids, pluginId]);
    showSnapshot(saved);
    try {
      const resolved = await resolvePlugin(send.current, pluginId, showSnapshot);
      showSnapshot(resolved);
      // A verified archive lists its native builds. Its cell can plan just the chosen installation.
      if (!resolved.registry.plugins.find(plugin => plugin.id === pluginId)?.resolved_project) void make(false);
      return resolved;
    } finally {
      setResolvingSources(ids => ids.filter(id => id !== pluginId));
    }
  }, [adopt, make]);

  const resolveOne = React.useCallback(async (pluginId: string): Promise<void> => {
    await attempt(async () => {
      const plugin = snapshotRef.current?.registry.plugins.find(p => p.id === pluginId);
      const before = plugin?.upstream_revision;
      const beforeDigest = plugin?.resolved_project?.digest;
      const beforeBuilds = JSON.stringify(plugin?.distributions ?? []);
      setResolvingSources(ids => (ids.includes(pluginId) ? ids : [...ids, pluginId]));
      try {
        const showSnapshot = (next: Snapshot) => adopt(next, { replan: false });
        const resolved = await resolvePlugin(send.current, pluginId, showSnapshot);
        showSnapshot(resolved);
        await make(false);
        const after = resolved.registry.plugins.find(p => p.id === pluginId);
        const name = after?.name ?? plugin?.name ?? pluginId;
        const changed = (!!after?.upstream_revision && after.upstream_revision !== before)
          || (!!after?.resolved_project?.digest && after.resolved_project.digest !== beforeDigest)
          || JSON.stringify(after?.distributions ?? []) !== beforeBuilds;
        say.current(changed ? `${name}: updated source detected.` : `${name}: up to date.`);
      } finally {
        setResolvingSources(ids => ids.filter(id => id !== pluginId));
      }
    });
  }, [attempt, adopt, make]);

  const check = React.useCallback(async (): Promise<void> => {
    await attempt(async () => {
      setChecking(true);
      setErrors([]);
      let active = true;
      try {
        const result = await send.current<CheckResult>('check', {}, event => {
          if (active) setCheckProgress(event);
        });
        // The plan first: the snapshot is then of the revision the plan is for, and `adopt` plans nothing more.
        hold(result.plan);
        setErrors(result.errors ?? []);
        adopt(result.snapshot);
      } finally {
        active = false;
        setCheckProgress(null);
        setChecking(false);
      }
    });
  }, [attempt, hold, adopt]);

  const openReview = React.useCallback(async (options: ReviewOptions = {}): Promise<void> => {
    if (progressRef.current) return;
    if (options.plan) {
      setError(null);
      show({ plan: options.plan, target_id: null, ...(options.pluginId ? { plugin_id: options.pluginId, reinstall: options.pluginId } : {}) });
      return;
    }
    const target = options.targetId ? snapshotRef.current?.registry.targets.find(t => t.id === options.targetId) : undefined;
    if (options.targetId && !target) return;
    const fresh = await attempt(() => target ? send.current<Plan>('plan', { target_id: target.id }) : refreshPlan());
    if (!fresh) return;
    show({ plan: fresh, target_id: target?.id ?? null });
  }, [attempt, refreshPlan, show]);

  const selectTarget = React.useCallback(async (pluginId: string, targetId: string): Promise<void> => {
    const snapshot = snapshotRef.current;
    if (!snapshot) return;
    await attempt(async () => {
      const next = await registryWrite(send.current, snapshot.registry.revision, 'select_plugin_target', { id: pluginId, target_id: targetId });
      adopt(next, { replan: false });
    });
  }, [attempt, adopt]);

  const pluginPlan = React.useCallback(async (pluginId: string, targetId: string): Promise<Plan> => {
    const plan = await send.current<Plan>('plan', { plugin_id: pluginId, target_id: targetId });
    if (plan.operations.some(o => o.plugin_id !== pluginId || o.target_id !== targetId || !['install', 'activate', 'update', 'reinstall'].includes(o.kind))) {
      throw new Error('This plan includes other changes. Open Review to see the full plan.');
    }
    return plan;
  }, []);

  const closeReview = React.useCallback((): void => {
    show(null);
    setError(null);
  }, [show]);

  /** Refresh the inventory and the refused plan. Another apply requires a newly reviewed plan. */
  const settle = React.useCallback(async (refused: Plan, scope: ReviewScope): Promise<void> => {
    const open = reviewRef.current?.plan.id === refused.id ? reviewRef.current : null;
    const { target_id, plugin_id, reinstall } = scope;
    const scoped = !!(target_id || reinstall);
    hold(null);
    if (scoped) {
      try {
        const plan = target_id && plugin_id && !reinstall
          ? await pluginPlan(plugin_id, target_id)
          : await send.current<Plan>('plan', {
              ...(target_id ? { target_id } : {}),
              ...(reinstall ? { reinstall, plugin_id } : {}),
            });
        if (open && reviewRef.current === open) show({ ...scope, plan });
      } catch {
        if (open && reviewRef.current === open) show(null);
      }
    }
    try { adopt(await send.current<Snapshot>('snapshot'), { replan: false }); }
    catch { /* the next focus or tick of the window reads it again */ }
    if (scoped) return;
    await make(true);
    const fresh = planRef.current?.plan;
    if (open && reviewRef.current === open) show(fresh && fresh.id !== refused.id ? { ...scope, plan: fresh } : null);
  }, [adopt, hold, make, show, pluginPlan]);

  const applyPlan = React.useCallback(async (planned: Plan, choice: Choice, scope: ReviewScope = { target_id: null }): Promise<void> => {
    const sent = applyRequest(planned, choice);
    if (!sent) return;
    await attempt(async () => {
      running(sent.progress);
      try {
        let answer: Snapshot;
        // The request that failed is reported by `attempt` once the window has read the registry again; nothing is applied from the sheet before that.
        try { answer = await send.current<Snapshot>('apply', sent.payload); }
        catch (e) { await settle(planned, scope); throw e; }
        // The plan is made again from what is installed now; the note says "Applying…" until it is.
        adopt(answer, { replan: false });
        hold(null);
        show(null);
        if (answer.sync.plan === null || (answer.sync.plan === undefined && !(scope.target_id && scope.plugin_id))) await make(false);
        say.current(appliedMessage(planned, answer), answer.status === 'failed' ? { kind: 'error' } : undefined);
      } finally { running(null); }
    });
  }, [attempt, running, settle, adopt, hold, show, make]);

  const apply = React.useCallback(async (options: ApplyOptions = {}): Promise<void> => {
    const open = reviewRef.current;
    if (!open) return;
    const { plan, ...scope } = open;
    await applyPlan(plan, options.choice ?? 'confirm', scope);
  }, [applyPlan]);

  const syncPlugin = React.useCallback(async (pluginId: string, targetId: string, shown: CellStatus): Promise<void> => {
    const shownBuild = displayedPlan(snapshotRef.current, planRef.current)?.operations
      .find(op => op.plugin_id === pluginId && op.target_id === targetId)?.artifact?.digest;
    const fresh = await attempt(async () => {
      const plan = await pluginPlan(pluginId, targetId);
      if (shown.kind === 'unscanned') adopt(await send.current<Snapshot>('snapshot'), { replan: false });
      return plan;
    });
    if (!fresh) return;
    const [operation] = fresh.operations;
    if (!fresh.blockers.length && fresh.operations.length === 1 && operation?.kind === shown.kind
      && (operation.from_version || '') === (shown.from || '') && (operation.to_version || '') === (shown.to || '')
      && (shownBuild === undefined || operation.artifact?.digest === shownBuild)) {
      await applyPlan(fresh, 'confirm', { plugin_id: pluginId, target_id: targetId });
    } else {
      show({ plan: fresh, target_id: targetId, plugin_id: pluginId });
    }
  }, [attempt, pluginPlan, adopt, applyPlan, show]);

  const applyAll = React.useCallback(async (): Promise<void> => {
    if (working.current) return;
    // What the note showed: the plan of the snapshot's revision, if any.
    const shown = displayedPlan(snapshotRef.current, planRef.current);
    const fresh = await attempt(refreshPlan);
    if (!fresh) return;
    if (mustReview(shown, fresh)) show({ plan: fresh, target_id: null });
    else await applyPlan(fresh, 'confirm');
  }, [attempt, refreshPlan, show, applyPlan]);

  const plan = displayedPlan(snapshot, heldPlan);
  const api = React.useMemo<SyncApi>(() => ({
    plan, planFor: plan?.revision ?? null, review, checking, busy, applying: progress?.plan_id ?? null, progress, errors, error,
    check, replan, openReview, selectTarget, syncPlugin, resolvingSources, resolveAdded, resolveOne, closeReview, apply, applyAll, adopt,
  }), [plan, review, checking, busy, progress, errors, error, check, replan, openReview, selectTarget, syncPlugin, resolvingSources, resolveAdded, resolveOne, closeReview, apply, applyAll, adopt]);
  return <SyncContext.Provider value={api}><CheckProgressContext.Provider value={checkProgress}>{children}</CheckProgressContext.Provider></SyncContext.Provider>;
}

/** The sync state of the window. The provider is mounted once, above every page (App.tsx). */
export function useSync(): SyncApi {
  const api = React.useContext(SyncContext);
  if (!api) throw new Error('useSync needs a SyncProvider above it');
  return api;
}
