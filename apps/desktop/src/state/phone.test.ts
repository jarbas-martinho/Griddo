import { describe, expect, test } from 'vitest';
import { draftOf, failure, fails, FakeService, homeOf, installed, iphone, layoutOf, settle } from '../test/fake';
import { arrive, connect, look, startDemo } from './phone';
import { type Clean, get, patch, set, type StepId, texts } from './store';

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

describe('what the iPhone waits for', () => {
  const locked = iphone({ readiness: 'locked' });
  const trusting = iphone({ readiness: 'needsTrust' });
  const news = async (doing: () => Promise<void>) => {
    set({ spoken: '' });
    await doing();
    return get().spoken;
  };

  test.each([
    ['a locked screen', [locked], 'Desbloqueie o iPhone e deixe a tela acesa'],
    ['one that does not know this computer', [trusting], 'Clique em Conectar. O iPhone vai perguntar se você confia neste computador'],
    ['more than one', [iphone(), iphone({ id: 'B' })], 'Qual iPhone?'],
  ])('is told once, however many times the cable is looked at: %s', async (_, devices, text) => {
    new FakeService({ devices });
    expect(await news(look)).toBe(text);
    expect(await news(look)).toBe('');
  });

  test('is told again after it leaves the cable and comes back', async () => {
    const service = new FakeService({ devices: [locked] });
    await look();
    service.answers.devices = [];
    expect(await news(look)).toBe('');
    service.answers.devices = [locked];
    expect(await news(look)).toBe('Desbloqueie o iPhone e deixe a tela acesa');
  });

  test('is told each time that the person tries', async () => {
    new FakeService({ devices: [trusting], connect: fails('device.needsTrust') });
    await look();
    expect(await news(() => connect(trusting))).toBe('No iPhone, toque em Confiar e digite o código');
    expect(await news(() => connect(trusting))).toBe('No iPhone, toque em Confiar e digite o código');
  });

  test('is not told again when Griddo tried by itself and nothing changed', async () => {
    new FakeService({ devices: [iphone()], connect: fails('device.locked') });
    expect(await news(look)).toBe('Desbloqueie o iPhone e deixe a tela acesa');
    expect(await news(look)).toBe('');
  });

  test('may be something that went wrong', async () => {
    const service = new FakeService({ devices: [iphone()], connect: fails('device.refused') });
    expect(await news(look)).toBe(texts().failure(failure('device.refused')));
    service.answers.devices = fails('device.serviceUnavailable');
    expect(await news(look)).toBe(texts().failure(failure('device.serviceUnavailable')));
    expect(await news(look)).toBe('');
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

  test.each(['draft', 'now'] as const)('that comes back without an open folder closes it, or the screens of the %s would not answer', async (view) => {
    new FakeService();
    arrive(homeOf());
    patch('board', { view, folder: 'Play#1', renaming: true, picked: ['item:bank', 'item:mail'] });
    arrive(homeOf());
    expect(get().board).toMatchObject({ view, folder: 'Play#1', renaming: true, picked: ['item:bank', 'item:mail'] });
    // The bank left too, and nobody could see that it was still picked.
    arrive(homeOf({}, layoutOf(['phone'], ['mail', 'maps', 'chess', 'cards'])));
    expect(get().board).toMatchObject({ view, folder: null, renaming: false, picked: ['item:mail'] });
    await settle();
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

  test('with dates of use does not give place to another one either', async () => {
    const service = new FakeService({ devices: [iphone()], connect: homeOf(), cleanup: [installed('mail', { lastUse: { type: 'never' } })] });
    await look();
    await settle();
    service.answers.devices = [iphone({ id: 'B' })];
    await look();
    expect(get().link.type).toBe('choosing');
    expect(service.requests('connect')).toHaveLength(1);
  });

  test.each<Partial<Clean>>([{ listed: ['mail'] }, { on: ['mail'] }, { off: ['mail'] }])('nor with a list to remove, until it is done: %o', async (choice) => {
    const service = new FakeService({ devices: [iphone()], connect: homeOf() });
    await look();
    await settle();
    patch('clean', choice);
    service.answers.devices = [iphone({ id: 'B' })];
    await look();
    expect(get().link.type).toBe('choosing');
    patch('clean', { state: 'done' });
    await look();
    expect(service.requests('connect').map(({ id }) => id)).toEqual(['A', 'B']);
  });

  const inPlaceOf = async (step: StepId) => {
    const service = new FakeService({ devices: [iphone()], connect: homeOf() });
    await look();
    set({ step });
    service.answers.devices = [iphone({ id: 'B' })];
    service.answers.connect = homeOf({ device: { ...homeOf().device, id: 'B', name: 'iPhone B' } });
    await look();
    expect(service.requests('connect').map(({ id }) => id)).toEqual(['A', 'B']);
    return get();
  };

  test('without changes gives place to the only one on the cable, and everybody is told', async () => {
    expect(await inPlaceOf('clean')).toMatchObject({ home: { device: { id: 'B' } }, toast: { text: 'iPhone B conectado' }, spoken: 'iPhone B conectado' });
  });

  test('gives place without a message on the first step, which has the name of the new one as its title', async () => {
    expect(await inPlaceOf('connect')).toMatchObject({ home: { device: { id: 'B' } }, toast: null, spoken: 'iPhone B conectado' });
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

  test('says how many copies there are, without being asked', async () => {
    new FakeService({ devices: [iphone()], connect: homeOf() });
    await look();
    await settle();
    expect(get().copies.view?.backups).toHaveLength(1);
  });
});

describe('the demonstration', () => {
  const DEMO = homeOf({ device: { id: 'DEMO', connection: 'simulated', name: 'Demo', productType: 'iPhone17,1', iosVersion: '27.3' } });
  const told = () => get().toast?.text ?? null;
  const REAL = 'Há um iPhone no cabo. O que está na tela ainda é a demonstração.';

  test('needs no cable', async () => {
    new FakeService({ devices: [], startDemo: DEMO });
    await look();
    await startDemo();
    await look();
    expect(get()).toMatchObject({ link: { type: 'open' }, home: { device: { id: 'DEMO' } }, toast: null });
  });

  test('is not taken for an iPhone that is plugged in meanwhile, which is told once and opens after it', async () => {
    const service = new FakeService({ devices: [], startDemo: DEMO, connect: homeOf(), disconnect: null });
    await startDemo();
    service.answers.devices = [iphone()];
    await look();
    expect(get()).toMatchObject({ home: { device: { id: 'DEMO' } }, toast: { text: REAL, action: { label: 'Sair da demonstração' } } });
    const { toast } = get();
    set({ toast: null });
    await look();
    expect(told()).toBeNull();

    toast?.action?.run();
    await settle();
    expect(get()).toMatchObject({ link: { type: 'open' }, home: { device: { id: 'A' } } });
  });

  test('tells again when the iPhone comes back, but not about one that was there before', async () => {
    const service = new FakeService({ devices: [iphone({ readiness: 'locked' })], startDemo: DEMO });
    await look();
    await startDemo();
    await look();
    expect(told()).toBeNull();
    service.answers.devices = [];
    await look();
    service.answers.devices = [iphone()];
    await look();
    expect(told()).toBe(REAL);
  });

  test('is left alone while it is being written', async () => {
    const service = new FakeService({ devices: [iphone()], startDemo: DEMO });
    await startDemo();
    patch('writing', { state: 'running' });
    await look();
    expect(service.requests('devices')).toEqual([]);
  });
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
