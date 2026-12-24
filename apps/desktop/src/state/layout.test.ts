import { describe, expect, test } from 'vitest';
import { layoutOf } from '../test/fake';
import { find, foldersOf, inOrder, itemsOf, keyOf, picked } from './layout';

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
