/** What a click is on. The picture inside a button is the button. */
const thing = (target: EventTarget | null) => (target instanceof Element ? target.closest('button, label') ?? target : null);

let first: Element | null = null;

/**
 * The second of two quick clicks only counts on what had the first. The next one of a list, or what just opened, can
 * come under the pointer between them.
 */
export function onQuickClick(event: MouseEvent): void {
  const now = thing(event.target);
  if (event.detail < 2) {
    if (event.type === 'mousedown') first = now;
  } else if (now !== first) {
    event.preventDefault();
    event.stopPropagation();
  }
}

/** The menu of a browser starts the page again, which loses where the person was. It is only good for text. */
export function onBrowserMenu(event: MouseEvent): void {
  const isField = event.target instanceof Element && event.target.closest('input, textarea') !== null;
  if (!isField && !getSelection()?.toString()) event.preventDefault();
}
