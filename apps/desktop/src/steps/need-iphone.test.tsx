import { render, screen } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { beforeEach, expect, test } from 'vitest';
import { failure, FakeService, iphone } from '../test/fake';
import { get, type Link, set, texts } from '../state/store';
import { NeedIphone } from './need-iphone';

const device = iphone();

beforeEach(() => { new FakeService(); });

test.each<[string, Link, string]>([
  ['nothing on the cable', { type: 'searching', problem: null }, 'Primeiro, ligue o iPhone'],
  ['one that is being read', { type: 'opening', device }, 'Lendo as telas e os apps'],
  ['one that is locked', { type: 'locked', device }, 'Desbloqueie o iPhone e deixe a tela acesa'],
  ['one that does not know this computer', { type: 'asking', device, asked: false }, 'Clique em Conectar. O iPhone vai perguntar se você confia neste computador'],
  ['one that is asking its owner', { type: 'asking', device, asked: true }, 'No iPhone, toque em Confiar e digite o código'],
  ['more than one', { type: 'choosing', devices: [device, iphone({ id: 'B' })] }, 'Qual iPhone?'],
])('says what is missing, with %s', (_, link, text) => {
  set({ link });
  render(<NeedIphone />);
  expect(screen.getByText(text)).toBeVisible();
});

test.each<Link>([
  { type: 'failed', device, problem: failure('device.refused') },
  { type: 'searching', problem: failure('device.serviceUnavailable') },
])('says what went wrong with the cable: %o', (link) => {
  set({ link });
  render(<NeedIphone />);
  const { problem } = link as Extract<Link, { problem: unknown }>;
  expect(screen.getByText(problem ? texts().failure(problem) : '')).toBeVisible();
  expect(screen.queryByText('Primeiro, ligue o iPhone')).toBeNull();
});

test('leads to the step that explains it', async () => {
  set({ step: 'screens' });
  render(<NeedIphone />);
  await userEvent.click(screen.getByRole('button', { name: 'Conectar' }));
  expect(get().step).toBe('connect');
});
