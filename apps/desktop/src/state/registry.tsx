// The registry as the window holds it: the last snapshot the service sent, and the one way to ask the service
// something. Every request goes through one queue (`serial` of queue.ts): the service takes its registry lock without
// waiting and refuses a second request that arrives meanwhile; the actions in `ALONE` take no lock and go at once.
//
// The tray's sync signals its progress and completion. Focus and a periodic refresh also pick up
// changes made by other clients. Reads use published state and can finish during a write.
import { createContext, useCallback, useContext, useEffect, useMemo, useRef, useState, type ReactNode } from 'react';
import { useWindow } from '@acaprino/imago';
import type { CheckProgress, Snapshot, Transport } from '../types.ts';
import { serial, ALONE } from '../queue.ts';

/** How often the open window reads the registry again while it has the focus. */
export const REFRESH_MS = 30_000;
export type BackgroundSync = 'checking' | 'syncing' | 'idle';
const FILE_OPERATIONS = new Set(['delete_project', 'edit_project', 'extract_plugin', 'extract_project', 'open_project', 'project_updates', 'release_project']);

export interface RegistryState {
  /** The last snapshot, or null until the first one arrives. */
  snapshot: Snapshot | null;
  backgroundSync: BackgroundSync;
  fileOperations: number;
  /** Asks the service: in the window's one queue, and counted as the person's own (a refresh waits for it). */
  request: Transport;
  /** Reads the registry again; a failure is `error`. */
  reload(): Promise<void>;
  /** Takes a snapshot an action returned (a save, a removal): it keeps the jobs and the data folder already held. */
  adopt(snapshot: Snapshot): void;
  /** Why the last reading failed, or null. */
  error: string | null;
}

const RegistryContext = createContext<RegistryState | null>(null);

/** The registry of the window. */
export function useRegistry(): RegistryState {
  const registry = useContext(RegistryContext);
  if (!registry) throw new Error('useRegistry needs a RegistryProvider above it');
  return registry;
}

const message = (error: unknown): string => String(error instanceof Error ? error.message : error);
/** The shell sends the jobs and the data folder only with `snapshot`: a snapshot an action returns keeps the ones already held. */
const merged = (next: Snapshot, before: Snapshot | null): Snapshot => ({ ...next, jobs: next.jobs ?? before?.jobs, data_dir: next.data_dir ?? before?.data_dir });

export interface RegistryProviderProps {
  /** How the service is reached: the shell's `request` (api.ts), or the fake of the tests. */
  transport: Transport;
  onBackgroundSync?(update: (phase: BackgroundSync) => void): Promise<() => void>;
  children?: ReactNode;
}

export function RegistryProvider({ transport, onBackgroundSync, children }: RegistryProviderProps) {
  const window_ = useWindow();
  const [snapshot, setSnapshot] = useState<Snapshot | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [backgroundSync, setBackgroundSync] = useState<BackgroundSync>('idle');
  const [fileOperations, setFileOperations] = useState(0);
  // What the refresh compares with and merges into, without waiting for a render.
  const held = useRef<Snapshot | null>(null);
  const adoption = useRef(0);
  const readSequence = useRef(0);
  // The requests of the person under way: while there is one, the window does not read the registry by itself. An action
  // of `ALONE` (a search for harnesses, a simulation that lasts as long as the AI takes) holds no lock and does not count,
  // as it held no refresh back in the Imago window: the window keeps following the registry meanwhile.
  const pending = useRef(0);
  const queue = useMemo(() => serial(transport, ALONE), [transport]);
  const request = useMemo<Transport>(() => <T,>(action: string, payload?: Record<string, unknown>, onProgress?: (event: CheckProgress) => void): Promise<T> => {
    const queued = !ALONE.includes(action), fileOperation = FILE_OPERATIONS.has(action);
    if (queued) pending.current++;
    if (fileOperation) setFileOperations(count => count + 1);
    return queue<T>(action, payload, onProgress).finally(() => {
      if (queued) pending.current--;
      if (fileOperation) setFileOperations(count => count - 1);
    });
  }, [queue]);

  const adopt = useCallback((next: Snapshot) => {
    if (held.current && next.registry.revision < held.current.registry.revision) return;
    adoption.current++;
    held.current = merged(next, held.current);
    setSnapshot(held.current);
  }, []);

  const read = useCallback(async (reportError: boolean) => {
    const observed = adoption.current;
    const sequence = ++readSequence.current;
    try {
      const next = await request<Snapshot>('snapshot');
      if (sequence !== readSequence.current) return;
      setError(null);
      if (observed !== adoption.current && next.registry.revision === held.current?.registry.revision) return;
      if (JSON.stringify(merged(next, held.current)) !== JSON.stringify(held.current)) adopt(next);
    } catch (e) {
      if (reportError && sequence === readSequence.current) setError(message(e));
    }
  }, [request, adopt]);

  const reload = useCallback(() => read(true), [read]);

  const refreshing = useRef(false);
  const refresh = useCallback(async () => {
    if (refreshing.current || pending.current > 0) return;
    refreshing.current = true;
    try { await read(false); }
    finally { refreshing.current = false; }
  }, [read]);

  useEffect(() => { void reload(); }, [reload]);
  useEffect(() => {
    if (!onBackgroundSync) return undefined;
    let active = true;
    const subscription = onBackgroundSync(phase => {
      if (!active) return;
      setBackgroundSync(phase);
      if (phase === 'idle') void read(false);
    });
    void subscription.catch(error => console.error('Background sync updates:', error));
    return () => {
      active = false;
      void subscription.then(stop => stop(), () => undefined);
    };
  }, [onBackgroundSync, read]);
  useEffect(() => {
    const wake = () => { void refresh(); };
    // A hidden window has no focus: WebView2 keeps `visibilityState` "visible" for it, so that says nothing.
    const timer = setInterval(() => { if (document.hasFocus()) wake(); }, REFRESH_MS);
    window.addEventListener('focus', wake);
    const stopShown = window_.onShown(wake);
    return () => { clearInterval(timer); window.removeEventListener('focus', wake); stopShown(); };
  }, [refresh, window_]);

  const value = useMemo<RegistryState>(() => ({ snapshot, backgroundSync, fileOperations, request, reload, adopt, error }), [snapshot, backgroundSync, fileOperations, request, reload, adopt, error]);
  return <RegistryContext.Provider value={value}>{children}</RegistryContext.Provider>;
}
