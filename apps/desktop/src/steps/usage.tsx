import { type ComponentProps, type DragEvent, type ReactNode, useEffect, useRef, useState } from 'react';
import { useShallow } from 'zustand/react/shallow';
import { AppIcon } from '../parts/app-icon';
import { Button, IconButton } from '../parts/button';
import { cx } from '../parts/cx';
import { Icon } from '../parts/icon';
import { Note, PathLine, Sheet } from '../parts/panel';
import type { CleanupApp, ItemView, Wishes } from '../service/types';
import { aiPlace } from '../state/ai';
import { watchPictures } from '../state/arriving';
import { go } from '../state/navigation';
import { set, useApp, useTexts } from '../state/store';
import {
  acceptReading, addPictures, answerByHand, answered, correct, FIRST_DAY, mark, morePictures, PICTURE_KINDS, readPictures, removePicture, stopReading,
  today, undated, wholeDate, wish,
} from '../state/usage';
import { AppPick, type Pickable } from './app-pick';
import { NeedIphone } from './need-iphone';
import { ProtectedApps } from './protected-apps';

/** Opens the files of the computer. */
function FileButton({ children, ...rest }: ComponentProps<typeof Button>) {
  const input = useRef<HTMLInputElement>(null);
  return (
    <>
      <input
        ref={input} type="file" hidden multiple accept={PICTURE_KINDS.join()}
        onChange={({ target }) => {
          void addPictures(target.files ?? []);
          // The same file has to count as a new choice later.
          target.value = '';
        }}
      />
      <Button {...rest} onClick={() => { input.current?.click(); }}>{children}</Button>
    </>
  );
}

/** A place where files can be dropped. */
function DropArea({ className, children }: { className: string; children: ReactNode }) {
  const [over, setOver] = useState(false);
  const onDrop = (event: DragEvent) => {
    event.preventDefault();
    setOver(false);
    void addPictures(event.dataTransfer.files);
  };
  return (
    <div
      className={cx(className, over && 'is-over')} onDrop={onDrop} onDragEnter={() => { setOver(true); }}
      onDragOver={(event) => { event.preventDefault(); }}
      onDragLeave={({ currentTarget, relatedTarget }) => {
        if (!(relatedTarget instanceof Node) || !currentTarget.contains(relatedTarget)) setOver(false);
      }}
    >
      {children}
    </div>
  );
}

const ART = [1, 0, 2];
const ROWS = 5;

/** What a picture of the storage screen looks like, with the apps of this iPhone. */
function Art() {
  const { t } = useTexts();
  const apps = useApp((state) => state.apps);
  return (
    <div className="drop-art" aria-hidden="true">
      {ART.map((sheet) => (
        <div key={sheet} className="print">
          <div className="print-top"><i /><b>{t('usage.storage')}</b></div>
          {Array.from({ length: ROWS }, (_, row) => {
            const app = apps?.[sheet * ROWS + row];
            return <div key={row} className="print-row"><AppIcon id={app?.bundleId ?? null} /><b>{app?.name ?? '\u00a0'}</b><i className="bar" /><span className="bar" /></div>;
          })}
        </div>
      ))}
    </div>
  );
}

/** Who gets the pictures, before they are chosen. */
function WhoReads() {
  const { t } = useTexts();
  const ai = useApp((state) => state.ai);
  const choices = useApp(({ settings }) => settings.ai);
  if (!ai.ready) {
    return (
      <Note icon="key">
        {t('usage.needAi')}
        <div className="row"><Button size="sm" onClick={() => { set({ dialog: 'key' }); }}>{t('usage.setAi')}</Button></div>
      </Note>
    );
  }
  const { name, here } = aiPlace(ai, choices);
  return <Note icon={here ? 'shield-check' : 'paper-plane-tilt'} tone={here ? 'ok' : 'plain'}>{t(here ? 'usage.local' : 'usage.goes', { a: name })}</Note>;
}

function Start() {
  const { t } = useTexts();
  const missing = useApp(({ home }) => home === null);
  const { adding, watching } = useApp(({ usage }) => usage);
  const most = useApp(({ settings }) => settings.pictures.most);
  const skip = <Button kind="ghost" size="lg" onClick={() => { go('screens'); }}>{t('usage.skip')}</Button>;
  return (
    <>
      <main className="stage is-pad">
        <DropArea className="drop">
          <Art />
          <h2>{t(watching ? 'usage.cableT' : 'usage.dropT')}</h2>
          <p>{t(watching ? 'usage.cableS' : 'usage.dropS', { n: most })}</p>
          <div className="row">
            <FileButton kind="ink" icon="images" disabled={missing || adding}>{t('usage.pick')}</FileButton>
            <Button icon="hand-tap" disabled={missing} onClick={answerByHand}>{t('usage.byHand')}</Button>
          </div>
        </DropArea>
      </main>
      <Sheet label={t('nav.usage')} title={t('usage.title')} lead={t('usage.sub')} foot={skip}>
        {missing && <NeedIphone />}
        <div className="path-card"><PathLine text={t('usage.path')} /></div>
        <p className="small">{t('usage.tip')}</p>
        {watching && <Note icon="usb">{t('usage.cable')}</Note>}
        <WhoReads />
      </Sheet>
    </>
  );
}

function Pictures() {
  const texts = useTexts();
  const { t } = texts;
  const { pictures, adding, watching, state, problem } = useApp(({ usage }) => usage);
  const most = useApp(({ settings }) => settings.pictures.most);
  const ai = useApp((all) => all.ai);
  const choices = useApp(({ settings }) => settings.ai);
  const reading = state === 'reading';
  const n = pictures.length;
  const next = reading
    ? <Button size="lg" onClick={stopReading}><span className="spin" />{t('g.cancel')}</Button>
    : (
      <>
        <Button kind="ink" size="lg" icon="sparkle" disabled={adding} onClick={() => void readPictures()}>{t('usage.read', { n })}</Button>
        <Button kind="ghost" onClick={answerByHand}>{t('usage.byHand')}</Button>
      </>
    );
  return (
    <>
      <main className="stage is-scroll">
        <DropArea className="prints">
          {pictures.map(({ id, name, source }) => (
            <figure key={id} className={cx('print is-picture', reading && 'is-now')}>
              <img src={source} alt={name} />
              <figcaption title={name}>{name}</figcaption>
              {!reading && <IconButton icon="x" iconSize={14} label={t('usage.drop', { a: name })} onClick={() => { removePicture(id); }} />}
            </figure>
          ))}
          {!reading && n < most && <FileButton className="print is-add" icon="plus">{t('usage.more')}</FileButton>}
        </DropArea>
      </main>
      <Sheet
        label={t('nav.usage')} title={t(reading ? 'usage.reading' : 'usage.ready', { n })}
        lead={t(reading ? 'usage.readingS' : 'usage.readyS', { a: aiPlace(ai, choices).name })} foot={next}
      >
        {problem && <Note icon="warning" tone="danger">{texts.failure(problem)}</Note>}
        {!reading && watching && n < most && <Note icon="usb">{t('usage.cableNext')}</Note>}
        {!reading && <WhoReads />}
      </Sheet>
    </>
  );
}

/** The person is done with the field, and the date is the one that they meant. One without the year has no value, and is no date. */
function leaveDate(bundleId: string, { value, validity }: HTMLInputElement): void {
  const meant = wholeDate(value);
  if (validity.badInput || value !== (meant ?? '')) correct(bundleId, meant);
}

function CheckDates() {
  const { t } = useTexts();
  const read = useApp(({ usage }) => usage.read);
  const marks = useApp(({ usage }) => usage.marks);
  if (!read) return null;
  const { apps, unclear } = read;
  // Who already answered for an app is not asked about its date.
  const toCheck = apps.filter(({ bundleId }) => !(bundleId in marks));
  const nothing = toCheck.length ? null : t(apps.length ? 'usage.checkNone' : 'usage.noneRead');
  const back = <Button kind={apps.length ? 'ghost' : 'line'} size={apps.length ? undefined : 'lg'} onClick={morePictures}>{t('usage.back')}</Button>;
  return (
    <>
      <main className="stage is-scroll">
        <div className="paper answers">
          {nothing && <div className="empty"><Icon name={apps.length ? 'check' : 'question'} size={40} /><p>{nothing}</p></div>}
          <div className="answer-list">
            {toCheck.map(({ bundleId, name, lastUse }) => (
              <div key={bundleId} className="miss-row">
                <AppIcon id={bundleId} /><span className="miss-name"><b title={name}>{name}</b>{lastUse?.type === 'never' && <i>{t('d.never')}</i>}</span>
                <input
                  type="date" className="field" aria-label={t('usage.date', { a: name })} min={FIRST_DAY} max={today()}
                  value={lastUse?.type === 'on' ? lastUse.date : ''} onChange={(event) => { correct(bundleId, event.target.value || null); }}
                  onBlur={({ target }) => { leaveDate(bundleId, target); }}
                />
                <IconButton icon="x" iconSize={13} label={t('usage.noDate', { a: name })} disabled={!lastUse} onClick={() => { correct(bundleId, null); }} />
              </div>
            ))}
          </div>
        </div>
      </main>
      <Sheet
        label={t('nav.usage')} title={t('usage.check')} lead={nothing ?? t('usage.checkS', { n: toCheck.length })}
        foot={apps.length ? (
          <>
            <Button kind="ink" size="lg" icon={nothing ? undefined : 'check'} onClick={() => void acceptReading()}>{t(nothing ? 'usage.toAnswers' : 'usage.use')}</Button>
            {back}
          </>
        ) : back}
      >
        {unclear.length > 0 && (
          <Note icon="question" title={t('usage.unclear')}>
            <ul className="names">{unclear.map((name) => <li key={name}>{name}</li>)}</ul>
            {t('usage.unclearS')}
          </Note>
        )}
      </Sheet>
    </>
  );
}

/** "Do you still use it?", for the apps that no picture dated. */
function StillUsed({ apps }: { apps: CleanupApp[] }) {
  const { t } = useTexts();
  const marks = useApp(({ usage }) => usage.marks);
  const left = apps.filter(({ bundleId }) => !(bundleId in marks)).length;
  return (
    <section className="paper answers">
      <div className="miss-top"><b>{left ? t('usage.missT', { n: left }) : t('usage.missDone')}</b><span>{t(left ? 'usage.missS' : 'usage.missOk')}</span></div>
      <div className="answer-list">
        {apps.map(({ bundleId, name }) => (
          <div key={bundleId} className="miss-row" role="group" aria-label={name}>
            <AppIcon id={bundleId} /><b title={name}>{name}</b>
            <div>
              <button type="button" aria-pressed={marks[bundleId] === 'yes'} onClick={() => void mark(bundleId, 'yes')}>{t('usage.m2')}</button>
              <button type="button" aria-pressed={marks[bundleId] === 'no'} onClick={() => void mark(bundleId, 'no')}>{t('usage.m0')}</button>
            </div>
          </div>
        ))}
      </div>
    </section>
  );
}

function Dated({ apps }: { apps: CleanupApp[] }) {
  const { t, ago } = useTexts();
  return (
    <section className="paper answers">
      <div className="miss-top"><b>{t('usage.dated')}</b></div>
      <div className="answer-list">
        {apps.map(({ bundleId, name, lastUse }) => <div key={bundleId} className="miss-row"><AppIcon id={bundleId} /><b title={name}>{name}</b><i>{ago(lastUse)}</i></div>)}
      </div>
    </section>
  );
}

const asPickable = ({ id, name, icon }: ItemView): Pickable => ({ id, name, icon });

/** The apps of one answer, which starts with what the screens of now already tell. */
function Named({ kind, label, most }: { kind: keyof Wishes; label: string; most?: number }) {
  const items = useApp((state) => state.items);
  const ids = useApp(useShallow((state) => answered(state)[kind]));
  const all = Object.values(items).filter((item) => item.kind === 'app' || item.kind === 'webClip').map(asPickable);
  const picked = ids.flatMap((id) => (items[id] ? [asPickable(items[id])] : []));
  const others = all.filter(({ id }) => !ids.includes(id));
  return <AppPick label={label} picked={picked} others={others} most={most} onToggle={(id) => { wish(kind, id); }} />;
}

/** The three questions. */
function Questions() {
  const { t } = useTexts();
  const work = useApp((state) => state.work);
  const dockRoom = useApp(({ home }) => home?.grid.dockCapacity ?? 0);

  return (
    <div className="qs">
      <section>
        <h2>{t('usage.q1')}</h2><p className="small">{t('usage.q1s')}</p>
        <Named kind="work" label={t('usage.q1')} />
        <input className="field" type="text" aria-label={t('usage.q1')} placeholder={t('usage.q1ph')} value={work} onChange={(event) => { set({ work: event.target.value }); }} />
      </section>
      <section>
        <h2>{t('usage.q2')}</h2><p className="small">{t('usage.q2s')}</p>
        <Named kind="daily" label={t('usage.q2')} />
        <h3>{t('usage.dock', { n: dockRoom })}</h3>
        <Named kind="dock" label={t('usage.dock', { n: dockRoom })} most={dockRoom} />
      </section>
      <section>
        <h2>{t('usage.q3')}</h2><p className="small">{t('usage.q3s')}</p>
        <ProtectedApps label={t('usage.q3')} />
      </section>
    </div>
  );
}

function Answers() {
  const { t, compare } = useTexts();
  const apps = useApp((state) => state.apps) ?? [];
  const byHand = [...useApp(useShallow(undated))].sort((one, other) => compare(one.name, other.name));
  const when = ({ lastUse }: CleanupApp) => (lastUse?.type === 'on' ? lastUse.date : '');
  const dated = apps.filter((app) => !byHand.includes(app)).sort((one, other) => when(one).localeCompare(when(other)));
  const next = (
    <>
      <Button kind="ink" size="lg" icon="broom" onClick={() => { go('clean'); }}>{t('usage.next')}</Button>
      <Button kind="ghost" onClick={morePictures}>{t('usage.more')}</Button>
    </>
  );
  return (
    <>
      <main className="stage is-scroll">
        {byHand.length > 0 && <StillUsed apps={byHand} />}
        {dated.length > 0 && <Dated apps={dated} />}
      </main>
      <Sheet
        label={t('nav.usage')} foot={next} title={dated.length ? t('usage.got', { a: dated.length, b: apps.length }) : t('usage.gotNone')}
        lead={t(dated.length ? 'usage.gotSub' : 'usage.gotNoneS')}
      >
        <Questions />
      </Sheet>
    </>
  );
}

export function UsageStep() {
  const state = useApp(({ usage }) => usage.state);
  useEffect(watchPictures, []);
  if (state === 'start') return <Start />;
  if (state === 'check') return <CheckDates />;
  return state === 'answers' ? <Answers /> : <Pictures />;
}
