import { useEffect } from 'react';
import { useStore } from 'zustand';
import { createStore } from 'zustand/vanilla';
import { ask } from '../service';

/** The iPhone answers one at a time, and the rest of the program needs its turn too. */
const AT_ONCE = 4;

/** The pictures of the icons that were read. `null` stands for one that could not be. */
const store = createStore<Record<string, string | null>>(() => ({}));

let waiting: string[] = [];
let asked = new Set<string>();
let running = 0;
/** Grows with each iPhone, so that a late answer is not taken for the one of now. */
let turn = 0;

export const iconOf = (id: string): string | null => store.getState()[id] ?? null;

async function fetchIcon(id: string): Promise<void> {
  const mine = turn;
  running += 1;
  const icon = await ask({ type: 'icon', identifier: id }).catch(() => null);
  if (mine !== turn) return;
  running -= 1;
  store.setState({ [id]: icon });
  next();
}

function next(): void {
  while (running < AT_ONCE) {
    const id = waiting.shift();
    if (id === undefined) return;
    void fetchIcon(id);
  }
}

/** Asks for an icon that was not asked for yet. */
export function askForIcon(id: string): void {
  if (asked.has(id)) return;
  asked.add(id);
  waiting.push(id);
  next();
}

/** Asks again for the ones that could not be read. */
export function retryIcons(): void {
  for (const [id, icon] of Object.entries(store.getState())) {
    if (icon !== null) continue;
    asked.delete(id);
    askForIcon(id);
  }
}

/** Starts from nothing, for another iPhone. */
export function forgetIcons(): void {
  turn += 1;
  running = 0;
  waiting = [];
  asked = new Set();
  store.setState({}, true);
}

/** The picture of an icon, which is asked for when something first shows it. */
export function useIcon(id: string | null): string | null {
  const icon = useStore(store, (icons) => (id === null ? null : icons[id] ?? null));
  useEffect(() => { if (id !== null) askForIcon(id); }, [id]);
  return icon;
}
