import { describe, expect, test } from 'vitest';
import { draftOf, failure, fails, FakeService, homeOf, iphone, layoutOf, settle } from '../test/fake';
import { connect, look, startDemo } from './phone';
import { get, patch, set } from './store';

describe('looking for an iPhone', () => {
  test('opens the one that is ready', async () => {
    const service = new FakeService({ devices: [iphone()], connect: homeOf() });
    await look();
    expect(get().link.type).toBe('open');
    expect(get().home?.device.name).toBe('iPhone A');
    expect(get().items['mail']?.name).toBe('Mail');
    expect(service.requests('connect')).toEqual([{ type: 'connect', id: 'A' }]);
  });

  test('waits for the screen to be unlocked', async () => {
    const service = new FakeService({ devices: [iphone({ readiness: 'locked' })] });
    await look();
    expect(get().link).toMatchObject({ type: 'locked' });
    expect(service.requests('connect')).toEqual([]);
  });

  test('never makes the iPhone ask its owner anything on its own', async () => {
    const service = new FakeService({ devices: [iphone({ readiness: 'needsTrust', name: null })] });
    await look();
    await look();
    expect(get().link).toMatchObject({ type: 'asking', asked: false });
    expect(service.requests('connect')).toEqual([]);
  });

  test('asks which one when there are several', async () => {
    const devices = [iphone(), iphone({ id: 'B', name: 'iPhone B' })];
    const service = new FakeService({ devices, connect: homeOf() });
    await look();
    expect(get().link).toEqual({ type: 'choosing', devices });
    await connect(devices[1] ?? iphone());
    expect(service.requests('connect')).toEqual([{ type: 'connect', id: 'B' }]);
  });

  test('tells why there is no way to look', async () => {
    new FakeService({ devices: fails('device.serviceUnavailable') });
    await look();
    expect(get().link).toMatchObject({ type: 'searching', problem: { code: 'device.serviceUnavailable' } });
  });

  test('does not insist on one that could not be opened', async () => {
    const service = new FakeService({ devices: [iphone()], connect: fails('device.refused') });
    await look();
    await look();
    expect(get().link).toMatchObject({ type: 'failed', problem: { code: 'device.refused' } });
    expect(service.requests('connect')).toHaveLength(1);

    service.answers.devices = [];
    await look();
    expect(get().link).toMatchObject({ type: 'searching' });
    service.answers.devices = [iphone()];
    service.answers.connect = homeOf();
    await look();
    expect(get().link.type).toBe('open');
  });
});

describe('trust', () => {
  test('is asked for only after the person says so', async () => {
    const device = iphone({ readiness: 'needsTrust' });
    const service = new FakeService({ devices: [device], connect: fails('device.needsTrust') });
    await look();
    await connect(device);
    expect(get().link).toMatchObject({ type: 'asking', asked: true });

    await look();
    expect(get().link).toMatchObject({ type: 'asking', asked: true });
    expect(service.requests('connect')).toHaveLength(1);

    service.answers.connect = homeOf();
    await connect(device);
    expect(get().link.type).toBe('open');
  });

  test('that was denied can be asked for again', async () => {
    const device = iphone({ readiness: 'needsTrust' });
    new FakeService({ devices: [device], connect: fails('device.trustDenied') });
    await look();
    await connect(device);
    await look();
    expect(get().link).toMatchObject({ type: 'failed', problem: { code: 'device.trustDenied' } });
  });
});

describe('an open iPhone', () => {
  test('that leaves the cable keeps the draft on the screen', async () => {
    const service = new FakeService({ devices: [iphone()], connect: homeOf() });
    await look();
    service.answers.devices = [];
    await look();
    expect(get().link).toMatchObject({ type: 'searching' });
    expect(get().home?.device.id).toBe('A');
  });

  test('that comes back is opened again and keeps what the person was doing', async () => {
    const service = new FakeService({ devices: [iphone()], connect: homeOf() });
    await look();
    set({ work: 'I sell shoes' });
    patch('board', { zoom: 1.3 });
    service.answers.devices = [];
    await look();
    service.answers.devices = [iphone({ id: 'B' }), iphone()];
    await look();
    expect(service.requests('connect')).toEqual([{ type: 'connect', id: 'A' }, { type: 'connect', id: 'A' }]);
    expect(get()).toMatchObject({ link: { type: 'open' }, work: 'I sell shoes', board: { zoom: 1.3 } });
  });

  test('gives place to another one, which starts from nothing', async () => {
    const service = new FakeService({ devices: [iphone()], connect: homeOf() });
    await look();
    set({ work: 'I sell shoes' });
    const other = homeOf({ device: { id: 'B', connection: 'usb', name: 'iPhone B', productType: 'iPhone17,1', iosVersion: '27.3' } }, layoutOf([], ['notes']));
    service.answers.connect = other;
    await connect(iphone({ id: 'B' }));
    expect(get()).toMatchObject({ work: '', home: { device: { id: 'B' } } });
    expect(Object.keys(get().items)).toEqual(['notes']);
  });

  test('with changes does not give place to another one before the person decides', async () => {
    const layout = layoutOf(['phone'], ['maps']);
    const service = new FakeService({ devices: [iphone()], connect: homeOf({ draft: draftOf(layout, { changed: true }) }) });
    await look();
    const other = iphone({ id: 'B', name: 'iPhone B' });
    service.answers.devices = [other];
    await look();
    expect(get()).toMatchObject({ link: { type: 'choosing', devices: [other] }, home: { device: { id: 'A' }, draft: { layout } } });
    expect(service.requests('connect')).toHaveLength(1);

    service.answers.devices = [other, iphone()];
    await look();
    expect(get().link.type).toBe('open');
    expect(service.requests('connect').map(({ id }) => id)).toEqual(['A', 'A']);
  });

  test('without changes gives place to the only one on the cable', async () => {
    const service = new FakeService({ devices: [iphone()], connect: homeOf() });
    await look();
    service.answers.devices = [iphone({ id: 'B' })];
    await look();
    expect(service.requests('connect').map(({ id }) => id)).toEqual(['A', 'B']);
  });

  const CONDITION = { batteryPercent: 82, totalBytes: 128e9, freeBytes: null };
  const WISHES = { dock: ['phone'], daily: ['mail'], work: [] };

  test.each([
    [{ condition: CONDITION, guessWishes: fails('device.refused') }, { condition: CONDITION, wishes: { dock: [], daily: [], work: [] } }],
    [{ condition: fails('device.refused'), guessWishes: WISHES }, { condition: null, wishes: WISHES }],
  ])('brings the rest of what is shown about it, and lives without what does not come', async (answers, shown) => {
    const service = new FakeService({ devices: [iphone()], connect: homeOf(), ...answers });
    await look();
    await settle();
    expect(get()).toMatchObject({ ...shown, toast: null });
    expect(service.requests('cleanup')).toHaveLength(1);
  });
});

test('the demonstration needs no cable and is not looked for on it', async () => {
  const home = homeOf({ device: { id: 'DEMO', connection: 'simulated', name: 'Demo', productType: 'iPhone17,1', iosVersion: '27.3' } });
  const service = new FakeService({ devices: [], startDemo: home });
  await look();
  await startDemo();
  await look();
  expect(get()).toMatchObject({ link: { type: 'open' }, home: { device: { id: 'DEMO' } } });
  expect(service.requests('devices')).toHaveLength(1);
});

test('an answer that arrives late does not undo what the person did meanwhile', async () => {
  let answer: (devices: []) => void = () => undefined;
  const service = new FakeService({ devices: () => new Promise((resolve) => { answer = resolve; }), startDemo: homeOf() });
  const looking = look();
  await startDemo();
  answer([]);
  await looking;
  expect(get().link.type).toBe('open');
  expect(service.requests('devices')).toHaveLength(1);
});

test('a demonstration that does not start says why', async () => {
  new FakeService({ startDemo: () => { throw failure('service.badReply'); } });
  await startDemo();
  expect(get().link).toMatchObject({ type: 'searching', problem: { code: 'service.badReply' } });
});
