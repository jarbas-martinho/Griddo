import { capture, type Motion } from '../board/flip';
import { ask, type ServiceError } from '../service';
import type { DraftView, Edit, Folder, Layout, Place, ScreensView } from '../service/types';
import { allItems, END, find, foldersOf, inOrder, itemsOf, keyOf, picked } from './layout';
import { closeToast, complain, toast } from './messages';
import { get, patch, set, type State, texts } from './store';
import { oneByOne } from './turns';

/** What is on the board: the iPhone of now, the draft, or how the draft would be. */
export const shown = ({ home, board: { view, drag } }: State): ScreensView | null =>
  home && (view === 'now' ? home.now : (drag?.preview ?? home.draft));

/** A suggestion has to be kept or dropped before anything else changes. */
export const canEdit = ({ home, step, board, suggestion }: State): boolean =>
  home !== null && step === 'screens' && board.view === 'draft' && suggestion.state !== 'ready' && suggestion.state !== 'thinking';

const draft = (): Layout => get().home?.draft.layout ?? { dock: [], pages: [] };

/** Puts another draft on the board. What was about to be written no longer is, and what was already written stays told. */
export function showDraft(next: DraftView, motion?: Motion): void {
  const { home } = get();
  if (!home) return;
  const now = shown(get());
  if (now) capture(now.layout, motion);
  // Its "undo" would take back this change, and not the one that it tells about.
  closeToast();
  set((state) => ({
    home: { ...home, draft: next },
    board: { ...state.board, picked: [], menu: null, drag: null },
    writing: state.writing.state === 'review' ? { ...state.writing, proposal: null, problem: null } : state.writing,
  }));
}

/** One change after the other, in the order in which the person made them. */
export const inTurn = oneByOne();

const NO_ROOM = ['edit.screenTooFull', 'edit.screenDoesNotFit'];

export interface EditOptions {
  /** Sends what does not fit to the next screen with room. */
  makeRoom?: boolean;
  motion?: Motion;
}

/** Changes the draft. Returns the new one, or `null` when the change was refused, which the person is told. */
export async function edit(change: Edit, said = '', { makeRoom = false, motion }: EditOptions = {}): Promise<DraftView | null> {
  if (!get().home) return null;
  try {
    const next = await inTurn(() => ask({ type: 'edit', edit: change, makeRoom }));
    showDraft(next, motion);
    if (said) toast(said, { label: texts().t('g.undo'), run: () => void undo() });
    return next;
  } catch (error) {
    const problem = error as ServiceError;
    const now = shown(get());
    if (now) capture(now.layout, motion);
    patch('board', { drag: null });
    const again = !makeRoom && NO_ROOM.includes(problem.code);
    complain(problem, again ? { label: texts().t('scr.makeRoom'), run: () => void edit(change, said, { makeRoom: true }) } : null);
    return null;
  }
}

/** The name of something, as the person sees it. */
export function nameOf(key: string, layout = draft()): string {
  const { type, id } = picked(key);
  return type === 'item' ? (get().items[id]?.name ?? id) : (foldersOf(layout).find((folder) => folder.id === id)?.name ?? '');
}

const placeName = (place: number | 'dock') => (place === 'dock' ? texts().t('scr.t.indock') : texts().t('scr.t.inscreen', { n: place + 1 }));

const wentTo = (keys: string[], b: string) =>
  keys.length === 1 && keys[0] ? texts().t('scr.t.moved', { a: nameOf(keys[0]), b }) : texts().t('scr.t.movedN', { n: keys.length, b });

/** Moves things to an exact place. Only a move to another place is worth telling. */
export function move(keys: string[], to: Place, motion?: Motion): Promise<DraftView | null> {
  const place = to.type === 'dock' ? 'dock' : to.type === 'screen' ? to.screen : to.type === 'newScreen' ? to.before : null;
  const same = keys.every((key) => {
    const found = find(draft(), key);
    return found?.folder === null && found.place === place;
  });
  const said = place === null || (same && to.type !== 'newScreen') ? '' : wentTo(keys, placeName(place));
  return edit({ type: 'move', picked: keys.map(picked), to }, said, { motion });
}

/** Moves things to the end of a screen or of the dock. */
export async function moveTo(keys: string[], place: number | 'dock' | 'new', motion?: Motion): Promise<void> {
  if (!canEdit(get()) || !keys.length) return;
  const to: Place = place === 'dock' ? { type: 'dock', index: END }
    : place === 'new' ? { type: 'newScreen', before: draft().pages.length }
      : { type: 'screen', screen: place, index: END };
  await move(inOrder(draft(), keys), to, motion);
}

/** Puts items in a new folder, which opens for its name to be written. The first item gives the place. */
async function createFolder(items: string[], motion?: Motion): Promise<void> {
  const { t } = texts();
  const next = await edit({ type: 'createFolder', name: t('scr.folderNew'), items }, t('scr.t.folder'), { motion });
  const made = next && foldersOf(next.layout).find(({ pages }) => items.every((item) => pages.flat().includes(item)));
  if (made) patch('board', { folder: made.id, renaming: true });
}

export async function makeFolder(keys: string[]): Promise<void> {
  if (!canEdit(get())) return;
  const items = itemsOf(draft(), inOrder(draft(), keys));
  if (items.length) await createFolder(items);
}

/** Lets things go over an app, which makes a folder, or over a folder. */
export async function dropOnto(keys: string[], target: string, motion?: Motion): Promise<void> {
  if (!canEdit(get())) return;
  const below = find(draft(), target)?.entry;
  if (!below) return;
  if (below.type === 'item') return createFolder([below.id, ...itemsOf(draft(), keys)], motion);
  const { t } = texts();
  const said = keys.length === 1 && keys[0] ? t('scr.t.infolder', { a: nameOf(keys[0]), b: below.name }) : wentTo(keys, below.name);
  await edit({ type: 'move', picked: keys.map(picked), to: { type: 'folder', folder: below.id, page: Math.max(0, below.pages.length - 1), index: END } }, said, { motion });
}

export async function renameFolder(folder: string, name: string): Promise<void> {
  const wanted = name.trim();
  if (!canEdit(get()) || !wanted || foldersOf(draft()).find(({ id }) => id === folder)?.name === wanted) return;
  await edit({ type: 'renameFolder', folder, name: wanted });
}

/** Takes a folder apart. What does not fit in its place goes to the next screen with room. */
export async function ungroup(folder: string): Promise<void> {
  if (!canEdit(get())) return;
  patch('board', { folder: null, renaming: false });
  await edit({ type: 'dissolveFolder', folder }, texts().t('scr.t.ungroup'), { makeRoom: true });
}

/** Takes an item out of its folder and leaves it right after the folder. */
export async function takeOut(key: string): Promise<void> {
  const found = find(draft(), key);
  if (!canEdit(get()) || !found?.folder) return;
  const index = found.index + 1;
  await move([key], found.place === 'dock' ? { type: 'dock', index } : { type: 'screen', screen: found.place, index });
}

/** The place of an item that goes a few places on inside its folder, or `null` at the first and at the last one. */
function placeInside({ id, pages }: Folder, item: string, by: number): Place | null {
  const page = pages.findIndex((items) => items.includes(item));
  const wanted = (pages[page]?.indexOf(item) ?? 0) + by;
  if (wanted >= 0 && wanted < (pages[page]?.length ?? 0)) return { type: 'folder', folder: id, page, index: wanted };
  const next = pages[page + Math.sign(by)];
  return next ? { type: 'folder', folder: id, page: page + Math.sign(by), index: by > 0 ? 0 : next.length - 1 } : null;
}

/**
 * Moves something a few places on, or back with a negative number. Past an edge, it goes to the next screen, or to the
 * next page of its folder.
 */
export async function nudge(key: string, by: number): Promise<void> {
  const found = find(draft(), key);
  if (!canEdit(get()) || !found) return;
  if (found.entry.type === 'folder' && found.folder) {
    const to = placeInside(found.entry, picked(key).id, by);
    if (to) await move([key], to);
    return;
  }
  const { place, index } = found;
  const wanted = index + by;
  const count = (place === 'dock' ? draft().dock : draft().pages[place])?.length ?? 0;
  patch('board', { focus: key });
  if (wanted >= 0 && wanted < count) {
    await move([key], place === 'dock' ? { type: 'dock', index: wanted } : { type: 'screen', screen: place, index: wanted });
  } else if (place !== 'dock') {
    const screen = place + Math.sign(by);
    if (screen >= 0 && screen < draft().pages.length) await move([key], { type: 'screen', screen, index: by > 0 ? 0 : END });
  }
}

export async function moveScreen(from: number, to: number): Promise<void> {
  if (canEdit(get()) && to >= 0 && to < draft().pages.length) await edit({ type: 'moveScreen', from, to }, texts().t('scr.t.page'));
}

/** When each item was last used, as a number that grows with time. */
function lastUses(): Map<string, number> {
  const { apps, items } = get();
  const byApp = new Map((apps ?? []).map(({ bundleId, lastUse }) => [bundleId, lastUse]));
  return new Map(Object.values(items).flatMap((item) => {
    const use = item.kind === 'app' && item.icon ? byApp.get(item.icon) : null;
    return use ? [[item.id, use.type === 'on' ? Date.parse(use.date) : 0]] : [];
  }));
}

/** Whether there is enough to put a screen in the order of use. */
export function canSort(screen: number): boolean {
  const uses = lastUses();
  return (draft().pages[screen] ?? []).filter((entry) => uses.has(entry.id)).length > 1;
}

/** Widgets first, then the apps from the last one used to the forgotten ones, then the folders. */
export async function sortScreen(screen: number): Promise<void> {
  const entries = draft().pages[screen];
  if (!canEdit(get()) || !entries) return;
  const uses = lastUses();
  const isApp = (id: string) => ['app', 'webClip'].includes(get().items[id]?.kind ?? '');
  const loose = entries.filter((entry) => entry.type === 'item');
  const wanted = [
    ...loose.filter(({ id }) => !isApp(id)),
    ...loose.filter(({ id }) => isApp(id)).sort((one, other) => (uses.get(other.id) ?? -1) - (uses.get(one.id) ?? -1)),
    ...entries.filter((entry) => entry.type === 'folder'),
  ];
  await edit({ type: 'move', picked: wanted.map((entry) => picked(keyOf(entry))), to: { type: 'screen', screen, index: 0 } }, texts().t('scr.t.sorted'));
}

async function travel(type: 'undo' | 'redo' | 'reset', motion?: Motion): Promise<void> {
  try {
    const next = await inTurn(() => ask({ type }));
    showDraft(next, motion);
    const { folder } = get().board;
    if (folder && !foldersOf(next.layout).some(({ id }) => id === folder)) patch('board', { folder: null, renaming: false });
  } catch (problem) {
    complain(problem as ServiceError);
  }
}

export async function undo(motion?: Motion): Promise<void> {
  if (get().home?.draft.canUndo) await travel('undo', motion);
}

export async function redo(): Promise<void> {
  if (get().home?.draft.canRedo) await travel('redo');
}

/** Goes back to how the iPhone is. */
export async function reset(): Promise<void> {
  if (get().home?.draft.changed) await travel('reset', { big: true });
}

/** How many apps and sites there are on the screens and in the dock. */
export const countApps = (layout: Layout, items: State['items']): number =>
  allItems(layout).filter((id) => ['app', 'webClip'].includes(items[id]?.kind ?? '')).length;
