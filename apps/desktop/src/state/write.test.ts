import { beforeEach, describe, expect, test } from 'vitest';
import type { DraftView, ProposalView, Written } from '../service/types';
import { aftermathOf, COPY, draftOf, fails, FakeService, homeOf, layoutOf, settle, viewOf } from '../test/fake';
import { edit } from './draft';
import { go } from './navigation';
import { arrive } from './phone';
import { get, patch, set, texts } from './store';
import { listenToWork } from './work';
import { cameBack, groupCameBack, propose, retry, write } from './write';

const proposal: ProposalView = { fingerprint: 'yes-1', changes: [{ type: 'reordered', at: { type: 'dock' } }], widgets: [], comingBack: [], after: viewOf(layoutOf([])) };
const written = (change: Partial<Written> = {}): Written => ({
  outcome: 'done', differences: [], aftermath: aftermathOf(), backup: COPY, home: homeOf(), ...change,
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
    expect(get().spoken).toBe('Ler outra vez');
    // It is news once, however many times the iPhone is read.
    set({ spoken: '' });
    service.tell({ type: 'write', step: { type: 'checking', read: 3 } });
    expect(get()).toMatchObject({ spoken: '', writing: { step: { read: 3 } } });
    finish(written());
    await writing;
    service.tell({ type: 'write', step: { type: 'reading' } });
    expect(get()).toMatchObject({ spoken: '', writing: { state: 'done', step: null } });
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

  test('says why, and the iPhone has to be found on the cable again', () => {
    expect(get()).toMatchObject({ link: { type: 'searching' }, writing: { state: 'failed', written: false, problem: { code: 'device.disconnected' } } });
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
    expect(get().writing).toMatchObject({ state: 'done', written: true, result: null, arrived: null });
  });

  test('keeps saying why while the iPhone cannot be read', async () => {
    service.answers.refresh = fails('device.locked');
    await retry();
    expect(get().writing).toMatchObject({ state: 'failed', problem: { code: 'device.locked' } });
  });
});

describe('after the iPhone stopped answering with the screens on their way', () => {
  beforeEach(async () => {
    service.answers.write = fails('write.unconfirmed');
    await propose();
    await write();
    service.answers.write = written();
  });

  test('looks for it on the cable', () => {
    expect(get()).toMatchObject({ link: { type: 'searching' }, writing: { state: 'failed', written: false, before: COPY.id } });
  });

  test('never sends them again without another yes, also when nothing had arrived', async () => {
    await retry();
    expect(service.requests('refresh')).toHaveLength(1);
    expect(service.requests('write')).toHaveLength(1);
    expect(get().writing).toMatchObject({ state: 'review', proposal: { fingerprint: 'yes-1' }, arrived: 'none', written: false });
    expect(get().spoken).toBe(texts().t('w.sentNone'));
    await write();
    expect(service.requests('write')).toHaveLength(2);
    expect(get().writing).toMatchObject({ state: 'done', arrived: null, result: { outcome: 'done' } });
  });

  test('tells that only part of them arrived', async () => {
    service.answers.propose = { ...proposal, fingerprint: 'yes-2' };
    service.answers.refresh = homeOf({ aftermath: aftermathOf() });
    await retry();
    expect(service.requests('write')).toHaveLength(1);
    expect(get().writing).toMatchObject({ state: 'review', proposal: { fingerprint: 'yes-2' }, arrived: 'part' });
    expect(get().spoken).toBe(texts().t('w.sentPart'));
  });

  test('goes by what the iPhone has, also when what is left to write is something else', async () => {
    service.answers.propose = { ...proposal, fingerprint: 'yes-2' };
    await retry();
    expect(get().writing).toMatchObject({ state: 'review', arrived: 'none' });
  });

  test('does not say that they arrived when there is nothing to write for another reason', async () => {
    service.answers.propose = fails('write.nothingChanged');
    await retry();
    expect(get().writing).toMatchObject({ state: 'done', arrived: null });
  });

  test('tells that they arrived, and still knows the way back', async () => {
    service.answers.propose = fails('write.nothingChanged');
    service.answers.refresh = homeOf({ aftermath: aftermathOf() });
    await retry();
    expect(get().writing).toMatchObject({ state: 'done', written: true, arrived: 'all', proposal, before: COPY.id });
  });

  test('knows no more while the iPhone cannot be read, and says why', async () => {
    service.answers.refresh = fails('device.locked');
    await retry();
    expect(get()).toMatchObject({ link: { type: 'searching' }, writing: { state: 'failed', problem: { code: 'write.unconfirmed' } } });
    expect(get().toast?.text).toMatch(/O iPhone está bloqueado/);
  });

  test.each(['connect', 'screens', 'copy', 'write'] as const)('waits to be looked at, also after going to %s and back', async (step) => {
    go(step);
    arrive(homeOf());
    go('write');
    await settle();
    expect(get().writing).toMatchObject({ state: 'failed', problem: { code: 'write.unconfirmed' }, proposal, before: COPY.id });
    service.answers.propose = fails('write.nothingChanged');
    service.answers.refresh = homeOf({ aftermath: aftermathOf() });
    await retry();
    expect(get().writing).toMatchObject({ state: 'done', written: true, arrived: 'all', proposal });
    expect(service.requests('write')).toHaveLength(1);
  });

  test('does not take what the person changed since for a part that did not arrive', async () => {
    patch('writing', { job: 'restore', undoable: true });
    go('screens');
    arrive(homeOf());
    service.answers.edit = draftOf(layoutOf(['phone'], ['bank'], ['mail']), { changed: true, canUndo: true });
    await edit({ type: 'moveScreen', from: 0, to: 1 });
    go('write');
    service.answers.propose = { ...proposal, fingerprint: 'yes-2' };
    await retry();
    expect(get().writing).toMatchObject({ state: 'review', proposal: { fingerprint: 'yes-2' }, arrived: null });
    // Giving up a copy undoes it, and now that would undo the last thing that the person did.
    go('screens');
    await settle();
    expect(service.requests('undo')).toEqual([]);
    expect(service.requests('write')).toHaveLength(1);
  });

  test('says why the draft no longer can be written', async () => {
    service.answers.propose = fails('write.doesNotFit');
    await retry();
    expect(get().writing).toMatchObject({ state: 'review', problem: { code: 'write.doesNotFit' }, arrived: null });
  });
});

test('screens that the iPhone took too long to show were written too', async () => {
  service.answers.write = written({ outcome: 'ignored' });
  await propose();
  await write();
  service.answers.propose = fails('write.nothingChanged');
  service.answers.refresh = homeOf({ aftermath: aftermathOf() });
  await retry();
  expect(get().writing).toMatchObject({ state: 'done', written: true, arrived: 'all' });
});

test('without an answer, the apps that came back are the ones that the next read shows', async () => {
  service.answers.write = fails('write.unconfirmed');
  await propose();
  await write();
  expect(cameBack(get())).toEqual([]);
  service.answers.propose = fails('write.nothingChanged');
  service.answers.refresh = homeOf({ aftermath: aftermathOf({ cameBack: ['wine'] }) });
  await retry();
  expect(cameBack(get())).toEqual(['wine']);
});

test('the apps that came back can go to a folder, which waits for another yes', async () => {
  const after = homeOf({}, layoutOf(['phone'], ['mail', 'radio', 'atlas']));
  service.answers.write = written({ aftermath: aftermathOf({ cameBack: ['radio', 'atlas'] }), home: after });
  service.answers.edit = draftOf(layoutOf(['phone'], ['mail', ['Biblioteca', 'radio', 'atlas']]), { changed: true });
  await propose();
  await write();
  await groupCameBack();
  expect(service.requests('edit').map(({ edit }) => edit)).toEqual([{ type: 'createFolder', name: 'Biblioteca', items: ['radio', 'atlas'] }]);
  expect(service.requests('write')).toHaveLength(1);
  expect(get().writing).toMatchObject({ state: 'review', proposal: { fingerprint: 'yes-1' } });
});
