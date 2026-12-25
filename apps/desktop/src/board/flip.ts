import { giveFocus } from '../parts/keyboard';
import type { Layout } from '../service/types';
import { folderKey, foldersOf, itemKey } from '../state/layout';
import { get } from '../state/store';

/** Whether the screens change without movement, because the person or the system asked for it. */
export const still = (): boolean =>
  get().settings.reduceMotion || (typeof matchMedia === 'function' && matchMedia('(prefers-reduced-motion: reduce)').matches);

export interface Motion {
  /** When almost everything changes its place, as with a suggestion. */
  big?: boolean;
  /** Where the carried things were when they were let go of. */
  from?: { key: string; box: DOMRect }[];
}

interface Before {
  boxes: Map<string, { box: DOMRect; element: HTMLElement | null }>;
  homes: Map<string, string>;
  motion: Motion;
  at: number;
}

/** A capture that no drawing used in this time is about something else. */
const OLD_MS = 250;

let before: Before | null = null;
/**
 * Key of what the keyboard was on, and of what gets it when that is gone. What changes its screen is drawn again, and
 * would lose the focus.
 */
let held: string[] = [];
const running = new Map<string, Animation>();

const boxes = () => document.querySelectorAll<HTMLElement>('[data-flip]');
/** The folder of each item that is inside one. */
const homesOf = (layout: Layout) => new Map(foldersOf(layout).flatMap(({ id, pages }) => pages.flat().map((item) => [itemKey(item), folderKey(id)])));
const center = (box: DOMRect) => ({ x: box.left + box.width / 2, y: box.top + box.height / 2 });

/** For a folder, which may be taken apart, what is inside it. For something in one, what is after it on its page, and then what is before it. */
function nextTo(key: string, layout: Layout): string[] {
  for (const { id, pages } of foldersOf(layout)) {
    const keys = pages.map((items) => items.map(itemKey));
    if (folderKey(id) === key) return keys.flat();
    const near = keys.slice(0, keys.findIndex((items) => items.includes(key)) + 1).flat();
    const at = near.indexOf(key);
    if (at >= 0) return [...near.slice(at + 1), ...near.slice(0, at).reverse()];
  }
  return [];
}

/** Remembers where everything is, just before the screens change. */
export function capture(layout: Layout, motion: Motion = {}): void {
  const key = document.activeElement?.closest<HTMLElement>('.board [data-item]')?.dataset.item;
  if (key) held = [key, ...nextTo(key, layout)];
  if (still() || (before && performance.now() - before.at < OLD_MS)) return;
  before = { boxes: new Map(), homes: homesOf(layout), motion, at: performance.now() };
  for (const element of boxes()) {
    const box = element.getBoundingClientRect();
    if (box.width && element.dataset.flip) before.boxes.set(element.dataset.flip, { box, element });
  }
  for (const { key, box } of motion.from ?? []) before.boxes.set(key, { box, element: null });
}

function giveFocusBack(homes: Map<string, string>): void {
  if (held.length && document.activeElement === document.body) {
    // Nothing behind an open folder can have the keyboard, not even what just left it.
    const folder = document.querySelector('.folder-view');
    const find = (key: string) => (folder ?? document).querySelector<HTMLElement>(`.board [data-item="${CSS.escape(key)}"]`);
    // What went into a closed folder leaves the keyboard on the folder.
    const element = [...held, ...held.slice(0, 1).map((key) => homes.get(key) ?? '')].map(find).find((found) => found !== null) ?? folder?.querySelector<HTMLElement>('.it');
    giveFocus(element, { preventScroll: true });
    // During a drag the screens follow the pointer and the wheel, and nothing else.
    if (!get().board.drag) element?.scrollIntoView({ block: 'nearest', inline: 'nearest', behavior: still() ? 'auto' : 'smooth' });
  }
  held = [];
}

/** Takes everything from where it was to where it is now, just after the screens changed. */
export function play(layout: Layout): void {
  giveFocusBack(homesOf(layout));
  const captured = before;
  before = null;
  if (!captured || performance.now() - captured.at > OLD_MS) return;
  const { big = false } = captured.motion;
  const style = getComputedStyle(document.documentElement);
  const spring = style.getPropertyValue('--spring').trim() || 'ease-out';
  const soft = style.getPropertyValue('--spring-soft').trim() || 'ease-out';

  const seen = new Set<string>();
  const moves: { element: HTMLElement; key: string; from: DOMRect; shrink: number }[] = [];
  for (const element of boxes()) {
    const key = element.dataset.flip ?? '';
    seen.add(key);
    running.get(key)?.cancel();
    running.delete(key);
    const own = captured.boxes.get(key)?.box;
    // What was inside a closed folder comes out of the folder.
    const home = own ? undefined : captured.boxes.get(captured.homes.get(key) ?? '')?.box;
    if (own ?? home) moves.push({ element, key, from: (own ?? home) as DOMRect, shrink: own ? 1 : 0.3 });
  }
  const now = moves.map(({ element }) => element.getBoundingClientRect());
  for (const [index, { element, key, from, shrink }] of moves.entries()) {
    const to = now[index];
    if (!to?.width) continue;
    const scale = (from.width / to.width) * shrink;
    const x = center(from).x - center(to).x;
    const y = center(from).y - center(to).y;
    if (Math.abs(x) + Math.abs(y) < 1 && Math.abs(scale - 1) < 0.02) continue;
    const animation = element.animate(
      [{ transform: `translate(${x}px, ${y}px) scale(${scale})`, zIndex: 5 }, { transform: 'none', zIndex: 5 }],
      {
        duration: big ? 560 + Math.min(240, Math.hypot(x, y) * 0.22) : 380,
        delay: big ? Math.min(260, index * 5) : 0,
        easing: big ? spring : soft,
        fill: 'backwards',
      },
    );
    running.set(key, animation);
    animation.onfinish = animation.oncancel = () => {
      if (running.get(key) === animation) running.delete(key);
    };
  }
  flyIntoFolders(captured, seen, homesOf(layout), big, soft);
}

/** What went into a closed folder flies there and disappears inside it. */
function flyIntoFolders({ boxes: old }: Before, seen: Set<string>, homes: Map<string, string>, big: boolean, easing: string) {
  const sky = document.getElementById('fly');
  if (!sky) return;
  for (const [key, { box, element }] of old) {
    const home = homes.get(key);
    if (seen.has(key) || !element || !home) continue;
    const folder = document.querySelector<HTMLElement>(`[data-flip="${CSS.escape(home)}"] .folder-box`);
    if (!folder) continue;
    const to = center(folder.getBoundingClientRect());
    const ghost = element.cloneNode(true) as HTMLElement;
    ghost.removeAttribute('data-flip');
    ghost.removeAttribute('data-item');
    Object.assign(ghost.style, {
      position: 'fixed', left: `${box.left}px`, top: `${box.top}px`, width: `${box.width}px`, height: `${box.height}px`, margin: '0', pointerEvents: 'none',
    });
    sky.style.setProperty('--u', getComputedStyle(folder).getPropertyValue('--u'));
    sky.append(ghost);
    const from = center(box);
    const animation = ghost.animate(
      [
        { transform: 'none', opacity: 1 },
        { opacity: 1, offset: 0.7 },
        { transform: `translate(${to.x - from.x}px, ${to.y - from.y}px) scale(.28)`, opacity: 0 },
      ],
      { duration: big ? 620 : 380, easing, fill: 'forwards' },
    );
    animation.onfinish = animation.oncancel = () => ghost.remove();
  }
}
