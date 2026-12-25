import { ask } from '../service';
import type { CleanupApp } from '../service/types';
import { settleRemoval } from './outcome';
import { get, patch, set } from './store';

/** Small groups, because the iPhone may take seconds with each one. */
const GROUP = 8;

const isOpen = (device: string | undefined) => device !== undefined && get().home?.device.id === device;

/** Forgets that the person put some apps on the list of the cleanup, because of something that is worth more. */
export const unlist = (ids: string[]): void => patch('clean', ({ listed, on }) => {
  const others = (list: string[]) => list.filter((id) => !ids.includes(id));
  return { listed: others(listed), on: others(on) };
});

/** Reads the installed apps again, with what is known about each one. */
export async function reviewApps(): Promise<void> {
  const device = get().home?.device.id;
  if (device === undefined) return;
  const apps = await ask({ type: 'cleanup' });
  if (!isOpen(device)) return;
  const before = new Map(get().apps?.map(({ bundleId, protection }) => [bundleId, protection]));
  const guarded = apps.filter(({ bundleId, protection }) => protection && before.has(bundleId) && before.get(bundleId) !== protection);
  set({ apps });
  // Protecting an app is worth more than having marked it before.
  if (guarded.length) unlist(guarded.map(({ bundleId }) => bundleId));
  settleRemoval(apps);
}

const busy = () => get().writing.state === 'running' || get().clean.state === 'running';

/** Asks for the size of what is inside of each app, in the order of the list. It stops when the iPhone gets busy. */
export async function measureApps(): Promise<void> {
  const device = get().home?.device.id;
  const left = (get().apps ?? []).filter(({ dataBytes }) => dataBytes === null).map(({ bundleId }) => bundleId);
  set({ measuring: left.length > 0 });
  try {
    while (left.length && isOpen(device) && !busy()) {
      const sizes = await ask({ type: 'measureData', bundleIds: left.splice(0, GROUP) });
      if (!isOpen(device)) return;
      const known = (app: CleanupApp) => ({ ...app, dataBytes: sizes[app.bundleId] ?? app.dataBytes });
      set(({ apps }) => ({ apps: apps && apps.map(known) }));
    }
  } finally {
    if (isOpen(device)) set({ measuring: false });
  }
}

/** Goes on with the sizes after a write or a removal that failed. When they end well, reading the iPhone starts it. */
export function resumeMeasuring(): void {
  if (!get().measuring) void measureApps().catch(() => undefined);
}
