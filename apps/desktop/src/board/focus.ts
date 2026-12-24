import { still } from './flip';

export const elementOf = (key: string): HTMLElement | null => document.querySelector<HTMLElement>(`.board [data-item="${CSS.escape(key)}"]`);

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
  best?.element.focus({ preventScroll: true });
  best?.element.scrollIntoView({ block: 'nearest', inline: 'nearest', behavior: still() ? 'auto' : 'smooth' });
}
