import { type KeyboardEvent, useEffect, useRef, useState } from 'react';
import { AppIcon, CloudMark } from '../parts/app-icon';
import { Button, IconButton } from '../parts/button';
import { cx } from '../parts/cx';
import { giveFocus } from '../parts/keyboard';
import type { Folder } from '../service/types';
import { canEdit, nudge, renameFolder, shown, ungroup } from '../state/draft';
import { folderKey, foldersOf, itemKey } from '../state/layout';
import { get, patch, useApp, useTexts } from '../state/store';
import { pressOn } from './drag';
import { elementOf, focusToward } from './focus';
import { ARROWS, openMenu, openMenuBeside, withCommand } from './item';
import { scrollToPage } from './scroll';

const NAME_LENGTH = 24;

const closeFolder = () => { patch('board', { folder: null, renaming: false }); };

function FolderItem({ id, folder }: { id: string; folder: Folder }) {
  const { t } = useTexts();
  const key = itemKey(id);
  const item = useApp(({ items }) => items[id]);
  const carried = useApp(({ board: { drag } }) => drag?.keys.includes(key) ?? false);
  const name = item?.name ?? id;

  const onKeyDown = (event: KeyboardEvent<HTMLElement>) => {
    const arrow = ARROWS[event.key];
    if (arrow) {
      event.preventDefault();
      if (withCommand(event) || event.altKey) void nudge(key, arrow[0] || arrow[1] * (get().home?.grid.folderColumns ?? 1));
      else focusToward(event.currentTarget, arrow, '.folder-view');
    } else if (event.key === 'ContextMenu') {
      event.preventDefault();
      openMenuBeside(key, event.currentTarget);
    }
  };

  return (
    <button
      type="button" data-item={key} data-flip={key} className={cx('it', carried && 'is-hole')}
      aria-label={t('scr.posFolder', { a: item?.offloaded ? t('scr.cloudA', { a: name }) : name, f: folder.name })}
      onPointerDown={(event) => { pressOn(event, key); }}
      onFocus={() => { patch('board', { focus: key }); }}
      onClick={(event) => { openMenuBeside(key, event.currentTarget); }}
      onContextMenu={(event) => { event.preventDefault(); openMenu(key, event.clientX, event.clientY); }}
      onKeyDown={onKeyDown}
    >
      <AppIcon id={item?.icon ?? null} />
      <span className="lb" dir="auto">{item?.offloaded && <CloudMark />}{name}</span>
    </button>
  );
}

/** What is inside a folder, one page beside the other. Only one is in sight, so the others have numbers below. */
function FolderPages({ folder }: { folder: Folder }) {
  const { t } = useTexts();
  const row = useRef<HTMLDivElement>(null);
  const [seen, setSeen] = useState(0);
  /** The page where what is being carried would go. */
  const aim = useApp(({ board: { drag } }) => (drag?.target?.type === 'inside' ? drag.target.page : seen));
  const { pages } = folder;
  const look = () => {
    const { scrollLeft = 0, scrollWidth = 0, clientWidth = 0 } = row.current ?? {};
    const step = (scrollWidth - clientWidth) / Math.max(1, pages.length - 1);
    setSeen(step > 0 ? Math.round(scrollLeft / step) : 0);
  };
  return (
    <>
      <div ref={row} className="folder-pages" onScroll={look}>
        {pages.map((items, page) => (
          <div key={page} className="folder-page">{items.map((item) => <FolderItem key={item} id={item} folder={folder} />)}</div>
        ))}
      </div>
      {pages.length > 1 && (
        <div className="folder-dots">
          {pages.map((_, page) => (
            <button
              key={page} type="button" className={cx(page === seen ? 'is-on' : page === aim && 'is-hot')} aria-current={page === seen ? 'true' : undefined}
              aria-label={t('scr.folderPg', { n: page + 1, t: pages.length })} onClick={() => { scrollToPage(page); }}
            >
              {page + 1}
            </button>
          ))}
        </div>
      )}
    </>
  );
}

/** An open folder, over the screens. Its apps can be carried out of it. */
export function FolderView() {
  const { t } = useTexts();
  const id = useApp(({ board }) => board.folder);
  const screens = useApp(shown);
  const editing = useApp(canEdit);
  const carrying = useApp(({ board }) => board.drag !== null);
  const box = useRef<HTMLDivElement>(null);
  const folder = screens && foldersOf(screens.layout).find((one) => one.id === id);
  const open = folder !== null && folder !== undefined;

  useEffect(() => {
    if (!open || id === null) return undefined;
    const { renaming } = get().board;
    const name = box.current?.querySelector('input');
    if (renaming && name) {
      name.focus();
      name.select();
    } else {
      giveFocus(box.current?.querySelector<HTMLElement>('.it'), { preventScroll: true });
    }
    // Who closes the folder goes back to it, unless something is being carried out.
    return () => { if (!get().board.drag) giveFocus(elementOf(folderKey(id)), { preventScroll: true }); };
  }, [open, id]);

  if (!folder) return null;
  const { name, pages } = folder;
  return (
    <div
      className="folder-layer"
      onMouseDown={(event) => {
        if (event.target !== event.currentTarget) return;
        // The name is kept when the focus leaves it, which would only happen after the field is gone.
        if (document.activeElement instanceof HTMLElement) document.activeElement.blur();
        closeFolder();
      }}
      onKeyDown={(event) => {
        if (event.key !== 'Escape') return;
        event.stopPropagation();
        closeFolder();
      }}
    >
      <div ref={box} className="folder-view" role="dialog" aria-label={t('scr.folderA', { a: name, n: pages.flat().length })}>
        <div className="folder-head">
          {editing || carrying ? (
            <input
              key={`${folder.id} ${name}`} defaultValue={name} dir="auto" maxLength={Math.max(NAME_LENGTH, name.length)} aria-label={t('scr.folderName')}
              onBlur={({ target }) => {
                if (target.value.trim()) void renameFolder(folder.id, target.value);
                else target.value = name;
              }}
              onKeyDown={(event) => {
                if (event.key === 'Escape') event.currentTarget.value = name;
                if (event.key !== 'Enter') return;
                event.preventDefault();
                giveFocus(box.current?.querySelector<HTMLElement>('.it'));
              }}
            />
          ) : <h2 dir="auto">{name}</h2>}
          <IconButton icon="x" label={t('g.close')} onClick={closeFolder} />
        </div>
        <FolderPages key={folder.id} folder={folder} />
        {editing && (
          <div className="folder-foot">
            <span>{t('scr.folderHint')}</span>
            <Button kind="ghost" size="sm" onClick={() => void ungroup(folder.id)}>{t('scr.m.undo')}</Button>
          </div>
        )}
      </div>
    </div>
  );
}
