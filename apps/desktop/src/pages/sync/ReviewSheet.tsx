// The review sheet: what a plan would change, harness by harness, each operation with its reason, and what is not ready yet. A port of the Imago window's
// `reviewSheet` (sheets.ts of commit 5e33a82) on Sigrid's dialog, as a side panel (`drawer`): its title and its buttons stay in place while a long list scrolls
// between them, at any height of the window, and the table stays in view beside it. It shows the sheet useSync holds (`review`: the whole plan, the plan of one harness, or a
// reinstall someone else planned) and asks useSync to apply it; it sends nothing itself.
// - With blockers, Apply still applies what is ready (`allow_blocked`): each item left out says so, and the notice afterwards counts them.
// - Removals are applied only through the main button, which names them (model.ts `removalLabel`: "Apply and uninstall 6 plugins", "Apply and clear 25 records
//   without files", "Apply, uninstall 6 and clear 25 without files") and sends their number; "Apply without uninstalling" leaves them out. A plan of removals only
//   has no such button. With removals the focus starts on Cancel; without, on Apply. The button that uninstalls is the destructive one, never the accent.
// - Confirming closes the sheet. Sync tracks the operation and reports its result from any page.
import * as React from 'react';
import { focusContent } from '@acaprino/imago';
import { Badge, Button, Cluster, Column, Heading, Icon, Text } from '@acaprino/sigrid/primitives';
import { Dialog } from '@acaprino/sigrid/components';
import type { Operation, Review } from '../../types.ts';
import { removalLabel, removals, replacementCount } from '../../model.ts';
import { plural } from '../../words.ts';
import { useRegistry } from '../../state/registry.tsx';
import { RefusalLine } from '../project/write/HarmonizeDialog.tsx';
import { useSync } from './useSync.tsx';
import { reasonOf, WARNINGS_TITLE, type Choice } from './words.ts';

const KINDS: Record<string, string> = { install: 'Install', update: 'Update', reinstall: 'Reinstall', activate: 'Activate', remove: 'Remove', 'remove-marketplace': 'Remove' };
const kindOf = (o: Operation): string => o.replaces_existing ? 'Replace' : KINDS[o.kind] ?? o.kind;
/** What an operation changes: a plugin by its name; a marketplace the harness cannot load, said as such. */
const subjectOf = (o: Operation): string => (o.kind === 'remove-marketplace' ? `The broken marketplace ${o.name}` : o.name);
/** The versions an operation moves between, whether the entry it removes has its files, and why the service planned it. */
const detailOf = (o: Operation): string => {
  if (o.kind === 'remove-marketplace') return [o.reason, o.plugins?.length ? `With it: ${o.plugins.join(', ')}` : ''].filter(Boolean).join(' · ');
  const versions = o.kind === 'remove' ? o.from_version : (o.kind === 'update' || o.replaces_existing)
    ? ((o.from_version || o.to_version) ? `${o.from_version || 'Version unknown'} → ${o.to_version}` : '') : o.to_version;
  return [versions, o.present === false ? 'files missing' : '', reasonOf(o)].filter(Boolean).join(' · ');
};
/** What the removals of a plan do, beside its buttons. */
const removalNote = ({ uninstall, missing }: { uninstall: number; missing: number }): string =>
  uninstall && missing ? `${plural(uninstall, 'plugin')} will be uninstalled and ${plural(missing, 'record')} without files cleared.`
    : missing ? `${plural(missing, 'record')} without files will be cleared.`
      : `${plural(uninstall, 'plugin')} will be uninstalled.`;

export function ReviewSheet() {
  const { snapshot } = useRegistry();
  const sync = useSync();
  const uid = React.useId();
  // The last sheet shown: the dialog stays mounted, closed, after it, so focus goes back to where it was opened from.
  const last = React.useRef<Review | null>(null);
  const confirmed = React.useRef<Review | null>(null);
  if (sync.review) last.current = sync.review;
  const review = sync.review ?? last.current;
  if (!review) return null;

  const plan = review.plan, ops = plan.operations, gone = removals(plan);
  const replacements = replacementCount(plan);
  const needsConfirmation = gone.total + replacements;
  const targets = snapshot?.registry.targets ?? [];
  const scope = review.target_id ? targets.find(t => t.id === review.target_id)?.name ?? 'this harness' : null;
  const plugin = review.plugin_id ? snapshot?.registry.plugins.find(p => p.id === review.plugin_id)?.name ?? review.plugin_id : null;
  // The operations harness by harness, in the order the plan holds them.
  const groups: { id: string; name: string; ops: Operation[] }[] = [];
  for (const o of ops) {
    let group = groups.find(g => g.id === o.target_id);
    if (!group) {
      group = { id: o.target_id, name: targets.find(t => t.id === o.target_id)?.name ?? o.target_id, ops: [] };
      groups.push(group);
    }
    group.ops.push(o);
  }

  const apply = (choice: Choice): void => {
    confirmed.current = review;
    void sync.apply({ choice });
  };
  let confirmLabel = removalLabel(plan);
  if (replacements) {
    const copies = plural(replacements, 'installed copy', 'installed copies');
    if (gone.total) confirmLabel = `${confirmLabel} and replace ${copies}`;
    else confirmLabel = `${replacements === ops.length ? 'Replace' : 'Apply and replace'} ${copies}`;
  }
  if (plugin && ops.length === 1) confirmLabel = `${kindOf(ops[0]!)} ${plugin}`;
  const footer = (
    // Three buttons whose words count what they do: they wrap where the panel has no room for them on one line.
    <Cluster justify="end">
      <Button variant="outline" onClick={() => sync.closeReview()}>{ops.length ? 'Cancel' : 'Close'}</Button>
      {needsConfirmation > 0 && ops.length > needsConfirmation ? (
        <Button variant="outline" disabled={sync.busy} onClick={() => apply('skip')}>
          {replacements ? 'Apply other changes' : 'Apply without uninstalling'}
        </Button>
      ) : null}
      {ops.length ? (
        <Button
          variant={gone.uninstall > 0 ? 'destructive' : 'default'}
          autoFocus={needsConfirmation === 0}
          data-autofocus={needsConfirmation === 0 ? '' : undefined}
          disabled={sync.busy}
          onClick={() => apply('confirm')}
        >
          {confirmLabel}
        </Button>
      ) : null}
    </Cluster>
  );

  return (
    <Dialog
      drawer
      open={sync.review !== null}
      onOpenChange={open => { if (!open) sync.closeReview(); }}
      onCloseAutoFocus={event => {
        if (confirmed.current === review) {
          confirmed.current = null;
          event.preventDefault();
          focusContent();
        }
      }}
      title={plugin ? (scope ? `Review ${plugin} on ${scope}` : `Reinstall ${plugin}`) : scope ? `Sync ${scope}` : 'Review changes'}
      description={plugin ? 'Review the changes for this plugin before applying.' : `${scope ? 'Only the changes of this harness. ' : ''}Nothing changes until you apply.`}
      footer={footer}
    >
      <Column gap="lg" data-review-sheet="">
        {review.refusal ? <RefusalLine>{review.refusal}</RefusalLine> : null}
        {groups.map((g, i) => (
          <Column key={g.id} as="section" aria-labelledby={`${uid}-group-${i}`}>
            <Heading size="small" id={`${uid}-group-${i}`}>{g.name}</Heading>
            <Column as="ul" gap="md">
              {g.ops.map((o, k) => (
                <Cluster key={`${o.plugin_id}-${o.kind}-${k}`} as="li" data-operation={o.kind} gap="md" align="start" wrap={false}>
                  <Badge tone={o.kind === 'remove' || o.kind === 'remove-marketplace' ? 'danger' : o.replaces_existing ? 'warning' : 'info'}>{kindOf(o)}</Badge>
                  <Column gap="xs">
                    <Text variant="strong" truncate>{subjectOf(o)}</Text>
                    <Text variant="note" pre>{detailOf(o)}</Text>
                  </Column>
                </Cluster>
              ))}
            </Column>
          </Column>
        ))}
        {ops.length ? null : <Text as="p" variant="muted">No change is ready to apply.</Text>}
        {plan.blockers.length > 0 ? (
          <Column as="section" aria-labelledby={`${uid}-blockers`}>
            <Heading size="small" id={`${uid}-blockers`} icon={<Icon name="alert" />}>Not ready yet</Heading>
            <Column as="ul" gap="md">
              {plan.blockers.map((b, k) => (
                <Column key={k} as="li" gap="xs">
                  <Text variant="strong" pre>{b}</Text>
                  <Text variant="note">It is left out of this sync.</Text>
                </Column>
              ))}
            </Column>
          </Column>
        ) : null}
        {(plan.warnings?.length ?? 0) > 0 ? (
          <Column as="section" aria-labelledby={`${uid}-warnings`}>
            <Heading size="small" id={`${uid}-warnings`} icon={<Icon name="alert" />}>{WARNINGS_TITLE}</Heading>
            <Column as="ul" gap="sm">
              {(plan.warnings ?? []).map((warning, k) => (
                <Column key={k} as="li" gap="xs">
                  <Text pre>{warning}</Text>
                </Column>
              ))}
            </Column>
          </Column>
        ) : null}
        {gone.total > 0 ? <Text variant="note" as="p">{removalNote(gone)}</Text> : null}
      </Column>
    </Dialog>
  );
}
