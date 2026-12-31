import type { Entry } from '../service/types';
import type { State } from './store';

const plain = (text: string) => text.toLowerCase().normalize('NFD').replace(/\p{M}/gu, '');

/** Whether a name has the words that the person wrote. */
export const says = (name: string, words: string): boolean => plain(name).includes(plain(words.trim()));

/** Whether something on the screens is what the person looks for: a folder also is, by what is inside it. */
export const isFound = (entry: Entry, items: State['items'], words: string, nickname: string | null = null): boolean =>
  entry.type === 'item'
    ? says(items[entry.id]?.name ?? '', words) || (nickname !== null && says(nickname, words))
    : says(entry.name, words) || entry.pages.flat().some((id) => says(items[id]?.name ?? '', words));
