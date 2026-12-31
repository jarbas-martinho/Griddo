import { type RefObject, useEffect, useRef, useState } from 'react';
import { IconButton } from '../parts/button';
import { Choice } from '../parts/choice';
import { cx } from '../parts/cx';
import { Icon } from '../parts/icon';
import { canEdit, redo, shown, undo } from '../state/draft';
import { isFound } from '../state/search';
import { get, patch, useApp, useTexts } from '../state/store';
import { nicknameOf } from '../state/widget-names';
import { clamp } from './aim';
import { capture, still } from './flip';
import { focusOn, stopOfBoard } from './focus';
import { scrollToScreen } from './scroll';

export const ZOOM = { least: 0.6, most: 1.6, step: 0.15 };

export function zoomBy(steps: number): void {
  patch('board', ({ zoom }) => ({ zoom: clamp(Number((zoom + steps * ZOOM.step).toFixed(2)), ZOOM.least, ZOOM.most) }));
}

/** Goes from the drawing to the iPhone of today, or back. */
function lookAt(view: 'draft' | 'now'): void {
  const now = shown(get());
  if (now) capture(now.layout, { big: true });
  patch('board', { view, picked: [], folder: null });
}

/** Which screens are in sight. */
function useSeen(scroller: RefObject<HTMLElement | null>): number[] {
  const [seen, setSeen] = useState<number[]>([]);
  useEffect(() => {
    const element = scroller.current;
    if (!element) return undefined;
    const look = () => {
      const { left, right } = element.getBoundingClientRect();
      setSeen([...element.querySelectorAll<HTMLElement>('.page[data-screen]')].flatMap((page) => {
        const box = page.getBoundingClientRect();
        const middle = box.left + box.width / 2;
        return middle > left && middle < right ? [Number(page.dataset.screen)] : [];
      }));
    };
    const observer = new ResizeObserver(look);
    observer.observe(element);
    if (element.firstElementChild) observer.observe(element.firstElementChild);
    element.addEventListener('scroll', look, { passive: true });
    return () => {
      observer.disconnect();
      element.removeEventListener('scroll', look);
    };
  }, [scroller]);
  return seen;
}

/** From this many screens on, their numbers do not fit beside the other tools, and the row scrolls. */
const LONG = 8;

function Pager({ screens, scroller }: { screens: number; scroller: RefObject<HTMLElement | null> }) {
  const { t } = useTexts();
  const seen = useSeen(scroller);
  const row = useRef<HTMLDivElement>(null);
  const first = seen[0];
  useEffect(() => {
    const element = row.current;
    const chip = element?.querySelector<HTMLElement>(`[data-chip="${first}"]`);
    if (element && chip) element.scrollTo({ left: chip.offsetLeft - (element.clientWidth - chip.offsetWidth) / 2, behavior: still() ? 'auto' : 'smooth' });
  }, [first]);
  const over = useApp(({ board: { drag } }) => (drag?.target?.type === 'chip' ? drag.target.screen : null));
  return (
    <div ref={row} className={cx('pager', screens >= LONG && 'is-long')} role="group" aria-label={t('scr.pager')}>
      {Array.from({ length: screens }, (_, screen) => (
        <button
          key={screen} type="button" data-chip={screen} className={cx(seen.includes(screen) && 'is-on', over === screen && 'is-hot')}
          aria-label={t('g.screen', { n: screen + 1 })} title={t('g.screen', { n: screen + 1 })} onClick={() => { scrollToScreen(screen); }}
        >
          {screen + 1}
        </button>
      ))}
    </div>
  );
}

/** Takes the board to the first thing that was found, when none of them is all in sight: a part may be behind the sheet. */
function showFound(): void {
  const around = document.querySelector('.board .pages')?.getBoundingClientRect();
  const hits = [...document.querySelectorAll('.board .it.is-hit')];
  if (!around) return;
  const seen = hits.some((hit) => {
    const { left, right, top, bottom } = hit.getBoundingClientRect();
    return hit.closest('.dock') !== null || (left >= around.left && right <= around.right && top >= around.top && bottom <= around.bottom);
  });
  if (!seen) hits[0]?.scrollIntoView({ block: 'nearest', inline: 'center', behavior: still() ? 'auto' : 'smooth' });
}

function Find() {
  const { t } = useTexts();
  const words = useApp(({ board }) => board.find);
  const found = useApp((state) => {
    const layout = shown(state)?.layout;
    return layout ? [...layout.dock, ...layout.pages.flat()].filter((entry) => isFound(entry, state.items, words, entry.type === 'item' ? nicknameOf(state, entry.id) : null)).length : 0;
  });
  useEffect(() => { if (words.trim()) showFound(); }, [words]);
  return (
    <label className="find">
      <Icon name="magnifying-glass" size={16} />
      <input
        id="find" type="search" placeholder={t('scr.find')} aria-label={t('scr.find')} value={words}
        onChange={(event) => { patch('board', { find: event.target.value }); }}
        onKeyDown={(event) => {
          if (event.key !== 'Escape') return;
          event.stopPropagation();
          const next = document.querySelector<HTMLElement>('.board .it.is-hit') ?? stopOfBoard();
          patch('board', { find: '' });
          if (next) focusOn(next);
          else event.currentTarget.blur();
        }}
      />
      <i aria-live="polite">{words.trim() && found}</i>
    </label>
  );
}

/** The tools over the screens. */
export function Toolbar({ scroller }: { scroller: RefObject<HTMLElement | null> }) {
  const { t } = useTexts();
  const editing = useApp(canEdit);
  const { view, zoom } = useApp(({ board }) => board);
  const suggested = useApp(({ suggestion }) => suggestion.state === 'ready');
  const canUndo = useApp(({ home }) => home?.draft.canUndo ?? false);
  const canRedo = useApp(({ home }) => home?.draft.canRedo ?? false);
  const screens = useApp((state) => shown(state)?.layout.pages.length ?? 0);
  return (
    <div className="toolbar glass" role="toolbar" aria-label={t('scr.tools')}>
      <IconButton icon="arrow-u-up-left" label={t('g.undo')} disabled={!canUndo || !editing} onClick={() => void undo()} />
      <IconButton icon="arrow-u-up-right" label={t('g.redo')} disabled={!canRedo || !editing} onClick={() => void redo()} />
      <Choice label={t('scr.viewL')} value={view} options={[['now', t('scr.now')], ['draft', t(suggested ? 'scr.sug' : 'scr.draft')]]} onPick={lookAt} />
      <Pager screens={screens} scroller={scroller} />
      <Find />
      <span className="zoom">
        <IconButton icon="minus" label={t('scr.zoomOut')} disabled={zoom <= ZOOM.least} onClick={() => { zoomBy(-1); }} />
        <IconButton icon="corners-out" label={t('scr.fit')} onClick={() => { patch('board', { zoom: 1 }); }} />
        <IconButton icon="plus" label={t('scr.zoomIn')} disabled={zoom >= ZOOM.most} onClick={() => { zoomBy(1); }} />
      </span>
    </div>
  );
}
