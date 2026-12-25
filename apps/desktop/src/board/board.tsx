import { type MouseEvent, useEffect, useLayoutEffect, useRef } from 'react';
import { Button, IconButton } from '../parts/button';
import { cx } from '../parts/cx';
import { Icon } from '../parts/icon';
import type { TextKey } from '../i18n';
import type { ScreensView } from '../service/types';
import { canEdit, makeFolder, moveTo, shown } from '../state/draft';
import { keyOf } from '../state/layout';
import { toast } from '../state/messages';
import { get, patch, texts, useApp, useTexts } from '../state/store';
import { usedSpaces } from './as-text';
import { useBox } from './box';
import { boardUnit } from './fit';
import { play } from './flip';
import { keepFocus } from './focus';
import { FolderView } from './folder';
import { BoardItem } from './item';
import { dockCell } from './mini';
import { Toolbar } from './toolbar';

/** Under this size the names would not be readable. Only the icons show, and the pointer says the names. */
const NAMED = 32;

/** What a place says while something that it cannot take is over it. */
const REFUSALS: Partial<Record<string, TextKey>> = {
  'edit.unknownSize': 'scr.leftAlone', 'edit.dockTooFull': 'scr.fullDock', 'edit.widgetOutsideScreen': 'scr.noDockW',
};

/** Why a place would not take what is over it now. */
function useRefusal(place: number | 'dock'): TextKey | null {
  const why = useApp(({ board: { drag } }) => (drag?.target?.type === 'full' && drag.target.place === place ? drag.target.why : null));
  return why === null ? null : (REFUSALS[why] ?? 'scr.full');
}

interface ScreenProps {
  screens: ScreensView;
  screen: number;
  /** Key of the one where the Tab key stops. */
  stop: string | null;
  /** Whether there is room for the names under the icons. */
  named: boolean;
  editing: boolean;
}

function Screen({ screens: { layout, cells }, screen, stop, named, editing }: ScreenProps) {
  const { t } = useTexts();
  const refusal = useRefusal(screen);
  const room = useApp(({ home }) => (home ? home.grid.columns * home.grid.rows : 0));
  const entries = layout.pages[screen] ?? [];
  const places = cells[screen] ?? [];
  const used = usedSpaces(places);
  const undrawn = places.filter((cell) => cell === null).length;
  const name = t('g.screen', { n: screen + 1 });

  const openOptions = (event: MouseEvent) => {
    const { right, bottom } = event.currentTarget.getBoundingClientRect();
    patch('board', { menu: { keys: [], screen, x: right - 210, y: bottom + 4 } });
  };

  return (
    <section className="page" data-screen={screen} aria-label={name}>
      <header>
        <h2>{name}</h2>
        <span title={t('g.spacesLong', { a: used, b: room })}>{t('g.spaces', { a: used, b: room })}</span>
        {editing && <IconButton icon="dots-three" label={t('scr.pmenu', { n: screen + 1 })} onClick={openOptions} />}
      </header>
      <div className={cx('sheet', refusal && 'is-full')} data-place={screen}>
        <div className="grid">
          {entries.map((entry, index) => {
            const cell = places[index];
            const key = keyOf(entry);
            return cell && <BoardItem key={key} entry={entry} cell={cell} place={screen} stop={key === stop} named={named} />;
          })}
          {entries.length === 0 && <p className="sheet-empty">{t('scr.empty')}</p>}
        </div>
        {refusal && <p className="sheet-full">{t(refusal)}</p>}
      </div>
      {undrawn > 0 && <p className="sheet-undrawn">{t('scr.undrawn', { n: undrawn })}</p>}
    </section>
  );
}

/** A screen that does not exist yet. */
function NewScreen() {
  const { t } = useTexts();
  const carrying = useApp(({ board }) => board.drag !== null);
  const over = useApp(({ board: { drag } }) => drag?.target?.type === 'new');
  const make = () => {
    const { picked } = get().board;
    if (picked.length) void moveTo(picked, 'new');
    else toast(texts().t('scr.newHow'));
  };
  return (
    <section className="page page-new">
      <header aria-hidden="true" />
      <button type="button" data-new-screen className={cx('sheet-new', over && 'is-hot')} onClick={make}>
        <Icon name="plus" size={22} /><span>{t(carrying ? 'scr.newDrop' : 'scr.new')}</span>
      </button>
    </section>
  );
}

function Dock({ screens: { layout }, stop, named }: Pick<ScreenProps, 'screens' | 'stop' | 'named'>) {
  const { t } = useTexts();
  const refusal = useRefusal('dock');
  const room = useApp(({ home }) => home?.grid.dockCapacity ?? 0);
  return (
    <div className="dock-row">
      <div className="dock-at">
        <p className="dock-lb"><b>{t('g.dock')}</b>{t('g.spaces', { a: layout.dock.length, b: room })}</p>
        <div className={cx('dock glass-dock', refusal && 'is-full')} role="group" aria-label={t('g.dock')}>
          <div className="grid">
            {layout.dock.map((entry, index) => {
              const key = keyOf(entry);
              return <BoardItem key={key} entry={entry} cell={dockCell(index)} place="dock" stop={key === stop} named={named} />;
            })}
          </div>
          {refusal && <p className="sheet-full">{t(refusal)}</p>}
        </div>
      </div>
    </div>
  );
}

/** What to do with everything that is picked. */
function PickedBar() {
  const { t } = useTexts();
  const picked = useApp(({ board }) => board.picked);
  const carrying = useApp(({ board }) => board.drag !== null);
  if (!picked.length || carrying) return null;
  const openPlaces = (event: MouseEvent) => {
    const { left, top } = event.currentTarget.getBoundingClientRect();
    patch('board', { menu: { keys: picked, screen: null, x: left, y: top - 250 } });
  };
  return (
    <div className="selbar glass" role="toolbar" aria-label={t('scr.sel', { n: picked.length })}>
      <b>{t('scr.sel', { n: picked.length })}</b>
      <Button kind="ghost" size="sm" icon="arrows-left-right" onClick={openPlaces}>{t('scr.selMove')}</Button>
      {picked.length > 1 && <Button kind="ghost" size="sm" icon="folder-simple-plus" onClick={() => void makeFolder(picked)}>{t('scr.selFolder')}</Button>}
      <IconButton icon="x" iconSize={16} label={t('scr.selClear')} onClick={() => { patch('board', { picked: [] }); }} />
    </div>
  );
}

/** Every screen of the iPhone, side by side, with the dock below. */
export function Board() {
  const { t } = useTexts();
  const [box, measure] = useBox();
  const scroller = useRef<HTMLDivElement>(null);
  const screens = useApp(shown);
  const grid = useApp(({ home }) => home?.grid);
  const editing = useApp((state) => canEdit(state) || state.board.drag !== null);
  const { view, zoom, focus, folder, picked, menu, drag } = useApp(({ board }) => board);

  useLayoutEffect(() => { if (screens) play(screens.layout); }, [screens]);
  const free = !folder && !menu && !drag;
  useEffect(() => { if (free) keepFocus(); }, [screens, picked, zoom, free]);

  const unit = grid && box.width > 0 ? boardUnit(box, grid, zoom) : 0;
  // The message at the foot of the window is not inside the board, and has to stay over the dock and the bar.
  useLayoutEffect(() => {
    const { style } = document.documentElement;
    if (unit) style.setProperty('--board-u', `${unit.toFixed(2)}px`);
    return () => { style.removeProperty('--board-u'); };
  }, [unit]);

  if (!screens || !grid) return null;
  const { layout } = screens;
  const named = unit >= NAMED;
  const keys = [...layout.pages.flat(), ...layout.dock].map(keyOf);
  const stop = keys.find((key) => key === focus) ?? keys[0] ?? null;
  const clear = (event: MouseEvent) => {
    if (event.target instanceof Element && event.target.closest('button')) return;
    if (get().board.picked.length) patch('board', { picked: [] });
  };

  return (
    <div ref={measure} className={cx('board', !editing && 'is-locked', !named && 'no-lb')} style={{ '--u': `${unit.toFixed(2)}px` }}>
      <div className="board-in" inert={folder !== null}>
        <div ref={scroller} className="pages" onClick={clear}>
          <div className="pages-in">
            {box.width > 0 && layout.pages.map((_, screen) => <Screen key={screen} screens={screens} screen={screen} stop={stop} named={named} editing={editing} />)}
            {box.width > 0 && editing && <NewScreen />}
          </div>
        </div>
        <Toolbar scroller={scroller} />
        <Dock screens={screens} stop={stop} named={named} />
        {view === 'now' && <p className="selbar glass is-note"><Icon name="lock-simple" weight="fill" size={14} />{t('scr.nowNote')}</p>}
        <PickedBar />
      </div>
      <FolderView />
    </div>
  );
}
