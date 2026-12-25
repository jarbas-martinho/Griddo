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

  test('that changes nothing has nothing to undo, or it would take back an earlier one', async () => {
    const { draft } = homeOf();
    service.answers.edit = draft;
    await edit({ type: 'moveScreen', from: 0, to: 1 }, 'Screen moved');
    expect(get().toast).toMatchObject({ text: 'Screen moved', action: null });
    // Where something went is only told when it went somewhere.
    await edit({ type: 'moveScreen', from: 0, to: 1 }, () => 'Mail went to screen 2');
    expect(get().toast).toBeNull();
    // The same order is a change when it closes an empty space of the iPhone.
    service.answers.edit = { ...draft, changed: true, canUndo: true };
    await edit({ type: 'moveScreen', from: 0, to: 1 }, () => 'Mail went to screen 2');
    expect(get().toast).toMatchObject({ text: 'Mail went to screen 2', action: { label: 'Desfazer' } });
  });

  test('that does not fit offers to make room', async () => {
    service.answers.edit = ({ makeRoom }) => (makeRoom ? draftOf(after) : fails('edit.screenTooFull')());
    await moveTo(['item:mail'], 1);
    expect(get().home?.draft.layout).not.toEqual(after);
    expect(get().toast).toMatchObject({ text: 'Não cabe nesta tela.', action: { label: 'Abrir espaço' } });
    expect(get().spoken).toBe('Não cabe nesta tela. Abrir espaço');

    get().toast?.action?.run();
    await settle();
    expect(get().home?.draft.layout).toEqual(after);
  });

  test('that makes room tells how many of the others had to leave the screen, also when it is asked for later', async () => {
    service.answers.edit = ({ makeRoom }) => (makeRoom ? draftOf(layoutOf(['phone'], ['maps', ['Play', 'chess', 'cards']], ['mail'], ['bank'])) : fails('edit.screenTooFull')());
    await moveTo(['item:mail'], 1);
    get().toast?.action?.run();
    await settle();
    expect(get().toast?.text).toBe('Mail foi para a tela 2. 1 item passou para outra tela.');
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
    service.answers.edit = draftOf(layoutOf(['phone'], ['maps', ['Play', 'chess', 'cards']], ['bank', 'mail']));
    await moveTo(['item:mail'], 1);
    expect(edits()).toEqual<Edit[]>([{ type: 'move', picked: [{ type: 'item', id: 'mail' }], to: { type: 'screen', screen: 1, index: 9999 } }]);
    expect(get().toast?.text).toBe('Mail foi para a tela 2');
  });

  test('says the number that the screen has now, when the one that was left empty is gone', async () => {
    arrive(homeOf({}, layoutOf(['phone'], ['mail'], ['bank'])));
    service.answers.edit = draftOf(layoutOf(['phone'], ['bank', 'mail']));
    await moveTo(['item:mail'], 1);
    expect(get().toast?.text).toBe('Mail foi para a tela 1');
  });

  test('to a new screen puts it after the others', async () => {
    service.answers.edit = draftOf(layoutOf(['phone'], ['maps'], ['bank'], ['mail', ['Play', 'chess', 'cards']]));
    await moveTo(['item:mail', 'folder:Play#1'], 'new');
    expect(edits()).toEqual<Edit[]>([
      { type: 'move', picked: [{ type: 'item', id: 'mail' }, { type: 'folder', id: 'Play#1' }], to: { type: 'newScreen', before: 2 } },
    ]);
    expect(get().toast?.text).toBe('2 itens foram para a tela 3');
  });

  describe('of a few places, with the keyboard', () => {
    test('asks the Rust side where it goes, says where it went and keeps the focus on it', async () => {
      await nudge('item:mail', 1);
      expect(edits()).toEqual<Edit[]>([{ type: 'nudge', picked: { type: 'item', id: 'mail' }, by: 1 }]);
      expect(get()).toMatchObject({ spoken: 'Mail: posição 2 de 3, Tela 1', toast: null, board: { focus: 'item:mail' } });
    });

    test('tells of another screen, with a way back', async () => {
      service.answers.edit = draftOf(layoutOf(['phone'], ['mail', 'maps'], [['Play', 'chess', 'cards'], 'bank']), { canUndo: true });
      await nudge('folder:Play#1', 4);
      expect(get().toast).toMatchObject({ text: 'Play foi para a tela 2', action: { label: 'Desfazer' } });
      expect(get().spoken).toBe('Play: posição 1 de 2, Tela 2');
    });

    test('says the place in the dock too', async () => {
      service.answers.edit = draftOf(layoutOf(['camera', 'phone'], ['mail']));
      arrive(homeOf({}, layoutOf(['phone', 'camera'], ['mail'])));
      await nudge('item:phone', 1);
      expect(get().spoken).toBe('Phone: posição 2 de 2, Barra de baixo');
    });

    test('counts over all the pages of a folder, which stays open', async () => {
      const inside = (...pages: string[][]) => {
        const layout = layoutOf(['phone'], ['mail'], ['bank']);
        layout.pages[0]?.push({ type: 'folder', id: 'Play#1', name: 'Play', pages });
        return layout;
      };
      arrive(homeOf({}, inside(['chess', 'cards'], ['maps', 'notes'])));
      patch('board', { folder: 'Play#1' });
      service.answers.edit = draftOf(inside(['chess'], ['cards', 'maps', 'notes']));
      await nudge('item:cards', 1);
      // The order is the same, but it is on the other page now.
      expect(get()).toMatchObject({ spoken: 'Cards: posição 2 de 4, Play', toast: null, board: { folder: 'Play#1' } });
    });

    test('says the same place when there is nowhere to go', async () => {
      service.answers.edit = draftOf(homeOf().draft.layout);
      await nudge('item:bank', 1);
      expect(get()).toMatchObject({ spoken: 'Bank: posição 1 de 1, Tela 2', toast: null });
    });

    test('offers room on a full screen, and then tells the same', async () => {
      service.answers.edit = ({ makeRoom }) => (makeRoom ? draftOf(layoutOf(['phone'], ['maps'], ['mail', 'bank'])) : fails('edit.screenTooFull')());
      await nudge('item:mail', 4);
      expect(get().toast?.action?.label).toBe('Abrir espaço');
      get().toast?.action?.run();
      await settle();
      expect(get()).toMatchObject({ spoken: 'Mail foi para a tela 2', toast: { text: 'Mail foi para a tela 2' } });
    });
  });

  test('a screen changes its place', async () => {
    await moveScreen(1, 0);
    expect(edits()).toEqual<Edit[]>([{ type: 'moveScreen', from: 1, to: 0 }]);
  });
});

describe('folders', () => {
  test('that are gone close, and the ones that stay do not', async () => {
    patch('board', { folder: 'Play#1' });
    await edit({ type: 'moveScreen', from: 0, to: 1 });
    expect(get().board.folder).toBe('Play#1');

    service.answers.edit = draftOf(layoutOf(['phone'], ['maps', 'mail', 'chess', 'cards'], ['bank']));
    patch('board', { renaming: true });
    await edit({ type: 'moveScreen', from: 0, to: 1 });
    expect(get().board).toMatchObject({ folder: null, renaming: false });
  });

  test('are made of what was picked, and open for their name to be written', async () => {
    const made = layoutOf(['phone'], [['Pasta nova', 'mail', 'maps'], ['Play', 'chess', 'cards']], ['bank']);
    service.answers.edit = draftOf(made);
    await makeFolder(['item:maps', 'item:mail']);
    expect(edits()).toEqual<Edit[]>([{ type: 'createFolder', name: 'Pasta nova', items: ['mail', 'maps'] }]);
    expect(get().board).toMatchObject({ folder: 'Pasta nova#1', renaming: true, picked: [] });
  });

  test('that are among what was picked keep their name and take the rest in', async () => {
    await makeFolder(['item:bank', 'folder:Play#1', 'item:mail']);
    expect(edits()).toEqual<Edit[]>([
      { type: 'move', picked: [{ type: 'item', id: 'mail' }, { type: 'item', id: 'bank' }], to: { type: 'folder', folder: 'Play#1', page: 0, index: 9999 } },
    ]);
    expect(get().toast?.text).toBe('2 itens foram para Play');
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
