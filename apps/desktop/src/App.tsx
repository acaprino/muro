// The window: Imago's (`AppWindow`), with the four pages as its views, the status row, the page of the view, and the foot. It also holds the
// action bar and the inspector of the page: of Sync its actions and the harness, of an open project its actions and what is selected.
// Every tab is a page of the window now; it opens on Sync.
import { useCallback, useRef, useState } from 'react';
import { AppWindow, ScreenBoundary, focusContent, useNotify, type AppView } from '@acaprino/imago';
import { Badge, Button, Icon, Text } from '@acaprino/sigrid/primitives';
import { Empty } from '@acaprino/sigrid/components';
import { useCommand } from '@acaprino/sigrid/assemblies';
import type { Page, Snapshot } from './types.ts';
import { syncHeadline } from './model.ts';
import { message, plural } from './words.ts';
import { useRegistry } from './state/registry.tsx';
import { ProjectJobsProvider, useJobs } from './pages/project/write/useJobs.tsx';
import { SyncProvider, useSync } from './pages/sync/useSync.tsx';
import { checkedLine, chipOf, noteOf, noteShown, timesLine } from './pages/sync/words.ts';
import { Sync, SyncActions, type SyncEntry } from './pages/sync/Sync.tsx';
import { resolvePlugin } from './pages/sync/registryWrite.ts';
import { indexProjectPlugins } from './pages/project/write/jobs.ts';
import { HarnessInspector } from './pages/sync/HarnessInspector.tsx';
import { Activity } from './pages/activity/Activity.tsx';
import { Projects } from './pages/Projects.tsx';
import { Settings } from './pages/Settings.tsx';
import { ProjectActions, ProjectInspector } from './pages/project/Workspace.tsx';
import { ProjectProvider, useProject } from './state/useProject.tsx';

/** The four pages, in the order of the bar. */
const PAGES: readonly AppView<Page>[] = [
  { id: 'projects', label: 'Projects', command: 'Go to Projects', icon: 'structure' },
  { id: 'sync', label: 'Sync', command: 'Go to Sync', icon: 'refresh' },
  { id: 'activity', label: 'Activity', command: 'Go to Activity', icon: 'history' },
  { id: 'settings', label: 'Settings', command: 'Go to Settings', icon: 'settings' },
];

/** The status row: the state of the sync in a few words and when it was checked and is next (the record the service keeps). The state is the sync state of the window (useSync): a check
 * or an apply under way says so; else the plan this window made, which counts only for the registry revision it was made for, and with none what the service recorded. Said once: the page
 * shows its own words while the registry is read, and on Sync the note under the row says the state, so the row there says only the times, the last sync and the automatic sync with them;
 * in sync the page draws no note (words.ts `noteShown`), and the chip says it there too. */
function StatusLine({ snapshot, onSync }: { snapshot: Snapshot | null; onSync: boolean }) {
  const sync = useSync();
  const jobs = useJobs();
  const { backgroundSync, fileOperations } = useRegistry();
  const work = jobs.active.length + jobs.startingRebuilds;
  const doing = !onSync && sync.progress ? `Applying ${plural(sync.progress.total, 'change')}…`
    : !onSync && sync.checking ? 'Checking…'
    : !onSync && sync.resolvingSources.length ? `Checking ${plural(sync.resolvingSources.length, 'plugin source')}…`
    : !onSync && sync.busy ? 'Preparing sync…'
    : !onSync && sync.review?.refusal ? 'Sync needs another review'
    : !onSync && sync.review ? 'Review ready in Sync'
    : backgroundSync === 'syncing' ? 'Background sync…' : backgroundSync === 'checking' ? 'Background check…' : null;
  const said = snapshot && onSync && noteShown(noteOf(snapshot, sync.plan, { checking: sync.checking, progress: sync.progress }));
  const chip = snapshot && !said ? chipOf(syncHeadline(snapshot, sync.plan), !onSync) : null;
  return (
    <>
      {work ? <Badge tone="info" role="status">{`${plural(work, 'run')} in progress`}</Badge> : null}
      {fileOperations ? <Badge tone="info" role="status">{`${plural(fileOperations, 'file operation')} in progress`}</Badge> : null}
      {doing || chip ? <Badge role={doing ? 'status' : undefined} tone={doing || chip?.tone === 'info' ? 'info' : chip?.tone === 'ok' ? 'success' : 'warning'}>{doing ?? chip?.text}</Badge> : null}
      {snapshot ? <Text truncate>{onSync ? timesLine(snapshot) : checkedLine(snapshot)}</Text> : null}
    </>
  );
}

/** The window with the page of the view. */
function Muro() {
  const { snapshot, error, reload, request } = useRegistry();
  const { busy, check, adopt } = useSync();
  const notify = useNotify();
  const project = useProject();
  const [page, setPage] = useState<Page>('sync');
  const [syncEntry, setSyncEntry] = useState<SyncEntry>();
  const [checkingProject, setCheckingProject] = useState(false);
  const projectCheck = useRef<symbol | null>(null);
  // The harness open in the inspector (Sync's column heads open it), kept while it closes, and the button it was opened from, where focus goes back.
  const [harness, setHarness] = useState<{ id: string; open: boolean } | null>(null);
  const harnessOpener = useRef<HTMLElement | null>(null);
  const openHarness = useCallback((id: string, opener: HTMLElement | null) => {
    harnessOpener.current = opener;
    setHarness({ id, open: true });
  }, []);
  const harnessOpenChange = useCallback((open: boolean) => {
    setHarness(now => (now ? { ...now, open } : now));
    if (open) return;
    // Once the frame has drawn it closed: back to its column, or, for a harness Muro no longer manages (its column is gone), to the content. Only when the focus was lost
    // with it (on the page's body, in the inspector, or in a question asked over it): a press elsewhere that closed the drawer keeps the focus it gave.
    setTimeout(() => {
      const now = document.activeElement;
      if (now && now !== document.body && !now.closest('[data-inspector-form], [role="dialog"], [role="alertdialog"]')) return;
      const back = harnessOpener.current;
      if (back?.isConnected) back.focus();
      else focusContent();
    }, 0);
  }, []);
  const go = useCallback((to: Page) => {
    projectCheck.current = null;
    setCheckingProject(false);
    setSyncEntry(undefined);
    setPage(to);
    // The inspector is Sync's: another page closes it.
    if (to !== 'sync') setHarness(null);
  }, []);
  async function installProject(): Promise<void> {
    const { view, info } = project;
    if (!view || !info?.file || !snapshot || projectCheck.current) return;
    const findPlugin = indexProjectPlugins(snapshot.registry.plugins);
    const existing = findPlugin({ id: view.id, path: info.file });
    if (existing?.project === view.id && !existing.resolved_project) {
      const token = Symbol();
      projectCheck.current = token;
      setCheckingProject(true);
      try {
        adopt(await resolvePlugin(request, existing.id, adopt));
        if (projectCheck.current !== token || project.current()?.id !== view.id) return;
      } catch (e) {
        if (projectCheck.current === token && project.current()?.id === view.id) notify(message(e), { kind: 'error' });
        return;
      } finally {
        if (projectCheck.current === token) { projectCheck.current = null; setCheckingProject(false); }
      }
    }
    setSyncEntry(existing ? { pluginId: existing.id } : { source: info.file, name: info.project.name || info.plugin.name });
    setPage('sync');
  }
  // From any page: the status row says what it found. Dimmed while another request about the sync runs.
  useCommand({ id: 'muro.check', label: 'Check now', group: 'Sync', keywords: 'sync refresh', icon: <Icon name="refresh" />, when: !busy, run: () => { void check(); } });

  const onSync = page === 'sync';
  return (
    <AppWindow
      views={PAGES}
      view={page}
      onView={go}
      status={<StatusLine snapshot={snapshot} onSync={onSync} />}
      // The actions and the details of a page are regions of the frame: the bar under the content, the inspector beside it (docked from 1000px, a drawer under).
      actions={onSync ? snapshot && <SyncActions /> : page === 'projects' && project.view && project.info ? <ProjectActions onInstall={() => void installProject()} checkingProject={checkingProject} /> : undefined}
      inspector={onSync && harness ? (
        // One inspector for every harness: another column changes its `targetId`, and the inspector decides what becomes of a form with changes.
        <ScreenBoundary of={harness.id}>
          <HarnessInspector targetId={harness.id} open={harness.open} onOpenChange={harnessOpenChange} />
        </ScreenBoundary>
      ) : page === 'projects' ? <ScreenBoundary><ProjectInspector /></ScreenBoundary> : undefined}
    >
      {!snapshot && error ? (
        <Empty fill title="Registry not available" description={error} action={<Button onClick={() => { void reload(); }}>Try again</Button>} />
      ) : page === 'projects' ? <Projects /> : onSync ? <Sync openHarness={openHarness} entry={syncEntry} /> : page === 'settings' ? <Settings /> : <Activity />}
    </AppWindow>
  );
}

/** The window, with the sync state (`useSync`), the AI runs of the runtime (`useJobs`) and the open project (`useProject`) available to every page of it. */
export function App() {
  return <SyncProvider><ProjectJobsProvider><ProjectProvider><Muro /></ProjectProvider></ProjectJobsProvider></SyncProvider>;
}
