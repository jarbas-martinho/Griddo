import { ask, ServiceError } from '../service';
import type { DetectedDevice, Home, ItemView } from '../service/types';
import { measureApps, reviewApps } from './apps';
import { forgetIcons, retryIcons } from './icons';
import { say } from './messages';
import { get, type Link, noIphone, set, texts } from './store';

const SEARCH_MS = 1500;
const WATCH_MS = 5000;

export const byId = (items: ItemView[]): Record<string, ItemView> => Object.fromEntries(items.map((item) => [item.id, item]));

/** Shows what was read from the iPhone. Another iPhone starts from nothing. */
export function see(home: Home): void {
  const same = get().home?.device.id === home.device.id;
  if (same) retryIcons();
  else forgetIcons();
  set((state) => ({
    ...(same ? {} : noIphone(state.ai)), home, items: byId(home.items), link: { type: 'open' },
    // What a copy would give depends on the apps of now.
    copies: same ? { ...state.copies, looks: {} } : noIphone(state.ai).copies,
  }));
  void learnMore(home, same);
}

/** The same for an iPhone that has just been opened, which is worth telling. */
export function arrive(home: Home): void {
  see(home);
  say(texts().t('connect.done', { name: home.device.name }));
}

/** What the app lives without: the failure of one of these is not told. */
async function learnMore(home: Home, same: boolean): Promise<void> {
  const still = () => get().home?.device.id === home.device.id;
  await Promise.allSettled([
    ask({ type: 'condition' }).then((condition) => { if (still()) set({ condition }); }),
    same ? null : ask({ type: 'guessWishes' }).then((wishes) => { if (still()) set({ wishes }); }),
    reviewApps().then(measureApps),
  ]);
}

async function reach(device: DetectedDevice): Promise<void> {
  set({ link: { type: 'opening', device } });
  try {
    arrive(await ask({ type: 'connect', id: device.id }));
  } catch (error) {
    const problem = error as ServiceError;
    const link: Link = problem.code === 'device.needsTrust' ? { type: 'asking', device, asked: true }
      : problem.code === 'device.locked' ? { type: 'locked', device }
        : { type: 'failed', device, problem };
    set({ link });
  }
}

/** Opens the iPhone that the person chose. It may make the iPhone ask its owner to trust this computer. */
export const connect = (device: DetectedDevice): Promise<void> => reach(device);

/** What the iPhones on the cable ask for, or the one to open now. */
function meet(devices: DetectedDevice[]): Link | DetectedDevice {
  const { link, home } = get();
  const device = devices.find(({ id }) => id === home?.device.id)
    ?? devices.find(({ id }) => 'device' in link && id === link.device.id)
    // Another iPhone takes the place of the draft, and losing changes is up to the person.
    ?? (devices.length === 1 && !home?.draft.changed ? devices[0] : undefined);
  if (!device) return devices.length ? { type: 'choosing', devices } : { type: 'searching', problem: null };

  const known = 'device' in link && link.device.id === device.id;
  if (known && link.type === 'failed') return link;
  if (device.readiness === 'locked') return { type: 'locked', device };
  // Opening it now would make the iPhone show the question, and that is up to the person.
  if (device.readiness === 'needsTrust') return { type: 'asking', device, asked: known && link.type === 'asking' && link.asked };
  return device;
}

/** Whether the cable has to be left alone for now. */
const busy = () => {
  const { link, home, writing, clean } = get();
  return link.type === 'opening' || writing.state === 'running' || clean.state === 'running'
    || (link.type === 'open' && home?.device.connection === 'simulated');
};

/** Looks once at what is on the cable. */
export async function look(): Promise<void> {
  if (busy()) return;
  const { link } = get();
  let devices: DetectedDevice[] = [];
  let problem: ServiceError | null = null;
  try {
    devices = await ask({ type: 'devices' });
  } catch (error) {
    problem = error as ServiceError;
  }
  // The person may have done something while the answer was on its way.
  if (busy() || get().link !== link) return;
  if (link.type === 'open') {
    if (devices.some(({ id }) => id === get().home?.device.id)) return;
    say(texts().t('side.lost'));
  }
  const next = problem ? { type: 'searching' as const, problem } : meet(devices);
  if ('id' in next) await reach(next);
  else set({ link: next });
}

/** Keeps looking at the cable until the returned function is called. */
export function watchCable(): () => void {
  let timer: ReturnType<typeof setTimeout> | undefined;
  let stopped = false;
  const turn = async () => {
    await look();
    if (!stopped) timer = setTimeout(() => void turn(), get().link.type === 'open' ? WATCH_MS : SEARCH_MS);
  };
  void turn();
  return () => {
    stopped = true;
    clearTimeout(timer);
  };
}

/** Forgets what went wrong and looks again at once. */
export async function lookAgain(): Promise<void> {
  set({ link: { type: 'searching', problem: null } });
  await look();
}

/** Opens a made-up iPhone, for who has none on the cable. */
export async function startDemo(): Promise<void> {
  try {
    arrive(await ask({ type: 'startDemo' }));
  } catch (problem) {
    set({ link: { type: 'searching', problem: problem as ServiceError } });
  }
}

/** Lets go of the iPhone and of everything about it. */
export async function leave(): Promise<void> {
  await ask({ type: 'disconnect' });
  set((state) => ({ ...noIphone(state.ai), link: { type: 'searching', problem: null }, step: 'connect' }));
}
