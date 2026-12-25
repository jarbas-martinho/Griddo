import { describe, expect, it } from 'vitest';
import { boardUnit, smallFit } from './fit';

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

  it('has the usual size where the buttons that change it do not fit', () => {
    const [wide, narrow] = [{ width: 721, height: 5000 }, { width: 720, height: 5000 }];
    expect(boardUnit(wide, GRID, 0.7)).toBeLessThan(boardUnit(wide, GRID, 1));
    expect(boardUnit(narrow, GRID, 0.7)).toBe(boardUnit(narrow, GRID, 1));
  });

  it('counts the columns and the rows of this iPhone', () => {
    expect(boardUnit({ width: 400, height: 5000 }, { columns: 6, rows: 6 }, 1)).toBeLessThan(boardUnit({ width: 400, height: 5000 }, GRID, 1));
  });
});

describe('the size of the icons on small screens', () => {
  const taken = ({ unit, inRow }: { unit: number; inRow: number }) => inRow * unit * 6.16 + (inRow - 1) * 14;

  it('fits every screen in one row, and one screen with the dock in the height', () => {
    const fit = smallFit({ width: 600, height: 5000 }, 5, GRID, 40);
    expect(fit.inRow).toBe(5);
    expect(taken(fit)).toBeLessThanOrEqual(601);
    expect(smallFit({ width: 9000, height: 132 }, 1, GRID, 40).unit).toBeCloseTo(10, 1);
  });

  it('takes more rows when there are a lot of screens, and still fits', () => {
    const box = { width: 673, height: 520 };
    expect(smallFit(box, 8, GRID, 34).inRow).toBe(8);
    for (const screens of [10, 12, 15]) {
      const fit = smallFit(box, screens, GRID, 34);
      const rows = Math.ceil(screens / fit.inRow);
      expect(rows).toBeGreaterThan(1);
      expect(fit.unit).toBeGreaterThan(10);
      expect(taken(fit)).toBeLessThanOrEqual(box.width);
      expect(rows * fit.unit * 10.54 + (rows - 1) * 14).toBeLessThanOrEqual(box.height);
    }
  });

  it('has a largest and a smallest size', () => {
    expect(smallFit({ width: 9000, height: 9000 }, 1, GRID, 34).unit).toBe(34);
    expect(smallFit({ width: 50, height: 50 }, 9, GRID, 34).unit).toBe(8);
  });
});
