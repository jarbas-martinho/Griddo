import { act, render, screen } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { beforeEach, expect, test } from 'vitest';
import { chosen } from '../state/clean';
import { arrive } from '../state/phone';
import { get, patch } from '../state/store';
import { FakeService, homeOf, installed, settle } from '../test/fake';
import { Menu } from './menu';

let service: FakeService;
const openOn = (id: string) => { act(() => { patch('board', { menu: { keys: [`item:${id}`], screen: null, x: 0, y: 0 } }); }); };

beforeEach(async () => {
  service = new FakeService({ cleanup: [installed('mail')] });
  arrive(homeOf());
  await settle();
  render(<Menu />);
});

test('an app goes to the list of the cleanup, and nothing leaves the iPhone yet', async () => {
  openOn('mail');
  await userEvent.click(screen.getByRole('menuitem', { name: 'Marcar para remover' }));
  expect(chosen(get()).map(({ name }) => name)).toEqual(['Mail']);
  expect(get().toast?.text).toContain('Mail');
  expect(service.requests('planRemoval')).toEqual([]);
});

test('an app that is part of iOS cannot be marked', () => {
  openOn('phone');
  expect(screen.getAllByRole('menuitem').length).toBeGreaterThan(0);
  expect(screen.queryByRole('menuitem', { name: 'Marcar para remover' })).toBeNull();
});
