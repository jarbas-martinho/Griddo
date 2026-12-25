import { describe, expect, it } from 'vitest';
import { layoutOf, viewOf } from '../test/fake';
import { aimAtDock, aimAtFolder, aimAtScreen } from './aim';

const GRID = { folderColumns: 3, folderRows: 3 };
const view = viewOf(layoutOf(['phone', 'mail', 'music'], ['maps', 'notes', ['Play', 'chess'], 'bank', 'photos']));
const anything = () => true;
const nothing = () => false;
/** The middle of an icon, counted in cells from the corner of the screen. */
const over = (column: number, row = 0) => ({ x: column + 0.5, y: row + 0.4 });

describe('aiming at a screen', () => {
  it('puts the carried thing before or after the one under the pointer, by the half that is under it', () => {
    expect(aimAtScreen(view, 0, { x: 1.1, y: 0.4 }, ['item:other'], nothing)).toEqual({ type: 'insert', place: 0, index: 1 });
    expect(aimAtScreen(view, 0, { x: 1.9, y: 0.4 }, ['item:other'], nothing)).toEqual({ type: 'insert', place: 0, index: 2 });
  });

  it('counts the place without the carried things', () => {
    expect(aimAtScreen(view, 0, { x: 3.9, y: 0.4 }, ['item:maps', 'item:notes'], nothing)).toEqual({ type: 'insert', place: 0, index: 2 });
  });

  it('keeps the gap that the carried thing opened', () => {
    expect(aimAtScreen(view, 0, over(1), ['item:notes'], anything)).toEqual({ type: 'insert', place: 0, index: 1 });
  });

  it('goes to the end when there is nothing under the pointer', () => {
    expect(aimAtScreen(view, 0, over(3, 4), ['item:maps'], anything)).toEqual({ type: 'insert', place: 0, index: 4 });
    expect(aimAtScreen(view, 7, over(0), ['item:maps'], anything)).toEqual({ type: 'insert', place: 7, index: 0 });
  });

  it('makes a folder with an app, or goes into a folder, at the middle of the icon', () => {
    expect(aimAtScreen(view, 0, over(3), ['item:maps'], anything)).toEqual({ type: 'folder', key: 'item:bank' });
    expect(aimAtScreen(view, 0, over(2), ['item:maps'], anything)).toEqual({ type: 'folder', key: 'folder:Play#1' });
    expect(aimAtScreen(view, 0, { x: 3.9, y: 0.4 }, ['item:maps'], anything)).toEqual({ type: 'insert', place: 0, index: 3 });
  });

  it('makes no folder on a place that was free, when the gap pushed an icon to it', () => {
    const pushed = viewOf(layoutOf([], ['maps', 'mail', 'photos'])).cells[0];
    const before = viewOf(layoutOf([], ['maps', 'photos'])).cells[0];
    const gap = { layout: layoutOf([], ['maps', 'mail', 'photos']), cells: [pushed ?? []] };
    expect(aimAtScreen(gap, 0, over(2), ['item:mail'], anything, before)).toEqual({ type: 'insert', place: 0, index: 2 });
    expect(aimAtScreen(gap, 0, over(1), ['item:mail'], anything, before)).toEqual({ type: 'insert', place: 0, index: 1 });
    expect(aimAtScreen(gap, 0, over(0), ['item:mail'], anything, before)).toEqual({ type: 'folder', key: 'item:maps' });
  });

  it('never makes a folder with what cannot be in one', () => {
    expect(aimAtScreen(view, 0, over(3), ['item:maps'], ({ id }) => id !== 'bank')).toMatchObject({ type: 'insert' });
  });

  it('takes the whole widget as one thing', () => {
    const wide = { layout: layoutOf([], ['clock', 'maps']), cells: [[{ column: 0, row: 0, span: { columns: 4, rows: 2 } }, { column: 0, row: 2, span: { columns: 1, rows: 1 } }]] };
    expect(aimAtScreen(wide, 0, { x: 1.4, y: 1.5 }, ['item:other'], nothing)).toEqual({ type: 'insert', place: 0, index: 0 });
    expect(aimAtScreen(wide, 0, { x: 2.6, y: 1.5 }, ['item:other'], nothing)).toEqual({ type: 'insert', place: 0, index: 1 });
  });
});

describe('aiming at the dock', () => {
  it('counts the apps that stay', () => {
    expect(aimAtDock(view.layout, 1.2, ['item:other'])).toEqual({ type: 'insert', place: 'dock', index: 1 });
    expect(aimAtDock(view.layout, 3.7, ['item:other'])).toEqual({ type: 'insert', place: 'dock', index: 3 });
    expect(aimAtDock(view.layout, 2.5, ['item:phone', 'item:mail'])).toEqual({ type: 'insert', place: 'dock', index: 1 });
    expect(aimAtDock(view.layout, -0.3, ['item:other'])).toEqual({ type: 'insert', place: 'dock', index: 0 });
  });
});

describe('aiming at an open folder', () => {
  it('reads the page in lines', () => {
    expect(aimAtFolder('Play#1', 1, { x: 1.4, y: 2.2 }, GRID)).toEqual({ type: 'inside', folder: 'Play#1', page: 1, index: 7 });
  });

  it('stays inside of the page', () => {
    expect(aimAtFolder('Play#1', 0, { x: 3.4, y: -0.2 }, GRID)).toEqual({ type: 'inside', folder: 'Play#1', page: 0, index: 2 });
  });
});
