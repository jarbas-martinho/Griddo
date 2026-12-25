import { ask, type ServiceError } from '../service';
import type { CleanupApp } from '../service/types';
import { resumeMeasuring } from './apps';
import { complain, say } from './messages';
import { sayOutcome } from './outcome';
import { see } from './phone';
import { saveSettings } from './settings';
import { CLEAN, type Clean, type CleanSort, get, patch, set, type State, texts } from './store';

const DAYS = 7;

export const totalBytes = (apps: CleanupApp[]): number => apps.reduce((sum, { appBytes, dataBytes }) => sum + (appBytes ?? 0) + (dataBytes ?? 0), 0);

/** What may leave: what looks unused, and what the person put on the list. */
export const suggested = ({ apps, clean: { listed } }: State): CleanupApp[] =>
  (apps ?? []).filter(({ bundleId, suggestion }) => suggestion !== null || listed.includes(bundleId));

/** Whether there is nothing to say that it is idle. Such an app only leaves when the person checks it. */
const isGuess = ({ suggestion }: CleanupApp) => suggestion === null || suggestion.type === 'offloaded';

/** What leaves if the person says yes now. */
export const chosen = (state: State): CleanupApp[] => {
  const { on, off } = state.clean;
  return suggested(state).filter((app) => on.includes(app.bundleId) || (!isGuess(app) && !off.includes(app.bundleId)));
};

/** What looks unused but is of a kind that Griddo never suggests. */
export const protectedIdle = ({ apps, clean: { listed } }: State): CleanupApp[] =>
  (apps ?? []).filter(({ bundleId, protection, idle }) => protection !== null && idle !== null && !listed.includes(bundleId));

/** A number that grows with time. An app without any use comes before the others. */
const usedAt = ({ lastUse }: CleanupApp) => (lastUse?.type === 'on' ? Date.parse(lastUse.date) : 0);

/** While more sizes come, the order goes by the ones of the click. Otherwise a row would leave from under the pointer. */
const sizeOf = ({ measuring, clean: { sizes } }: State, app: CleanupApp) => (measuring ? sizes[app.bundleId] : undefined) ?? totalBytes([app]);

const byColumn: Record<CleanSort, (one: CleanupApp, other: CleanupApp, state: State) => number> = {
  name: (one, other) => texts().compare(one.name, other.name),
  subject: (one, other) => texts().compare(one.subject, other.subject),
  size: (one, other, state) => sizeOf(state, one) - sizeOf(state, other),
  last: (one, other) => usedAt(other) - usedAt(one),
};

/** The list in the order of the chosen column. What iOS already took away has a group of its own at the end. */
export function sorted(state: State): CleanupApp[] {
  const { sort, down } = state.clean;
  const compare = (one: CleanupApp, other: CleanupApp) => byColumn[sort](one, other, state);
  return suggested(state).sort((one, other) => Number(one.offloaded) - Number(other.offloaded) || (down ? compare(other, one) : compare(one, other)));
}

/** Orders by a column. The same one again turns the order around. */
export const sortBy = (sort: CleanSort): void => patch('clean', (clean) => ({
  sort, down: clean.sort === sort ? !clean.down : sort === 'size' || sort === 'last',
  sizes: Object.fromEntries((get().apps ?? []).map((app) => [app.bundleId, totalBytes([app])])),
}));

/** Checks or unchecks some apps. They all stay on the list, for the person to think again. */
export const toggle = (ids: string[], yes: boolean): void => patch('clean', ({ on, off }) => {
  const others = (list: string[]) => list.filter((id) => !ids.includes(id));
  return yes ? { on: [...others(on), ...ids], off: others(off) } : { on: others(on), off: [...others(off), ...ids] };
});

/** Puts on the list an app that Griddo does not suggest, already checked. Only the person does it. */
export function include(bundleId: string): void {
  patch('clean', ({ listed }) => ({ listed: [...listed.filter((id) => id !== bundleId), bundleId] }));
  toggle([bundleId], true);
}

/** Changes how long an app may be idle. What the person checked or unchecked stays as it is. */
export async function setIdleWeeks(weeks: number): Promise<void> {
  const { cleanup } = get().settings;
  await saveSettings({ cleanup: { ...cleanup, unusedDays: weeks * DAYS } });
}

/** Shows exactly what would leave, for the person to say yes or no. */
export async function prepareRemoval(): Promise<void> {
  const picked = chosen(get()).map(({ bundleId }) => bundleId);
  const apps = sorted(get()).filter(({ bundleId }) => picked.includes(bundleId));
  try {
    const plan = await ask({
      type: 'planRemoval',
      chosen: apps.map(({ bundleId }) => bundleId),
      warned: apps.filter(({ protection }) => protection !== null).map(({ bundleId }) => bundleId),
    });
    patch('clean', { plan, queue: apps, space: get().condition, problem: null });
    set({ dialog: 'clean' });
  } catch (problem) {
    complain(problem as ServiceError);
  }
}

/** Removes what the person said yes to, which is the list of the dialog and nothing else. */
export async function remove(): Promise<void> {
  const { clean: { plan, state }, apps } = get();
  if (!plan || state === 'running') return;
  set({ dialog: null });
  patch('clean', ({ queue }): Partial<Clean> => ({
    // More sizes may have come while the person was reading.
    queue: queue.map((one) => apps?.find(({ bundleId }) => bundleId === one.bundleId) ?? one),
    state: 'running', step: null, stopping: false, problem: null, result: null,
  }));
  try {
    const result = await ask({ type: 'remove', fingerprint: plan.fingerprint });
    patch('clean', { state: 'done', step: null, result });
    if (result.home) see(result.home);
    // It could not be read after the removal, so what is on the board is old.
    else set({ link: { type: 'searching', problem: null } });
    sayOutcome(result);
  } catch (problem) {
    patch('clean', { state: 'list', step: null, plan: null, problem: problem as ServiceError });
    say(texts().failure(problem as ServiceError));
    resumeMeasuring();
  }
}

/** Lets the app of the moment finish leaving and keeps the others. */
export async function stopRemoval(): Promise<void> {
  if (get().clean.state !== 'running' || get().clean.stopping) return;
  patch('clean', { stopping: true });
  await ask({ type: 'stopRemoval' }).catch((problem: unknown) => { complain(problem as ServiceError); });
}

/** Whether something left this iPhone since it was opened. */
export const hasCleaned = ({ cleaned, result }: Clean): boolean => cleaned || (result?.apps.some(({ fate }) => fate.type === 'removed') ?? false);

/** Whether the iPhone still has to come back and tell what became of some apps. Until then the result cannot be left behind. */
export const isUnsettled = ({ clean: { result }, link }: State): boolean =>
  link.type !== 'open' && (result?.apps.some(({ fate }) => fate.type === 'unknown') ?? false);

/** Leaves the result behind and goes back to the list, with what the person chose for the apps that are still there. */
export const finishCleaning = (): void => patch('clean', (clean) => {
  const { listed, on, off, sort, down, sizes, result } = clean;
  const gone = (result?.apps ?? []).filter(({ fate }) => fate.type === 'removed').map(({ bundleId }) => bundleId);
  const left = (list: string[]) => list.filter((id) => !gone.includes(id));
  return { ...CLEAN, listed: left(listed), on: left(on), off: left(off), sort, down, sizes, cleaned: hasCleaned(clean) };
});
