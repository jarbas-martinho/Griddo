import { act, fireEvent, render, screen, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { afterEach, beforeEach, describe, expect, test, vi } from 'vitest';
import { draftOf, FakeService, homeOf, layoutOf, settle, viewOf } from '../test/fake';
import { takeOut } from '../state/draft';
import { arrive } from '../state/phone';
import { get, patch, set } from '../state/store';
import { Board } from './board';

const LAYOUT = layoutOf(['phone'], ['mail', ['Play', 'chess', 'cards', 'dice']]);
let service: FakeService;

beforeEach(() => { service = new FakeService(); });
afterEach(() => { vi.restoreAllMocks(); });

/** The screens with a folder that has these pages. */
function withPages(...pages: string[][]) {
  const layout = layoutOf(['phone'], ['mail']);
  layout.pages[0]?.push({ type: 'folder', id: 'Play#1', name: 'Play', pages });
  return layout;
}
const inside = (name: string) => screen.getByRole('button', { name: `${name}, na pasta Play` });

async function open(layout = LAYOUT) {
  arrive(homeOf({}, layout));
  set({ step: 'screens' });
  await settle();
  render(<Board />);
  act(() => { patch('board', { folder: 'Play#1' }); });
}

test('the keyboard stays in the folder when an app leaves it', async () => {
  await open();
  inside('Chess').focus();
  service.answers.edit = draftOf(layoutOf(['phone'], ['mail', ['Play', 'cards', 'dice'], 'chess']));
  await act(() => takeOut('item:chess'));
  expect(inside('Cards')).toHaveFocus();
});

test('and on the page that the app left, for as long as there is one', async () => {
  await open(withPages(['chess', 'cards'], ['dice', 'go', 'maze']));
  const leaves = async (name: string, ...pages: string[][]) => {
    inside(name).focus();
    service.answers.edit = draftOf(withPages(...pages));
    await act(() => takeOut(`item:${name.toLowerCase()}`));
  };
  await leaves('Go', ['chess', 'cards'], ['dice', 'maze']);
  expect(inside('Maze')).toHaveFocus();
  await leaves('Maze', ['chess', 'cards'], ['dice']);
  expect(inside('Dice')).toHaveFocus();
  await leaves('Dice', ['chess', 'cards']);
  expect(inside('Cards')).toHaveFocus();
});

test('only a folder with more than one page shows the numbers of its pages', async () => {
  await open();
  expect(screen.queryByRole('button', { name: /^Página/ })).toBeNull();
});

test('the numbers of the pages take the person to each one', async () => {
  await open(withPages(['chess', 'cards'], ['dice']));
  const pages = within(screen.getByRole('dialog')).getAllByRole('button', { name: /^Página/ });
  expect(pages.map((page) => page.getAttribute('aria-label'))).toEqual(['Página 1 de 2', 'Página 2 de 2']);
  expect(pages[0]).toHaveAttribute('aria-current', 'true');

  const look = vi.spyOn(Element.prototype, 'scrollIntoView');
  await userEvent.click(pages[1] as HTMLElement);
  expect(look.mock.contexts.at(-1)).toContainElement(inside('Dice'));
});

describe('carrying something over the number of a page', () => {
  /** Nothing has a size in jsdom. Here the pages are at the left, one beside the other, and their numbers are below. */
  const sizes = () => {
    vi.spyOn(Element.prototype, 'getBoundingClientRect').mockImplementation(function box(this: Element) {
      const at = (left: number, top: number, width: number, height: number) => new DOMRect(left, top, width, height);
      const place = [...(this.parentElement?.children ?? [])].indexOf(this);
      if (this.matches('.folder-view')) return at(0, 0, 300, 420);
      if (this.matches('.folder-page')) return at(place * 300, 50, 300, 300);
      if (this.matches('.folder-dots button')) return at(100 + place * 30, 370, 28, 26);
      return at(0, 0, 0, 0);
    });
  };
  const carryTo = (x: number, y: number) => {
    fireEvent.pointerDown(inside('Chess'), { clientX: 10, clientY: 60, button: 0 });
    fireEvent.pointerMove(window, { clientX: x, clientY: y });
  };

  beforeEach(async () => {
    const layout = withPages(['chess', 'cards'], ['dice'], ['go']);
    service = new FakeService({ edit: draftOf(layout), preview: viewOf(layout) });
    await open(layout);
    sizes();
  });

  test('takes it to that page, and not to the last one', async () => {
    carryTo(140, 380);
    fireEvent.pointerUp(window);
    await act(settle);
    expect(service.requests('edit').at(-1)?.edit).toMatchObject({ to: { type: 'folder', folder: 'Play#1', page: 1, index: 8 } });
  });

  test('says which page it is, and shows it to who waits', async () => {
    vi.useFakeTimers({ shouldAdvanceTime: true });
    try {
      const look = vi.spyOn(Element.prototype, 'scrollIntoView');
      carryTo(140, 380);
      await act(async () => { await vi.advanceTimersByTimeAsync(100); });
      expect(screen.getByRole('button', { name: 'Página 2 de 3' })).toHaveClass('is-hot');
      expect(look).not.toHaveBeenCalled();
      await act(async () => { await vi.advanceTimersByTimeAsync(400); });
      expect(look.mock.contexts.at(-1)).toContainElement(inside('Dice'));
      fireEvent.pointerCancel(window);
    } finally {
      vi.useRealTimers();
    }
    expect(get().board.drag).toBeNull();
  });
});

test('the names are written in the direction of their own language', async () => {
  await open();
  expect(screen.getByRole('textbox', { name: 'Nome da pasta' })).toHaveAttribute('dir', 'auto');
  expect(within(screen.getByRole('dialog')).getByText('Chess')).toHaveAttribute('dir', 'auto');
});
