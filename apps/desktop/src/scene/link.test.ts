import { expect, test } from 'vitest';
import type { Link } from '../state/store';
import { failure, iphone } from '../test/fake';
import { sceneOf } from './link';

const device = iphone();

test.each<[string, Link, string]>([
  ['no cable', { type: 'searching', problem: null }, '0 off'],
  ['more than one iPhone', { type: 'choosing', devices: [device] }, '1 on'],
  ['a locked iPhone', { type: 'locked', device }, '1 locked'],
  ['an iPhone that has nothing to answer yet', { type: 'asking', device, asked: false }, '2 on'],
  ['an iPhone that asks', { type: 'asking', device, asked: true }, '2 trust'],
  ['an iPhone that is being read', { type: 'opening', device }, '3 on'],
  ['an open iPhone', { type: 'open' }, '3 on'],
  ['a refused question', { type: 'failed', device, problem: failure('device.trustDenied') }, '2 on'],
  ['an iPhone that refuses because of the lock', { type: 'failed', device, problem: failure('device.refused') }, '1 locked'],
  ['an iPhone that left while it was being read', { type: 'failed', device, problem: failure('device.disconnected') }, '1 on'],
  ['any other failure of one that was ready', { type: 'failed', device, problem: failure('device.timedOut') }, '3 on'],
  ['any other failure of one that had to trust', { type: 'failed', device: iphone({ readiness: 'needsTrust' }), problem: failure('device.timedOut') }, '2 on'],
])('the scene shows %s', (_, link, expected) => {
  const { done, phone } = sceneOf(link);
  expect(`${done} ${phone}`).toBe(expected);
});
