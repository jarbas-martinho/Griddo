import type { Translator } from '../i18n';
import { ask, ServiceError } from '../service';
import type { DetectedDevice, Home, ItemView } from '../service/types';
import { measureApps, reviewApps } from './apps';
import { forgetIcons, retryIcons } from './icons';
import { find, hasFolder } from './layout';
import { say, toast } from './messages';
import { type Board, get, type Link, noIphone, patch, set, type State, texts } from './store';

const SEARCH_MS = 1500;
const WATCH_MS = 5000;

export const byId = (items: ItemView[]): Record<string, ItemView> => Object.fromEntries(items.map((item) => [item.id, item]));

/** The board without what is no longer on the iPhone. The screens wait behind an open folder, so one that is gone closes. */
function onlyThere(board: Board, { now, draft }: Home): Board {
  const { layout } = board.view === 'now' ? now : draft;
  const picked = board.picked.filter((key) => find(layout, key));
  return { ...board, picked, menu: null, ...(!hasFolder(layout, board.folder) && { folder: null, renaming: false }) };
}

/** Shows what was read from the iPhone. Another iPhone starts from nothing. */
export function see(home: Home): void {
  const same = get().home?.device.id === home.device.id;
  if (same) retryIcons();
  else forgetIcons();
  set((state) => ({
    ...(same ? { board: onlyThere(state.board, home) } : noIphone(state.ai)), home, items: byId(home.items), link: { type: 'open' },
    // What a copy would give depends on the apps of now.
    // What was there before the new widget is about the other one too.
    ...(!same && { maker: { ...state.maker, marked: false, found: null, plan: null, result: null } }),
    copies: same ? { ...state.copies, looks: {} } : noIphone(state.ai).copies,
  }));
  void learnMore(home, same);
}

/** The same for an iPhone that has just been opened, which is worth telling. */
export function arrive(home: Home): void {
  const { home: before, step } = get();
  see(home);
  const text = texts().t('connect.done', { name: home.device.name });
  // One that takes the place of another has to be seen too. The title of the first step already says it.
  if (before && before.device.id !== home.device.id && step !== 'connect') toast(text);
  else say(text);
}

/** What the app lives without: the failure of one of these is not told. */
async function learnMore(home: Home, same: boolean): Promise<void> {
  const still = () => get().home?.device.id === home.device.id;
  await Promise.allSettled([
    ask({ type: 'condition' }).then((condition) => { if (still()) set({ condition }); }),
    same ? null : ask({ type: 'guessWishes' }).then((wishes) => { if (still()) set({ wishes }); }),
    ask({ type: 'backups' }).then((view) => { if (still()) patch('copies', { view }); }),
    reviewApps().then(measureApps),
  ]);
}

/** What an iPhone that is not open yet waits for, in words, or what went wrong with it. */
export function asksFor(link: Link, { t, failure }: Translator): string | null {
  switch (link.type) {
    case 'locked': return t('connect.w2');
    case 'asking': return t(link.asked ? 'connect.w3' : 'connect.w3ask');
    case 'choosing': return t('connect.choose');
    case 'searching':
    case 'failed': return link.problem && failure(link.problem);
    default: return null;
  }
}

/** Shows how far the computer got with the iPhone, and says what it waits for, unless it was the same `before`. */
function stand(link: Link, before: Link | null): void {
  set({ link });
  const text = asksFor(link, texts());
  if (text && text !== (before && asksFor(before, texts()))) say(text);
}

async function reach(device: DetectedDevice, before: Link | null): Promise<void> {
  set({ link: { type: 'opening', device } });
  try {
    arrive(await ask({ type: 'connect', id: device.id }));
  } catch (error) {
    const problem = error as ServiceError;
    const link: Link = problem.code === 'device.needsTrust' ? { type: 'asking', device, asked: true }
      : problem.code === 'device.locked' ? { type: 'locked', device }
        : { type: 'failed', device, problem };
    stand(link, before);
  }
}

/** Opens the iPhone that the person chose. It may make the iPhone ask its owner to trust this computer. */
export const connect = (device: DetectedDevice): Promise<void> => reach(device, null);

/** Whether another iPhone would take the place of something that the person did: the draft, the dates, their pictures or the list to remove. */
export function hasWork({ home, apps, usage, clean }: State): boolean {
  const hasList = clean.state !== 'done' && [clean.listed, clean.on, clean.off].some(({ length }) => length > 0);
  return (home?.draft.changed ?? false) || usage.pictures.length > 0 || (apps?.some(({ lastUse }) => lastUse !== null) ?? false) || hasList;
}

/** What the iPhones on the cable ask for, or the one to open now. */
function meet(devices: DetectedDevice[]): Link | DetectedDevice {
  const { link, home } = get();
  const device = devices.find(({ id }) => id === home?.device.id)
    ?? devices.find(({ id }) => 'device' in link && id === link.device.id)
    // Losing what was done is up to the person.
    ?? (devices.length === 1 && !hasWork(get()) ? devices[0] : undefined);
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
  const { link, writing, clean } = get();
  return link.type === 'opening' || writing.state === 'running' || clean.state === 'running';
};

const inDemo = () => get().link.type === 'open' && get().home?.device.connection === 'simulated';
/** Whether the person knows of the iPhone that is on the cable during the demonstration. */
let told = false;

/** The demonstration needs no cable, but the iPhone that somebody plugs in is not the one on the screen. */
async function lookFromDemo(): Promise<void> {
  const devices = await ask({ type: 'devices' }).catch(() => []);
  if (!inDemo()) return;
  const { t } = texts();
  if (devices.length > 0 && !told) toast(t('connect.real'), { label: t('connect.leave'), run: () => void leave() });
  told = devices.length > 0;
}

/** Looks once at what is on the cable. */
export async function look(): Promise<void> {
  if (busy()) return;
  if (inDemo()) { await lookFromDemo(); return; }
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
  if ('id' in next) await reach(next, link);
  else stand(next, link);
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
  told = get().link.type !== 'searching';
  try {
    arrive(await ask({ type: 'startDemo' }));
  } catch (problem) {
    stand({ type: 'searching', problem: problem as ServiceError }, null);
  }
}

/** Lets go of the iPhone and of everything about it. */
export async function leave(): Promise<void> {
  await ask({ type: 'disconnect' });
  set((state) => ({ ...noIphone(state.ai), link: { type: 'searching', problem: null }, step: 'connect' }));
  await look();
}
