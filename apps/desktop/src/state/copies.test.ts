import { beforeEach, describe, expect, test } from 'vitest';
import type { Backup, BackupsView, Restored } from '../service/types';
import { COPY, draftOf, fails, FakeService, homeOf, layoutOf, settle, viewOf } from '../test/fake';
import { importCopy, lookAt, openInDraft, openCopies, pickCopy, restoreCopy, saveCopy } from './copies';
import { go } from './navigation';
import { arrive, see } from './phone';
import { get, set } from './store';

const later: Backup = { ...COPY, id: 'copy-2', createdAt: '2026-12-24T13:00:00Z', reason: 'beforeWrite' };
const view: BackupsView = { folder: '/copies', backups: [later, COPY], unreadable: [] };
const past = layoutOf(['phone'], ['maps', 'mail'], ['bank']);
const restored: Restored = { draft: draftOf(past, { changed: true, canUndo: true }), gone: ['Old'], away: [], added: [] };
let service: FakeService;

beforeEach(async () => {
  service = new FakeService({
    backups: view, lookAtBackup: { screens: viewOf(past), same: false, gone: ['Old'], away: [], added: [] }, restore: restored, undo: draftOf(homeOf().draft.layout),
    propose: { fingerprint: 'yes-1', changes: [], widgets: [], comingBack: [], after: viewOf(layoutOf([])) }, aiCancel: null,
  });
  arrive(homeOf());
  await settle();
});

describe('the list', () => {
  test('opens with the newest copy, and only looks into the one that is picked', async () => {
    await openCopies();
    expect(get().copies).toMatchObject({ view, picked: 'copy-2', problem: null });
    expect(get().copies.looks['copy-2']).toMatchObject({ gone: ['Old'] });
    await pickCopy('copy-1');
    await pickCopy('copy-2');
    expect(service.requests('lookAtBackup').map(({ id }) => id)).toEqual(['copy-2', 'copy-1']);
  });

  test('looks again after the iPhone changed', async () => {
    await openCopies();
    see(homeOf());
    await openCopies();
    expect(service.requests('lookAtBackup').map(({ id }) => id)).toEqual(['copy-2', 'copy-2']);
  });

  test('says why a copy cannot be looked at, and the others still can', async () => {
    service.answers.lookAtBackup = fails('backup.damaged');
    await openCopies();
    expect(get().copies.looks['copy-2']).toMatchObject({ code: 'backup.damaged' });
    service.answers.lookAtBackup = { screens: viewOf(past), same: false, gone: [], away: [], added: [] };
    await pickCopy('copy-1');
    expect(get().copies.looks['copy-1']).toMatchObject({ gone: [] });
  });

  test('asks once about a copy that is in sight and picked at the same time', async () => {
    await Promise.all([lookAt('copy-1'), pickCopy('copy-1')]);
    expect(service.requests('lookAtBackup')).toHaveLength(1);
  });

  test('drops what it finds out about the iPhone from before', async () => {
    const asked = lookAt('copy-1');
    see(homeOf());
    await asked;
    expect(get().copies.looks).toEqual({});
  });

  test('says why it could not be read', async () => {
    service.answers.backups = fails('backup.file');
    await openCopies();
    expect(get().copies).toMatchObject({ view: null, problem: { code: 'backup.file' } });
  });
});

describe('a new copy', () => {
  test('is made when the person asks, and becomes the first one of an iPhone without any', async () => {
    set((state) => ({ home: state.home && { ...state.home, copy: null } }));
    service.answers.saveBackup = COPY;
    await saveCopy();
    expect(get().home?.copy).toEqual(COPY);
    expect(get().toast?.text).toBe('Cópia guardada');
  });

  test('is not made twice at the same time, and can be made again after a failure', async () => {
    service.answers.saveBackup = fails('backup.file');
    await Promise.all([saveCopy(), saveCopy()]);
    expect(service.requests('saveBackup')).toHaveLength(1);
    service.answers.saveBackup = COPY;
    await saveCopy();
    expect(service.requests('saveBackup')).toHaveLength(2);
  });

  test('may come from a file', async () => {
    const brought: Backup = { ...COPY, id: 'copy-3', reason: 'imported' };
    service.answers = { ...service.answers, importBackup: brought, backups: { ...view, backups: [...view.backups, brought] } };
    await importCopy(new File([new Uint8Array([1, 2, 3])], 'screens.plist'));
    expect(service.requests('importBackup')).toEqual([{ type: 'importBackup', file: 'AQID' }]);
    expect(get().copies.picked).toBe('copy-3');
  });

  test.each(['core.invalidPlist', 'core.unexpectedFormat'])('from a file that is not one blames the file, and not the iPhone (%s)', async (code) => {
    service.answers.importBackup = fails(code);
    await importCopy(new File(['x'], 'photo.png'));
    expect(get().toast?.text).toBe('Este arquivo não é uma cópia de telas. Escolha um arquivo .plist guardado pelo Griddo.');
  });

  test('that cannot be kept says why', async () => {
    service.answers.importBackup = fails('backup.file');
    await importCopy(new File(['x'], 'screens.plist'));
    expect(get().toast?.text).toContain('pasta das cópias');
  });
});

describe('restoring', () => {
  test('goes through the same review as any other change, and writes nothing by itself', async () => {
    go('copies');
    await settle();
    await restoreCopy('copy-1');
    await settle();
    expect(service.requests('restore')).toEqual([{ type: 'restore', id: 'copy-1' }]);
    expect(get()).toMatchObject({ step: 'write', writing: { job: 'restore', state: 'review', proposal: { fingerprint: 'yes-1' } }, home: { draft: { layout: past } } });
    expect(service.requests('write')).toEqual([]);
  });

  test('that is given up puts the draft back as it was', async () => {
    await restoreCopy('copy-1');
    await settle();
    go('screens');
    await settle();
    expect(service.requests('undo')).toHaveLength(1);
    expect(get()).toMatchObject({ step: 'screens', writing: { job: 'apply' } });
  });

  test('of a copy like the draft leaves nothing to put back', async () => {
    service.answers.restore = { ...restored, draft: get().home?.draft ?? restored.draft };
    await restoreCopy('copy-1');
    go('screens');
    await settle();
    expect(service.requests('undo')).toEqual([]);
  });

  test('may only open the copy in the draft, which stays there', async () => {
    await openInDraft('copy-1');
    expect(get()).toMatchObject({ step: 'screens', writing: { job: 'apply' }, home: { draft: { layout: past } } });
    go('copies');
    await settle();
    expect(service.requests('undo')).toEqual([]);
  });

  test('that failed stays on the list and says why', async () => {
    go('copies');
    service.answers.restore = fails('backup.damaged');
    await restoreCopy('copy-1');
    expect(get().step).toBe('copies');
    expect(get().toast?.text).toContain('danificada');
  });
});
