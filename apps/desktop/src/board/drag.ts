import type { PointerEvent as PointerDown } from 'react';
import { ask, type ServiceError } from '../service';
import type { Entry, Place } from '../service/types';
import { canEdit, dropOnto, move, moveTo, shown } from '../state/draft';
import { END, find, folderKey, inOrder, picked } from '../state/layout';
import { closeToast } from '../state/messages';
import { get, patch, type State, type Target } from '../state/store';
import { aimAtDock, aimAtFolder, aimAtScreen, clamp } from './aim';
import { capture } from './flip';
import { scrollToPage, scrollToScreen } from './scroll';

/** How far the mouse goes before a press becomes a drag, in pixels. */
const START = 5;
/** A finger has to rest before it carries something, or it would not be possible to scroll. */
const TOUCH = { holdMs: 280, slack: 9 };
/** How long the pointer rests over a place before the screens answer, so that passing by moves nothing. */
const REST_MS = { insert: 110, folder: 200, chip: 380 };
/** Near an edge, the board scrolls by itself. */
const EDGE = { size: 64, pull: 0.28, most: 16 };
/** How far outside of each thing the pointer still counts as over it, in pixels. */
const MARGIN = { folder: 18, page: 6, chip: 2, dock: 8, newScreen: 6, screen: 12 };

interface Press { key: string; element: HTMLElement; x: number; y: number; touch: boolean; hold: number | undefined }
interface Carry {
  keys: string[];
  /** From the pointer to the corner of the ghost. */
  hand: { x: number; y: number };
  /** Whether the carried things and this one could be together in a folder. */
  foldable: (entry: Entry) => boolean;
  target: Target | null;
}

let press: Press | null = null;
let carry: Carry | null = null;
const pointer = { x: 0, y: 0 };
let rest: number | undefined;
let frame = 0;
/** The drawing that has to come after a rest, with nothing moving in it. */
let calm = 0;

/** Starts to watch a press on something of the board, which may become a drag. */
export function pressOn(event: PointerDown<HTMLElement>, key: string): void {
  if (!canEdit(get()) || event.button > 0 || event.ctrlKey || event.metaKey) return;
  release();
  const touch = event.pointerType === 'touch';
  press = {
    key, element: event.currentTarget, x: event.clientX, y: event.clientY, touch,
    hold: touch ? window.setTimeout(begin, TOUCH.holdMs) : undefined,
  };
  addEventListener('pointermove', onMove, { passive: false });
  addEventListener('pointerup', onUp);
  addEventListener('pointercancel', cancel);
  addEventListener('keydown', onKey, true);
  addEventListener('touchmove', onTouch, { passive: false });
  // The wheel puts something else under a pointer that did not move.
  addEventListener('scroll', onScroll, true);
}

function release(): void {
  clearTimeout(press?.hold);
  clearTimeout(rest);
  cancelAnimationFrame(frame);
  cancelAnimationFrame(calm);
  removeEventListener('pointermove', onMove);
  removeEventListener('pointerup', onUp);
  removeEventListener('pointercancel', cancel);
  removeEventListener('keydown', onKey, true);
  removeEventListener('touchmove', onTouch);
  removeEventListener('scroll', onScroll, true);
  document.documentElement.classList.remove('is-dragging');
  press = null;
  carry = null;
}

const isApp = ({ items }: State, id: string) => ['app', 'webClip'].includes(items[id]?.kind ?? '');

function begin(): void {
  const state = get();
  if (!press || !state.home) return;
  const { key, element, x, y } = press;
  const others = state.board.picked.includes(key) ? state.board.picked.filter((other) => other !== key) : [];
  const keys = [key, ...others].filter((one) => find(state.home?.draft.layout ?? { dock: [], pages: [] }, one));
  if (!keys.length) return;

  const box = element.getBoundingClientRect();
  const onlyApps = keys.every((one) => picked(one).type === 'item' && isApp(state, picked(one).id));
  carry = {
    keys, target: null,
    hand: { x: x - box.left, y: y - box.top },
    foldable: (entry) => onlyApps && (entry.type === 'folder' || isApp(get(), entry.id)),
  };
  pointer.x = x;
  pointer.y = y;
  document.documentElement.classList.add('is-dragging');
  closeToast();
  const unit = Number.parseFloat(getComputedStyle(element).getPropertyValue('--u')) || 0;
  // A press does not take the keyboard along in every system, and Escape would send it back to where it was before.
  patch('board', { drag: { keys, target: null, preview: null, unit, width: box.width, height: box.height }, focus: key, menu: null, find: '' });
  follow();
}

/** Keeps the ghost under the pointer. The drawing is not made again for it. */
export function placeGhost(): void {
  const ghost = document.getElementById('ghost');
  if (ghost && carry) ghost.style.transform = `translate(${pointer.x - carry.hand.x}px, ${pointer.y - carry.hand.y}px)`;
}

function follow(): void {
  if (!carry) return;
  placeGhost();
  scrollNearEdges();
  frame = requestAnimationFrame(follow);
}

function scrollNearEdges(): void {
  const scroller = document.querySelector('.pages');
  if (!scroller || get().board.folder) return;
  const { left, right, top, bottom } = scroller.getBoundingClientRect();
  const past = Math.max(0, pointer.x - (right - EDGE.size)) - Math.max(0, left + EDGE.size - pointer.x);
  if (!past || pointer.y < top || pointer.y > bottom || overTools()) return;
  const before = scroller.scrollLeft;
  scroller.scrollLeft += clamp(past * EDGE.pull, -EDGE.most, EDGE.most);
  if (scroller.scrollLeft !== before) aim();
}

function onMove(event: PointerEvent): void {
  if (!press) return;
  pointer.x = event.clientX;
  pointer.y = event.clientY;
  if (!carry) {
    const far = Math.hypot(event.clientX - press.x, event.clientY - press.y);
    if (press.touch) {
      if (far > TOUCH.slack) release();
      return;
    }
    if (far < START) return;
    begin();
    pointer.x = event.clientX;
    pointer.y = event.clientY;
  }
  event.preventDefault();
  placeGhost();
  aim();
}

function onTouch(event: TouchEvent): void {
  if (carry) event.preventDefault();
}

function onKey(event: KeyboardEvent): void {
  if (!carry) return;
  // Undoing or moving something else would change the screens under what is in the hand.
  event.preventDefault();
  event.stopPropagation();
  if (event.key !== 'Escape') return;
  cancel();
  swallowReleaseClick();
}

/** The box of an element, when the pointer is over it or almost. */
function over(element: Element | null | undefined, margin: number): DOMRect | null {
  if (!element) return null;
  const box = element.getBoundingClientRect();
  const { x, y } = pointer;
  return x >= box.left - margin && x <= box.right + margin && y >= box.top - margin && y <= box.bottom + margin ? box : null;
}

const overTools = () => [...document.querySelectorAll('.board .toolbar, .board .dock')].some((element) => over(element, MARGIN.dock));

/** Where the pointer is on a grid, counted in cells. */
const spotOn = (box: DOMRect, columns: number, rows: number) => ({
  x: ((pointer.x - box.left) / box.width) * columns,
  y: ((pointer.y - box.top) / box.height) * rows,
});

/** What is under the pointer now. */
function underPointer({ keys, foldable }: Carry): Target | null {
  const state = get();
  const screens = shown(state);
  const { home, board: { folder } } = state;
  if (!home || !screens) return null;
  const { grid } = home;

  if (folder) {
    if (over(document.querySelector('.folder-view'), MARGIN.folder)) {
      for (const [page, element] of document.querySelectorAll('.folder-dots button').entries()) {
        // Its last cell, because what goes after a full page goes on to the next one.
        if (over(element, 0)) return aimAtFolder(folder, page, { x: grid.folderColumns, y: grid.folderRows }, grid);
      }
      const pages = [...document.querySelectorAll('.folder-page')];
      for (const [page, element] of pages.entries()) {
        const box = over(element, MARGIN.page);
        if (box) return aimAtFolder(folder, page, spotOn(box, grid.folderColumns, grid.folderRows), grid);
      }
      return { type: 'inside', folder, page: Math.max(0, pages.length - 1), index: END };
    }
    // Leaving the folder shows the screens below it, and the keyboard stays with it if the person gives up.
    patch('board', { folder: null, renaming: false, focus: folderKey(folder) });
    return null;
  }

  for (const element of document.querySelectorAll<HTMLElement>('[data-chip]')) {
    if (over(element, MARGIN.chip)) return { type: 'chip', screen: Number(element.dataset.chip) };
  }
  const dock = document.querySelector('.board .dock');
  if (over(dock, MARGIN.dock)) {
    const box = dock?.querySelector('.grid')?.getBoundingClientRect();
    return box ? aimAtDock(screens.layout, spotOn(box, grid.dockCapacity, 1).x, keys) : null;
  }
  // The screens go on behind the sheet of the step, and nobody lets something go on what is not seen.
  if (!over(document.querySelector('.board .pages'), 0)) return null;
  if (over(document.querySelector('[data-new-screen]'), MARGIN.newScreen)) return { type: 'new' };
  for (const element of document.querySelectorAll<HTMLElement>('.board .sheet[data-place]')) {
    const box = over(element, MARGIN.screen) && element.querySelector('.grid')?.getBoundingClientRect();
    if (!box) continue;
    const { x, y } = spotOn(box, grid.columns, grid.rows);
    // The border of the screen counts as the cell next to it.
    const spot = { x: clamp(x, 0, grid.columns - 0.01), y: clamp(y, 0, grid.rows - 0.01) };
    const screen = Number(element.dataset.place);
    return aimAtScreen(screens, screen, spot, keys, foldable, home.draft.cells[screen]);
  }
  return null;
}

const same = (one: Target | null, other: Target | null) => JSON.stringify(one) === JSON.stringify(other);

/**
 * While the screens move, the pointer rests over nothing. A gap that opened then would also stop them halfway: React puts
 * back the scroll that it saw before it moved what has the keyboard, and that ends the movement in WebKit.
 */
function onScroll(): void {
  aim(true);
}

function aim(moving = false): void {
  if (!carry) return;
  const mine = carry;
  const target = underPointer(mine);
  const wait = target?.type === 'folder' ? REST_MS.folder : target?.type === 'insert' ? REST_MS.insert : 0;
  if (same(target, mine.target) && !(moving && wait)) return;
  mine.target = target;
  clearTimeout(rest);
  cancelAnimationFrame(calm);
  rest = window.setTimeout(() => {
    // On a busy computer the time goes by between two steps of the same movement. The next one comes before this.
    calm = requestAnimationFrame(() => {
      void show(mine, target);
      rest = window.setTimeout(() => {
        if (target?.type === 'chip') scrollToScreen(target.screen);
        else if (target?.type === 'inside') scrollToPage(target.page);
      }, REST_MS.chip);
    });
  }, wait);
}

/** The exact place that a target stands for, when it has one. */
function placeOf(target: Target | null): Place | null {
  if (target?.type === 'insert') {
    return target.place === 'dock' ? { type: 'dock', index: target.index } : { type: 'screen', screen: target.place, index: target.index };
  }
  return target?.type === 'inside' ? { type: 'folder', folder: target.folder, page: target.page, index: target.index } : null;
}

const inReadingOrder = (keys: string[]) => inOrder(get().home?.draft.layout ?? { dock: [], pages: [] }, keys);

/** Shows how the screens would be if the person let go now. The Rust side says it, with the same rules of the change. */
async function show(mine: Carry, target: Target | null): Promise<void> {
  const place = placeOf(target);
  if (!place) {
    // Nothing moves while a folder forms, or it would run away from the pointer.
    paint(mine, target, target?.type === 'folder' ? get().board.drag?.preview ?? null : null);
    return;
  }
  try {
    const preview = await ask({ type: 'preview', edit: { type: 'move', picked: inReadingOrder(mine.keys).map(picked), to: place } });
    // Not only an equal one: the screens may have moved since.
    if (mine.target === target) paint(mine, target, preview);
  } catch (problem) {
    const full: Target | null = target?.type === 'insert' ? { type: 'full', place: target.place, why: (problem as ServiceError).code } : null;
    if (mine.target === target) paint(mine, full, null);
  }
}

type Preview = NonNullable<State['board']['drag']>['preview'];

function paint(mine: Carry, target: Target | null, preview: Preview): void {
  const now = shown(get());
  if (carry !== mine || !now) return;
  capture(now.layout);
  patch('board', ({ drag }) => ({ drag: drag && { ...drag, target, preview } }));
}

/** Where the ghost is, for the things to go from there to their places. */
function boxOfGhost(keys: string[]) {
  const box = document.querySelector('#ghost .it')?.getBoundingClientRect();
  return box ? { from: keys.map((key) => ({ key, box })) } : {};
}

function putBack(keys: string[]): void {
  const now = shown(get());
  if (!now || !get().board.drag) return;
  capture(now.layout, boxOfGhost(keys));
  patch('board', { drag: null });
}

function cancel(): void {
  const keys = carry?.keys;
  release();
  if (keys) putBack(keys);
}

/** Letting go also counts as a click, which must not pick what was just carried. */
function swallowClick(): void {
  const swallow = (event: Event) => { event.stopPropagation(); event.preventDefault(); };
  addEventListener('click', swallow, { capture: true, once: true });
  setTimeout(() => { removeEventListener('click', swallow, true); }, 50);
}

/** After Escape the button is still down, and the click only comes when the person lets it go. */
function swallowReleaseClick(): void {
  const ended = new AbortController();
  const { signal } = ended;
  addEventListener('pointerup', () => { ended.abort(); swallowClick(); }, { signal });
  // Another press says that this one ended where the page could not see it.
  addEventListener('pointerdown', () => { ended.abort(); }, { capture: true, signal });
}

function onUp(): void {
  if (!carry) {
    release();
    return;
  }
  const { keys, target } = carry;
  const what = seen(target);
  release();
  swallowClick();
  void drop(inReadingOrder(keys), what).finally(() => { putBack(keys); });
}

/**
 * A folder that did not form yet is not what the person saw: the gap next to it is. A gap on another screen, from
 * before the wheel or the edge moved them, is not what the person sees now.
 */
function seen(target: Target | null): Target | null {
  const { home, board: { drag } } = get();
  const gap = drag?.target;
  if (target?.type !== 'folder' || gap?.type !== 'insert' || !home) return target;
  return find(home.draft.layout, target.key)?.place === gap.place ? gap : target;
}

async function drop(keys: string[], target: Target | null): Promise<void> {
  const motion = boxOfGhost(keys);
  const place = placeOf(target);
  if (place) await move(keys, place, motion);
  else if (target?.type === 'folder') await dropOnto(keys, target.key, motion);
  else if (target?.type === 'chip') await moveTo(keys, target.screen, motion);
  else if (target?.type === 'new') await moveTo(keys, 'new', motion);
}
