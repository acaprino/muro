import * as React from 'react';
import { ConfirmDialog } from '@acaprino/sigrid/components';
import { useNotify } from '@acaprino/imago';
import { harnessNames, text } from '../../../model.ts';
import { message } from '../../../words.ts';
import { exporterUpgrade, rebuildPayload } from './jobs.ts';
import { useJobs } from './useJobs.tsx';

export interface RebuildTarget {
  project?: { name?: string };
  plugin?: { name?: string };
  digest: string;
  built_with_muro?: string | null;
  muro_version?: string | null;
  export_harnesses?: readonly string[];
}

export interface RebuildDialogProps {
  id: string;
  info: RebuildTarget;
  open: boolean;
  onOpenChange(open: boolean): void;
}

/** Rebuild: the installed Muro builds the same package again (`rebuild_project`), with no AI run and no cost, so the file gets the builds of every harness this Muro knows (an older
 * Muro made it without the ones it learned since). The version moves by a patch, which a harness needs to take the new build: that is not taken back from here, so it is asked first.
 * The run's card says how it went; a refusal (another run goes, the file changed) is a notice, and nothing started. */
export function RebuildDialog({ id, info, open, onOpenChange }: RebuildDialogProps) {
  const jobs = useJobs();
  const notify = useNotify();
  const [busy, setBusy] = React.useState(false);
  const name = text(info.project?.name) || text(info.plugin?.name) || id;
  const upgrade = exporterUpgrade(info);
  const missing = upgrade.missing.map(h => harnessNames[h] ?? h);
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
  const versionDetail = upgrade.current
    ? ` with Muro ${upgrade.current}${upgrade.builtWith && upgrade.builtWith !== upgrade.current ? ` (currently Muro ${upgrade.builtWith})` : ''}`
    : ' with this version of Muro';
  return (
    <ConfirmDialog
      open={open}
      onOpenChange={next => { if (!busy) onOpenChange(next); }}
      title={`Rebuild ${name}?`}
      description={`Re-exports the same harmonized package${versionDetail}: no AI run, no cost.${missing.length ? ` Adds builds for ${missing.join(', ')}.` : ''} The version goes up by a patch, so your harnesses take the new build.`}
      confirmLabel="Rebuild (no AI)"
      destructive={false}
      busy={busy}
      onConfirm={() => void rebuild()}
    />
  );
}
