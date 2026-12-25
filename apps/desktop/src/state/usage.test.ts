import { beforeEach, describe, expect, test, vi } from 'vitest';
import type { UsageReading } from '../service/types';
import { AI, failure, fails, FakeService, homeOf, installed, settle } from '../test/fake';
import { chosen, suggested, toggle } from './clean';
import { arrive } from './phone';
import { get, patch, set, texts } from './store';
import { redraw } from './redraw';
import { addPictures, answerByHand, answered, correct, mark, morePictures, protect, readPictures, removePicture, undated, acceptReading, wholeDate, wish } from './usage';

vi.mock('./redraw');

/** What the file holds is not what goes on: that is what was drawn, which here is always the same. */
const picture = (name: string, type = 'image/png') => new File([new Uint8Array([9, 9, 9])], name, { type });
const reading: UsageReading = {
  apps: [
    { bundleId: 'com.example.mail', name: 'Mail', lastUse: { type: 'on', date: '2026-12-20' } },
    { bundleId: 'com.example.maps', name: 'Maps', lastUse: { type: 'on', date: '2016-01-01' } },
  ],
  unclear: ['Chess'], tokens: { input: 10, output: 5 },
};
let service: FakeService;

beforeEach(async () => {
  vi.mocked(redraw).mockReset().mockImplementation(({ type }) => Promise.resolve(`data:${type};base64,AQID`));
  service = new FakeService({ cleanup: [installed('mail'), installed('maps'), installed('chess')], aiReadUsage: reading });
  arrive(homeOf());
  await settle();
  set({ ai: { ...AI, hasKey: true, ready: true } });
});

describe('the pictures', () => {
  test('are kept until the person sends them', async () => {
    await addPictures([picture('one.png'), picture('two.jpg', 'image/jpeg')]);
    expect(get().usage).toMatchObject({ state: 'pictures', pictures: [{ name: 'one.png', base64: 'AQID', source: 'data:image/png;base64,AQID' }, { name: 'two.jpg' }] });
    expect(service.requests('aiReadUsage')).toEqual([]);

    removePicture(get().usage.pictures[0]?.id ?? '');
    expect(get().usage.pictures.map(({ name }) => name)).toEqual(['two.jpg']);
    removePicture(get().usage.pictures[0]?.id ?? '');
    expect(get().usage.state).toBe('start');
  });

  test('have to be of a kind that can be read, and not too many', async () => {
    set((state) => ({ settings: { ...state.settings, pictures: { ...state.settings.pictures, longestSide: 1600, most: 2 } } }));
    await addPictures([picture('one.heic', 'image/heic')]);
    expect(get().usage.pictures).toEqual([]);
    expect(get().toast?.text).toBe('Só dá para ler imagens PNG, JPEG ou WebP.');

    await addPictures([picture('one.png'), picture('two.png'), picture('three.png')]);
    expect(get().usage.pictures.map(({ name }) => name)).toEqual(['one.png', 'two.png']);
    expect(get().toast?.text).toContain('2');
  });

  test('are drawn again, no larger than the person wants', async () => {
    set((state) => ({ settings: { ...state.settings, pictures: { ...state.settings.pictures, longestSide: 800, most: 10 } } }));
    const one = picture('one.png');
    await addPictures([one]);
    expect(redraw).toHaveBeenCalledExactlyOnceWith(one, 800);
    await readPictures();
    expect(service.requests('aiReadUsage')[0]?.files).toEqual(['AQID']);
  });

  test('that cannot be drawn say so', async () => {
    vi.mocked(redraw).mockRejectedValueOnce(new Error('not a picture'));
    await addPictures([picture('one.png')]);
    expect(get().usage).toMatchObject({ state: 'start', pictures: [], adding: false });
    expect(get().toast?.text).toBe('Não foi possível abrir um dos arquivos. Escolha de novo.');
  });

  test('that are still being drawn are waited for, and count for how many there may be', async () => {
    set((state) => ({ settings: { ...state.settings, pictures: { ...state.settings.pictures, longestSide: 1600, most: 2 } } }));
    const drawn: (() => void)[] = [];
    vi.mocked(redraw).mockImplementation(() => new Promise((resolve) => { drawn.push(() => { resolve('data:image/png;base64,AQID'); }); }));
    const adding = [addPictures([picture('one.png')]), addPictures([picture('two.png'), picture('three.png')])];
    await settle();
    expect(get().usage.adding).toBe(true);
    await readPictures();
    expect(service.requests('aiReadUsage')).toEqual([]);
    drawn[0]?.();
    await settle();
    drawn[1]?.();
    await Promise.all(adding);
    expect(get().usage).toMatchObject({ state: 'pictures', adding: false });
    expect(get().usage.pictures.map(({ name }) => name)).toEqual(['one.png', 'two.png']);
  });

  test('do not bring back who went on without them', async () => {
    let drawn: () => void = () => undefined;
    vi.mocked(redraw).mockImplementation(() => new Promise((resolve) => { drawn = () => { resolve('data:image/png;base64,AQID'); }; }));
    const adding = addPictures([picture('one.png')]);
    await settle();
    answerByHand();
    drawn();
    await adding;
    expect(get().usage.state).toBe('answers');
  });

  test('stay out while the AI reads the others, and the person is told', async () => {
    let answer: (value: UsageReading) => void = () => undefined;
    service.answers.aiReadUsage = () => new Promise((resolve) => { answer = resolve; });
    await addPictures([picture('one.png')]);
    const asking = readPictures();
    await addPictures([picture('two.png')]);
    expect(get().usage).toMatchObject({ state: 'reading', pictures: [{ name: 'one.png' }] });
    expect(get().toast?.text).toBe('A IA ainda está lendo. Inclua os outros prints quando ela terminar.');
    answer(reading);
    await asking;
    expect(get().usage.state).toBe('check');
  });

  test('ask for a key first when there is none', async () => {
    set({ ai: AI });
    await addPictures([picture('one.png')]);
    await readPictures();
    expect(get().dialog).toBe('key');
    expect(service.requests('aiReadUsage')).toEqual([]);
  });

  test('that could not be read are still there to try again', async () => {
    service.answers.aiReadUsage = fails('ai.cannotSee');
    await addPictures([picture('one.png')]);
    await readPictures();
    expect(get().usage).toMatchObject({ state: 'pictures', problem: { code: 'ai.cannotSee' }, pictures: [{ name: 'one.png' }] });
    expect(get().spoken).toBe(texts().failure(failure('ai.cannotSee')));
  });

  test('that the person gave up on are not told as a failure', async () => {
    service.answers.aiReadUsage = fails('ai.cancelled');
    await addPictures([picture('one.png')]);
    set({ spoken: '' });
    await readPictures();
    expect(get()).toMatchObject({ usage: { state: 'pictures', problem: null }, spoken: '' });
  });
});

describe('what the AI read', () => {
  beforeEach(async () => {
    await addPictures([picture('one.png')]);
    await readPictures();
  });

  test('waits for the person to check it', () => {
    expect(service.requests('aiReadUsage')).toEqual([{ type: 'aiReadUsage', files: ['AQID'] }]);
    expect(get().usage).toMatchObject({ state: 'check', read: reading });
    expect(service.requests('setLastUses')).toEqual([]);
  });

  test('is used as the person corrected it', async () => {
    service.answers.setLastUses = [installed('mail', { lastUse: { type: 'on', date: '2026-12-21' } }), installed('maps'), installed('chess')];
    correct('com.example.mail', '2026-12-21');
    correct('com.example.maps', null);
    await acceptReading();
    // A date that was taken out has to go, also when it was known from before.
    expect(service.requests('setLastUses')).toEqual([{ type: 'setLastUses', uses: { 'com.example.mail': { type: 'on', date: '2026-12-21' }, 'com.example.maps': null } }]);
    expect(get().usage.state).toBe('answers');
    expect(undated(get()).map(({ name }) => name)).toEqual(['Maps', 'Chess']);
  });
});

test('another reading does not undo what the person corrected, also after the dates were used', async () => {
  const dates = () => get().usage.read?.apps.map(({ lastUse }) => lastUse);
  service.answers.setLastUses = [];
  await addPictures([picture('one.png')]);
  await readPictures();
  correct('com.example.maps', '2026-12-21');
  morePictures();
  await addPictures([picture('two.png')]);
  await readPictures();
  expect(dates()).toEqual([{ type: 'on', date: '2026-12-20' }, { type: 'on', date: '2026-12-21' }]);

  correct('com.example.mail', null);
  await acceptReading();
  morePictures();
  await addPictures([picture('three.png')]);
  await readPictures();
  expect(dates()).toEqual([null, { type: 'on', date: '2026-12-21' }]);
  // Another iPhone has its own dates.
  arrive(homeOf({ device: { ...homeOf().device, id: 'B' } }));
  expect(get().usage.fixed).toEqual({});
});

test('other pictures may take the place of the ones that were read', async () => {
  set((state) => ({ settings: { ...state.settings, pictures: { ...state.settings.pictures, longestSide: 1600, most: 1 } } }));
  await addPictures([picture('one.png')]);
  await readPictures();
  morePictures();
  expect(get().usage).toMatchObject({ state: 'pictures', read: null, pictures: [{ name: 'one.png' }] });
  removePicture(get().usage.pictures[0]?.id ?? '');
  await addPictures([picture('two.png')]);
  expect(get().usage.pictures.map(({ name }) => name)).toEqual(['two.png']);

  // After the answers, the pictures were used and there is nothing left to show.
  service.answers.setLastUses = [];
  await readPictures();
  await acceptReading();
  morePictures();
  expect(get().usage).toMatchObject({ state: 'start', pictures: [] });
});

test('a date is what the person meant, never one that is still to come nor from before there was an iPhone', () => {
  vi.useFakeTimers({ now: new Date(2026, 11, 24, 12), toFake: ['Date'] });
  expect(['0026-12-24', '2026-12-24', '2025-02-01', '2026-12-25', '0031-01-01', ''].map(wholeDate)).toEqual(['2026-12-24', '2026-12-24', '2025-02-01', null, null, null]);
  // A year without its last number.
  expect(['0202-12-01', '0001-01-01', '2007-06-28', '2007-06-29'].map(wholeDate)).toEqual([null, null, null, '2007-06-29']);
  vi.useRealTimers();
});

test('an app is in one wish at a time', () => {
  patch('wishes', { dock: ['phone'], daily: ['mail', 'maps'], work: [] });
  wish('dock', 'mail');
  expect(get().wishes).toEqual({ dock: ['phone', 'mail'], daily: ['maps'], work: [] });
  wish('dock', 'mail');
  expect(get().wishes).toEqual({ dock: ['phone'], daily: ['maps'], work: [] });
});

test('what the person answered is worth more than what the AI read', async () => {
  service.answers.setLastUses = [];
  await mark('com.example.maps', 'yes');
  await addPictures([picture('one.png')]);
  await readPictures();
  await acceptReading();
  expect(service.requests('setLastUses').at(-1)?.uses).toEqual({ 'com.example.mail': { type: 'on', date: '2026-12-20' } });
});

describe('answers by hand', () => {
  test('need no picture', () => {
    answerByHand();
    expect(get().usage.state).toBe('answers');
    expect(undated(get())).toHaveLength(3);
  });

  test('count as used today, or as never used, and can be taken back', async () => {
    vi.useFakeTimers({ now: new Date(2026, 11, 24, 23, 30), toFake: ['Date'] });
    service.answers.setLastUses = ({ uses }) => [installed('mail', { lastUse: uses['com.example.mail'] ?? null }), installed('maps')];
    await mark('com.example.mail', 'yes');
    expect(service.requests('setLastUses').at(-1)?.uses).toEqual({ 'com.example.mail': { type: 'on', date: '2026-12-24' } });
    expect(undated(get()).map(({ name }) => name)).toEqual(['Mail', 'Maps']);

    await mark('com.example.mail', 'no');
    expect(service.requests('setLastUses').at(-1)?.uses).toEqual({ 'com.example.mail': { type: 'never' } });
    expect(get().usage.marks).toEqual({ 'com.example.mail': 'no' });

    await mark('com.example.mail', 'no');
    expect(service.requests('setLastUses').at(-1)?.uses).toEqual({ 'com.example.mail': null });
    expect(get().usage.marks).toEqual({});
    vi.useRealTimers();
  });

  test('are all kept when they come faster than the iPhone answers', async () => {
    const answers: (() => void)[] = [];
    service.answers.setLastUses = () => new Promise((resolve) => { answers.push(() => { resolve([]); }); });
    const marking = [mark('com.example.mail', 'no'), mark('com.example.maps', 'yes')];
    await settle();
    for (const answer of answers) answer();
    await Promise.all(marking);
    expect(get().usage.marks).toEqual({ 'com.example.mail': 'no', 'com.example.maps': 'yes' });
  });

  test('that could not be kept say so', async () => {
    service.answers.setLastUses = fails('service.noIphone');
    await mark('com.example.mail', 'yes');
    expect(get().usage.marks).toEqual({});
    expect(get().toast?.text).toBe('Ligue um iPhone primeiro.');
  });
});

test('an app that answers a question is in use, whatever its date says', async () => {
  service.answers.cleanup = [installed('mail', { suggestion: { type: 'notUsedFor', days: 40 } }), installed('maps', { suggestion: { type: 'neverUsed' } })];
  arrive(homeOf({ device: { id: 'B', connection: 'usb', name: 'iPhone B', productType: 'iPhone17,1', iosVersion: '27.3' } }));
  await settle();
  const leaving = () => chosen(get()).map(({ name }) => name);
  expect(leaving()).toEqual(['Mail', 'Maps']);
  wish('daily', 'mail');
  expect(leaving()).toEqual(['Maps']);
  // It stays on the list, where the person may still check it. No longer being an answer does not check it.
  expect(suggested(get())).toHaveLength(2);
  wish('daily', 'mail');
  expect(leaving()).toEqual(['Maps']);
});

test('what the screens of now answer does not hold for an app that is about to leave', async () => {
  const idle = { type: 'notUsedFor', days: 40 } as const;
  service.answers.guessWishes = { dock: ['phone'], daily: ['mail', 'bank'], work: ['maps'] };
  service.answers.cleanup = [
    installed('mail', { idle, suggestion: idle }), installed('maps', { idle, suggestion: idle }), installed('bank', { idle, protection: 'bank' }),
  ];
  arrive(homeOf({ device: { ...homeOf().device, id: 'B' } }));
  await settle();
  // The bank never leaves by itself.
  expect(answered(get())).toEqual({ dock: ['phone'], daily: ['bank'], work: [] });
  toggle(['com.example.maps'], false);
  expect(answered(get())).toEqual({ dock: ['phone'], daily: ['bank'], work: ['maps'] });
  wish('dock', 'mail');
  expect(answered(get())).toEqual({ dock: ['phone', 'mail'], daily: ['bank'], work: ['maps'] });
  expect(chosen(get())).toEqual([]);
});

test('an app that can never leave is protected from now on, and may be let go', async () => {
  service.answers.saveSettings = ({ settings }) => settings;
  await protect('com.example.chess', true);
  expect(get().settings.protections.bundleIds).toEqual(['com.example.chess']);
  await protect('com.example.chess', false);
  expect(get().settings.protections.bundleIds).toEqual([]);
  expect(service.requests('cleanup').length).toBeGreaterThan(2);
});

test('a question about another iPhone does not reach this one', async () => {
  patch('usage', { marks: { 'com.example.mail': 'yes' } });
  arrive(homeOf({ device: { id: 'B', connection: 'usb', name: 'iPhone B', productType: 'iPhone17,1', iosVersion: '27.3' } }));
  await settle();
  expect(get().usage).toMatchObject({ state: 'start', marks: {} });
});
