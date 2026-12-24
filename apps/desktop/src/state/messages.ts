import type { ServiceError } from '../service';
import { get, set, texts, type Toast } from './store';

const TOAST_MS = 5200;
/** With something to decide, it stays longer. */
const DECISION_MS = 9000;

let count = 0;
let timer: ReturnType<typeof setTimeout> | undefined;

/** Says something to who uses a screen reader. */
export const say = (text: string) => set({ spoken: text });

export function closeToast() {
  clearTimeout(timer);
  if (get().toast) set({ toast: null });
}

/** Shows a short message at the foot of the window, with at most one thing to do about it. */
export function toast(text: string, action: Toast['action'] = null) {
  clearTimeout(timer);
  count += 1;
  const id = count;
  set({ toast: { id, text, action }, spoken: text });
  timer = setTimeout(() => {
    if (get().toast?.id === id) set({ toast: null });
  }, action ? DECISION_MS : TOAST_MS);
}

export const complain = (problem: ServiceError, action: Toast['action'] = null) => toast(texts().failure(problem), action);
