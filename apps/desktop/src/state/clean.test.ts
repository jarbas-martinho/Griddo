import { beforeEach, describe, expect, test } from 'vitest';
import type { Home, InstalledApp, Removed } from '../service/types';
import { COPY, fails, FakeService, homeOf, installed, settle } from '../test/fake';
import {
  chosen, finishCleaning, include, prepareRemoval, protectedIdle, remove, setIdleWeeks, sortBy, sorted, stopRemoval, suggested, toggle, totalBytes,
} from './clean';
import { measureApps, reviewApps } from './apps';
import { go, stepDone } from './navigation';
import { arrive } from './phone';
import { get, patch, set } from './store';
import { acceptReading, mark, protect } from './usage';
import { listenToWork } from './work';

const old = { type: 'on', date: '2026-01-01' } as const;
const APPS = [
  installed('game', { appBytes: 900e6, dataBytes: 100e6, lastUse: old, suggestion: { type: 'notUsedFor', days: 357 } }),
  installed('radio', { appBytes: 50e6, offloaded: true, suggestion: { type: 'offloaded' } }),
  installed('atlas', { appBytes: 300e6, lastUse: { type: 'never' }, suggestion: { type: 'neverUsed' } }),
  installed('bank', { lastUse: old, protection: 'bank', idle: { type: 'notUsedFor', days: 357 } }),
  installed('mail', { lastUse: { type: 'on', date: '2099-01-01' } }),
];
const planned = (bundleId: string): InstalledApp => ({ bundleId, name: bundleId, version: null, source: 'user', offloaded: false, appBytes: null, genres: [] });
const names = (apps: { name: string }[]) => apps.map(({ name }) => name);
let service: FakeService;

beforeEach(async () => {
  service = new FakeService({ cleanup: APPS, planRemoval: ({ chosen: ids }) => ({ fingerprint: 'plan-1', apps: ids.map(planned) }) });
  arrive(homeOf());
  await settle();
});

describe('the list', () => {
  test('has only what is suggested, with what the iPhone took away at the end', () => {
    expect(names(sorted(get()))).toEqual(['Atlas', 'Game', 'Radio']);
    expect(names(protectedIdle(get()))).toEqual(['Bank']);
  });

  test('starts with a check only on what is known to be idle', () => {
    expect(names(chosen(get()))).toEqual(['Game', 'Atlas']);
    toggle(['com.example.radio'], true);
    expect(names(chosen(get()))).toEqual(['Game', 'Radio', 'Atlas']);
  });

  test('can be put in another order', () => {
    patch('clean', { sort: 'size', down: true });
    expect(names(sorted(get()))).toEqual(['Game', 'Atlas', 'Radio']);
    patch('clean', { sort: 'name', down: false });
    expect(names(sorted(get()))).toEqual(['Atlas', 'Game', 'Radio']);
  });

  test('in the order of size stands still while the sizes are coming, or a click would check another app', () => {
    const measured = (name: string, dataBytes: number) => {
      set(({ apps }) => ({ measuring: true, apps: apps && apps.map((app) => (app.name === name ? { ...app, dataBytes } : app)) }));
    };
    sortBy('size');
    measured('Atlas', 5e9);
    expect(names(sorted(get()))).toEqual(['Game', 'Atlas', 'Radio']);
    sortBy('size');
    expect(names(sorted(get()))).toEqual(['Game', 'Atlas', 'Radio']);
    measured('Game', 9e9);
    expect(names(sorted(get()))).toEqual(['Game', 'Atlas', 'Radio']);
    set({ measuring: false });
    expect(names(sorted(get()))).toEqual(['Atlas', 'Game', 'Radio']);
  });

  test('keeps what the person unchecked, without choosing it', () => {
    toggle(['com.example.game'], false);
    expect(names(suggested(get()))).toContain('Game');
    expect(names(chosen(get()))).toEqual(['Atlas']);
    toggle(['com.example.game', 'com.example.atlas'], true);
    expect(names(chosen(get()))).toEqual(['Game', 'Atlas']);
  });

  test('takes a protected app only when the person includes it', () => {
    include('com.example.bank');
    expect(names(chosen(get()))).toContain('Bank');
    expect(protectedIdle(get())).toEqual([]);
  });

  test('keeps what the person put on it when it is unchecked, to be checked again', () => {
    include('com.example.bank');
    include('com.example.mail');
    const all = suggested(get()).map(({ bundleId }) => bundleId);
    toggle(['com.example.mail'], false);
    expect(names(chosen(get()))).toEqual(['Game', 'Atlas', 'Bank']);
    toggle(all, false);
    expect(names(suggested(get()))).toEqual(['Game', 'Radio', 'Atlas', 'Bank', 'Mail']);
    expect(chosen(get())).toEqual([]);
    toggle(all, true);
    expect(names(chosen(get()))).toEqual(['Game', 'Radio', 'Atlas', 'Bank', 'Mail']);
  });

  test('adds up the app and its data', () => {
    expect(totalBytes(chosen(get()))).toBe(900e6 + 100e6 + 300e6);
  });

  test('keeps what the person chose when the time limit changes', async () => {
    service.answers.saveSettings = ({ settings }) => settings;
    toggle(['com.example.game'], false);
    include('com.example.bank');
    await setIdleWeeks(8);
    expect(get().settings.cleanup.unusedDays).toBe(56);
    expect(names(chosen(get()))).toEqual(['Atlas', 'Bank']);
  });

  test('takes an app marked on the screens, and leaves its last use as it is', () => {
    include('com.example.mail');
    expect(service.requests('setLastUses')).toEqual([]);
    expect(names(chosen(get()))).toContain('Mail');
  });

  test('does not check again what the person unchecked, when a date comes later', async () => {
    const dated = { lastUse: old, suggestion: { type: 'notUsedFor', days: 357 } } as const;
    toggle(['com.example.radio'], true);
    toggle(['com.example.radio'], false);
    patch('usage', { state: 'check', read: { apps: [{ bundleId: 'com.example.radio', name: 'Radio', lastUse: old }], unclear: [], tokens: { input: 1, output: 1 } } });
    service.answers.setLastUses = APPS.map((app) => (app.name === 'Radio' ? { ...app, ...dated } : app));
    await acceptReading();
    expect(names(suggested(get()))).toContain('Radio');
    expect(names(chosen(get()))).toEqual(['Game', 'Atlas']);
  });

  test('loses what the person marked and then protected, or said that is still in use', async () => {
    service.answers.saveSettings = ({ settings }) => settings;
    include('com.example.mail');
    include('com.example.bank');
    service.answers.cleanup = APPS.map((app) => (app.name === 'Mail' ? { ...app, protection: 'chosen' } : app));
    await protect('com.example.mail', true);
    // The bank was already protected when the person put it there.
    expect(names(chosen(get()))).toEqual(['Game', 'Atlas', 'Bank']);
    expect(names(suggested(get()))).not.toContain('Mail');

    service.answers.setLastUses = service.answers.cleanup;
    await mark('com.example.bank', 'yes');
    expect(names(chosen(get()))).toEqual(['Game', 'Atlas']);
    expect(names(suggested(get()))).not.toContain('Bank');
  });

  test('checks again what the person unchecked, and says later that is not in use', async () => {
    toggle(['com.example.atlas', 'com.example.game'], false);
    service.answers.setLastUses = APPS;
    await mark('com.example.atlas', 'no');
    expect(names(chosen(get()))).toEqual(['Atlas']);
    // Taking the answer back chooses nothing.
    await mark('com.example.game', 'yes');
    await mark('com.example.game', 'yes');
    expect(names(chosen(get()))).toEqual(['Atlas']);
  });
});

describe('removing', () => {
  const removed = (change: Partial<Removed> = {}): Removed => ({
    apps: [{ bundleId: 'com.example.game', name: 'Game', fate: { type: 'removed' } }], backup: COPY, stoppedBy: null, home: homeOf(), ...change,
  });

  test('shows the exact list before anything, and the yes is about that list', async () => {
    include('com.example.bank');
    toggle(['com.example.atlas'], false);
    await prepareRemoval();
    expect(service.requests('planRemoval')).toEqual([{ type: 'planRemoval', chosen: ['com.example.game', 'com.example.bank'], warned: ['com.example.bank'] }]);
    expect(get()).toMatchObject({ dialog: 'clean', clean: { plan: { fingerprint: 'plan-1' }, state: 'list' } });
    expect(service.requests('remove')).toEqual([]);

    service.answers.remove = removed();
    await remove();
    expect(service.requests('remove')).toEqual([{ type: 'remove', fingerprint: 'plan-1' }]);
    expect(get()).toMatchObject({ dialog: null, clean: { state: 'done', result: { apps: [{ name: 'Game' }] } } });
  });

  test('keeps what was known about the list, which is gone from the iPhone in the end', async () => {
    set({ condition: { batteryPercent: null, totalBytes: 100, freeBytes: 30 } });
    toggle(['com.example.atlas'], false);
    await prepareRemoval();
    service.answers.cleanup = [];
    service.answers.remove = removed();
    await remove();
    await settle();
    expect(get().apps).toEqual([]);
    expect(get().clean.queue).toMatchObject([{ bundleId: 'com.example.game', name: 'Game' }]);
    expect(get().clean.space).toMatchObject({ totalBytes: 100, freeBytes: 30 });
    finishCleaning();
    expect(get().clean).toMatchObject({ queue: [], space: null });
  });

  test('counts the sizes that came while the person was reading the question', async () => {
    await prepareRemoval();
    set(({ apps }) => ({ apps: apps && apps.map((app) => (app.name === 'Atlas' ? { ...app, dataBytes: 70e6 } : app)) }));
    service.answers.cleanup = [];
    service.answers.remove = removed();
    await remove();
    await settle();
    expect(get().clean.queue.map(({ name, dataBytes }) => [name, dataBytes])).toEqual([['Atlas', 70e6], ['Game', 100e6]]);
  });

  test('needs a plan', async () => {
    await remove();
    expect(service.requests('remove')).toEqual([]);
  });

  test('of a list that is not good says why and does not open the question', async () => {
    service.answers.planRemoval = fails('removal.protected');
    await prepareRemoval();
    expect(get().dialog).toBeNull();
    expect(get().toast?.text).toContain('protegido');
  });

  test('tells which app is leaving, and stops after it when asked', async () => {
    const stop = listenToWork();
    let finish: (value: Removed) => void = () => undefined;
    service.answers.remove = () => new Promise((resolve) => { finish = resolve; });
    service.answers.stopRemoval = null;
    await prepareRemoval();
    const removing = remove();
    service.tell({ type: 'removal', step: { type: 'removing', number: 1, total: 3, name: 'Game' } });
    expect(get().clean).toMatchObject({ state: 'running', step: { number: 1, total: 3 }, stopping: false });

    await stopRemoval();
    await stopRemoval();
    expect(get().clean.stopping).toBe(true);
    expect(service.requests('stopRemoval')).toHaveLength(1);
    finish(removed());
    await removing;
    expect(get().clean.state).toBe('done');
    stop();
  });

  test('is told to a screen reader, app by app and in the end', async () => {
    const stop = listenToWork();
    let finish: (value: Removed) => void = () => undefined;
    service.answers.remove = () => new Promise((resolve) => { finish = resolve; });
    await prepareRemoval();
    const removing = remove();
    service.tell({ type: 'removal', step: { type: 'removing', number: 1, total: 2, name: 'Game' } });
    expect(get().spoken).toBe('Removendo Game, 1 de 2');
    service.tell({ type: 'removal', step: { type: 'removing', number: 2, total: 2, name: 'Atlas' } });
    expect(get().spoken).toBe('Removendo Atlas, 2 de 2');
    finish(removed());
    await removing;
    expect(get().spoken).toBe('1 app removido. A lista do iPhone foi lida de novo e confere.');
    stop();
  });

  test('that failed at once goes back to the list and says why', async () => {
    await prepareRemoval();
    service.answers.remove = fails('device.locked');
    await remove();
    expect(get().clean).toMatchObject({ state: 'list', problem: { code: 'device.locked' } });
    expect(get().spoken).toMatch(/[Dd]esbloqueie/);
  });

  test('shows the iPhone as it is after it', async () => {
    const home: Home = homeOf({ library: [{ bundleId: 'com.example.new', name: 'New' }] });
    service.answers.remove = removed({ home });
    await prepareRemoval();
    await remove();
    expect(get().home?.library).toEqual(home.library);
    finishCleaning();
    expect(get().clean).toMatchObject({ state: 'list', result: null });
  });

  test('keeps what the person chose for what is still there', async () => {
    toggle(['com.example.atlas'], false);
    include('com.example.mail');
    include('com.example.game');
    service.answers.remove = removed();
    await prepareRemoval();
    await remove();
    finishCleaning();
    // Game left. If it is installed again, it is another choice.
    expect(get().clean).toMatchObject({ off: ['com.example.atlas'], listed: ['com.example.mail'], on: ['com.example.mail'] });
  });

  test('without reading the iPhone after it leaves the screens to be read again', async () => {
    service.answers.remove = removed({ home: null, stoppedBy: 'device.disconnected' });
    await prepareRemoval();
    await remove();
    expect(get().clean).toMatchObject({ state: 'done', result: { stoppedBy: 'device.disconnected' } });
  });

  test('that nobody could check is settled when the iPhone is read again, and nothing is removed for it', async () => {
    const lost = (name: string) => ({ bundleId: `com.example.${name.toLowerCase()}`, name, fate: { type: 'unknown' } as const });
    service.answers.remove = removed({
      apps: [lost('Game'), lost('Atlas'), { ...lost('Radio'), fate: { type: 'notTried' } }], home: null, stoppedBy: 'device.disconnected',
    });
    await prepareRemoval();
    await remove();
    expect(get().spoken).toMatch(/^Não deu para conferir o que saiu/);
    // The person may look at something else in the meantime.
    go('screens');
    // The list from before the cable came out tells nothing.
    await reviewApps();
    expect(get().clean.result?.apps.map(({ fate }) => fate.type)).toEqual(['unknown', 'unknown', 'notTried']);

    service.answers.cleanup = APPS.filter(({ name }) => name !== 'Game');
    arrive(homeOf());
    await settle();
    expect(get().clean).toMatchObject({ state: 'done', result: { home: { device: { id: 'A' } } } });
    expect(get().clean.result?.apps.map(({ fate }) => fate.type)).toEqual(['removed', 'stillThere', 'notTried']);
    expect(get().spoken).toMatch(/^1 app removido/);
    expect(service.requests('remove')).toHaveLength(1);
    expect(stepDone(get(), 'clean')).toBe(true);
    go('clean');
    expect(get().clean).toMatchObject({ state: 'list', result: null, cleaned: true });
  });

  test('tells that an app which took long is gone, and not that one which is still there will stay', async () => {
    const unsure = (name: string) => ({ bundleId: `com.example.${name.toLowerCase()}`, name, fate: { type: 'unknown' } as const });
    const fates = () => get().clean.result?.apps.map(({ fate }) => fate.type);
    service.answers.remove = removed({ apps: [unsure('Game'), unsure('Atlas')], stoppedBy: 'device.timeout' });
    await prepareRemoval();
    await remove();
    await settle();
    expect(fates()).toEqual(['unknown', 'unknown']);
    expect(get().spoken).toMatch(/^Não deu para conferir o que saiu/);
    expect(stepDone(get(), 'clean')).toBe(false);

    service.answers.cleanup = APPS.filter(({ name }) => name !== 'Game');
    set({ spoken: '' });
    await reviewApps();
    expect(fates()).toEqual(['removed', 'unknown']);
    expect(get().spoken).toMatch(/^Não deu para conferir o que saiu/);
    expect(stepDone(get(), 'clean')).toBe(true);

    // Nothing new, nothing said.
    set({ spoken: '' });
    await reviewApps();
    expect(get().spoken).toBe('');
    service.answers.cleanup = APPS.filter(({ name }) => name !== 'Game' && name !== 'Atlas');
    await reviewApps();
    expect(fates()).toEqual(['removed', 'removed']);
    expect(get().spoken).toBe('2 apps removidos. A lista do iPhone foi lida de novo e confere.');
  });
});

test('the sizes of the data come in small groups, the suggested apps first', async () => {
  const asked = service.requests('measureData').map(({ bundleIds }) => bundleIds);
  expect(asked[0]?.[0]).toBe('com.example.radio');
  expect(asked.every((ids) => ids.length <= 8)).toBe(true);
  expect(asked.flat()).not.toContain('com.example.game');
  set({ apps: null });
  await measureApps();
  expect(service.requests('measureData')).toHaveLength(asked.length);
});
