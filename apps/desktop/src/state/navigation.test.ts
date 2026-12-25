import { beforeEach, describe, expect, test } from 'vitest';
import { AI, COPY, draftOf, FakeService, homeOf, installed, layoutOf, settle, viewOf } from '../test/fake';
import { go, isBusy, stepDone } from './navigation';
import { arrive } from './phone';
import { get, patch, set, STEPS } from './store';

let service: FakeService;

beforeEach(async () => {
  service = new FakeService({ propose: { fingerprint: 'yes-1', changes: [], widgets: [], comingBack: [], after: viewOf(layoutOf([])) } });
  arrive(homeOf());
  await settle();
});

describe('going to another step', () => {
  test('leaves behind what was open', () => {
    go('screens');
    patch('board', { folder: 'Play#1', picked: ['item:mail'], menu: { keys: ['item:mail'], screen: null, x: 0, y: 0 } });
    set({ dialog: 'key' });
    go('settings');
    expect(get()).toMatchObject({ step: 'settings', dialog: null, board: { folder: null, picked: [], menu: null } });
  });

  test('waits for a write or a removal to end', () => {
    patch('clean', { state: 'running' });
    expect(isBusy(get())).toBe(true);
    go('screens');
    expect(get().step).toBe('connect');
    patch('clean', { state: 'done' });
    patch('writing', { state: 'running' });
    go('screens');
    expect(get().step).toBe('connect');
  });

  test('starts the review when it is the one to write', async () => {
    go('write');
    await settle();
    expect(service.requests('propose')).toHaveLength(1);
    expect(get().writing.proposal?.fingerprint).toBe('yes-1');
  });

  test('keeps a suggestion that was waiting when the person goes to write', () => {
    patch('suggestion', { state: 'ready' });
    go('usage');
    expect(get().suggestion.state).toBe('ready');
    go('write');
    expect(get().suggestion.state).toBe('idle');
  });

  test('to write stops the AI that is still thinking', () => {
    service.answers.aiCancel = null;
    patch('suggestion', { state: 'thinking', by: 'ai' });
    go('usage');
    expect(service.requests('aiCancel')).toHaveLength(0);
    go('write');
    expect(service.requests('aiCancel')).toHaveLength(1);
  });

  test('leaves behind the result of a write and of a removal', () => {
    patch('writing', { state: 'done', written: true, job: 'restore' });
    patch('clean', { state: 'done', off: ['one'] });
    go('screens');
    expect(get()).toMatchObject({ writing: { state: 'review', job: 'apply', written: true }, clean: { state: 'list', off: ['one'] } });
  });

  test('to the cleanup leaves its own result behind too', () => {
    set({ step: 'clean' });
    patch('clean', { state: 'done' });
    go('clean');
    expect(get()).toMatchObject({ step: 'clean', clean: { state: 'list' } });
  });

  test('to the copies reads them', async () => {
    // The first time was for the number at the side, when the iPhone opened.
    expect(service.requests('backups')).toHaveLength(1);
    go('copies');
    await settle();
    expect(service.requests('backups')).toHaveLength(2);
  });

  test('without an iPhone does not ask for what needs one', async () => {
    service = new FakeService();
    go('write');
    go('copies');
    await settle();
    expect(service.requests('propose')).toEqual([]);
    expect(service.requests('backups')).toEqual([]);
  });
});

describe('a step is done', () => {
  const done = () => STEPS.filter((step) => stepDone(get(), step));

  test('one by one, as the person goes', () => {
    expect(done()).toEqual(['connect', 'copy']);
    set({ apps: [installed('mail', { lastUse: { type: 'never' } })] });
    expect(done()).toEqual(['connect', 'copy', 'usage']);
    patch('clean', { state: 'done', result: { apps: [{ bundleId: 'a', name: 'A', fate: { type: 'removed' } }], backup: COPY, stoppedBy: null, home: null } });
    expect(done()).toEqual(['connect', 'copy', 'usage', 'clean']);
    set((state) => ({ home: state.home && { ...state.home, draft: draftOf(layoutOf([], ['mail']), { changed: true }) } }));
    expect(done()).toEqual(['connect', 'copy', 'usage', 'clean', 'screens']);
    patch('writing', { written: true });
    expect(done()).toEqual([...STEPS]);
  });

  test('not without an iPhone', () => {
    new FakeService();
    expect(done()).toEqual([]);
    set({ ai: AI });
  });

  test('cleaning is still done after leaving its result behind', () => {
    patch('clean', { state: 'done', result: { apps: [{ bundleId: 'a', name: 'A', fate: { type: 'removed' } }], backup: COPY, stoppedBy: null, home: null } });
    go('screens');
    expect(stepDone(get(), 'clean')).toBe(true);
  });
});
