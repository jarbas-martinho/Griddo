import { ask, type ServiceError } from '../service';
import type { AppChange, HealthHistory, HealthView } from '../service/types';
import { suggested, toggle } from './clean';
import { complain, say } from './messages';
import { go } from './navigation';
import { saveSettings } from './settings';
import { get, patch, texts } from './store';

/** Does something about the iPhone of now, and leaves out what comes after another one took its place. */
async function about<T>(what: () => Promise<T>, then: (answer: T) => void): Promise<void> {
  const owner = get().home?.device.id;
  const answer = await what();
  if (get().home?.device.id === owner) then(answer);
}

const keepHistory = (history: HealthHistory): void => patch('health', { history });

/** What is known without asking the iPhone anything. */
export async function openHealth(): Promise<void> {
  await Promise.allSettled([
    get().health.measuring ? null : about(() => ask({ type: 'health' }), (view) => { if (view) patch('health', { view }); }),
    about(() => ask({ type: 'healthHistory' }), keepHistory),
  ]);
}

/** Measures the iPhone. The apps come in small groups, and what came already shows. */
export async function measureHealth(): Promise<void> {
  const owner = get().home?.device.id;
  if (!owner || get().health.measuring) return;
  const here = () => get().home?.device.id === owner;
  patch('health', { measuring: true, stopping: false, problem: null });
  try {
    const view = await ask({ type: 'measureHealth' });
    if (!here()) return;
    patch('health', { view });
    say(texts().t(view.complete ? 'hl.saidDone' : 'hl.saidPart'));
    await about(() => ask({ type: 'healthHistory' }), keepHistory);
  } catch (problem) {
    if (here()) patch('health', { problem: problem as ServiceError });
  } finally {
    if (here()) patch('health', { measuring: false, stopping: false });
  }
}

export function stopHealth(): void {
  if (!get().health.measuring) return;
  patch('health', { stopping: true });
  askToStop();
}

function askToStop(): void {
  ask({ type: 'stopHealth' }).catch((problem: unknown) => { complain(problem as ServiceError); });
}

export function hearHealth(view: HealthView): void {
  if (!get().health.measuring) return;
  patch('health', { view });
  // The request to stop can overtake the one that starts the measurement, and then nothing hears it.
  if (get().health.stopping) askToStop();
}

/** Whether the measurements stay on the disk. What is there already only leaves when the person erases it. */
export async function rememberHealth(keep: boolean): Promise<void> {
  if (await saveSettings({ health: { ...get().settings.health, keepHistory: keep } })) await openHealth();
}

/** Erases what was kept about one iPhone. */
export async function forgetHealth(key: string): Promise<void> {
  try {
    await about(() => ask({ type: 'forgetHealth', key }), keepHistory);
    say(texts().t('hl.forgot'));
  } catch (problem) {
    complain(problem as ServiceError);
  }
}

/** Goes to the cleanup to review the apps. Coming from here, nothing starts checked. */
export function reviewInCleanup(): void {
  toggle(suggested(get()).map(({ bundleId }) => bundleId), false);
  go('clean');
}

/** What is worth telling between two measurements. */
export const isChange = ({ presence, data, app }: AppChange): boolean => presence !== 'stayed' || Boolean(data) || Boolean(app);
