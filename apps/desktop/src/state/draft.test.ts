import { beforeEach, describe, expect, test } from 'vitest';
import type { Edit } from '../service/types';
import { draftOf, fails, FakeService, homeOf, installed, layoutOf, settle, viewOf } from '../test/fake';
import { canEdit, dropOnto, edit, makeFolder, moveScreen, moveTo, nudge, redo, renameFolder, sortScreen, takeOut, undo, ungroup } from './draft';
import { arrive } from './phone';
import { get, patch, set } from './store';

const after = layoutOf(['phone'], ['maps', 'mail', ['Play', 'chess', 'cards']], ['bank']);
let service: FakeService;
const edits = () => service.requests('edit').map((request) => request.edit);

beforeEach(async () => {
  service = new FakeService({ edit: draftOf(after, { changed: true, canUndo: true }), undo: draftOf(after), redo: draftOf(after) });
  arrive(homeOf());
  set({ step: 'screens' });
  await settle();
});

describe('a change', () => {
  test('goes to the service and shows what came back', async () => {
    await edit({ type: 'moveScreen', from: 0, to: 1 }, 'Screen moved');
    expect(get().home?.draft).toMatchObject({ layout: after, canUndo: true });
    expect(get().toast).toMatchObject({ text: 'Screen moved', action: { label: 'Desfazer' } });
  });

  test('waits for the one before it', async () => {
    const order: string[] = [];
    service.answers.edit = async ({ edit: { type } }) => {
      order.push(`starts ${type}`);
      await settle();
      order.push(`ends ${type}`);
      return draftOf(after);
    };
    await Promise.all([edit({ type: 'moveScreen', from: 0, to: 1 }), edit({ type: 'dissolveFolder', folder: 'Play#1' })]);
    expect(order).toEqual(['starts moveScreen', 'ends moveScreen', 'starts dissolveFolder', 'ends dissolveFolder']);
  });

  test('without words of its own takes away the message of the one before, which would undo something else', async () => {
    await edit({ type: 'moveScreen', from: 0, to: 1 }, 'Screen moved');
    await edit({ type: 'renameFolder', folder: 'Play#1', name: 'Games' });
    expect(get().toast).toBeNull();
  });

  test('that does not fit offers to make room', async () => {
    service.answers.edit = ({ makeRoom }) => (makeRoom ? draftOf(after) : fails('edit.screenTooFull')());
    await moveTo(['item:mail'], 1);
    expect(get().home?.draft.layout).not.toEqual(after);
    expect(get().toast).toMatchObject({ text: 'Esta tela está cheia.', action: { label: 'Abrir espaço' } });

    get().toast?.action?.run();
    await settle();
    expect(get().home?.draft.layout).toEqual(after);
  });

  test('that is not possible says why, and there is nothing to do about it', async () => {
    service.answers.edit = fails('edit.dockTooFull');
    await moveTo(['item:mail'], 'dock');
    expect(get().toast).toMatchObject({ text: 'A barra de baixo está cheia.', action: null });
  });

  test('is not made while the iPhone of now is on the board, nor while a suggestion waits', async () => {
    patch('board', { view: 'now' });
    expect(canEdit(get())).toBe(false);
    await moveTo(['item:mail'], 1);
    patch('board', { view: 'draft' });
    patch('suggestion', { state: 'ready' });
    await moveTo(['item:mail'], 1);
    expect(edits()).toEqual([]);
  });
});

describe('moving', () => {
  test('to the end of another screen says what went where', async () => {
    await moveTo(['item:mail'], 1);
    expect(edits()).toEqual<Edit[]>([{ type: 'move', picked: [{ type: 'item', id: 'mail' }], to: { type: 'screen', screen: 1, index: 9999 } }]);
    expect(get().toast?.text).toBe('Mail foi para a tela 2');
  });

  test('to a new screen puts it after the others', async () => {
    await moveTo(['item:mail', 'folder:Play#1'], 'new');
    expect(edits()).toEqual<Edit[]>([
      { type: 'move', picked: [{ type: 'item', id: 'mail' }, { type: 'folder', id: 'Play#1' }], to: { type: 'newScreen', before: 2 } },
    ]);
    expect(get().toast?.text).toBe('2 itens foram para a tela 3');
  });

  test('one place at a time stays on the screen while there is where to go', async () => {
    await nudge('item:mail', 1);
    await nudge('item:mail', -1);
    expect(edits()).toEqual<Edit[]>([
      { type: 'move', picked: [{ type: 'item', id: 'mail' }], to: { type: 'screen', screen: 0, index: 1 } },
      { type: 'move', picked: [{ type: 'item', id: 'mail' }], to: { type: 'screen', screen: 0, index: 0 } },
    ]);
  });

  test('one place at a time goes on to the next screen, and stops at the last one', async () => {
    await nudge('folder:Play#1', 1);
    await nudge('item:bank', -1);
    await nudge('item:bank', 4);
    await nudge('item:phone', -1);
    expect(edits()).toEqual<Edit[]>([
      { type: 'move', picked: [{ type: 'folder', id: 'Play#1' }], to: { type: 'screen', screen: 1, index: 0 } },
      { type: 'move', picked: [{ type: 'item', id: 'bank' }], to: { type: 'screen', screen: 0, index: 9999 } },
    ]);
  });

  test('one place at a time also works inside a folder, and goes on to its next page', async () => {
    const layout = layoutOf(['phone'], ['mail'], ['bank']);
    layout.pages[0]?.push({ type: 'folder', id: 'Play#1', name: 'Play', pages: [['chess', 'cards'], ['maps', 'notes']] });
    service.answers.edit = draftOf(layout);
    arrive(homeOf({}, layout));
    set({ step: 'screens' });
    await settle();
    await nudge('item:chess', 1);
    await nudge('item:cards', 1);
    await nudge('item:maps', -1);
    await nudge('item:chess', -1);
    await nudge('item:notes', 3);
    const inside = (id: string, page: number, index: number): Edit => ({ type: 'move', picked: [{ type: 'item', id }], to: { type: 'folder', folder: 'Play#1', page, index } });
    expect(edits()).toEqual<Edit[]>([inside('chess', 0, 1), inside('cards', 1, 0), inside('maps', 0, 1)]);
  });

  test('a screen changes its place', async () => {
    await moveScreen(1, 0);
    expect(edits()).toEqual<Edit[]>([{ type: 'moveScreen', from: 1, to: 0 }]);
  });
});

describe('folders', () => {
  test('are made of what was picked, and open for their name to be written', async () => {
    const made = layoutOf(['phone'], [['Pasta nova', 'mail', 'maps'], ['Play', 'chess', 'cards']], ['bank']);
    service.answers.edit = draftOf(made);
    await makeFolder(['item:maps', 'item:mail']);
    expect(edits()).toEqual<Edit[]>([{ type: 'createFolder', name: 'Pasta nova', items: ['mail', 'maps'] }]);
    expect(get().board).toMatchObject({ folder: 'Pasta nova#1', renaming: true, picked: [] });
  });

  test('are made when an app is dropped on another one, in the place of the one below', async () => {
    await dropOnto(['item:bank'], 'item:maps');
    expect(edits()).toEqual<Edit[]>([{ type: 'createFolder', name: 'Pasta nova', items: ['maps', 'bank'] }]);
  });

  test('take what is dropped on them at the end', async () => {
    await dropOnto(['item:bank'], 'folder:Play#1');
    expect(edits()).toEqual<Edit[]>([
      { type: 'move', picked: [{ type: 'item', id: 'bank' }], to: { type: 'folder', folder: 'Play#1', page: 0, index: 9999 } },
    ]);
    expect(get().toast?.text).toBe('Bank entrou em Play');
  });

  test('let go of an app, which stays beside them', async () => {
    await takeOut('item:chess');
    expect(edits()).toEqual<Edit[]>([{ type: 'move', picked: [{ type: 'item', id: 'chess' }], to: { type: 'screen', screen: 0, index: 3 } }]);
  });

  test('that are undone make room for what was inside', async () => {
    patch('board', { folder: 'Play#1' });
    await ungroup('Play#1');
    expect(service.requests('edit')).toEqual([{ type: 'edit', edit: { type: 'dissolveFolder', folder: 'Play#1' }, makeRoom: true }]);
    expect(get().board.folder).toBeNull();
  });

  test('keep the name when the new one is empty or the same', async () => {
    await renameFolder('Play#1', '  ');
    await renameFolder('Play#1', ' Play ');
    await renameFolder('Play#1', ' Games ');
    expect(edits()).toEqual<Edit[]>([{ type: 'renameFolder', folder: 'Play#1', name: 'Games' }]);
  });
});

test('a screen in the order of use has the most recent first and leaves folders at the end', async () => {
  set({ apps: [installed('mail', { lastUse: { type: 'on', date: '2026-12-01' } }), installed('maps', { lastUse: { type: 'on', date: '2026-12-20' } })] });
  await sortScreen(0);
  expect(edits()).toEqual<Edit[]>([
    { type: 'move', picked: [{ type: 'item', id: 'maps' }, { type: 'item', id: 'mail' }, { type: 'folder', id: 'Play#1' }], to: { type: 'screen', screen: 0, index: 0 } },
  ]);
});

test('undo and redo only ask when there is something to go back to', async () => {
  await undo();
  await redo();
  expect(service.requests('undo')).toEqual([]);
  await edit({ type: 'moveScreen', from: 0, to: 1 });
  await undo();
  expect(service.requests('undo')).toHaveLength(1);
});

test('a change takes back what was about to be written', async () => {
  patch('writing', { proposal: { fingerprint: 'x', changes: [], widgets: [], comingBack: [], after: viewOf(layoutOf([])) } });
  await edit({ type: 'moveScreen', from: 0, to: 1 });
  expect(get().writing.proposal).toBeNull();
});
