import type { ReactNode } from 'react';
import { Button } from '../parts/button';
import { cx } from '../parts/cx';
import { Icon } from '../parts/icon';
import { Sheet } from '../parts/panel';
import { stopReading } from '../state/contacts';
import { useApp, useTexts } from '../state/store';

/** The steps of something that takes a while. The ones after the one of now say nothing yet. */
export function StepList({ steps, now }: { steps: readonly (readonly [name: string, about: ReactNode])[]; now: number }) {
  return (
    <ol className="checks">
      {steps.map(([name, about], place) => (
        <li key={name} className={cx(place < now && 'is-ok', place === now && 'is-now')} aria-current={place === now ? 'step' : undefined}>
          <span className="ck">{place < now ? <Icon name="check" size={14} /> : place === now && <span className="spin" />}</span>
          <span><b>{name}</b>{place <= now && about}</span>
        </li>
      ))}
    </ol>
  );
}

/** While the account is being read. Nothing changes in it. */
export function Reading() {
  const { t, number } = useTexts();
  const { step, email } = useApp(({ contacts }) => contacts);
  const isLooking = step?.type === 'looking';
  const [done, total] = step?.type === 'reading' ? [step.number, step.total] : isLooking ? [1, 1] : [0, 0];
  const count = step?.type === 'reading' ? t('ct.read.count', { a: number(done), b: number(total) }) : '';
  return (
    <>
      <main className="stage is-pad">
        <div className="paper load">
          <h2>{t(isLooking ? 'ct.read.look' : 'ct.read.t')}</h2>
          <p>{count || t('ct.read.lookS')}</p>
          <div className="meter" role="progressbar" aria-label={t('ct.read.t')} aria-valuemin={0} aria-valuemax={total || undefined} aria-valuenow={total ? done : undefined}>
            <i style={{ '--part': total ? done / total : 0 }} />
          </div>
        </div>
      </main>
      <Sheet label={t('nav.contacts')} title={t('ct.read.sheet')} lead={t('ct.read.s')} foot={<Button kind="ghost" size="lg" onClick={stopReading}>{t('g.cancel')}</Button>}>
        <StepList now={isLooking ? 2 : 1} steps={[[t('ct.read.enter'), email], [t('ct.read.t'), count], [t('ct.read.look'), t('ct.read.lookS')]]} />
      </Sheet>
    </>
  );
}
