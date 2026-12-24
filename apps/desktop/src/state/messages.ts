import type { ServiceError } from '../service';
import { get, set, texts, type Toast } from './store';

const TOAST_MS = 5200;
/** With something to decide, it stays longer. */
const DECISION_MS = 9000;

let count = 0;
let timer: ReturnType<typeof setTimeout> | undefined;

/** Says something to who uses a screen reader. The same text twice in a row only counts as new when it is not the same. */
export const say = (text: string) => set(({ spoken }) => ({ spoken: spoken === text ? `${text}\u00a0` : text }));

export function closeToast() {
  clearTimeout(timer);
  if (get().toast) set({ toast: null });
}

/** Keeps the message for as long as someone is on it. */
export const holdToast = () => clearTimeout(timer);

export function releaseToast() {
  clearTimeout(timer);
  timer = setTimeout(closeToast, get().toast?.action ? DECISION_MS : TOAST_MS);
}

/** Shows a short message at the foot of the window, with at most one thing to do about it. */
export function toast(text: string, action: Toast['action'] = null) {
  count += 1;
  set({ toast: { id: count, text, action } });
  say(text);
  releaseToast();
}

export const complain = (problem: ServiceError, action: Toast['action'] = null) => toast(texts().failure(problem), action);
