import { describe, expect, it } from 'vitest';
import { boardUnit, rowUnit } from './fit';

const GRID = { columns: 4, rows: 6 };

describe('the size of the icons on the board', () => {
  it('shows one, two or three whole screens, by the width of the window', () => {
    const wide = boardUnit({ width: 1000, height: 5000 }, GRID, 1);
    expect(3 * (wide * 6.16 + 22)).toBeLessThanOrEqual(1000 - 24);
    const narrow = boardUnit({ width: 500, height: 5000 }, GRID, 1);
    expect(narrow * 6.16 + 22).toBeLessThanOrEqual(500 - 24);
    expect(2 * narrow * 6.16).toBeGreaterThan(500);
  });

  it('leaves room for the tools and for the dock', () => {
    const unit = boardUnit({ width: 5000, height: 700 }, GRID, 1);
    expect(unit * 10.54).toBeLessThanOrEqual(700 - 74 - 128);
  });

  it('follows the zoom and stays readable', () => {
    const box = { width: 1000, height: 5000 };
    expect(boardUnit(box, GRID, 1.15)).toBeGreaterThan(boardUnit(box, GRID, 1));
    expect(boardUnit({ width: 100, height: 100 }, GRID, 0.6)).toBe(24);
    expect(boardUnit({ width: 9000, height: 9000 }, GRID, 1.6)).toBe(78);
  });

  it('counts the columns and the rows of this iPhone', () => {
    expect(boardUnit({ width: 400, height: 5000 }, { columns: 6, rows: 6 }, 1)).toBeLessThan(boardUnit({ width: 400, height: 5000 }, GRID, 1));
  });
});

describe('the size of the icons on a row of small screens', () => {
  it('fits every screen in the width, and one screen with the dock in the height', () => {
    const unit = rowUnit({ width: 600, height: 5000 }, 5, GRID, 40);
    expect(5 * unit * 6.16 + 4 * 14).toBeLessThanOrEqual(601);
    expect(rowUnit({ width: 9000, height: 132 }, 1, GRID, 40)).toBeCloseTo(10, 1);
  });

  it('has a largest and a smallest size', () => {
    expect(rowUnit({ width: 9000, height: 9000 }, 1, GRID, 34)).toBe(34);
    expect(rowUnit({ width: 50, height: 50 }, 9, GRID, 34)).toBe(8);
  });
});
