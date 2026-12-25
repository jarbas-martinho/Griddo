import { afterEach, beforeEach, describe, expect, test, vi } from 'vitest';
import type { PhonePicture } from '../service/types';
import { fails, FakeService, homeOf, SETTINGS } from '../test/fake';
import { watchPictures } from './arriving';
import { arrive } from './phone';
import { redraw } from './redraw';
import { get, patch, set } from './store';
import { answerByHand, removePicture } from './usage';

vi.mock('./redraw');

const AT_HOME = homeOf().device;
/** The screenshots on the iPhone since the page started to look. */
let photos: string[];
let service: FakeService;
let stop: () => void = () => undefined;

const next = ({ have }: { have: string[] | null }): PhonePicture | null => {
  const name = have && photos.find((photo) => !have.includes(photo));
  return name ? { name, source: 'data:image/png;base64,CQkJ' } : null;
};
const names = () => get().usage.pictures.map(({ name }) => name);
/** Lets the usual wait go by. */
const wait = (times = 1) => vi.advanceTimersByTimeAsync(times * SETTINGS.pictures.lookSeconds * 1000);

beforeEach(async () => {
  vi.useFakeTimers();
  vi.mocked(redraw).mockReset().mockResolvedValue('data:image/png;base64,AQID');
  photos = [];
  service = new FakeService({ newPicture: next });
  arrive(homeOf());
  await wait();
});
afterEach(() => {
  stop();
  vi.useRealTimers();
});

const watch = async () => {
  stop = watchPictures();
  await wait(0);
};

test('what the person takes arrives by itself, and nothing goes to the AI', async () => {
  await watch();
  expect(service.requests('newPicture')).toEqual([{ type: 'newPicture', have: null }]);
  expect(get().usage).toMatchObject({ state: 'start', watching: true });

  photos = ['100APPLE/IMG_0001.PNG', '100APPLE/IMG_0002.PNG'];
  await wait(2);
  expect(names()).toEqual(['IMG_0001.PNG', 'IMG_0002.PNG']);
  expect(get()).toMatchObject({ usage: { state: 'pictures' }, spoken: '2 prints prontos' });
  const [file] = vi.mocked(redraw).mock.calls[0] ?? [];
  expect(file).toMatchObject({ type: 'image/png', size: 3 });
  expect(service.requests('aiReadUsage')).toEqual([]);
});

test('what the person took out does not come back', async () => {
  await watch();
  photos = ['100APPLE/IMG_0001.PNG'];
  await wait();
  removePicture(get().usage.pictures[0]?.id ?? '');
  await wait(3);
  expect(names()).toEqual([]);
});

test('one that cannot be drawn is told once', async () => {
  vi.mocked(redraw).mockRejectedValueOnce(new Error('not a picture'));
  await watch();
  photos = ['100APPLE/IMG_0001.PNG', '100APPLE/IMG_0002.PNG'];
  await wait(3);
  expect(redraw).toHaveBeenCalledTimes(2);
  expect(names()).toEqual(['IMG_0002.PNG']);
});

describe('it does not look', () => {
  const asked = () => service.requests('newPicture').length;

  test('when the person does not want it', async () => {
    set({ settings: { ...SETTINGS, pictures: { ...SETTINGS.pictures, fromIphone: false } } });
    await watch();
    expect(asked()).toBe(0);
    expect(get().usage.watching).toBe(false);
  });

  test('in the demonstration', async () => {
    arrive(homeOf({ device: { ...AT_HOME, connection: 'simulated' } }));
    await watch();
    expect(asked()).toBe(0);
  });

  test('without the iPhone, and goes on when it is back', async () => {
    await watch();
    set({ link: { type: 'searching', problem: null } });
    await wait(3);
    expect(asked()).toBe(1);
    photos = ['100APPLE/IMG_0001.PNG'];
    set({ link: { type: 'open' } });
    await wait();
    expect(names()).toEqual(['IMG_0001.PNG']);
  });

  test('while the AI reads, and what was taken then comes after it', async () => {
    await watch();
    patch('usage', { state: 'reading' });
    photos = ['100APPLE/IMG_0001.PNG'];
    await wait(3);
    expect(asked()).toBe(1);
    patch('usage', { state: 'pictures' });
    await wait();
    expect(names()).toEqual(['IMG_0001.PNG']);
  });

  test('when there is no more room', async () => {
    set({ settings: { ...SETTINGS, pictures: { ...SETTINGS.pictures, most: 1 } } });
    await watch();
    photos = ['100APPLE/IMG_0001.PNG', '100APPLE/IMG_0002.PNG'];
    await wait(3);
    expect(names()).toEqual(['IMG_0001.PNG']);
    expect(get().toast).toBeNull();
  });

  test('after the person left the page', async () => {
    await watch();
    stop();
    await wait(3);
    expect(asked()).toBe(1);
    expect(get().usage.watching).toBe(false);
  });
});

test('one that arrives after the person went on is left out', async () => {
  let answer: (picture: PhonePicture) => void = () => undefined;
  await watch();
  service.answers.newPicture = () => new Promise((resolve) => { answer = resolve; });
  await wait();
  answerByHand();
  answer({ name: '100APPLE/IMG_0001.PNG', source: 'data:image/png;base64,CQkJ' });
  await wait(0);
  expect(get().usage).toMatchObject({ state: 'answers', pictures: [], taken: [] });
});

test('a failure says nothing, waits longer, and does not lose where it started', async () => {
  service.answers.newPicture = fails('device.refused');
  await watch();
  expect(get()).toMatchObject({ usage: { watching: false }, toast: null });
  await wait(4);
  expect(service.requests('newPicture')).toHaveLength(1);
  service.answers.newPicture = next;
  await wait();
  expect(service.requests('newPicture').map(({ have }) => have)).toEqual([null, null]);
  expect(get().usage.watching).toBe(true);
});
