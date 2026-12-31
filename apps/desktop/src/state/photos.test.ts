import { beforeEach, describe, expect, test } from 'vitest';
import type { PhotosExported, PhotosView, PhotoView } from '../service/types';
import { fails, FakeService, homeOf, settle } from '../test/fake';
import { arrive } from './phone';
import { analyze, exportPicked, filterBy, findRepeated, pick, pickedFiles, repeatedBytes, showPreview, shownPhotos, shownRepeated, stopPhotos } from './photos';
import { get, patch } from './store';
import { listenToWork } from './work';

const file = (id: string, change: Partial<PhotoView> = {}): PhotoView =>
  ({ id, name: `${id}.JPG`, folder: '100APPLE', format: 'jpeg', kind: 'photo', bytes: 2e6, taken: '2026-03-14T10:00:00', seconds: null, screenshot: false, whole: true, preview: true, ...change });
const VIEW: PhotosView = {
  files: [
    file('a'), file('b', { taken: '2026-05-01T08:00:00' }), file('live', { kind: 'video', format: 'mov', bytes: 3e6 }),
    file('film', { kind: 'video', format: 'mp4', bytes: 200e6, taken: null }), file('shot', { format: 'png', screenshot: true, bytes: 5e5 }),
  ],
  groups: [{ kind: 'livePhoto', members: ['a', 'live'], incomplete: false }], repeated: null, unreadable: 0, stoppedBy: null,
};
const RESULT: PhotosExported = { folder: '/photos', exported: [], bytes: 0, there: [], failed: [], left: [], stoppedBy: null, listFailed: false };
const names = () => shownPhotos(get()).map(({ id }) => id);
let service: FakeService;

beforeEach(async () => {
  service = new FakeService({ analyzePhotos: VIEW, findRepeated: { ...VIEW, repeated: [{ members: ['a', 'b'], bytes: 2e6 }] }, exportPhotos: RESULT, stopPhotos: null });
  arrive(homeOf());
  await settle();
});

test('nothing is read when an iPhone comes, only when the person asks', async () => {
  expect(service.requests('analyzePhotos')).toHaveLength(0);
  await analyze();
  expect(names()).toEqual(['b', 'a', 'live', 'shot', 'film']);
});

test('the views and the filters show only what fits', async () => {
  await analyze();
  patch('photos', { tab: 'videos' });
  expect(names()).toEqual(['film']);
  patch('photos', { tab: 'screenshots' });
  expect(names()).toEqual(['shot']);
  patch('photos', { tab: 'all' });
  filterBy({ from: '2026-04-01' });
  expect(names()).toEqual(['b']);
  filterBy({ from: '', to: '2026-03-14', kind: 'video' });
  expect(names()).toEqual(['live']);
  filterBy({ to: '', kind: 'all', format: 'all', least: 100 });
  expect(names()).toEqual(['film']);
});

test('the same content is told from what only the export takes', async () => {
  await analyze();
  await findRepeated();
  expect(get().photos.tab).toBe('repeated');
  expect(repeatedBytes(shownRepeated(get()))).toBe(2e6);
  pick(['a'], true);
  expect(pickedFiles(get()).map(({ id }) => id)).toEqual(['a', 'live']);
  patch('photos', { withTheRest: false });
  expect(pickedFiles(get()).map(({ id }) => id)).toEqual(['a']);
});

describe('exporting', () => {
  test('goes to the folder of the person, without a list unless they want one', async () => {
    await analyze();
    pick(['a'], true);
    await exportPicked();
    expect(service.requests('exportPhotos')).toEqual([{ type: 'exportPhotos', ids: ['a'], withTheRest: true, keepList: false }]);
    expect(get().photos).toMatchObject({ result: RESULT, doing: null });
  });

  test('does nothing for who gives up on the folder', async () => {
    service.folder = null;
    await analyze();
    pick(['a'], true);
    await exportPicked();
    expect(service.requests('exportPhotos')).toHaveLength(0);
  });

  test('says what went wrong and keeps the list and the choice', async () => {
    service.answers.exportPhotos = fails('device.disconnected');
    await analyze();
    pick(['a'], true);
    await exportPicked();
    expect(get().photos).toMatchObject({ problem: { code: 'device.disconnected' }, view: VIEW, doing: null });
    expect(get().photos.picked.has('a')).toBe(true);
  });
});

test('how far it is shows while it works, and it can be stopped', async () => {
  const stop = listenToWork();
  let end: (view: PhotosView) => void = () => undefined;
  service.answers.analyzePhotos = () => new Promise<PhotosView>((resolve) => { end = resolve; });
  const work = analyze();
  service.tell({ type: 'photos', step: { type: 'analyzing', step: { type: 'looking', number: 1, total: 5, bytes: 10 } } });
  expect(get().photos.step).toMatchObject({ step: { number: 1 } });
  stopPhotos();
  expect(get().photos.stopping).toBe(true);
  expect(service.requests('stopPhotos')).toHaveLength(1);
  // It goes on, so the first one was not heard.
  service.tell({ type: 'photos', step: { type: 'analyzing', step: { type: 'looking', number: 2, total: 5, bytes: 20 } } });
  expect(service.requests('stopPhotos')).toHaveLength(2);
  end({ ...VIEW, stoppedBy: 'photos.stopped' });
  await work;
  expect(get().photos).toMatchObject({ doing: null, step: null, view: { stoppedBy: 'photos.stopped' } });
  stop();
});

test('what comes from the iPhone from before is left out', async () => {
  let end: (view: PhotosView) => void = () => undefined;
  service.answers.analyzePhotos = () => new Promise<PhotosView>((resolve) => { end = resolve; });
  const work = analyze();
  arrive(homeOf({ device: { ...homeOf().device, id: 'B' } }));
  end(VIEW);
  await work;
  expect(get().photos.view).toBeNull();
});

test('a photo that cannot be shown stays without its picture and is not asked for again', async () => {
  service.answers.photoPreview = null;
  await analyze();
  await Promise.all([showPreview('a'), showPreview('a')]);
  expect(get().photos.previews).toEqual({ a: null });
  expect(service.requests('photoPreview')).toHaveLength(1);
});
