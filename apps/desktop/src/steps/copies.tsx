import { useCallback, useEffect, useRef, useState } from 'react';
import { useBox } from '../board/box';
import { isWidget } from '../board/face';
import { smallFit } from '../board/fit';
import { ScreensRow } from '../board/mini';
import { Button } from '../parts/button';
import { walk } from '../parts/choice';
import { Icon } from '../parts/icon';
import { Note, Sheet } from '../parts/panel';
import { openCopiesFolder, ServiceError } from '../service';
import type { Backup, BackupLook, Home } from '../service/types';
import { amountOf, importCopy, lookAt, openInDraft, pickCopy, restoreCopy, saveCopy } from '../state/copies';
import { complain } from '../state/messages';
import { useApp, useTexts } from '../state/store';
import { NeedIphone } from './need-iphone';

/** The largest icon of the small screens, what is around them, and the fewest screens that they are sized for. */
const SMALL = { icon: 21, widest: 900, sides: 110, height: 250, screens: 5 };
/** How far a card may be from the window to start looking into it. */
const NEAR = '400px';
/** How many names show before the rest is left out. */
const SOME = 4;

const some = (names: readonly string[]) => names.slice(0, SOME).join(', ') + (names.length > SOME ? '…' : '');
const openFolder = () => { openCopiesFolder().catch((problem: unknown) => { complain(problem as ServiceError); }); };

/** The first copy is the original. The others are named by why they were made. */
function useNames(): (copy: Backup) => string {
  const { t } = useTexts();
  const first = useApp(({ copies }) => copies.view?.backups.at(-1)?.id);
  return ({ id, reason }) => t(id === first ? 'cp.orig' : `cp.r.${reason}`);
}

/** Whether an element has been near the window. */
function useSight(): [boolean, (element: HTMLElement | null) => (() => void) | undefined] {
  const [seen, setSeen] = useState(false);
  const watch = useCallback((element: HTMLElement | null) => {
    if (!element) return undefined;
    const observer = new IntersectionObserver((entries) => {
      if (entries.some(({ isIntersecting }) => isIntersecting)) setSeen(true);
    }, { rootMargin: NEAR });
    observer.observe(element);
    return () => { observer.disconnect(); };
  }, []);
  return [seen, watch];
}

interface CardProps { copy: Backup; name: string; original: boolean; picked: boolean; width: number; home: Home }

function Card({ copy, name, original, picked, width, home: { grid } }: CardProps) {
  const { t, stamp } = useTexts();
  const look = useApp(({ copies }) => copies.looks[copy.id]);
  const [seen, watch] = useSight();
  useEffect(() => {
    if (seen && look === undefined) void lookAt(copy.id);
  }, [seen, look, copy.id]);
  const screens = look && 'screens' in look ? look.screens : null;
  const fit = smallFit({ width, height: SMALL.height }, Math.max(SMALL.screens, screens?.layout.pages.length ?? 0), grid, SMALL.icon);
  return (
    <button ref={watch} type="button" role="radio" aria-checked={picked} tabIndex={picked ? 0 : -1} className="copy-card" onClick={() => void pickCopy(copy.id)}>
      <span className="cc-head">
        <b>{name}</b>
        {original && <span role="img" aria-label={t('cp.lock')} title={t('cp.lock')}><Icon name="lock-simple" weight="fill" size={15} /></span>}
        <i>{stamp(copy.createdAt)}</i>
        <span className="sr">{t('cp.meta', amountOf(copy))}</span>
      </span>
      {seen && screens && width > 0 && <ScreensRow screens={screens} fit={fit} />}
    </button>
  );
}

/** What a copy gives back and what it does not, said before the person decides. */
function Facts({ look: { same, gone, away, added }, copy }: { look: BackupLook; copy: Backup }) {
  const { t } = useTexts();
  const items = useApp((state) => state.items);
  const named = added.flatMap((id) => items[id] ?? []).filter(({ name }) => name);
  const widgets = named.filter(isWidget).map(({ name }) => name);
  const others = named.filter((item) => !isWidget(item)).map(({ name }) => name);
  // With nothing to restore, what is left to say is what the iPhone no longer shows.
  if (same && !gone.length && !away.length) return null;
  return (
    <div className="sent">
      {!same && <><b id="cp-yes">{t('cp.yes')}</b><ul aria-labelledby="cp-yes"><li>{t('cp.yes1')}</li></ul></>}
      <b id="cp-no">{t('cp.no')}</b>
      <ul aria-labelledby="cp-no" className="no">
        {gone.length > 0 && <li>{t('cp.no1', { n: gone.length, a: some(gone) })}</li>}
        {away.length > 0 && <li>{t('cp.no5', { n: away.length, a: some(away) })}</li>}
        {!same && others.length > 0 && <li>{t('cp.no2', { n: others.length, a: some(others) })}</li>}
        {!same && widgets.length > 0 && <li>{t('cp.no6', { n: widgets.length, a: some(widgets) })}</li>}
        {!same && copy.contents.widgets > 0 && <li>{t('cp.no3')}</li>}
        {!same && <li>{t('cp.no4')}</li>}
      </ul>
    </div>
  );
}

/** The folder of the copies and what may be put in it. */
function Folder({ path }: { path: string }) {
  const { t } = useTexts();
  const saving = useApp(({ copies }) => copies.saving);
  const input = useRef<HTMLInputElement>(null);
  return (
    <>
      <dl className="facts"><div><dt>{t('copy.where')}</dt><dd><code>{path}</code></dd></div></dl>
      <div className="row">
        <Button size="sm" icon="folder-open" onClick={openFolder}>{t('copy.open')}</Button>
        <Button size="sm" icon="upload-simple" onClick={() => { input.current?.click(); }}>{t('cp.import')}</Button>
        <Button size="sm" icon="archive" disabled={saving} onClick={() => void saveCopy()}>{t('copy.cta')}</Button>
      </div>
      <input
        ref={input} type="file" hidden accept=".plist"
        onChange={({ target }) => {
          const [file] = target.files ?? [];
          if (file) void importCopy(file);
          // The same file has to count as a new choice later.
          target.value = '';
        }}
      />
    </>
  );
}

/** No list yet: there is no iPhone, no copy, or something in the way. */
function Nothing({ home }: { home: Home | null }) {
  const { t, failure } = useTexts();
  const { view, problem, saving } = useApp((state) => state.copies);
  return (
    <>
      <main className="stage is-pad">
        <div className="paper empty-paper">
          {home && view && (
            <div className="empty">
              <Icon name="arrow-counter-clockwise" weight="regular" size={40} />
              <h2>{t('cp.emptyT')}</h2><p>{t('cp.emptyS')}</p>
              <Button kind="ink" icon="archive" disabled={saving} onClick={() => void saveCopy()}>{t('copy.cta')}</Button>
            </div>
          )}
        </div>
      </main>
      <Sheet label={t('nav.copies')} title={t('cp.title')} lead={t('cp.sub')}>
        {!home && <NeedIphone />}
        {problem && <Note icon="warning" tone="danger">{failure(problem)}</Note>}
      </Sheet>
    </>
  );
}

function Copies({ home, list, copy }: { home: Home; list: Backup[]; copy: Backup }) {
  const { t, stamp, failure } = useTexts();
  const nameOf = useNames();
  const [box, measure] = useBox();
  const open = useApp(({ link }) => link.type === 'open');
  const view = useApp(({ copies }) => copies.view);
  const look = useApp(({ copies }) => copies.looks[copy.id]) ?? null;
  const width = box.width > 0 ? Math.min(box.width, SMALL.widest) - SMALL.sides : 0;
  const ids = list.map(({ id }) => id);
  const ready = look !== null && !(look instanceof ServiceError);
  const same = ready && look.same;
  return (
    <>
      <main ref={measure} className="stage is-scroll">
        <div className="copies" role="radiogroup" aria-label={t('cp.title')} onKeyDown={(event) => { walk(event, ids, copy.id, (id) => void pickCopy(id)); }}>
          {list.map((one, index) => (
            <Card key={one.id} copy={one} name={nameOf(one)} original={index === list.length - 1} picked={one === copy} width={width} home={home} />
          ))}
        </div>
      </main>
      <Sheet
        label={t('nav.copies')} title={nameOf(copy)} lead={`${stamp(copy.createdAt)}. ${t('cp.meta', amountOf(copy))}.`}
        foot={(
          <>
            <Button kind="cable" size="lg" icon="usb" disabled={!open || !ready || same} onClick={() => void restoreCopy(copy.id)}>{t('cp.cta')}</Button>
            <Button kind="ghost" size="lg" icon="squares-four" disabled={!ready} onClick={() => void openInDraft(copy.id)}>{t('cp.edit')}</Button>
          </>
        )}
      >
        {!open && <NeedIphone />}
        {look instanceof ServiceError && <Note icon="warning" tone="danger">{failure(look)}</Note>}
        {same && <Note icon="check" tone="ok">{t('cp.same')}</Note>}
        {ready && <Facts look={look} copy={copy} />}
        {view && <Folder path={view.folder} />}
        {view && view.unreadable.length > 0 && <Note icon="warning" tone="warn">{t('cp.bad', { n: view.unreadable.length, a: some(view.unreadable) })}</Note>}
      </Sheet>
    </>
  );
}

export function CopiesStep() {
  const home = useApp((state) => state.home);
  const { view, picked } = useApp((state) => state.copies);
  const list = view?.backups ?? [];
  const copy = list.find(({ id }) => id === picked) ?? list[0];
  return home && copy ? <Copies home={home} list={list} copy={copy} /> : <Nothing home={home} />;
}
