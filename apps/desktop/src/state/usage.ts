import { ask, type ServiceError } from '../service';
import type { CleanupApp, LastUse, Wishes } from '../service/types';
import { unlist } from './apps';
import { chosen, toggle } from './clean';
import { contentOf } from './files';
import { complain, say, toast } from './messages';
import { redraw } from './redraw';
import { saveSettings } from './settings';
import { get, patch, type Picture, type Reading, set, type State, texts, type Usage } from './store';
import { oneByOne } from './turns';

/** What the Rust side can read. */
export const PICTURE_KINDS = ['image/png', 'image/jpeg', 'image/webp'];

let count = 0;

async function read(file: File): Promise<Picture> {
  const source = await redraw(file, get().settings.pictures.longestSide);
  count += 1;
  return { id: `picture-${count}`, name: file.name, source, base64: contentOf(source) };
}

const inTurn = oneByOne();

/** Puts pictures of the storage screen on the table. Nothing is sent yet. It says whether they had their chance. */
export function addPictures(files: Iterable<File>): Promise<boolean> {
  // The field that they come from is cleared right after this.
  const all = [...files];
  return inTurn(() => add(all));
}

async function add(all: File[]): Promise<boolean> {
  const { t } = texts();
  if (get().usage.state === 'reading') { toast(t('usage.busy')); return false; }
  const good = all.filter(({ type }) => PICTURE_KINDS.includes(type));
  const { most } = get().settings.pictures;
  const taken = good.slice(0, Math.max(0, most - get().usage.pictures.length));
  if (good.length < all.length) toast(t('fail.ai.pictureFormat'));
  else if (taken.length < good.length) toast(t('usage.most', { n: most }));
  if (!taken.length) return false;
  patch('usage', { adding: true });
  try {
    const pictures: Picture[] = [];
    // One after the other: a picture that is open takes a lot of memory.
    for (const file of taken) pictures.push(await read(file));
    patch('usage', (usage): Partial<Usage> => ({
      // The person may have gone on without them.
      state: usage.state === 'start' ? 'pictures' : usage.state, problem: null, pictures: [...usage.pictures, ...pictures],
    }));
  } catch {
    toast(t('usage.unreadable'));
  } finally {
    patch('usage', { adding: false });
  }
  return true;
}

export const removePicture = (id: string): void => patch('usage', (usage): Partial<Usage> => {
  const pictures = usage.pictures.filter((picture) => picture.id !== id);
  return { pictures, state: pictures.length ? 'pictures' : 'start' };
});

/** What the AI read, with the dates that the person changed. */
const corrected = (reading: Reading, fixed: Usage['fixed']): Reading => ({
  ...reading, apps: reading.apps.map((app) => (app.bundleId in fixed ? { ...app, lastUse: fixed[app.bundleId] ?? null } : app)),
});

/** Sends the pictures to the AI of the person, who checks what it read before anything is used. */
export async function readPictures(): Promise<void> {
  const { ai, usage: { pictures, adding }, home } = get();
  if (adding) return;
  if (!ai.ready) { set({ dialog: 'key' }); return; }
  patch('usage', { state: 'reading', problem: null });
  try {
    const reading = await ask({ type: 'aiReadUsage', files: pictures.map(({ base64 }) => base64) });
    if (get().home?.device.id === home?.device.id) patch('usage', ({ fixed }): Partial<Usage> => ({ state: 'check', read: corrected(reading, fixed) }));
  } catch (error) {
    if (get().usage.state !== 'reading') return;
    const problem = error as ServiceError;
    const gaveUp = problem.code === 'ai.cancelled';
    patch('usage', { state: 'pictures', problem: gaveUp ? null : problem });
    if (!gaveUp) say(texts().failure(problem));
  }
}

/** Gives up while the AI reads. */
export const stopReading = (): void => { void ask({ type: 'aiCancel' }).catch(() => undefined); };

/** The day when the first iPhone was sold. */
export const FIRST_DAY = '2007-06-29';

/** The date that the person meant: `0026` is 2026, `0202` lacks a number, and nobody used an app tomorrow. */
export function wholeDate(date: string): string | null {
  const meant = date.replace(/^00/, '20');
  return meant >= FIRST_DAY && meant <= today() ? meant : null;
}

/** Changes a date that the AI read, or leaves the app without one. */
export const correct = (bundleId: string, date: string | null): void => patch('usage', ({ read: reading, fixed: others }): Partial<Usage> => {
  const fixed = { ...others, [bundleId]: date ? { type: 'on' as const, date } : null };
  return { fixed, read: reading && corrected(reading, fixed) };
});

const keep = async (uses: Record<string, LastUse | null>) => { set({ apps: await ask({ type: 'setLastUses', uses }) }); };

/** Uses what the AI read, as the person left it. */
export async function acceptReading(): Promise<void> {
  const { read: reading, marks } = get().usage;
  // What the person answered is worth more than a picture, and a date that was taken out has to go.
  const dates = (reading?.apps ?? []).filter(({ bundleId }) => !(bundleId in marks));
  try {
    await keep(Object.fromEntries(dates.map(({ bundleId, lastUse }) => [bundleId, lastUse])));
    patch('usage', { state: 'answers', pictures: [], problem: null });
  } catch (problem) {
    complain(problem as ServiceError);
  }
}

/** Goes on without pictures: the person answers for each app. */
export const answerByHand = (): void => patch('usage', { state: 'answers' });
/** Goes back to the pictures, with the ones that were not used yet. What is known stays. */
export const morePictures = (): void => patch('usage', ({ pictures }): Partial<Usage> => ({
  state: pictures.length ? 'pictures' : 'start', read: null, problem: null,
}));

/** The day of the computer, as `2026-12-24`. */
export function today(): string {
  const now = new Date();
  return [now.getFullYear(), now.getMonth() + 1, now.getDate()].map((part) => String(part).padStart(2, '0')).join('-');
}

/** Answers "Do you still use it?". The same answer again takes it back. */
export async function mark(bundleId: string, answer: 'yes' | 'no'): Promise<void> {
  const again = get().usage.marks[bundleId] === answer;
  try {
    await keep({ [bundleId]: again ? null : answer === 'yes' ? { type: 'on', date: today() } : { type: 'never' } });
    // Other answers may have been given in the meantime.
    patch('usage', ({ marks }): Partial<Usage> => {
      const others = Object.fromEntries(Object.entries(marks).filter(([id]) => id !== bundleId));
      return { marks: again ? others : { ...others, [bundleId]: answer } };
    });
    if (answer === 'yes') unlist([bundleId]);
    // The last word of the person is that nobody uses it.
    else patch('clean', ({ off }) => ({ off: off.filter((id) => id !== bundleId) }));
  } catch (problem) {
    complain(problem as ServiceError);
  }
}

/** The apps that no picture dated, with the answers given by hand. */
export const undated = ({ apps, usage: { marks } }: State): CleanupApp[] =>
  (apps ?? []).filter(({ bundleId, lastUse }) => lastUse === null || bundleId in marks);

/** The answers of now. The ones that came with the screens do not hold for an app that is about to leave. */
export function answered(state: State): Wishes {
  const leaving = chosen(state).map(({ bundleId }) => bundleId);
  const staying = (ids: string[]) => ids.filter((id) => !leaving.includes(state.items[id]?.icon ?? ''));
  const { dock, daily, work } = state.wishes;
  return { dock: staying(dock), daily: staying(daily), work: staying(work) };
}

/**
 * Puts an item in one of the wishes, which takes it out of the others, or takes it out. An app that the person names is in
 * use, whatever its date says, and it only leaves the iPhone when the person checks it.
 */
export function wish(kind: keyof Wishes, id: string): void {
  const wishes = answered(get());
  const without = (list: string[]) => list.filter((other) => other !== id);
  const others = { dock: without(wishes.dock), daily: without(wishes.daily), work: without(wishes.work) };
  const named = !wishes[kind].includes(id);
  patch('wishes', named ? { ...others, [kind]: [...others[kind], id] } : others);
  const item = get().items[id];
  if (named && item?.kind === 'app' && item.icon) toggle([item.icon], false);
}

/** Says that an app can never be suggested for removal, or that it can. */
export async function protect(bundleId: string, on: boolean): Promise<void> {
  const { protections } = get().settings;
  const others = protections.bundleIds.filter((id) => id !== bundleId);
  await saveSettings({ protections: { ...protections, bundleIds: on ? [...others, bundleId] : others } });
}
