import { beforeEach, expect, test } from 'vitest';
import { FakeService, homeOf, installed, settle } from '../test/fake';
import { arrive } from './phone';
import { get, patch } from './store';

let service: FakeService;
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
