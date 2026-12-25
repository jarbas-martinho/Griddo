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
export const suggested = ({ apps, clean: { added } }: State): CleanupApp[] =>
  (apps ?? []).filter(({ bundleId, suggestion }) => suggestion !== null || added.includes(bundleId));

/** Whether there is nothing to say that it is idle. Such an app only leaves when the person checks it. */
const isGuess = ({ suggestion }: CleanupApp) => suggestion === null || suggestion.type === 'offloaded';

/** What leaves if the person says yes now. */
export const chosen = (state: State): CleanupApp[] => {
  const { off, added } = state.clean;
  return suggested(state).filter((app) => added.includes(app.bundleId) || (!isGuess(app) && !off.includes(app.bundleId)));
};

/** What looks unused but is of a kind that Griddo never suggests. */
export const protectedIdle = ({ apps, clean: { added } }: State): CleanupApp[] =>
  (apps ?? []).filter(({ bundleId, protection, idle }) => protection !== null && idle !== null && !added.includes(bundleId));

/** A number that grows with time. An app without any use comes before the others. */
const usedAt = ({ lastUse }: CleanupApp) => (lastUse?.type === 'on' ? Date.parse(lastUse.date) : 0);

const byColumn: Record<CleanSort, (one: CleanupApp, other: CleanupApp) => number> = {
  name: (one, other) => texts().compare(one.name, other.name),
  subject: (one, other) => texts().compare(one.subject, other.subject),
  size: (one, other) => totalBytes([one]) - totalBytes([other]),
  last: (one, other) => usedAt(other) - usedAt(one),
};

/** The list in the order of the chosen column. What iOS already took away has a group of its own at the end. */
export function sorted(state: State): CleanupApp[] {
  const { sort, down } = state.clean;
  const compare = byColumn[sort];
  return suggested(state).sort((one, other) => Number(one.offloaded) - Number(other.offloaded) || (down ? compare(other, one) : compare(one, other)));
}

/** Orders by a column. The same one again turns the order around. */
export const sortBy = (sort: CleanSort): void => patch('clean', (clean) => ({
  sort, down: clean.sort === sort ? !clean.down : sort === 'size' || sort === 'last',
}));

/** Checks or unchecks some apps. One that Griddo does not suggest leaves the list when it is unchecked. */
export const toggle = (ids: string[], on: boolean): void => patch('clean', ({ off, added }) => {
  const others = (list: string[]) => list.filter((id) => !ids.includes(id));
  if (!on) return { off: [...others(off), ...ids], added: others(added) };
  const guesses = (get().apps ?? []).filter((app) => isGuess(app) && ids.includes(app.bundleId)).map(({ bundleId }) => bundleId);
  return { off: others(off), added: [...added.filter((id) => !guesses.includes(id)), ...guesses] };
});

/** Puts on the list an app that Griddo does not suggest. Only the person does it. */
export const include = (bundleId: string): void => patch('clean', ({ off, added }) => ({
  off: off.filter((id) => id !== bundleId), added: [...added.filter((id) => id !== bundleId), bundleId],
}));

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
  const { plan, state } = get().clean;
  if (!plan || state === 'running') return;
  set({ dialog: null });
  patch('clean', { state: 'running', step: null, stopping: false, problem: null, result: null });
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

/** Leaves the result behind and goes back to the list, with what the person chose for the apps that are still there. */
export const finishCleaning = (): void => patch('clean', (clean) => {
  const { off, added, sort, down, result } = clean;
  const gone = (result?.apps ?? []).filter(({ fate }) => fate.type === 'removed').map(({ bundleId }) => bundleId);
  const left = (list: string[]) => list.filter((id) => !gone.includes(id));
  return { ...CLEAN, off: left(off), added: left(added), sort, down, cleaned: hasCleaned(clean) };
});
