import { Fragment, type KeyboardEvent, useEffect, useLayoutEffect, useRef } from 'react';
import type { Translator } from '../i18n';
import { Icon, type IconName } from '../parts/icon';
import { giveFocus } from '../parts/keyboard';
import { moveKey } from '../parts/platform';
import { include } from '../state/clean';
import { canSort, moveScreen, moveTo, nameOf, nudge, sortScreen, takeOut, ungroup } from '../state/draft';
import { find, type Found } from '../state/layout';
import { toast } from '../state/messages';
import { patch, type State, useApp, useTexts } from '../state/store';
import { clamp } from './aim';
import { openFolder } from './item';

interface Choice { icon: IconName; text: string; run: () => void; hint?: string; off?: boolean }

const EDGE = 8;

/** What can be done with a whole screen. */
function aboutScreen(screen: number, screens: number, { t }: Translator): Choice[][] {
  return [[
    { icon: 'sort-descending', text: t('scr.puse'), run: () => void sortScreen(screen), off: !canSort(screen) },
    { icon: 'arrow-line-left', text: t('scr.pl'), run: () => void moveScreen(screen, screen - 1), off: screen === 0 },
    { icon: 'arrow-line-right', text: t('scr.pr'), run: () => void moveScreen(screen, screen + 1), off: screen === screens - 1 },
  ]];
}

/** What can be done with one thing, before the places where it can go. */
function aboutOne(key: string, { entry, folder }: Found, { t }: Translator): Choice[][] {
  if (folder) return [[{ icon: 'sign-out', text: t('scr.m.out'), run: () => void takeOut(key) }]];
  const held = moveKey();
  const steps: Choice[] = [
    { icon: 'arrow-u-up-left', text: t('scr.m.left'), hint: `${held} ←`, run: () => void nudge(key, -1) },
    { icon: 'arrow-u-up-right', text: t('scr.m.right'), hint: `${held} →`, run: () => void nudge(key, 1) },
  ];
  if (entry.type === 'item') return [steps];
  return [[
    { icon: 'folder-open', text: t('scr.m.open'), run: () => { openFolder(entry.id); } },
    { icon: 'swap', text: t('scr.m.undo'), run: () => void ungroup(entry.id) },
  ], steps];
}

/** The app behind something, when the person can remove it. */
function removable({ apps, items }: State, key: string): string | null {
  const icon = key.startsWith('item:') ? items[key.slice('item:'.length)] : undefined;
  return icon?.kind === 'app' && apps?.some(({ bundleId }) => bundleId === icon.icon) ? icon.icon : null;
}

function choices(state: State, texts: Translator): Choice[][] {
  const { home, board: { menu } } = state;
  if (!home || !menu) return [];
  const { layout } = home.draft;
  const { t } = texts;
  const { keys, screen } = menu;
  if (screen !== null) return aboutScreen(screen, layout.pages.length, texts);

  const [key] = keys;
  const only = keys.length === 1 && key ? { key, found: find(layout, key) } : null;
  const here = only?.found && !only.found.folder ? only.found.place : null;
  const go = (place: number | 'dock' | 'new') => () => {
    patch('board', { folder: null });
    void moveTo(keys, place);
  };
  const places: Choice[] = [
    ...layout.pages.flatMap((_, page): Choice[] => (page === here ? [] : [{ icon: 'device-mobile', text: t('scr.m.to', { n: page + 1 }), run: go(page) }])),
    ...(here === 'dock' ? [] : [{ icon: 'arrow-line-down' as const, text: t('scr.m.dock'), run: go('dock') }]),
    { icon: 'plus', text: t('scr.m.newp'), run: go('new') },
  ];
  const app = only && removable(state, only.key);
  const mark: Choice[] = app ? [{
    icon: 'trash', text: t('scr.m.clean'),
    run: () => {
      include(app);
      toast(t('scr.t.toclean', { a: nameOf(only.key) }));
    },
  }] : [];
  return [...(only?.found ? aboutOne(only.key, only.found, texts) : []), places, mark].filter((group) => group.length > 0);
}

/** The menu of the right button, which also opens with the keyboard. */
export function Menu() {
  const texts = useTexts();
  const menu = useApp(({ board }) => board.menu);
  const state = useApp((all) => (all.board.menu ? all : null));
  const box = useRef<HTMLDivElement>(null);
  const opener = useRef<Element>(null);

  // It opens where it was asked for, and moves just enough to be whole inside the window.
  useLayoutEffect(() => {
    const element = box.current;
    if (!element || !menu) return;
    const { width, height } = element.getBoundingClientRect();
    element.style.left = `${clamp(menu.x, EDGE, Math.max(EDGE, innerWidth - width - EDGE))}px`;
    element.style.top = `${clamp(menu.y, EDGE, Math.max(EDGE, innerHeight - height - EDGE))}px`;
    opener.current = document.activeElement;
    giveFocus(element.querySelector<HTMLElement>('button:not(:disabled)'), { preventScroll: true });
  }, [menu]);

  useEffect(() => {
    if (!menu) return undefined;
    const close = (event: Event) => {
      if (event.target instanceof Node && box.current?.contains(event.target)) return;
      patch('board', { menu: null });
    };
    addEventListener('pointerdown', close, true);
    addEventListener('resize', close);
    addEventListener('blur', close);
    return () => {
      removeEventListener('pointerdown', close, true);
      removeEventListener('resize', close);
      removeEventListener('blur', close);
    };
  }, [menu]);

  if (!state || !menu) return null;
  const close = () => {
    if (opener.current instanceof HTMLElement) giveFocus(opener.current, { preventScroll: true });
    patch('board', { menu: null });
  };
  const onKeyDown = (event: KeyboardEvent) => {
    const stops = [...(box.current?.querySelectorAll<HTMLElement>('button:not(:disabled)') ?? [])];
    const at = stops.findIndex((stop) => stop === document.activeElement);
    const next = { ArrowDown: at + 1, ArrowUp: at - 1, Home: 0, End: -1 }[event.key];
    if (next !== undefined) {
      event.preventDefault();
      giveFocus(stops.at(next % stops.length));
    } else if (event.key === 'Escape' || event.key === 'Tab') {
      event.preventDefault();
      event.stopPropagation();
      close();
    }
  };

  return (
    <div ref={box} className="menu" role="menu" onKeyDown={onKeyDown}>
      {choices(state, texts).map((group, index) => (
        <Fragment key={index}>
          {index > 0 && <hr />}
          {group.map(({ icon, text, run, hint, off }) => (
            <button key={text} type="button" role="menuitem" disabled={off} onClick={() => { close(); run(); }}>
              <Icon name={icon} size={16} /><span>{text}</span>{hint && <i>{hint}</i>}
            </button>
          ))}
        </Fragment>
      ))}
    </div>
  );
}
