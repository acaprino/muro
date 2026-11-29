import * as React from 'react';
import { ConfirmDialog } from '@acaprino/sigrid/components';
import { useNotify } from '@acaprino/imago';
import { harnessNames } from '../../../model.ts';
import { message } from '../../../words.ts';
import { missingBuilds, rebuildPayload } from './jobs.ts';
import { projectName } from './HarmonizeDialog.tsx';
import type { ChangeDialogProps } from './HarmonizeDialog.tsx';
import { useJobs } from './useJobs.tsx';

/** Rebuild: the installed Muro builds the same package again (`rebuild_project`), with no AI run and no cost, so the file gets the builds of every harness this Muro knows (an older
 * Muro made it without the ones it learned since). The version moves by a patch, which a harness needs to take the new build: that is not taken back from here, so it is asked first.
 * The run's card says how it went; a refusal (another run goes, the file changed) is a notice, and nothing started. */
export function RebuildDialog({ id, info, open, onOpenChange }: ChangeDialogProps) {
  const jobs = useJobs();
  const notify = useNotify();
  const [busy, setBusy] = React.useState(false);
  const name = projectName(info, id);
  const missing = missingBuilds(info.export_harnesses).map(h => harnessNames[h] ?? h);
  async function rebuild(): Promise<void> {
    setBusy(true);
    try {
      await jobs.start('rebuild_project', rebuildPayload(id, info.digest));
      onOpenChange(false);
    } catch (e) {
      notify(message(e), { kind: 'error' });
    } finally {
      setBusy(false);
    }
  }
  return (
    <ConfirmDialog
      open={open}
      onOpenChange={next => { if (!busy) onOpenChange(next); }}
      title={`Rebuild ${name}?`}
      description={`Muro builds the same package again with this version of Muro: no AI run, no cost.${missing.length ? ` It adds the build for ${missing.join(', ')}.` : ''} The version goes up by a patch, so your harnesses take the new build.`}
      confirmLabel="Rebuild"
      destructive={false}
      busy={busy}
      onConfirm={() => void rebuild()}
    />
  );
}
