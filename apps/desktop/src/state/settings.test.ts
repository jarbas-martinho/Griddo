import { beforeEach, describe, expect, test } from 'vitest';
import type { AiView, ModelChoice, Settings } from '../service/types';
import { AI, fails, FakeService, homeOf, SETTINGS, settle } from '../test/fake';
import { arrive } from './phone';
import { changeAi, forgetKey, isPassing, listModels, saveKey, saveSettings } from './settings';
import { get } from './store';

let service: FakeService;

beforeEach(async () => {
  service = new FakeService({ saveSettings: ({ settings }) => settings, ai: AI });
  arrive(homeOf());
  await settle();
});

describe('a choice', () => {
  test('shows at once and stays as the Rust side kept it', async () => {
    service.answers.saveSettings = ({ settings }) => ({ ...settings, cleanup: { ...settings.cleanup, unusedDays: 1 } });
    const saving = saveSettings({ cleanup: { unusedDays: -5, offloaded: true } });
    expect(get().settings.cleanup.unusedDays).toBe(-5);
    await saving;
    expect(get().settings.cleanup.unusedDays).toBe(1);
  });

  test('goes back when it could not be kept, and the person is told', async () => {
    service.answers.saveSettings = fails('settings.notSaved');
    await saveSettings({ theme: 'dark' });
    expect(get().settings).toEqual(SETTINGS);
    expect(get().toast?.text).toContain('salvar os ajustes');
  });

  test('is not undone by the answer to an earlier one', async () => {
    const answers: (() => void)[] = [];
    service.answers.saveSettings = ({ settings }) => new Promise<Settings>((resolve) => { answers.push(() => resolve(settings)); });
    const [one, other] = [saveSettings({ theme: 'dark' }), saveSettings({ reduceMotion: false })];
    await settle();
    answers[0]?.();
    await one;
    expect(get().settings).toMatchObject({ theme: 'dark', reduceMotion: false });
    answers[1]?.();
    await other;
    expect(get().settings).toMatchObject({ theme: 'dark', reduceMotion: false });
    expect(service.requests('saveSettings').at(-1)?.settings).toMatchObject({ theme: 'dark', reduceMotion: false });
  });

  test('about what may leave the iPhone reviews the apps again, and others do not', async () => {
    const reviews = service.requests('cleanup').length;
    await saveSettings({ theme: 'dark' });
    expect(service.requests('cleanup')).toHaveLength(reviews);
    await saveSettings({ protections: { bundleIds: [], words: ['tax'] } });
    expect(service.requests('cleanup')).toHaveLength(reviews + 1);
  });
});

describe('the AI', () => {
  test('is asked again what it can do after a change', async () => {
    service.answers.ai = { ...AI, provider: 'here', ready: true };
    await changeAi({ provider: 'here' });
    expect(get().settings.ai.provider).toBe('here');
    expect(get().ai).toMatchObject({ provider: 'here', ready: true });
  });

  test('is the one of the last change, also when the answer about an earlier one comes after it', async () => {
    const answers: ((ai: AiView) => void)[] = [];
    service.answers.ai = () => new Promise((resolve) => { answers.push(resolve); });
    const one = changeAi({ provider: 'one' });
    await settle();
    const here = changeAi({ provider: 'here' });
    await settle();
    answers[1]?.({ ...AI, provider: 'here' });
    await here;
    answers[0]?.(AI);
    await one;
    expect(get()).toMatchObject({ settings: { ai: { provider: 'here' } }, ai: { provider: 'here' } });
  });

  test('says whether a change was kept', async () => {
    expect(await changeAi({ effort: 'low' })).toBe(true);
    service.answers.saveSettings = fails('settings.notSaved');
    expect(await changeAi({ effort: 'high' })).toBe(false);
  });

  test('takes a key that works, and says which models there are', async () => {
    service.answers.testAiKey = [{ id: 'model-1', name: 'Model 1' }];
    service.answers.setAiKey = { ...AI, hasKey: true, ready: true };
    expect(await saveKey(' key ', true)).toBeNull();
    expect(service.requests('testAiKey')).toEqual([{ type: 'testAiKey', provider: 'one', key: 'key' }]);
    expect(service.requests('setAiKey')).toEqual([{ type: 'setAiKey', provider: 'one', key: 'key', keep: true }]);
    expect(get().ai.ready).toBe(true);
    expect(get().models).toEqual([{ id: 'model-1', name: 'Model 1' }]);
  });

  test.each(['ai.wrongKey', 'ai.unreachable'])('leaves the key from before as it was when the new one fails with %s', async (code) => {
    service.answers.testAiKey = fails(code);
    expect(await saveKey('key', true)).toMatchObject({ code });
    expect([...service.requests('setAiKey'), ...service.requests('forgetAiKey')]).toEqual([]);
  });

  test('does not take a key that is no longer wanted when the answer comes', async () => {
    service.answers.testAiKey = [];
    expect(await saveKey('key', true, () => false)).toBeNull();
    expect(service.requests('setAiKey')).toEqual([]);
  });

  test('knows which keys last only until the program closes', async () => {
    service.answers.testAiKey = [];
    service.answers.setAiKey = { ...AI, hasKey: true, ready: true };
    await saveKey('key', false);
    expect(isPassing(get(), 'one')).toBe(true);
    expect(isPassing(get(), 'here')).toBe(false);
    await saveKey('key', true);
    expect(isPassing(get(), 'one')).toBe(false);
  });

  test('forgets the key and the models that it gave', async () => {
    service.answers.aiModels = [{ id: 'model-1', name: 'Model 1' }];
    await listModels();
    expect(get().models).toHaveLength(1);
    service.answers.forgetAiKey = AI;
    await forgetKey();
    expect(get().models).toBeNull();
  });

  test('does not show the models of one provider for another', async () => {
    service.answers.aiModels = [{ id: 'model-1', name: 'Model 1' }];
    await listModels();
    service.answers.ai = { ...AI, provider: 'here' };
    await changeAi({ provider: 'here' });
    expect(get().models).toBeNull();
  });

  test('does not take the models of a provider that is no longer the one in use', async () => {
    let answer: (models: ModelChoice[]) => void = () => undefined;
    service.answers.aiModels = () => new Promise((resolve) => { answer = resolve; });
    const asking = listModels();
    service.answers.ai = { ...AI, provider: 'here' };
    await changeAi({ provider: 'here' });
    answer([{ id: 'model-1', name: 'Model 1' }]);
    await asking;
    expect(get().models).toBeNull();
  });

  test('does not show the models of one address for another', async () => {
    service.answers.aiModels = [{ id: 'model-1', name: 'Model 1' }];
    await listModels();
    await changeAi({ effort: 'low' });
    expect(get().models).toHaveLength(1);
    await changeAi({ addresses: { one: 'https://two.example/v1' } });
    expect(get().models).toBeNull();
  });
});
