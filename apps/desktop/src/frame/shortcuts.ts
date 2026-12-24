import { withCommand } from '../board/item';
import { canEdit, redo, undo } from '../state/draft';
import { get, patch } from '../state/store';

const typing = (target: EventTarget | null) =>
  target instanceof Element && target.matches('input:not([type="checkbox"], [type="radio"]), textarea, select');

/** The keys that work anywhere while the screens are being arranged. */
export function onShortcut(event: KeyboardEvent): void {
  const state = get();
  if (state.step !== 'screens' || state.dialog || event.defaultPrevented) return;
  const key = withCommand(event) ? event.key.toLowerCase() : null;
  if (key === 'f') {
    const field = document.querySelector<HTMLInputElement>('#find');
    if (!field) return;
    event.preventDefault();
    field.focus();
    field.select();
  } else if (typing(event.target)) {
    return;
  } else if (key === 'z' || key === 'y') {
    event.preventDefault();
    if (canEdit(state)) void (key === 'y' || event.shiftKey ? redo() : undo());
  } else if (event.key === 'Escape') {
    patch('board', state.board.folder === null ? { picked: [] } : { folder: null, renaming: false });
  }
}
