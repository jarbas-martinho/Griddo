import { get } from '../state/store';
import { still } from './flip';

export const elementOf = (key: string): HTMLElement | null => document.querySelector<HTMLElement>(`.board [data-item="${CSS.escape(key)}"]`);

/** Gives the keyboard to something of the board and brings it into sight. */
export function focusOn(element: HTMLElement | null | undefined): void {
  element?.focus({ preventScroll: true });
  element?.scrollIntoView({ block: 'nearest', inline: 'nearest', behavior: still() ? 'auto' : 'smooth' });
}

/** Where the Tab key stops among the icons. */
export const stopOfBoard = (): HTMLElement | null => document.querySelector<HTMLElement>('.board [data-item][tabindex="0"]');

/** Whether the person is on the keyboard. For the mouse, the board must not go anywhere by itself. */
let typing = false;
/** Whether the keyboard was on the board. What goes away from the sheet at its side is not about the icons. */
let here = false;
addEventListener('keydown', () => { typing = true; }, true);
addEventListener('pointerdown', () => { typing = false; }, true);
addEventListener('focusin', ({ target }) => { here = target instanceof Element && target.closest('.board') !== null; });

/** When what had the keyboard is gone, it goes to the icon where it was last. From a tool that is off now, to one beside it. */
export function keepFocus(): void {
  const { activeElement } = document;
  const off = activeElement?.matches(':disabled') ? activeElement : null;
  if (!typing || !here || get().dialog || (activeElement && activeElement !== document.body && !off)) return;
  focusOn(off?.parentElement?.querySelector<HTMLElement>('button:not(:disabled)') ?? stopOfBoard());
}

/** Moves the focus of the keyboard to the closest thing in a direction. */
export function focusToward(from: HTMLElement, [across, down]: readonly [number, number], within: string): void {
  const middle = (element: Element) => {
    const { left, top, width, height } = element.getBoundingClientRect();
    return { x: left + width / 2, y: top + height / 2 };
  };
  const start = middle(from);
  let best: { element: HTMLElement; far: number } | null = null;
  for (const element of document.querySelectorAll<HTMLElement>(`${within} [data-item]`)) {
    const { x, y } = middle(element);
    const along = (x - start.x) * across + (y - start.y) * down;
    if (element === from || along < 6) continue;
    // Being out of line costs more than being far, or the focus would jump to another line.
    const far = along + Math.abs((x - start.x) * down + (y - start.y) * across) * 2.6;
    if (!best || far < best.far) best = { element, far };
  }
  focusOn(best?.element);
}
