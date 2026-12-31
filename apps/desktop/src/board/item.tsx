import type { KeyboardEvent, MouseEvent } from 'react';
import { CloudMark } from '../parts/app-icon';
import { cx } from '../parts/cx';
import { Icon } from '../parts/icon';
import type { Cell, Entry } from '../service/types';
import { canEdit, nudge } from '../state/draft';
import { keyOf, picked } from '../state/layout';
import { closeToast } from '../state/messages';
import { isFound } from '../state/search';
import { get, patch, type State, useApp, useTexts } from '../state/store';
import { nicknameOf } from '../state/widget-names';
import { pressOn } from './drag';
import { cellStyle, Face, isWidget } from './face';
import { focusToward } from './focus';

export const ARROWS: Partial<Record<string, readonly [number, number]>> = {
  ArrowLeft: [-1, 0], ArrowRight: [1, 0], ArrowUp: [0, -1], ArrowDown: [0, 1],
};

export const withCommand = (event: { ctrlKey: boolean; metaKey: boolean }): boolean => event.ctrlKey || event.metaKey;

/** Picks things. The message about what was done before gives its place to the bar of what is picked. */
function pick(keys: (picked: string[]) => string[]): void {
  closeToast();
  patch('board', ({ picked: now }) => ({ picked: keys(now) }));
}

const toggled = (keys: string[], key: string) => (keys.includes(key) ? keys.filter((one) => one !== key) : [...keys, key]);

export const openFolder = (folder: string): void => { patch('board', { folder, renaming: false, picked: [], menu: null }); };

/** Opens the menu of something, or of everything that is picked when it is one of them. */
export function openMenu(key: string, x: number, y: number): void {
  if (!canEdit(get())) return;
  patch('board', ({ picked: keys }) => ({ menu: { keys: keys.includes(key) ? keys : [key], screen: null, x, y }, focus: key }));
}

/** The same, next to the thing itself, for who does not use a mouse. */
export function openMenuBeside(key: string, element: Element): void {
  const { right, top } = element.getBoundingClientRect();
  openMenu(key, right - 8, top + 12);
}

function onClick(event: MouseEvent, key: string): void {
  const { type, id } = picked(key);
  if (!canEdit(get())) {
    if (type === 'folder') openFolder(id);
  } else if (withCommand(event) || event.shiftKey) {
    pick((now) => toggled(now, key));
  } else if (type === 'folder') {
    openFolder(id);
  } else {
    pick((now) => (now.length === 1 && now[0] === key ? [] : [key]));
  }
}

function onKeyDown(event: KeyboardEvent<HTMLElement>, key: string): void {
  const arrow = ARROWS[event.key];
  const { type, id } = picked(key);
  if (arrow) {
    event.preventDefault();
    if (withCommand(event) || event.altKey) void nudge(key, arrow[0] || arrow[1] * (get().home?.grid.columns ?? 1));
    else focusToward(event.currentTarget, arrow, '.board');
  } else if (event.key === ' ') {
    event.preventDefault();
    if (canEdit(get())) pick((now) => toggled(now, key));
  } else if (event.key === 'Enter' && type === 'folder') {
    event.preventDefault();
    openFolder(id);
  } else if (event.key === 'Enter' || event.key === 'ContextMenu') {
    event.preventDefault();
    openMenuBeside(key, event.currentTarget);
  }
}

/** Whether something of the drawing is like this, for a part that only cares about one thing. */
const useBoard = <T,>(select: (board: State['board']) => T): T => useApp(({ board }) => select(board));

interface BoardItemProps {
  entry: Entry;
  cell: Cell;
  place: number | 'dock';
  /** Whether the Tab key stops here. The arrows go to the others. */
  stop: boolean;
  /** Whether the name shows under it. */
  named: boolean;
}

export function BoardItem({ entry, cell, place, stop, named }: BoardItemProps) {
  const { t } = useTexts();
  const key = keyOf(entry);
  const item = useApp(({ items }) => (entry.type === 'item' ? items[entry.id] : undefined));
  const isPicked = useBoard((board) => board.picked.includes(key));
  const carried = useBoard(({ drag }) => drag?.keys.includes(key) ?? false);
  const into = useBoard(({ drag }) => drag?.target?.type === 'folder' && drag.target.key === key);
  const searching = useBoard(({ find }) => find.trim() !== '');
  const nickname = useApp((state) => (entry.type === 'item' ? nicknameOf(state, entry.id) : null));
  const isNew = useApp(({ maker }) => maker.view === 'found' && Boolean(maker.found?.new.some(({ item: id }) => id === entry.id)));
  const found = useApp(({ items, board: { find } }) => isFound(entry, items, find, nickname));

  const name = entry.type === 'folder' ? entry.name : (nickname ?? item?.name ?? entry.id);
  const spoken = entry.type === 'folder' ? t('scr.folderA', { a: name, n: entry.pages.flat().length })
    : isWidget(item) ? (nickname ? t('wd.nickname', { a: nickname, b: item?.name ?? '' }) : t(item?.kind === 'widgetStack' ? 'wd.stackName' : 'wd.name', { a: name }))
      : item?.offloaded ? t('scr.cloudA', { a: name }) : name;

  return (
    <button
      type="button" data-item={key} data-flip={key} tabIndex={stop ? 0 : -1} style={cellStyle(cell)} title={named ? undefined : name}
      className={cx('it', carried && 'is-hole', isPicked && 'is-sel', searching && (found ? 'is-hit' : 'is-dim'), into && 'is-into', isNew && 'is-new')}
      aria-label={place === 'dock' ? t('scr.posDock', { a: spoken }) : t('scr.pos', { a: spoken, n: place + 1 })} aria-pressed={isPicked}
      onPointerDown={(event) => { pressOn(event, key); }}
      onFocus={() => { patch('board', { focus: key }); }}
      onClick={(event) => { onClick(event, key); }}
      onContextMenu={(event) => { event.preventDefault(); openMenu(key, event.clientX, event.clientY); }}
      onKeyDown={(event) => { onKeyDown(event, key); }}
    >
      <Face entry={entry} />
      <span className="lb" dir="auto">{item?.offloaded && <CloudMark />}{name}</span>
      {isNew && <span className="new-tag">{t('wd.new')}</span>}
      {isPicked && <span className="sel-dot"><Icon name="check" size={11} /></span>}
    </button>
  );
}

