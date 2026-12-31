import { ask, chooseExportFolder, type ServiceError } from '../service';
import type { MediaId, PhotosStep, PhotosView, PhotoView, Repeated } from '../service/types';
import { complain, say, toast } from './messages';
import { get, patch, PHOTO_FILTER, type PhotoFilter, PHOTOS, type Photos, type State, texts } from './store';
import { oneByOne } from './turns';

const MEGABYTE = 1_000_000;
/** The longest side of a small picture. The original would fill the memory of the computer. */
const SMALL = 240;

/** Does something with the photos of the iPhone of now. What comes after another iPhone took its place is left out. */
async function work<T>(doing: NonNullable<Photos['doing']>, what: () => Promise<T>, then: (answer: T) => void): Promise<void> {
  const owner = get().home?.device.id;
  if (!owner || get().photos.doing) return;
  const here = () => get().home?.device.id === owner;
  patch('photos', { doing, step: null, stopping: false, problem: null, result: null });
  try {
    const answer = await what();
    if (here()) then(answer);
  } catch (problem) {
    if (here()) patch('photos', { problem: problem as ServiceError });
  } finally {
    if (here()) patch('photos', { doing: null, step: null, stopping: false });
  }
}

/** Lists what the cable shows. It only happens when the person asks. */
export const analyze = (): Promise<void> => work('analyzing', () => ask({ type: 'analyzePhotos' }), (view) => {
  patch('photos', ({ withTheRest, keepList }) => ({ ...PHOTOS, withTheRest, keepList, view }));
  say(texts().t('ph.found', { n: view.files.length }));
});

/** Reads the files that may be the same from beginning to end, and tells which ones are. */
export const findRepeated = (): Promise<void> => work('comparing', () => ask({ type: 'findRepeated' }), (view) => {
  patch('photos', { view, tab: 'repeated' });
  say(texts().t('ph.groups', { n: view.repeated?.length ?? 0 }));
});

export function stopPhotos(): void {
  if (!get().photos.doing) return;
  patch('photos', { stopping: true });
  askToStop();
}

function askToStop(): void {
  ask({ type: 'stopPhotos' }).catch((problem: unknown) => { complain(problem as ServiceError); });
}

/** Hears how far the work with the photos is. */
export function hearPhotos(step: PhotosStep): void {
  if (!get().photos.doing) return;
  patch('photos', { step });
  // The request to stop can overtake the one that starts the work, and then nothing hears it.
  if (get().photos.stopping) askToStop();
}

/** Asks for a folder, copies what is picked to it and tells what was read back. */
export async function exportPicked(): Promise<void> {
  const { photos: { picked, withTheRest, keepList, doing } } = get();
  if (doing || !picked.size) return;
  let folder: string | null;
  try {
    folder = await chooseExportFolder();
  } catch (problem) {
    complain(problem as ServiceError);
    return;
  }
  if (folder === null) return;
  await work('exporting', () => ask({ type: 'exportPhotos', ids: [...picked], withTheRest, keepList }), (result) => {
    patch('photos', { result });
    toast(texts().t('ph.exported', { n: result.exported.length }));
  });
}

export const filterBy = (change: Partial<PhotoFilter>): void => patch('photos', ({ filter }) => ({ filter: { ...filter, ...change }, pages: 1 }));
export const clearFilter = (): void => patch('photos', { filter: PHOTO_FILTER, pages: 1 });

export const pick = (ids: readonly MediaId[], yes: boolean): void => patch('photos', ({ picked }) => {
  const next = new Set(picked);
  for (const id of ids) {
    if (yes) next.add(id);
    else next.delete(id);
  }
  return { picked: next };
});

const passes = ({ kind, format, bytes, taken }: PhotoView, filter: PhotoFilter): boolean => {
  const day = taken?.slice(0, 10) ?? null;
  return (filter.kind === 'all' || filter.kind === kind) && (filter.format === 'all' || filter.format === format) && bytes >= filter.least * MEGABYTE
    && (!filter.from || (day !== null && day >= filter.from)) && (!filter.to || (day !== null && day <= filter.to));
};

/** What the person asked to see, the newest first. What has no date comes at the end. */
export function shownPhotos({ photos: { view, tab, filter }, settings }: State): PhotoView[] {
  const inTab = ({ kind, bytes, screenshot }: PhotoView) =>
    tab === 'screenshots' ? screenshot : tab === 'videos' ? kind === 'video' && bytes >= settings.photos.largeVideoMb * MEGABYTE : true;
  return (view?.files ?? []).filter((file) => inTab(file) && passes(file, filter))
    .sort((one, other) => (other.taken ?? '').localeCompare(one.taken ?? '') || one.name.localeCompare(other.name));
}

/** The groups of files with the same content that have something the person asked to see. */
export function shownRepeated({ photos: { view, filter } }: State): Repeated[] {
  const files = new Map(view?.files.map((file) => [file.id, file]));
  return (view?.repeated ?? []).filter(({ members }) => members.some((id) => {
    const file = files.get(id);
    return file && passes(file, filter);
  }));
}

/** What the copies beyond the first one of each take. */
export const repeatedBytes = (groups: readonly Repeated[]): number => groups.reduce((sum, { members, bytes }) => sum + bytes * (members.length - 1), 0);

/** What an export would take now, with what makes one thing with a picked photo. */
export function pickedFiles({ photos: { view, picked, withTheRest } }: State): PhotoView[] {
  const ids = new Set(picked);
  if (withTheRest) for (const { members } of view?.groups ?? []) if (members.some((id) => picked.has(id))) for (const id of members) ids.add(id);
  return (view?.files ?? []).filter(({ id }) => ids.has(id));
}

/** Draws a picture again in the size of its place. */
async function shrink(source: string): Promise<string | null> {
  const image = new Image();
  image.src = source;
  await image.decode();
  const by = Math.min(1, SMALL / Math.max(image.naturalWidth, image.naturalHeight));
  const canvas = document.createElement('canvas');
  canvas.width = Math.max(1, Math.round(image.naturalWidth * by));
  canvas.height = Math.max(1, Math.round(image.naturalHeight * by));
  const context = canvas.getContext('2d');
  if (!context) return null;
  context.drawImage(image, 0, 0, canvas.width, canvas.height);
  return canvas.toDataURL('image/jpeg', 0.8);
}

const inTurn = oneByOne();

/** Brings the small picture of a photo that came into sight, one at a time. A format that this computer cannot open stays without it. */
export function showPreview(id: MediaId): Promise<void> {
  const { view } = get().photos;
  const same = (now: PhotosView | null) => now !== null && now.files === view?.files;
  return inTurn(async () => {
    if (!same(get().photos.view) || id in get().photos.previews) return;
    const source = await ask({ type: 'photoPreview', id }).catch(() => null);
    const small = source === null ? null : await shrink(source).catch(() => null);
    if (get().photos.view?.files.some((file) => file.id === id)) patch('photos', ({ previews }) => ({ previews: { ...previews, [id]: small } }));
  });
}
