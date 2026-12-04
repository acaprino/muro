import type { CheckProgress, Transport } from './types.ts';

/** Requests that can run during a registry check or apply. The native shell allows the same
 * operations through its sync gate. File and folder pickers are handled by the shell itself. */
export const ALONE: readonly string[] = [
  'autostart', 'cancel_job', 'cancel_simulation', 'create_project', 'discover',
  'edit_project', 'env_present', 'extract_project', 'jobs', 'mcp_status', 'models',
  'open_folder', 'pick_file', 'pick_folder', 'project', 'project_job', 'project_updates',
  'projects', 'rebuild_project', 'release_project', 'set_autostart', 'simulate', 'snapshot', 'status',
];

/** The page's requests wait for each other, in the order they were made. The service takes its registry lock without waiting
 * and refuses a second request that arrives meanwhile ("Registry is busy"), and the page sends such a pair by itself: `adopt`
 * plans in the background after a save while the step that saved goes on with its next request. An action in `alone` does not
 * take that lock (`discover` runs Mukade and can last a minute): it is sent at once, waits for nobody and holds nobody back.
 * A request that fails reaches its own caller only; the ones behind it still go. */
export function serial(send: Transport, alone: readonly string[] = []): Transport {
  let tail: Promise<unknown> = Promise.resolve();
  return <T>(action: string, payload?: Record<string, unknown>, onProgress?: (event: CheckProgress) => void): Promise<T> => {
    if (alone.includes(action)) return send<T>(action, payload, onProgress);
    const sent = tail.then(() => send<T>(action, payload, onProgress));
    tail = sent.catch(() => undefined);
    return sent;
  };
}
