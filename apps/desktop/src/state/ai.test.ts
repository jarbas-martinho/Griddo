import { expect, test } from 'vitest';
import type { Provider } from '../service/types';
import { AI, SETTINGS } from '../test/fake';
import { aiPlace, asUrl } from './ai';

const place = (provider: string, addresses: Record<string, string> = {}) => aiPlace({ ...AI, provider }, { ...SETTINGS.ai, addresses });

test('tells a program of this computer from a company', () => {
  expect(place('one')).toEqual({ name: 'One', here: false });
  expect(place('here')).toEqual({ name: 'Here', here: true });
});

test('follows the address that the person chose', () => {
  expect(place('here', { here: 'http://192.168.0.5:11434/v1' })).toEqual({ name: 'Here', here: false });
  expect(place('one', { one: 'http://127.0.0.1:9/v1' }).here).toBe(true);
});

test('knows an address in a system that has no newer functions', () => {
  const newer = Object.getOwnPropertyDescriptor(URL, 'parse');
  Reflect.deleteProperty(URL, 'parse');
  try {
    expect(asUrl('http://box.lan:8080/v1')?.host).toBe('box.lan:8080');
    expect(asUrl('box')).toBeNull();
    expect(place('here')).toMatchObject({ here: true });
  } finally {
    if (newer) Object.defineProperty(URL, 'parse', newer);
  }
});

test('names by its address the one that the person describes', () => {
  const other: Provider = { id: 'other', name: null, company: null, protocol: 'openAi', address: '', keyPage: null, needsKey: false, model: null, modelForPeople: null, keepers: [] };
  const ai = { ...AI, provider: 'other', providers: [...AI.providers, other] };
  expect(aiPlace(ai, { ...SETTINGS.ai, addresses: { other: 'http://box.lan:8080/v1' } })).toEqual({ name: 'box.lan:8080', here: false });
  expect(aiPlace(ai, SETTINGS.ai)).toEqual({ name: '', here: false });
});
