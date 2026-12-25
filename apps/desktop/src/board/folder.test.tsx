import { act, render, screen, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { beforeEach, expect, test } from 'vitest';
import { draftOf, FakeService, homeOf, layoutOf, settle } from '../test/fake';
import { takeOut } from '../state/draft';
import { arrive } from '../state/phone';
import { patch, set } from '../state/store';
import { Board } from './board';

const LAYOUT = layoutOf(['phone'], ['mail', ['Play', 'chess', 'cards', 'dice']]);
let service: FakeService;

beforeEach(() => { service = new FakeService(); });

async function open(layout = LAYOUT) {
  arrive(homeOf({}, layout));
  set({ step: 'screens' });
  await settle();
  render(<Board />);
  act(() => { patch('board', { folder: 'Play#1' }); });
}

test('the keyboard stays in the folder when an app leaves it', async () => {
  await open();
  screen.getByRole('button', { name: 'Chess, na pasta Play' }).focus();
  service.answers.edit = draftOf(layoutOf(['phone'], ['mail', ['Play', 'cards', 'dice'], 'chess']));
  await act(() => takeOut('item:chess'));
  expect(screen.getByRole('button', { name: 'Cards, na pasta Play' })).toHaveFocus();
});

test('only a folder with more than one page shows the numbers of its pages', async () => {
  await open();
  expect(screen.queryByRole('button', { name: /^Página/ })).toBeNull();
});

test('the numbers of the pages take the person to each one', async () => {
  const layout = layoutOf(['phone'], ['mail']);
  layout.pages[0]?.push({ type: 'folder', id: 'Play#1', name: 'Play', pages: [['chess', 'cards'], ['dice']] });
  await open(layout);
  const pages = within(screen.getByRole('dialog')).getAllByRole('button', { name: /^Página/ });
  expect(pages.map((page) => page.getAttribute('aria-label'))).toEqual(['Página 1 de 2', 'Página 2 de 2']);
  expect(pages[0]).toHaveAttribute('aria-current', 'true');

  const shown: Element[] = [];
  Element.prototype.scrollIntoView = function look(this: Element) { shown.push(this); };
  await userEvent.click(pages[1] as HTMLElement);
  expect(shown.at(-1)).toContainElement(screen.getByRole('button', { name: 'Dice, na pasta Play' }));
});

test('the names are written in the direction of their own language', async () => {
  await open();
  expect(screen.getByRole('textbox', { name: 'Nome da pasta' })).toHaveAttribute('dir', 'auto');
  expect(within(screen.getByRole('dialog')).getByText('Chess')).toHaveAttribute('dir', 'auto');
});
