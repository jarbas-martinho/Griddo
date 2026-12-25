import { beforeEach, expect, test } from 'vitest';
import { fails, FakeService, settle } from '../test/fake';
import { askForIcon, forgetIcons, iconOf, retryIcons } from './icons';

let service: FakeService;
const asked = () => service.requests('icon').map(({ identifier }) => identifier);

beforeEach(() => {
  forgetIcons();
  service = new FakeService({ icon: ({ identifier }) => `data:${identifier}` });
});

test('an icon is asked for once', async () => {
  askForIcon('one');
  askForIcon('one');
  await settle();
  askForIcon('one');
  expect(asked()).toEqual(['one']);
  expect(iconOf('one')).toBe('data:one');
});

test('few are asked for at the same time', async () => {
  const waiting: (() => void)[] = [];
  service.answers.icon = ({ identifier }) => new Promise((resolve) => { waiting.push(() => resolve(identifier)); });
  for (const id of ['1', '2', '3', '4', '5', '6']) askForIcon(id);
  expect(asked()).toEqual(['1', '2', '3', '4']);
  waiting[0]?.();
  await settle();
  expect(asked()).toEqual(['1', '2', '3', '4', '5']);
});

test('one that could not be read is asked for again when the iPhone is back', async () => {
  service.answers.icon = fails('device.disconnected');
  askForIcon('one');
  await settle();
  expect(iconOf('one')).toBeNull();
  service.answers.icon = 'data:one';
  askForIcon('one');
  await settle();
  expect(asked()).toEqual(['one']);
  retryIcons();
  await settle();
  expect(iconOf('one')).toBe('data:one');
});

test('the icons of one iPhone are not shown for another', async () => {
  let finish: (icon: string) => void = () => undefined;
  service.answers.icon = () => new Promise((resolve) => { finish = resolve; });
  askForIcon('one');
  forgetIcons();
  finish('data:old');
  await settle();
  expect(iconOf('one')).toBeNull();
});
