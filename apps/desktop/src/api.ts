import { Channel, invoke } from '@tauri-apps/api/core';
import type { CheckProgress, Transport } from './types.ts';
import type { BackgroundSync } from './state/registry.tsx';

export const request: Transport = (action, payload = {}, onProgress) => {
  if (!onProgress) return invoke('request', { action, payload });
  const channel = new Channel<CheckProgress>();
  channel.onmessage = onProgress;
  return invoke('request', { action, payload, onProgress: channel });
};

export async function onBackgroundSync(update: (phase: BackgroundSync) => void): Promise<() => void> {
  const channel = new Channel<BackgroundSync>();
  let first = true;
  channel.onmessage = phase => {
    if (!first || phase !== 'idle') update(phase);
    first = false;
  };
  await invoke('request', { action: 'background_sync', payload: {}, onProgress: channel });
  return () => { channel.onmessage = () => undefined; };
}
