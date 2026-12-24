import { expect, test, vi } from 'vitest';
import { AI, fails, FakeService, SETTINGS, settle } from '../test/fake';
import { prepare } from './start';

const answers = { settings: SETTINGS, about: { version: '9.8.7' }, ai: AI };

test('everything that is needed before the first screen comes together', async () => {
  new FakeService(answers);
  expect(await prepare()).toEqual({ settings: SETTINGS, version: '9.8.7', ai: AI });
});

test('without a chosen language, the one of the computer is kept, for the names of the folders too', async () => {
  vi.spyOn(navigator, 'languages', 'get').mockReturnValue(['en-GB', 'pt-BR']);
  const service = new FakeService({ ...answers, settings: { ...SETTINGS, language: null }, saveSettings: ({ settings }) => settings });
  expect((await prepare()).settings.language).toBe('en-US');
  await settle();
  expect(service.requests('saveSettings')).toEqual([{ type: 'saveSettings', settings: { ...SETTINGS, language: 'en-US' } }]);
});

test('a language that cannot be kept does not stop the program', async () => {
  new FakeService({ ...answers, settings: { ...SETTINGS, language: null }, saveSettings: fails('settings.notSaved') });
  expect((await prepare()).settings.language).not.toBeNull();
});

test('a program that does not answer says so', async () => {
  new FakeService({ ...answers, about: fails('app.unreachable') });
  await expect(prepare()).rejects.toMatchObject({ code: 'app.unreachable' });
});
