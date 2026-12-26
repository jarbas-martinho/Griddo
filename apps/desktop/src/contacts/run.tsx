import { type ReactNode, useEffect, useMemo, useRef } from 'react';
import type { Translator } from '../i18n';
import { Button } from '../parts/button';
import { cx } from '../parts/cx';
import { Icon, type IconName } from '../parts/icon';
import { Note, Sheet } from '../parts/panel';
import { ServiceError } from '../service';
import type { ContactFate, PlannedContact } from '../service/types';
import { planUndo, readAgain, showContacts, stopWriting, wellDone } from '../state/contacts';
import { type Contacts, type ContactsJob, useApp, useTexts } from '../state/store';
import { Account } from './account';
import { Face } from './face';
import { StepList } from './reading';
import { Head } from './tips';
import { shortChanges } from './words';

/** What becomes of a contact while the others are being written. */
type Turn = { type: 'waiting' | 'now' | 'sent' } | ContactFate;

function turnOf({ change, written, running, job }: Contacts, place: number): Turn {
  if (written) return written.fates[place] ?? { type: 'unknown' };
  if (!running) return { type: 'notTried' };
  if (change?.type === 'checking') return { type: 'sent' };
  // Some may turn out not to be ready, and then the numbers are not the ones of this list.
  if (change?.type !== 'writing' || change.total !== job?.plan.contacts.length) return { type: 'waiting' };
  return { type: place + 1 < change.number ? 'sent' : place + 1 === change.number ? 'now' : 'waiting' };
}

/** How the account wrote what it did not keep as it was sent. */
const keptOf = (fate: Extract<ContactFate, { type: 'adjusted' }>) => fate.differences.flatMap(({ after }) => after).map((text) => text.replace(/;+/g, ' ').trim()).filter(Boolean).join(', ');

function turnText(turn: Turn, isUndo: boolean, { t, failure }: Translator): string {
  switch (turn.type) {
    case 'waiting': return '';
    case 'now': return t(isUndo ? 'ct.fate.nowBack' : 'ct.fate.now');
    case 'changed': return t(isUndo ? 'ct.fate.back' : 'ct.fate.changed');
    case 'adjusted': {
      const a = keptOf(turn);
      return a ? t('ct.fate.adjustedTo', { a }) : t('ct.fate.adjusted');
    }
    case 'unchanged': return failure(new ServiceError({ code: turn.code, detail: '' }));
    default: return t(`ct.fate.${turn.type}`);
  }
}

const LOOKS: Partial<Record<Turn['type'], [className: string, icon: IconName]>> = {
  changed: ['is-ok', 'check'], adjusted: ['is-ok', 'check'], unchanged: ['is-kept', 'minus'], overtaken: ['is-kept', 'minus'], gone: ['is-kept', 'minus'], notTried: ['is-kept', 'minus'],
  unknown: ['is-odd', 'question'],
};

function RunRow({ contact: { name }, lines, turn, isUndo }: { contact: PlannedContact; lines: string[]; turn: Turn; isUndo: boolean }) {
  const texts = useTexts();
  const box = useRef<HTMLDivElement>(null);
  const isNow = turn.type === 'now';
  // The person may want to stop at the one of the moment, and the list may be longer than the window.
  useEffect(() => { if (isNow) box.current?.scrollIntoView({ block: 'nearest' }); }, [isNow]);
  const [className, icon] = LOOKS[turn.type] ?? [];
  return (
    <div ref={box} role="row" className={cx('tr', 'wr', className, isNow && 'is-now')}>
      <span role="cell" className="run-dot">{isNow ? <span className="spin" /> : icon && <Icon name={icon} size={16} />}</span>
      <span role="cell" className="td-app"><Face name={name} /><b>{name}</b></span>
      <span role="cell" className="stays">{lines.map((line, place) => <span key={place}>{line}</span>)}</span>
      <span role="cell" className="fate">{turnText(turn, isUndo, texts)}</span>
    </div>
  );
}

function Rows({ job }: { job: ContactsJob }) {
  const texts = useTexts();
  const { t } = texts;
  const contacts = useApp((state) => state.contacts);
  const isUndo = job.type === 'undo';
  const lines = useMemo(() => job.plan.contacts.map(({ before, after }) => shortChanges(before, after, texts)), [job, texts]);
  return (
    <main className="stage is-pad">
      <div className="paper table-paper">
        <header>{t(!contacts.running ? 'ct.run.after' : isUndo ? 'ct.run.back' : 'ct.run.approved')}</header>
        <div className="table" role="table" aria-label={t('nav.contacts')}>
          <div role="row" className="tr thead wr"><span role="columnheader" /><Head name={t('ct.h.who')} /><Head name={t('ct.h.stays')} /><Head name={t('ct.h.fate')} /></div>
          {job.plan.contacts.map((contact, place) => <RunRow key={contact.id} contact={contact} lines={lines[place] ?? []} turn={turnOf(contacts, place)} isUndo={isUndo} />)}
        </div>
      </div>
    </main>
  );
}

function Running({ job }: { job: ContactsJob }) {
  const { t } = useTexts();
  const { change, stopping } = useApp(({ contacts }) => contacts);
  const isUndo = job.type === 'undo';
  const now = change?.type === 'checking' ? 2 : change?.type === 'writing' ? 1 : 0;
  const count = change?.type === 'writing' ? t('ct.read.count', { a: change.number, b: change.total }) : '';
  return (
    <Sheet
      label={t('nav.contacts')} title={t(isUndo ? 'ct.run.undoT' : 'ct.run.t')} lead={t('ct.run.s')}
      foot={<Button size="lg" icon="hand-palm" disabled={stopping || now === 2} onClick={stopWriting}>{t(stopping ? 'ct.run.stopping' : 'ct.run.stop')}</Button>}
    >
      <StepList
        now={now}
        steps={[
          [t('ct.run.copying'), t(now > 0 ? 'ct.run.copied' : 'ct.run.copyS')],
          [t(isUndo ? 'ct.run.writeBack' : 'ct.run.writing'), count],
          [t('ct.run.checking'), t('ct.run.checkS')],
        ]}
      />
    </Sheet>
  );
}

function Outcome({ job }: { job: ContactsJob }) {
  const { t, stamp, failure } = useTexts();
  const contacts = useApp((state) => state.contacts);
  const { written, problem, stopping, planning } = contacts;
  const isUndo = job.type === 'undo';
  const good = wellDone(contacts);
  const count = (type: ContactFate['type']) => written?.fates.filter((fate) => fate.type === type).length ?? 0;
  const [unknown, overtaken, left] = [count('unknown'), count('overtaken'), count('notTried')];
  // Without knowing how the account is, nothing else can be decided.
  const isUnsure = written !== null && (unknown > 0 || !written.now);
  const copy = written?.copy;
  const notes: ReactNode = (
    <>
      {problem && <Note icon="warning" tone="danger">{failure(problem)}</Note>}
      {written?.stoppedBy && <Note icon="warning" tone="danger" title={t('ct.done.stoppedT')}>{failure(new ServiceError({ code: written.stoppedBy, detail: '' }))}</Note>}
      {isUnsure && <Note icon="warning" tone="warn">{t(unknown ? 'ct.done.unknown' : 'ct.done.unread', { n: unknown })}</Note>}
      {overtaken > 0 && <Note icon="info">{t('ct.done.overtaken', { n: overtaken })}</Note>}
      {left > 0 && <Note icon="info">{stopping && !written?.stoppedBy && `${t('ct.done.asked')} `}{t('ct.done.left', { n: left })}</Note>}
    </>
  );
  return (
    <Sheet
      label={t('nav.contacts')} title={t(!good ? 'ct.done.none' : isUndo ? 'ct.done.undone' : 'ct.done.written', { n: good })}
      lead={!good || isUnsure ? undefined : t(isUndo ? 'ct.done.undoneS' : 'ct.done.s')}
      foot={(
        <>
          {isUnsure
            ? <Button kind="ink" size="lg" onClick={() => void readAgain()}>{t('ct.done.read')}</Button>
            : <Button kind="ink" size="lg" onClick={() => { showContacts('review'); }}>{t('ct.done.back')}</Button>}
          {!isUndo && copy && good + unknown > 0 && <Button kind="ghost" size="lg" icon="arrow-u-up-left" disabled={planning} onClick={() => void planUndo(copy, 'run')}>{t('g.undo')}</Button>}
        </>
      )}
    >
      {notes}
      {copy && <dl className="facts"><div><dt>{t('ct.done.copy')}</dt><dd>{stamp(copy.createdAt)}</dd></div></dl>}
      <Account />
    </Sheet>
  );
}

/** What the person said yes to, being done, and what came of it. */
export function Run({ job }: { job: ContactsJob }) {
  const running = useApp(({ contacts }) => contacts.running);
  return <><Rows job={job} />{running ? <Running job={job} /> : <Outcome job={job} />}</>;
}
