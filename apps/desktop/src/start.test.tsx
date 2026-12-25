import { act, screen, waitFor } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { createRoot, type Root } from 'react-dom/client';
import { afterEach, beforeEach, expect, test } from 'vitest';
import { start } from './start';
import { ABOUT, AI, fails, FakeService, homeOf, iphone, SETTINGS, settle } from './test/fake';

let root: Root;
let stop: () => void = () => undefined;

beforeEach(() => {
  const place = document.createElement('div');
  document.body.append(place);
  root = createRoot(place);
});

afterEach(() => {
  act(() => { stop(); root.unmount(); });
  document.body.replaceChildren();
});

const run = () => act(async () => { stop = await start(root); await settle(); });

test('opens the window and looks for an iPhone on the cable', async () => {
  const service = new FakeService({ settings: SETTINGS, about: ABOUT, ai: AI, devices: [iphone()], connect: homeOf() });
  await run();
  await waitFor(() => { expect(screen.getByRole('heading', { level: 1 })).toHaveTextContent('iPhone A'); });
  expect(service.requests('connect')).toHaveLength(1);
});

test('says that the settings were lost, and takes the person to them', async () => {
  new FakeService({ settings: SETTINGS, about: { ...ABOUT, settingsLost: true }, ai: AI, devices: [] });
  await run();
  expect(document.querySelector('.toast')).toHaveTextContent('Não deu para ler os seus ajustes');
  await userEvent.click(screen.getByRole('button', { name: 'Ver ajustes' }));
  expect(screen.getByRole('heading', { level: 1 })).toHaveTextContent('Ajustes');
  expect(screen.getByRole('main')).toHaveTextContent('confira os apps e as palavras que você protegeu');
});

test('says nothing about settings that were read', async () => {
  new FakeService({ settings: SETTINGS, about: ABOUT, ai: AI, devices: [] });
  await run();
  expect(document.querySelector('.toast')).toBeNull();
});

test('says why the window did not close', async () => {
  const service = new FakeService({ settings: SETTINGS, about: ABOUT, ai: AI, devices: [] });
  await run();
  act(() => { service.refuseClose(); });
  expect(document.querySelector('.toast')).toHaveTextContent('O Griddo fica aberto até o iPhone terminar');
});

test('says that it did not open, and tries again', async () => {
  const service = new FakeService({ settings: fails('app.unreachable'), about: ABOUT, ai: AI, devices: [] });
  await run();
  expect(screen.getByRole('heading', { level: 1 })).toHaveTextContent('Griddo did not open');
  service.answers.settings = SETTINGS;
  await userEvent.click(screen.getByRole('button', { name: 'Try again' }));
  await act(settle);
  expect(screen.getByRole('navigation', { name: 'Etapas' })).toBeVisible();
});
