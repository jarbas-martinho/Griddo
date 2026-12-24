import type { Entry, Folder, Layout, Picked } from '../service/types';

/** Past the end of any list, which the Rust side reads as the end. */
export const END = 9999;

/** Names something on the board, in the state and in the page: `item:…` or `folder:…`. */
export const keyOf = (entry: Pick<Entry, 'type' | 'id'>): string => `${entry.type}:${entry.id}`;
export const itemKey = (id: string): string => `item:${id}`;
export const folderKey = (id: string): string => `folder:${id}`;

export function picked(key: string): Picked {
  const cut = key.indexOf(':');
  return { type: key.slice(0, cut) as Picked['type'], id: key.slice(cut + 1) };
}

export interface Found {
  place: number | 'dock';
  /** Position on the screen or in the dock: of the folder, when it is inside one. */
  index: number;
  entry: Entry;
  /** The folder that it is inside of. */
  folder: string | null;
}

const lists = ({ dock, pages }: Layout): [number | 'dock', Entry[]][] => [['dock', dock], ...pages.entries()];
const inside = (entry: Entry): string[] => (entry.type === 'item' ? [entry.id] : entry.pages.flat());

export function find(layout: Layout, key: string): Found | null {
  const { type, id } = picked(key);
  for (const [place, entries] of lists(layout)) {
    for (const [index, entry] of entries.entries()) {
      if (entry.type === type && entry.id === id) return { place, index, entry, folder: null };
      if (type === 'item' && entry.type === 'folder' && inside(entry).includes(id)) return { place, index, entry, folder: entry.id };
    }
  }
  return null;
}

export const foldersOf = (layout: Layout): Folder[] =>
  lists(layout).flatMap(([, entries]) => entries.filter((entry) => entry.type === 'folder'));

/** The items behind some keys. A folder stands for what is inside it. */
export const itemsOf = (layout: Layout, keys: readonly string[]): string[] =>
  keys.flatMap((key) => {
    const found = find(layout, key);
    return found ? (found.folder === null ? inside(found.entry) : [picked(key).id]) : [];
  });

/** Every item, in the order in which a person reads the screens. */
export const allItems = (layout: Layout): string[] => lists(layout).flatMap(([, entries]) => entries.flatMap(inside));

/** The same keys in the order in which a person reads the screens. */
export function inOrder(layout: Layout, keys: readonly string[]): string[] {
  const all = lists(layout).flatMap(([, entries]) => entries.flatMap((entry) => (entry.type === 'folder' ? [keyOf(entry), ...inside(entry).map(itemKey)] : [keyOf(entry)])));
  return all.filter((key) => keys.includes(key));
}
