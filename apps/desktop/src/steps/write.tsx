import type { MouseEvent, ReactNode } from 'react';
import { ScreensText } from '../board/as-text';
import { useBox } from '../board/box';
import { smallFit } from '../board/fit';
import { ScreensRow } from '../board/mini';
import type { TextKey } from '../i18n';
import { AppIcon } from '../parts/app-icon';
import { Button } from '../parts/button';
import { cx } from '../parts/cx';
import { Icon, type IconName } from '../parts/icon';
import { Note, PathLine, Section, Sheet } from '../parts/panel';
import { CableScene } from '../scene/cable';
import type { PhoneState } from '../scene/phone';
import type { Change, Home, ScreensView, Spot, Written, WriteStep as Step } from '../service/types';
import { openCopyFromBefore, saveCopy } from '../state/copies';
import { useFirstScreen } from '../state/first-screen';
import { itemKey } from '../state/layout';
import { go } from '../state/navigation';
import { patch, useApp, useTexts } from '../state/store';
import { groupCameBack, retry, write } from '../state/write';
import { NeedIphone } from './need-iphone';

/** The largest icon of the small screens, and what is around them in the two halves of the stage. */
const SMALL = { icon: 30, sides: 56, around: 150 };
/** How many icons show before the rest becomes a number. */
const SOME = 9;

interface CompareProps { home: Home; after: ScreensView; marked: string[] }

/** The screens of today above the ones that would take their place. */
function Compare({ home: { now, grid }, after, marked }: CompareProps) {
  const { t } = useTexts();
  const list = useApp(({ writing }) => writing.list);
  const [box, measure] = useBox();
  const room = { width: box.width - SMALL.sides, height: (box.height - SMALL.around) / 2 };
  const fitOf = ({ layout }: ScreensView) => smallFit(room, layout.pages.length, grid, SMALL.icon);
  /** The same size in both, so that they can be compared. */
  const unit = Math.min(fitOf(now).unit, fitOf(after).unit);
  const half = (title: string, screens: ScreensView, className?: string) => (
    <section className={cx('cmp', className)}>
      <h2>{title}</h2>
      {box.width > 0 && <ScreensRow screens={screens} fit={{ ...fitOf(screens), unit }} marked={screens === after ? marked : undefined} />}
    </section>
  );
  return (
    <div ref={measure} className="compare">
      <div className="cmp-bar">
        <Button size="sm" icon={list ? 'squares-four' : 'list-bullets'} onClick={() => { patch('writing', { list: !list }); }}>{t(list ? 'w.pics' : 'w.list')}</Button>
      </div>
      {list ? <div className="paper text-paper"><ScreensText screens={after} /></div> : <>{half(t('w.today'), now, 'is-old')}{half(t('w.new'), after)}</>}
    </div>
  );
}

/** What changes, in a few lines. The last one is about what nobody can see from here. */
function Changes({ changes, screens }: { changes: Change[]; screens: number }) {
  const { t } = useTexts();
  const count = (...types: Change['type'][]) => changes.filter(({ type }) => types.includes(type)).length;
  const nameOf = (at: Spot) => (at.type === 'dock' ? t('g.dock') : at.type === 'screen' ? t('g.screen', { n: at.screen + 1 }) : at.name);
  const sorted = changes.flatMap((change) => (change.type === 'reordered' ? [nameOf(change.at)] : []));
  const lines: [IconName, TextKey, number][] = [
    ['swap', 'w.ch.moved', count('itemMoved', 'folderMoved')],
    ['folder-simple-plus', 'w.ch.folders', count('folderCreated')],
    ['folder-open', 'w.ch.foldersLess', count('folderRemoved')],
    ['pencil-simple', 'w.ch.names', count('folderRenamed')],
    ['list-bullets', 'w.ch.order', sorted.length],
    ['device-mobile', screens < 0 ? 'w.ch.pagesLess' : 'w.ch.pagesMore', Math.abs(screens)],
  ];
  return (
    <ul className="deltas">
      {lines.map(([icon, key, n]) => n > 0 && <li key={key}><Icon name={icon} size={17} /><span>{t(key, { n, a: sorted.join(', ') })}</span></li>)}
      <li><Icon name="arrow-line-left" size={17} /><span>{t('w.ch.gaps')}</span></li>
    </ul>
  );
}

function Checked({ saved }: { saved: boolean }) {
  const { t } = useTexts();
  const saving = useApp(({ copies }) => copies.saving);
  const line = (ok: boolean, key: TextKey, more?: ReactNode) => (
    <li className={ok ? 'is-ok' : 'is-bad'}><span className="ck"><Icon name={ok ? 'check' : 'x'} size={14} /></span><div><b>{t(key)}</b>{more}</div></li>
  );
  return (
    <Section title={t('w.checks')}>
      <ol className="checks is-tight">
        {line(true, 'w.k1')}{line(true, 'w.k2')}{line(true, 'w.k3')}
        {saved ? line(true, 'w.k4') : line(false, 'w.k4no', <button type="button" className="link" disabled={saving} onClick={() => void saveCopy()}>{t('w.k4cta')}</button>)}
      </ol>
    </Section>
  );
}

/** The second click of a double click on the step before lands on the buttons of the review, which nobody has read yet. */
const onFirstClick = (run: () => void) => ({ detail }: MouseEvent) => { if (detail < 2) run(); };

/** What would be written, for the person to say yes to exactly that. */
function Review() {
  const texts = useTexts();
  const { t } = texts;
  const home = useApp((state) => state.home);
  const open = useApp(({ link }) => link.type === 'open');
  const { job, state, proposal, problem } = useApp(({ writing }) => writing);
  const copy = job === 'restore';
  const coming = proposal?.comingBack ?? [];
  const n = coming.length;
  const after = proposal?.after ?? home?.draft;
  const checking = state === 'checking';
  return (
    <>
      <main className="stage is-pad">{home && after && <Compare home={home} after={after} marked={coming.map(({ id }) => itemKey(id))} />}</main>
      <Sheet
        label={t('nav.write')} title={t(copy ? 'cp.check' : 'w.title')} lead={t(copy ? 'cp.checkS' : 'w.sub')}
        foot={(
          <>
            <Button kind="cable" size="lg" icon="usb" disabled={!open || !proposal || !home?.copy} onClick={onFirstClick(() => void write())}>{t(copy ? 'cp.write' : 'w.cta')}</Button>
            <Button kind="ghost" size="lg" onClick={onFirstClick(() => { go(copy ? 'copies' : 'screens'); })}>{t(copy ? 'cp.back' : 'w.back')}</Button>
          </>
        )}
      >
        {!open && <NeedIphone />}
        {problem && <Note icon="warning" tone="danger">{texts.failure(problem)}</Note>}
        {home && !problem && (
          <Section title={t('w.changes')}>
            {proposal
              ? <Changes changes={proposal.changes} screens={proposal.after.layout.pages.length - home.now.layout.pages.length} />
              : <ul className="deltas"><li>{checking && <span className="spin" />}<span>{t(checking ? 'w.checking' : 'w.ch.none')}</span></li></ul>}
          </Section>
        )}
        {n > 0 && (
          <Section className="back" title={t('w.backT', { n })}>
            <div className="back-ics">
              {coming.slice(0, SOME).map(({ id, name, icon }) => <span key={id} title={name}><AppIcon id={icon} /></span>)}
              {n > SOME && <b>+{n - SOME}</b>}
            </div>
            <p className="small">{t('w.backS', { n })}</p>
          </Section>
        )}
        {home && proposal && <Checked saved={home.copy !== null} />}
        {proposal && proposal.widgets.length > 0 && <Note icon="squares-four">{t('w.widget')}</Note>}
      </Sheet>
    </>
  );
}

const STEPS = ['w.s1', 'w.s2', 'w.s3', 'w.s4', 'w.s5'] as const;
/** Which of those the Rust side is at. The comparison comes together with the last read. */
const AT: Record<Step['type'], number> = { reading: 0, copying: 1, writing: 2, checking: 3 };

function Progress({ at }: { at: number }) {
  const { t } = useTexts();
  return (
    <ol className="checks">
      {STEPS.map((key, index) => (
        <li key={key} className={cx(index < at && 'is-ok', index === at && 'is-now')} aria-current={index === at ? 'step' : undefined}>
          <span className="ck">{index < at ? <Icon name="check" size={14} /> : index === at && <span className="spin" />}</span>
          <div><b>{t(key)}</b></div>
        </li>
      ))}
    </ol>
  );
}

/** What came back from the App Library, and the way to hide it again, which is only on the iPhone. */
function CameBack({ n, grouped }: { n: number; grouped: boolean }) {
  const { t } = useTexts();
  return (
    <>
      {grouped && <Note icon="stack">{t('w.hideFS')} <PathLine text={t('w.hideF')} /></Note>}
      {n > 0 && (
        <Note icon="stack" title={t('w.cameT', { n })}>
          {t('w.hideLS')} <PathLine text={t('w.hideL')} />
          {n > 1 && <><p>{t('w.groupS')}</p><Button size="sm" icon="folder-simple-plus" onClick={() => void groupCameBack()}>{t('w.group')}</Button></>}
        </Note>
      )}
    </>
  );
}

/** The last check is by eye: the iPhone in the hand, and its first screen here when it gives a picture. */
function LookAtIt() {
  const { t } = useTexts();
  const [picture, again] = useFirstScreen();
  const how = <p className="small">{t('w.photoS')}</p>;
  return (
    <Section className="photo" title={t('w.photoT')}>
      {picture ? (
        <div className="first-screen">
          <img src={picture} alt={t('w.shot')} />
          <div>{how}<Button size="sm" aria-label={t('w.shotNewL')} onClick={again}>{t('w.shotNew')}</Button></div>
        </div>
      ) : how}
    </Section>
  );
}

/** What the iPhone did to the widgets that only the person can put right. */
function Widgets({ reset }: { reset: string[] }) {
  const { t } = useTexts();
  const items = useApp((state) => state.items);
  const some = useApp(({ writing }) => Boolean(writing.proposal?.widgets.length));
  if (!reset.length) return some && <Note icon="squares-four">{t('w.widget')}</Note>;
  const names = reset.map((id) => items[id]?.name ?? '').filter(Boolean);
  return (
    <Note icon="warning" tone="warn" title={t('w.resetT', { n: reset.length })}>
      {t('w.resetS', { a: names.join(', ') })} <PathLine text={t('w.resetP')} />
    </Note>
  );
}

const again = (text: string) => <Button kind="cable" size="lg" icon="usb" onClick={() => void retry()}>{text}</Button>;
const finish = (text: string, kind: 'ink' | 'ghost' = 'ink') => (
  <Button kind={kind} size="lg" icon={kind === 'ink' ? 'check' : undefined} onClick={() => { go('screens'); }}>{text}</Button>
);

function Done({ result }: { result: Written | null }) {
  const { t } = useTexts();
  const { job, grouped } = useApp(({ writing }) => writing);
  if (!result) return <Sheet label={t('nav.write')} title={t('w.sameT')} lead={t('w.sameS')} foot={finish(t('w.finish'))} />;
  const copy = job === 'restore';
  return (
    <Sheet
      label={t('nav.write')} title={t(copy ? 'cp.rDone' : 'w.doneT')} lead={t(copy ? 'cp.rDoneS' : 'w.doneS')}
      foot={(
        <>
          {finish(t('w.finish'))}
          {!copy && <Button kind="ghost" size="lg" icon="arrow-counter-clockwise" onClick={openCopyFromBefore}>{t('w.undo')}</Button>}
        </>
      )}
    >
      <Progress at={STEPS.length} />
      <CameBack n={result.cameBack.length} grouped={grouped} />
      {result.adjusted.length > 0 && (
        <Note icon="squares-four" title={t('w.adjT')}>{t('w.adjS', { a: result.adjusted.map((screen) => t('g.screen', { n: screen + 1 })).join(', ') })}</Note>
      )}
      <Widgets reset={result.reset} />
      {!copy && <LookAtIt />}
    </Sheet>
  );
}

/** The iPhone took the screens and arranged some of it in its own way. */
function Different({ result: { differences, missing, unexpected, reset } }: { result: Written }) {
  const { t } = useTexts();
  return (
    <Sheet
      label={t('nav.write')} title={t('w.difT')} lead={t('w.difS')}
      foot={<><Button kind="ink" size="lg" icon="arrows-left-right" onClick={() => { go('write'); }}>{t('w.difCta')}</Button>{finish(t('w.finish'), 'ghost')}</>}
    >
      <ul className="deltas">
        {differences.length > 0 && <li><Icon name="swap" size={17} /><span>{t('w.difMoved', { n: differences.length })}</span></li>}
        {missing.length > 0 && <li><Icon name="minus-circle" size={17} /><span>{t('w.difGone', { a: missing.join(', ') })}</span></li>}
        {unexpected.length > 0 && <li><Icon name="plus" size={17} /><span>{t('w.difNew', { n: unexpected.length })}</span></li>}
      </ul>
      <Widgets reset={reset} />
    </Sheet>
  );
}

/** What went wrong, in the words that fit it. Without words of its own, the reason goes in the lead. */
const FAILED: Partial<Record<string, { title: TextKey; lead?: TextKey; next: TextKey }>> = {
  'device.disconnected': { title: 'w.fT', lead: 'w.fS', next: 'w.fCta' },
  'write.unconfirmed': { title: 'w.sentT', next: 'w.sentCta' },
};

function Failed({ ignored }: { ignored: boolean }) {
  const { t, failure } = useTexts();
  const saved = useApp(({ home }) => Boolean(home?.copy));
  const problem = useApp(({ writing }) => writing.problem);
  const copy = useApp(({ writing }) => writing.job === 'restore');
  const about = ignored ? { title: 'w.ignT', lead: 'w.ignS', next: 'w.fCta' } as const : FAILED[problem?.code ?? ''] ?? { title: 'w.fOther', next: 'w.fCta' } as const;
  return (
    <Sheet
      label={t('nav.write')} title={t(about.title)} lead={about.lead ? t(about.lead) : problem && failure(problem)}
      foot={<>{again(t(about.next))}<Button kind="ghost" size="lg" onClick={() => { go(copy ? 'copies' : 'screens'); }}>{t(copy ? 'cp.back' : 'w.back')}</Button></>}
    >
      {saved && <Note icon="shield-check" tone="ok">{t('w.fSafe')}</Note>}
    </Sheet>
  );
}

/** How the scene shows each thing that may stop a write. */
const STOPPED: Partial<Record<string, { done: 0 | 1; phone: PhoneState }>> = {
  'device.disconnected': { done: 0, phone: 'off' }, 'write.unconfirmed': { done: 0, phone: 'off' }, 'device.locked': { done: 1, phone: 'locked' },
};

/** From the yes on: the cable at work and what came of it. */
function Work() {
  const { t } = useTexts();
  const now = useApp(({ home }) => home?.now ?? null);
  const { job, state, step, proposal, problem, result } = useApp(({ writing }) => writing);
  const at = step ? AT[step.type] : 0;
  const running = state === 'running';
  const arriving = running ? at >= AT.writing : state === 'done' && result?.outcome === 'done';
  const { done, phone } = (state === 'failed' && STOPPED[problem?.code ?? '']) || { done: 3, phone: 'on' } as const;
  return (
    <>
      <main className="stage">
        <CableScene done={done} phone={phone} screens={running && arriving ? proposal?.after ?? now : now} travelling={running && arriving} arriving={arriving} />
      </main>
      {running && <Sheet label={t('nav.write')} title={t(job === 'restore' ? 'cp.rT' : 'w.runT')} lead={t('w.runS')}><Progress at={at} /></Sheet>}
      {state === 'failed' && <Failed ignored={false} />}
      {state === 'done' && (result?.outcome === 'different' ? <Different result={result} /> : result?.outcome === 'ignored' ? <Failed ignored /> : <Done result={result} />)}
    </>
  );
}

export function WriteStep() {
  const state = useApp(({ writing }) => writing.state);
  return state === 'checking' || state === 'review' ? <Review /> : <Work />;
}
