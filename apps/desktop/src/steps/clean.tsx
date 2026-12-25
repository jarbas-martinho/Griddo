import { type ReactNode, useEffect, useRef } from 'react';
import { useShallow } from 'zustand/react/shallow';
import { AppIcon, CloudMark } from '../parts/app-icon';
import { Button } from '../parts/button';
import { Check } from '../parts/choice';
import { cx } from '../parts/cx';
import { Icon } from '../parts/icon';
import { Note, Sheet } from '../parts/panel';
import { ServiceError } from '../service';
import type { CleanupApp, Fate } from '../service/types';
import {
  chosen, finishCleaning, include, isUnsettled, prepareRemoval, protectedIdle, sortBy, sorted, stopRemoval, toggle, totalBytes,
} from '../state/clean';
import { go } from '../state/navigation';
import { outcome } from '../state/outcome';
import { type Clean, type CleanSort, useApp, useTexts } from '../state/store';
import { NeedIphone } from './need-iphone';
import { WeekPick } from './week-pick';

/** What becomes of an app of the list while the others are being removed. */
type Turn = 'waiting' | 'now' | Fate['type'];

function turnOf({ step, result }: Clean, bundleId: string, place: number): Turn {
  if (result) return result.apps.find((app) => app.bundleId === bundleId)?.fate.type ?? 'unknown';
  // What left is only known when the apps are listed again, in the end.
  return step?.type === 'removing' && place + 1 === step.number ? 'now' : 'waiting';
}

function TurnMark({ turn }: { turn: Turn }) {
  return (
    <span className="run-dot">
      {turn === 'removed' && <Icon name="check" size={13} />}
      {turn === 'now' && <span className="spin" />}
      {turn === 'unknown' && <Icon name="question" size={13} />}
    </span>
  );
}

interface RowProps {
  app: CleanupApp;
  /** The largest one, which fills the bar. */
  most: number;
  on: boolean;
  /** `null` while the person still chooses. */
  turn: Turn | null;
}

function Row({ app, most, on, turn }: RowProps) {
  const { t, size, ago } = useTexts();
  const box = useRef<HTMLDivElement>(null);
  // The person may want to stop at the app of the moment, and the list may be longer than the window.
  useEffect(() => { if (turn === 'now') box.current?.scrollIntoView({ block: 'nearest' }); }, [turn]);
  const { bundleId, name, subject, protection, offloaded, widgets, lastUse } = app;
  const loose = useApp(({ home }) => home?.library.some((one) => one.bundleId === bundleId) ?? false);
  const marked = useApp(({ usage }) => usage.marks[bundleId] === 'no');
  // Nothing suggests it: it is here because the person asked. A protected one says so with the shield.
  const listed = app.suggestion === null && !protection;
  const bytes = totalBytes([app]);
  const last = turn === 'removed' ? t('clean.gone')
    : turn === 'stillThere' || turn === 'notTried' ? t('clean.stays')
      : turn === 'unknown' ? t('clean.unsure')
        : marked ? t('clean.marked') : ago(lastUse);
  return (
    <div ref={box} role="row" className={cx('tr', !on && 'is-unsel', turn === 'removed' && 'is-gone', turn === 'now' && 'is-now')}>
      <span role="cell">{turn ? <TurnMark turn={turn} /> : <Check on={on} label={name} onChange={(yes) => { toggle([bundleId], yes); }} />}</span>
      <span role="cell" className="td-app">
        <AppIcon id={bundleId} />
        <span className="td-name">
          <b>{name}{offloaded && <CloudMark />}</b>
          {(listed || loose) && !turn && <i>{t(listed ? 'clean.listed' : 'clean.tagLib')}</i>}
          {widgets > 0 && !turn && <i>{t('clean.tagWd', { n: widgets })}</i>}
        </span>
        {protection && <span className="td-prot" title={t('clean.added')}><Icon name="shield-check" weight="fill" size={15} /><span className="sr">{t('clean.added')}</span></span>}
      </span>
      <span role="cell" className="td-cat">{subject}</span>
      <span role="cell" className="td-size"><i style={{ '--part': bytes / most }} /><b>{size(bytes)}</b></span>
      <span role="cell" className="td-last">{last}</span>
    </div>
  );
}

function Heading({ column, className, locked }: { column: CleanSort; className?: string; locked: boolean }) {
  const { t } = useTexts();
  const { sort, down } = useApp(({ clean }) => clean);
  const here = sort === column;
  const names = { name: t('clean.h.app'), subject: t('clean.h.cat'), size: t('clean.h.size'), last: t('clean.h.last') };
  return (
    <span role="columnheader" className={className} aria-sort={here ? (down ? 'descending' : 'ascending') : 'none'}>
      <button type="button" className={cx('th', here && !locked && 'is-on')} disabled={locked} onClick={() => { sortBy(column); }}>
        {names[column]}<Icon name={here && !down ? 'caret-up' : 'caret-down'} size={12} />
      </button>
    </span>
  );
}

/** A box for many apps at once. */
function CheckMany({ apps, on, label }: { apps: CleanupApp[]; on: string[]; label: string }) {
  const ids = apps.map(({ bundleId }) => bundleId);
  const count = ids.filter((id) => on.includes(id)).length;
  return <Check label={label} on={count === ids.length} mixed={count > 0 && count < ids.length} onChange={(yes) => { toggle(ids, yes); }} />;
}

function Table({ apps, locked }: { apps: CleanupApp[]; locked: boolean }) {
  const { t } = useTexts();
  const clean = useApp((state) => state.clean);
  const on = useApp(useShallow((state) => chosen(state).map(({ bundleId }) => bundleId)));
  const most = Math.max(...apps.map((app) => totalBytes([app])), 1);
  const away = apps.filter(({ offloaded }) => offloaded);
  const row = (app: CleanupApp) => (
    <Row
      key={app.bundleId} app={app} most={most} on={locked || on.includes(app.bundleId)}
      turn={locked ? turnOf(clean, app.bundleId, apps.indexOf(app)) : null}
    />
  );
  return (
    <div role="table" aria-label={t('nav.clean')}>
      <div role="row" className="tr thead">
        <span role="columnheader">{locked ? <span className="sr">{t('clean.h.st')}</span> : <CheckMany apps={apps} on={on} label={t('clean.all')} />}</span>
        <Heading column="name" locked={locked} />
        <Heading column="subject" className="td-cat" locked={locked} />
        <Heading column="size" className="td-size" locked={locked} />
        <Heading column="last" locked={locked} />
      </div>
      {apps.filter(({ offloaded }) => !offloaded).map(row)}
      {away.length > 0 && (
        <div role="row" className="tr tr-group">
          <span role="cell">{!locked && <CheckMany apps={away} on={on} label={t('clean.cloudAll')} />}</span>
          <div role="cell" aria-colspan={4}><b><Icon name="cloud-arrow-down" size={17} />{t('clean.cloudT')}</b><p>{t('clean.cloudS')}</p></div>
        </div>
      )}
      {away.map(row)}
    </div>
  );
}

/** What looks idle and is of a kind that Griddo never suggests. The person may still put it on the list. */
function Protected() {
  const { t, ago } = useTexts();
  const apps = useApp(useShallow(protectedIdle));
  const heading = useRef<HTMLHeadingElement>(null);
  if (!apps.length) return null;
  const add = (bundleId: string) => {
    include(bundleId);
    // The button that was used is gone, and the next app must not go to the list with one more press of the key.
    heading.current?.focus({ preventScroll: true });
  };
  return (
    <div className="prot">
      <h2 ref={heading} tabIndex={-1}><Icon name="shield-check" weight="fill" size={17} />{t('clean.protT')}</h2>
      <p>{t('clean.protS')}</p>
      <div>
        {apps.map(({ bundleId, name, protection, lastUse }) => (
          <div key={bundleId} className="prot-item">
            <AppIcon id={bundleId} />
            <span><b>{name}</b><i>{protection && `${t(`prot.${protection}`)}, `}{ago(lastUse)}</i></span>
            <button type="button" className="link" aria-label={t('clean.addA', { a: name })} onClick={() => { add(bundleId); }}>{t('clean.add')}</button>
          </div>
        ))}
      </div>
    </div>
  );
}

/** The storage of the iPhone: what is used, what leaves or left, and what is free. */
function Space({ gain, freed }: { gain: number; freed: boolean }) {
  const { t, size } = useTexts();
  const before = useApp(({ clean }) => clean.space);
  const now = useApp((state) => state.condition);
  const { totalBytes: total = null, freeBytes: free = null } = (freed ? before : now) ?? {};
  if (!total || free === null) return null;
  const part = (bytes: number) => ({ width: `${Math.max(0, bytes / total) * 100}%` });
  const name = t(freed ? 'clean.freedK' : 'clean.gain');
  return (
    <>
      <div className="store" role="img" aria-label={`${name}: ${size(gain)}`}>
        <span style={part(total - free - gain)} /><span className={freed ? 'is-freed' : 'is-gain'} style={part(gain)} />
      </div>
      <div className="store-key">
        <span><i />{t('clean.used')}</span>
        <span className={freed ? 'k-freed' : 'k-gain'}><i />{name}</span>
        <span className="k-free"><i />{t('clean.left')}</span>
      </div>
    </>
  );
}

function Total({ apps, freed }: { apps: CleanupApp[]; freed: boolean }) {
  const { t, size } = useTexts();
  // The removal has the iPhone for itself.
  const measuring = useApp((state) => state.measuring && state.clean.state === 'list');
  const gain = totalBytes(apps);
  const unknown = apps.filter(({ dataBytes }) => dataBytes === null).length;
  return (
    <>
      <div className="big-num"><b>{size(gain)}</b><span>{t(freed ? 'clean.freed' : 'clean.free')}</span></div>
      <Space gain={gain} freed={freed} />
      {unknown > 0 && <p className="small">{t(measuring ? 'clean.measuring' : 'clean.unmeasured', { n: unknown })}</p>}
    </>
  );
}

const next = (text: string) => <Button kind="ink" size="lg" icon="squares-four" onClick={() => { go('screens'); }}>{text}</Button>;

function Paper({ locked, children }: { locked: boolean; children: ReactNode }) {
  const { t } = useTexts();
  return (
    <main className="stage is-pad">
      <div className="paper table-paper"><header><span>{t('clean.since')}</span><WeekPick label={t('clean.since')} disabled={locked} /></header>{children}</div>
    </main>
  );
}

/** While the apps leave, and after it. */
function Removal() {
  const texts = useTexts();
  const { t } = texts;
  const clean = useApp((state) => state.clean);
  const { queue, step, stopping, result } = clean;
  const open = useApp(({ link }) => link.type === 'open');
  const unsettled = useApp(isUnsettled);
  // With the cable back, there is nothing left to plug in.
  const stoppedBy = open && result?.stoppedBy === 'device.disconnected' ? null : result?.stoppedBy;
  const gone = queue.filter((app, place) => turnOf(clean, app.bundleId, place) === 'removed');
  const ended = result && outcome(result, texts);
  const title = ended ? ended.title
    : step?.type === 'checking' ? t('clean.checkT')
      : step?.type === 'removing' ? t('clean.runT', { i: step.number, n: step.total }) : t('clean.copyT');
  const lead = ended ? ended.lead : t(step?.type === 'checking' ? 'clean.checkS' : 'clean.runS');
  const back = gone.length < queue.length && !unsettled && <Button kind="ghost" size="lg" onClick={finishCleaning}>{t('clean.list')}</Button>;
  return (
    <>
      <Paper locked><div className="table"><Table apps={queue} locked /></div></Paper>
      <Sheet
        label={t('nav.clean')} title={title} lead={lead}
        foot={result ? <>{next(t('clean.next'))}{back}</> : (
          <Button size="lg" icon="hand-palm" disabled={stopping || step?.type === 'checking'} onClick={() => void stopRemoval()}>
            {t(stopping ? 'clean.stopping' : 'clean.stop')}
          </Button>
        )}
      >
        {stoppedBy && <Note icon="warning" tone="danger" title={t('clean.brokeT')}>{texts.failure(new ServiceError({ code: stoppedBy, detail: '' }))}</Note>}
        {/* What was freed is only known in the end, and what will be only as long as nobody asks to stop. */}
        {(ended ? !ended.unsure : !stopping) && <Total apps={ended ? gone : queue} freed={ended !== null} />}
        {result && !result.home && <Note icon="plugs" tone="warn">{t('clean.lost')}</Note>}
        {gone.length > 0 && result && <p className="small">{t('clean.back')}</p>}
      </Sheet>
    </>
  );
}

/** What may leave, for the person to choose. */
function List() {
  const texts = useTexts();
  const { t } = texts;
  const here = useApp(({ home }) => home !== null);
  const open = useApp(({ link }) => link.type === 'open');
  const loading = useApp(({ apps }) => apps === null);
  const known = useApp(({ apps }) => apps?.some(({ lastUse }) => lastUse !== null) ?? false);
  const apps = useApp(useShallow(sorted));
  const leaving = useApp(useShallow(chosen));
  const problem = useApp(({ clean }) => clean.problem);
  const complete = useApp((state) => state.fullBackup);
  const days = useApp(({ settings }) => settings.cleanup.unusedDays);
  const idle = useApp((state) => protectedIdle(state).length > 0);
  const w = Math.round(days / 7);
  const ready = known || apps.length > 0;
  const allIdle = apps.every(({ idle: why }) => why !== null && why.type !== 'offloaded');
  const skip = <Button kind="ghost" size="lg" onClick={() => { go('screens'); }}>{t('clean.skip')}</Button>;

  if (!here || loading || !ready) {
    const waiting = here && loading;
    return (
      <>
        <Paper locked={waiting}>
          <div className="empty">{waiting ? <span className="spin" /> : <Icon name="clock" weight="regular" size={40} />}{!waiting && <p>{t('clean.nodate')}</p>}</div>
        </Paper>
        <Sheet
          label={t('nav.clean')} title={t(waiting ? 'clean.loading' : 'nav.clean')} lead={waiting ? undefined : t('clean.nodate')}
          foot={waiting ? skip : <><Button kind="ink" size="lg" icon="clock" onClick={() => { go('usage'); }}>{t('clean.nodateCta')}</Button>{skip}</>}
        >
          {!here && <NeedIphone />}
        </Sheet>
      </>
    );
  }
  return (
    <>
      <Paper locked={false}>
        <div className="table">
          {apps.length > 0 && <Table apps={apps} locked={false} />}
          {!apps.length && !idle && <div className="empty"><Icon name="check" size={40} /><p>{t('clean.none')}</p></div>}
          <Protected />
        </div>
      </Paper>
      <Sheet
        label={t('nav.clean')} title={apps.length ? t(allIdle ? 'clean.title' : 'clean.titleM', { n: apps.length, w }) : t('clean.none')} lead={t(leaving.length ? 'clean.sub' : apps.length ? 'clean.subNone' : 'clean.noneS')}
        foot={!apps.length ? next(t('clean.next')) : (
          <>
            {leaving.length > 0 && (
              <Button kind="danger-line" size="lg" icon="trash" disabled={!open} onClick={() => void prepareRemoval()}>{t('clean.cta', { n: leaving.length })}</Button>
            )}
            {skip}
          </>
        )}
      >
        {problem && <Note icon="warning" tone="danger">{texts.failure(problem)}</Note>}
        {apps.length > 0 && <Total apps={leaving} freed={false} />}
        {!known && <Note icon="clock">{t('clean.nodate')} <button type="button" className="link" onClick={() => { go('usage'); }}>{t('clean.nodateCta')}</button></Note>}
        {!complete && leaving.length > 0 && (
          <Note icon="warning" tone="warn">
            {t('clean.nobackup')} <button type="button" className="link" onClick={() => { go('copy'); }}>{t('clean.nobackupCta')}</button>
          </Note>
        )}
      </Sheet>
    </>
  );
}

export function CleanStep() {
  return useApp(({ clean }) => clean.state) === 'list' ? <List /> : <Removal />;
}
