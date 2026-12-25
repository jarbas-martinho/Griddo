import { act, cleanup, fireEvent, render, screen } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { afterEach, beforeEach, describe, expect, test, vi } from 'vitest';
import { draftOf, FakeService, homeOf, layoutOf, settle, viewOf } from '../test/fake';
import { showDraft } from '../state/draft';
import { toast } from '../state/messages';
import { arrive } from '../state/phone';
import { get, patch, set } from '../state/store';
import { Board } from './board';

const LAYOUT = layoutOf(['phone'], ['mail', 'maps'], ['bank'], ['notes']);
let service: FakeService;
const icon = (name: RegExp) => screen.getByRole('button', { name });

/** Nothing has a size in jsdom. Here the board is 800 pixels wide, with screens of 400 that go on behind the sheet at its right. */
function sizes(wide = 800): void {
  vi.spyOn(Element.prototype, 'getBoundingClientRect').mockImplementation(function box(this: Element) {
    const at = (left: number, top: number, width: number, height: number) => new DOMRect(left, top, width, height);
    const place = this.closest<HTMLElement>('[data-place]')?.dataset.place;
    if (this.matches('.pages')) return at(0, 0, wide, 600);
    if (this.closest('.dock')) return at(200, 610, 400, 80);
    return place === undefined ? at(0, 0, 0, 0) : at(Number(place) * 400, 0, 400, 600);
  });
}

beforeEach(async () => {
  service = new FakeService({ edit: draftOf(LAYOUT), preview: viewOf(LAYOUT) });
  arrive(homeOf({}, LAYOUT));
  set({ step: 'screens' });
  await settle();
  // A board without a width shows no screens.
  vi.spyOn(Element.prototype, 'clientWidth', 'get').mockReturnValue(800);
  vi.stubGlobal('ResizeObserver', class {
    readonly #tell: ResizeObserverCallback;
    constructor(tell: ResizeObserverCallback) { this.#tell = tell; }
    observe = (target: Element) => { this.#tell([{ target, contentRect: new DOMRect() } as unknown as ResizeObserverEntry], this); };
    unobserve = () => undefined;
    disconnect = () => undefined;
  });
  render(<Board />);
});

afterEach(() => {
  vi.unstubAllGlobals();
  vi.restoreAllMocks();
});

test('a stack of widgets is told from a widget', async () => {
  const size = { size: 'small', span: { columns: 2, rows: 2 } } as const;
  const home = homeOf({}, layoutOf(['phone'], ['mail', 'maps']));
  act(() => { arrive({ ...home, items: home.items.map((item) => (item.id === 'mail' ? { ...item, ...size, kind: 'widgetStack', name: 'Mail, Maps' } : { ...item, ...size, kind: 'widget' })) }); });
  await act(settle);
  expect(icon(/^Pilha de widgets: Mail, Maps/)).toHaveTextContent('Pilha');
  expect(icon(/^Widget Maps/)).toHaveTextContent('Widget');
});

describe('carrying something', () => {
  const carry = (name: RegExp, x: number, y: number) => {
    fireEvent.pointerDown(icon(name), { clientX: 10, clientY: 10, button: 0 });
    fireEvent.pointerMove(window, { clientX: x, clientY: y });
  };

  test('lets it go on a screen that is in sight, and not on one behind the sheet', async () => {
    sizes();
    carry(/^Mail/, 500, 100);
    fireEvent.pointerUp(window);
    await act(settle);
    expect(service.requests('edit')).toHaveLength(1);

    carry(/^Mail/, 900, 100);
    fireEvent.pointerUp(window);
    await act(settle);
    expect(service.requests('edit')).toHaveLength(1);
    expect(get().board.drag).toBeNull();
  });

  test.each([
    ['edit.screenTooFull', 0, 'Não cabe nesta tela'],
    ['edit.unknownSize', 0, 'O Griddo não mexe nesta tela'],
    ['edit.dockTooFull', 'dock', 'Barra cheia'],
    ['edit.widgetOutsideScreen', 'dock', 'Widget não cabe na barra'],
  ] as const)('says on the place itself why it is refused: %s', (why, place, text) => {
    act(() => { patch('board', { drag: { keys: ['item:mail'], target: { type: 'full', place, why }, preview: null, unit: 40, width: 40, height: 40 } }); });
    expect(screen.getByText(text)).toBeVisible();
  });
});

describe('looking for an app', () => {
  const looked: Element[] = [];
  beforeEach(() => {
    sizes();
    looked.length = 0;
    vi.spyOn(Element.prototype, 'scrollIntoView').mockImplementation(function look(this: Element) { looked.push(this); });
  });

  test('takes the board to it when it is not in sight', async () => {
    await userEvent.type(screen.getByRole('searchbox'), 'notes');
    expect(looked.at(-1)).toBe(icon(/^Notes/));
    expect(screen.getByRole('searchbox')).toHaveFocus();
  });

  test('takes the board to it when a part of it is behind the sheet', async () => {
    sizes(1_100);
    await userEvent.type(screen.getByRole('searchbox'), 'notes');
    expect(looked.at(-1)).toBe(icon(/^Notes/));
  });

  test('moves nothing when one is in sight already', async () => {
    await userEvent.type(screen.getByRole('searchbox'), 'bank');
    expect(looked).toEqual([]);
  });
});

test('picking something takes an older message off the bar of what is picked', async () => {
  toast('Mail foi para a tela 3');
  await userEvent.click(icon(/^Mail/));
  expect(get()).toMatchObject({ toast: null, board: { picked: ['item:mail'] } });
});

describe('the keyboard is never left on nothing', () => {
  const press = async (keys: string) => {
    await userEvent.keyboard(keys);
    await act(settle);
  };
  const focusOn = (element: HTMLElement) => { act(() => { element.focus(); }); };

  test('when the bar of what is picked goes away', async () => {
    focusOn(icon(/^Bank/));
    await press(' ');
    focusOn(icon(/^Limpar seleção/));
    await press('{Enter}');
    expect(icon(/^Bank/)).toHaveFocus();
  });

  test('when the search is left, which goes to what it found', async () => {
    focusOn(screen.getByRole('searchbox'));
    await press('maps{Escape}');
    expect(icon(/^Maps/)).toHaveFocus();
    focusOn(screen.getByRole('searchbox'));
    await press('{Escape}');
    expect(icon(/^Maps/)).toHaveFocus();
  });

  test('when a tool turns itself off, which gives it to the one beside it', async () => {
    service.answers.undo = draftOf(LAYOUT, { canRedo: true });
    act(() => { patch('board', { zoom: 0.75 }); });
    focusOn(icon(/^Diminuir/));
    await press('{Enter}');
    expect(icon(/^Ajustar à janela/)).toHaveFocus();

    arrive({ ...homeOf({}, LAYOUT), draft: draftOf(LAYOUT, { canUndo: true }) });
    await act(settle);
    focusOn(icon(/^Desfazer/));
    await press('{Enter}');
    expect(icon(/^Refazer/)).toHaveFocus();
  });

  test('but the mouse does not send it anywhere', async () => {
    await userEvent.click(icon(/^Bank/));
    await userEvent.click(icon(/^Limpar seleção/));
    expect(document.body).toHaveFocus();
    // The shortcut to undo is for who is on the mouse too.
    await press('{Control>}z{/Control}');
    act(() => { showDraft(draftOf(layoutOf(['phone'], ['maps', 'mail'], ['bank'], ['notes']))); });
    expect(document.body).toHaveFocus();
  });
});

describe('the names under the icons', () => {
  const open = (height: number) => {
    cleanup();
    vi.spyOn(Element.prototype, 'clientHeight', 'get').mockReturnValue(height);
    return render(<Board />).container.querySelector('.board');
  };

  test('are there in a window that is a little smaller than the smallest one', () => {
    expect(open(607)).not.toHaveClass('no-lb');
    expect(icon(/^Mail/)).not.toHaveAttribute('title');
  });

  test('are said by the pointer when there is no room for them', () => {
    expect(open(570)).toHaveClass('no-lb');
    expect(icon(/^Mail/)).toHaveAttribute('title', 'Mail');
    expect(icon(/^Phone/)).toHaveAttribute('title', 'Phone');
  });

  test('are written in the direction of their own language', () => {
    expect(screen.getByText('Mail')).toHaveAttribute('dir', 'auto');
  });
});
