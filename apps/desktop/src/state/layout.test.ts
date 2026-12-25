import { describe, expect, test } from 'vitest';
import type { Edit } from '../service/types';
import { layoutOf } from '../test/fake';
import { find, foldersOf, inOrder, itemsOf, keyOf, movedAlong, picked } from './layout';

const layout = layoutOf(['phone'], ['mail', 'maps', ['Play', 'chess', 'cards']], ['bank']);

test('a key says what it is about', () => {
  expect(layout.pages[0]?.map(keyOf)).toEqual(['item:mail', 'item:maps', 'folder:Play#1']);
  expect(picked('item:app:com.example')).toEqual({ type: 'item', id: 'app:com.example' });
  expect(picked('folder:Play#1')).toEqual({ type: 'folder', id: 'Play#1' });
});

describe('finding something', () => {
  test('in the dock and on a screen', () => {
    expect(find(layout, 'item:phone')).toMatchObject({ place: 'dock', index: 0, folder: null });
    expect(find(layout, 'folder:Play#1')).toMatchObject({ place: 0, index: 2, folder: null });
  });

  test('inside a folder', () => {
    expect(find(layout, 'item:cards')).toMatchObject({ place: 0, index: 2, folder: 'Play#1' });
  });

  test('that is not there', () => {
    expect(find(layout, 'item:notes')).toBeNull();
    expect(find(layout, 'folder:Work#1')).toBeNull();
  });
});

test('the items of something are the ones inside it', () => {
  expect(itemsOf(layout, ['folder:Play#1', 'item:bank', 'item:gone'])).toEqual(['chess', 'cards', 'bank']);
  expect(foldersOf(layout).map(({ name }) => name)).toEqual(['Play']);
});

test('picked things follow the order of the screens, whatever the order of the clicks', () => {
  expect(inOrder(layout, ['item:bank', 'item:cards', 'item:phone', 'item:mail'])).toEqual(['item:phone', 'item:mail', 'item:cards', 'item:bank']);
});

describe('what had to go to another screen for a change to fit', () => {
  const move = (id: string, screen: number): Edit => ({ type: 'move', picked: [{ type: 'item', id }], to: { type: 'screen', screen, index: 0 } });

  test('is counted without what the person moved, also out of a folder', () => {
    expect(movedAlong(layout, layoutOf(['phone'], ['maps', ['Play', 'chess', 'cards']], ['mail', 'bank']), move('mail', 1))).toBe(0);
    expect(movedAlong(layout, layoutOf(['phone'], ['maps', ['Play', 'chess', 'cards']], ['mail'], ['bank']), move('mail', 1))).toBe(1);
    expect(movedAlong(layout, layoutOf(['phone'], ['mail', 'maps', ['Play', 'cards']], ['chess', 'bank']), move('chess', 1))).toBe(0);
  });

  test('does not count the screens that only changed their number', () => {
    const three = layoutOf([], ['mail'], ['maps'], ['bank', 'notes']);
    expect(movedAlong(three, layoutOf([], ['mail', 'maps'], ['bank', 'notes']), move('mail', 1))).toBe(0);
    expect(movedAlong(three, layoutOf([], ['mail'], ['bank', 'notes', 'maps']), move('mail', 1))).toBe(1);
  });

  test('counts what was inside a folder that was taken apart', () => {
    expect(movedAlong(layout, layoutOf(['phone'], ['mail', 'maps', 'chess'], ['bank', 'cards']), { type: 'dissolveFolder', folder: 'Play#1' })).toBe(1);
  });

  test('counts what a folder of the dock left on a screen, but not what stays in the dock', () => {
    const before = layoutOf(['phone', ['Play', 'chess', 'cards', 'dice']], ['mail']);
    expect(movedAlong(before, layoutOf(['phone', 'chess'], ['mail', 'cards', 'dice']), { type: 'dissolveFolder', folder: 'Play#1' })).toBe(2);
    expect(movedAlong(before, layoutOf([['Play', 'chess', 'cards', 'dice']], ['mail', 'phone']), move('phone', 0))).toBe(0);
  });

  test('leaves out what the keyboard took to the next screen', () => {
    const nudge = { type: 'nudge', picked: { type: 'item', id: 'maps' }, by: 1 } as const;
    expect(movedAlong(layout, layoutOf(['phone'], ['mail', ['Play', 'chess', 'cards']], ['maps'], ['bank']), nudge)).toBe(1);
  });
});
