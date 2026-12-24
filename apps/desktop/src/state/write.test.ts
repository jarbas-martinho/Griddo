import { beforeEach, describe, expect, test } from 'vitest';
import type { DraftView, ProposalView, Written } from '../service/types';
import { COPY, draftOf, fails, FakeService, homeOf, layoutOf, settle, viewOf } from '../test/fake';
import { edit } from './draft';
import { go } from './navigation';
import { arrive } from './phone';
import { get, set } from './store';
import { listenToWork } from './work';
import { groupCameBack, propose, retry, write } from './write';

const proposal: ProposalView = { fingerprint: 'yes-1', changes: [{ type: 'reordered', at: { type: 'dock' } }], widgets: [], comingBack: [], after: viewOf(layoutOf([])) };
const written = (change: Partial<Written> = {}): Written => ({
  outcome: 'done', differences: [], missing: [], unexpected: [], cameBack: [], adjusted: [], reset: [], backup: COPY, home: homeOf(), ...change,
});
let service: FakeService;

beforeEach(async () => {
  service = new FakeService({ propose: proposal, write: written(), refresh: homeOf() });
  arrive(homeOf());
  await settle();
  set({ step: 'write' });
});

describe('the review', () => {
  test('shows what would be written', async () => {
    await propose();
    expect(get().writing).toMatchObject({ state: 'review', proposal, problem: null });
    expect(service.requests('write')).toEqual([]);
  });

  test('of a draft like the iPhone has nothing to write, which is no problem', async () => {
    service.answers.propose = fails('write.nothingChanged');
    await propose();
    expect(get().writing).toMatchObject({ state: 'review', proposal: null, problem: null });
  });

  test('is of the draft with every change that was on its way', async () => {
    let answer: (draft: DraftView) => void = () => undefined;
    service.answers.edit = () => new Promise((resolve) => { answer = resolve; });
    set({ step: 'screens' });
    const editing = edit({ type: 'moveScreen', from: 0, to: 1 });
    go('write');
    await settle();
    expect(service.requests('propose')).toHaveLength(0);
    expect(get().writing.state).toBe('checking');
    answer(draftOf(layoutOf([], ['bank']), { changed: true }));
    await editing;
    await settle();
    expect(service.requests('propose')).toHaveLength(1);
    expect(get().writing).toMatchObject({ state: 'review', proposal });
  });

  test('shows the answer to the last question, also when an earlier one comes after it', async () => {
    const answers: ((value: ProposalView) => void)[] = [];
    service.answers.propose = () => new Promise((resolve) => { answers.push(resolve); });
    const [one, other] = [propose(), propose()];
    await settle();
    answers[0]?.(proposal);
    await one;
    expect(get().writing).toMatchObject({ state: 'checking', proposal: null });
    answers[1]?.({ ...proposal, fingerprint: 'yes-2' });
    await other;
    expect(get().writing).toMatchObject({ state: 'review', proposal: { fingerprint: 'yes-2' } });
  });

  test('says why a draft cannot be written', async () => {
    service.answers.propose = fails('write.doesNotFit');
    await propose();
    expect(get().writing).toMatchObject({ proposal: null, problem: { code: 'write.doesNotFit' } });
  });
});

describe('writing', () => {
  test('does nothing without a proposal that the person saw', async () => {
    await write();
    expect(service.requests('write')).toEqual([]);
  });

  test('sends the yes to that proposal and shows the iPhone as it is after it', async () => {
    const after = homeOf({}, layoutOf(['phone'], ['maps', 'mail']));
    service.answers.write = written({ home: after });
    await propose();
    await write();
    expect(service.requests('write')).toEqual([{ type: 'write', fingerprint: 'yes-1' }]);
    expect(get()).toMatchObject({ home: after, writing: { state: 'done', written: true, result: { outcome: 'done' } } });
  });

  test('tells each step', async () => {
    const stop = listenToWork();
    let finish: (value: Written) => void = () => undefined;
    service.answers.write = () => new Promise((resolve) => { finish = resolve; });
    await propose();
    const writing = write();
    service.tell({ type: 'write', step: { type: 'checking', read: 2 } });
    expect(get().writing).toMatchObject({ state: 'running', step: { type: 'checking', read: 2 } });
    finish(written());
    await writing;
    service.tell({ type: 'write', step: { type: 'reading' } });
    expect(get().writing).toMatchObject({ state: 'done', step: null });
    stop();
  });

  test('that the iPhone ignored is not told as written', async () => {
    service.answers.write = written({ outcome: 'ignored' });
    await propose();
    await write();
    expect(get().writing).toMatchObject({ state: 'done', written: false, result: { outcome: 'ignored' } });
  });
});

describe('after a failure', () => {
  beforeEach(async () => {
    service.answers.write = fails('device.disconnected');
    await propose();
    await write();
    service.answers.write = written();
  });

  test('says why', () => {
    expect(get().writing).toMatchObject({ state: 'failed', written: false, problem: { code: 'device.disconnected' } });
  });

  test('reads the iPhone again and sends the same change', async () => {
    await retry();
    expect(service.requests('refresh')).toHaveLength(1);
    expect(service.requests('write').map(({ fingerprint }) => fingerprint)).toEqual(['yes-1', 'yes-1']);
    expect(get().writing.state).toBe('done');
  });

  test('asks for a new yes when the change is no longer the same', async () => {
    service.answers.propose = { ...proposal, fingerprint: 'yes-2' };
    await retry();
    expect(service.requests('write')).toHaveLength(1);
    expect(get().writing).toMatchObject({ state: 'review', proposal: { fingerprint: 'yes-2' } });
  });

  test('finds out that it had been written after all', async () => {
    service.answers.propose = fails('write.nothingChanged');
    await retry();
    expect(service.requests('write')).toHaveLength(1);
    expect(get().writing).toMatchObject({ state: 'done', written: true, result: null });
  });

  test('keeps saying why while the iPhone cannot be read', async () => {
    service.answers.refresh = fails('device.locked');
    await retry();
    expect(get().writing).toMatchObject({ state: 'failed', problem: { code: 'device.locked' } });
  });
});

test('the apps that came back can go to a folder, which waits for another yes', async () => {
  const after = homeOf({}, layoutOf(['phone'], ['mail', 'radio', 'atlas']));
  service.answers.write = written({ cameBack: ['radio', 'atlas'], home: after });
  service.answers.edit = draftOf(layoutOf(['phone'], ['mail', ['Biblioteca', 'radio', 'atlas']]), { changed: true });
  await propose();
  await write();
  await groupCameBack();
  expect(service.requests('edit').map(({ edit }) => edit)).toEqual([{ type: 'createFolder', name: 'Biblioteca', items: ['radio', 'atlas'] }]);
  expect(service.requests('write')).toHaveLength(1);
  expect(get().writing).toMatchObject({ state: 'review', proposal: { fingerprint: 'yes-1' } });
});
