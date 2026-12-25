import { useState } from 'react';
import { AppIcon, CloudMark } from '../parts/app-icon';
import { Button } from '../parts/button';
import { Check } from '../parts/choice';
import { Dialog } from '../parts/dialog';
import { Note } from '../parts/panel';
import type { CleanupApp } from '../service/types';
import { remove } from '../state/clean';
import { set, useApp, useTexts } from '../state/store';

const close = () => { set({ dialog: null }); };

/** The last question before something that cannot be undone. The list is exactly what would leave. */
export function CleanDialog() {
  const { t } = useTexts();
  const apps = useApp(({ clean }) => clean.queue);
  const complete = useApp((state) => state.fullBackup);
  const [sure, setSure] = useState(false);
  const n = apps.length;
  const offloaded = apps.filter((app) => app.offloaded).length;
  const kept = apps.filter(({ protection }) => protection !== null);
  const seen = apps.filter(({ widgets }) => widgets > 0);
  const names = (some: CleanupApp[]) => some.map(({ name }) => name).join(', ');
  return (
    <Dialog
      title={t('clean.dT', { n })} onClose={close}
      foot={(
        <>
          <Check className="big" on={sure} onChange={setSure}>{t('clean.dC', { n })}</Check>
          <Button onClick={close} data-autofocus>{t('g.cancel')}</Button>
          <Button kind="danger" icon="trash" disabled={!sure} onClick={() => void remove()}>{t('clean.dGo', { n })}</Button>
        </>
      )}
    >
      <p className="lead">{t('clean.dS', { n })}</p>
      <div className="dlg-apps">
        {apps.map(({ bundleId, name, offloaded: away }) => <span key={bundleId}><AppIcon id={bundleId} />{name}{away && <CloudMark />}</span>)}
      </div>
      {offloaded > 0 && <Note icon="cloud-arrow-down">{t('clean.dCloud', { n: offloaded })}</Note>}
      {seen.length > 0 && <Note icon="squares-four">{t('clean.dWd', { n: seen.length, a: names(seen) })}</Note>}
      {kept.length > 0 && <Note icon="shield-check" tone="danger">{t('clean.dProt', { n: kept.length, a: names(kept) })}</Note>}
      {!complete && <Note icon="warning" tone="warn">{t('clean.nobackup')}</Note>}
    </Dialog>
  );
}
