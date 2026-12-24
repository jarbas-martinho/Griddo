import { beforeEach, expect, test } from 'vitest';
import type { ProposalView } from '../service/types';
import { failure, fails, FakeService, homeOf, installed, settle } from '../test/fake';
import { remove } from './clean';
import { arrive } from './phone';
import { get, patch } from './store';
import { write } from './write';

let service: FakeService;
const PROPOSAL: ProposalView = { fingerprint: 'yes-1', changes: [], widgets: [], comingBack: [], after: homeOf().now };
const APPS = Array.from({ length: 10 }, (_, place) => installed(`app${String(place)}`));

beforeEach(() => { service = new FakeService({ cleanup: APPS }); });

test('the data of each app is measured in small groups, and it shows that there is more to come', async () => {
  const waiting: ((sizes: Record<string, number>) => void)[] = [];
  service.answers.measureData = () => new Promise((resolve) => { waiting.push(resolve); });
  arrive(homeOf());
  await settle();
  expect(get().measuring).toBe(true);
  expect(service.requests('measureData')[0]?.bundleIds).toHaveLength(8);
  waiting[0]?.({ 'com.example.app0': 5 });
  await settle();
  expect(get().apps?.[0]?.dataBytes).toBe(5);
  expect(service.requests('measureData')[1]?.bundleIds).toHaveLength(2);
  waiting[1]?.({});
  await settle();
  // What could not be measured stays unknown, and nobody waits for it.
  expect(get().apps?.[9]?.dataBytes).toBeNull();
  expect(get().measuring).toBe(false);
});

test.each<[string, () => Promise<void>]>([
  ['write', async () => { patch('writing', { state: 'review', proposal: PROPOSAL }); await write(); }],
  ['removal', async () => { patch('clean', { plan: { fingerprint: 'plan-1', apps: [] } }); await remove(); }],
])('measuring goes on after a %s that failed', async (_, work) => {
  const waiting: (() => void)[] = [];
  let refuse: () => void = () => undefined;
  const refused = () => new Promise<never>((_resolve, reject) => { refuse = () => { reject(failure('device.locked')); }; });
  service.answers = { ...service.answers, measureData: () => new Promise((resolve) => { waiting.push(() => { resolve({}); }); }), write: refused, remove: refused };
  arrive(homeOf());
  await settle();
  const working = work();
  waiting[0]?.();
  await settle();
  expect(get().measuring).toBe(false);
  refuse();
  await working;
  await settle();
  expect(get().measuring).toBe(true);
  expect(service.requests('measureData')).toHaveLength(2);
});

test('measuring does not start twice when the failure comes before the sizes', async () => {
  service.answers.measureData = () => new Promise(() => undefined);
  service.answers.write = fails('device.locked');
  arrive(homeOf());
  await settle();
  patch('writing', { state: 'review', proposal: PROPOSAL });
  await write();
  await settle();
  expect(service.requests('measureData')).toHaveLength(1);
});

test('measuring stops for a removal', async () => {
  let answer: (sizes: Record<string, number>) => void = () => undefined;
  service.answers.measureData = () => new Promise((resolve) => { answer = resolve; });
  arrive(homeOf());
  await settle();
  patch('clean', { state: 'running' });
  answer({});
  await settle();
  expect(service.requests('measureData')).toHaveLength(1);
  expect(get().measuring).toBe(false);
});
