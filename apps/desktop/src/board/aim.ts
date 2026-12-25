import type { Cell, Entry, GridSpec, Layout, ScreensView } from '../service/types';
import { keyOf } from '../state/layout';
import type { Target } from '../state/store';

/** Where the pointer is on a grid, counted in cells from its corner. */
export interface Spot { x: number; y: number }

/** The part of an icon that stands for "together with this one". The rest of the cell stands for "next to it". */
const MIDDLE = { left: 0.24, right: 0.76, top: 0.04, bottom: 0.78 };

const covers = ({ column, row, span }: Cell, { x, y }: Spot) =>
  x >= column && x < column + span.columns && y >= row && y < row + span.rows;

/**
 * What the pointer means on a screen as it shows, with the gap of the carried things already open. The places are
 * counted without the carried things, as the Rust side does.
 *
 * `settled` are the places as they are without the gap. The gap can push an icon to a place that was free, and who
 * aimed at the free place did not ask for a folder with it.
 */
export function aimAtScreen(
  { layout, cells }: ScreensView, screen: number, spot: Spot, carried: readonly string[], foldable: (entry: Entry) => boolean,
  settled: readonly (Cell | null)[] | undefined = cells[screen],
): Target {
  const entries = layout.pages[screen] ?? [];
  const staying = (before: number) => entries.slice(0, before).filter((entry) => !carried.includes(keyOf(entry))).length;
  const at = entries.findIndex((_, index) => {
    const cell = cells[screen]?.[index];
    return cell && covers(cell, spot);
  });
  const entry = entries[at];
  const cell = cells[screen]?.[at];
  const atTheEnd: Target = { type: 'insert', place: screen, index: staying(entries.length) };
  if (!entry || !cell) return atTheEnd;
  if (carried.includes(keyOf(entry))) return { type: 'insert', place: screen, index: staying(at) };
  if (!settled?.some((one) => one && covers(one, spot))) return atTheEnd;

  const inside = { x: spot.x - cell.column, y: spot.y - cell.row };
  const middle = inside.x > MIDDLE.left && inside.x < MIDDLE.right && inside.y > MIDDLE.top && inside.y < MIDDLE.bottom;
  if (middle && foldable(entry)) return { type: 'folder', key: keyOf(entry) };
  return { type: 'insert', place: screen, index: staying(at) + (inside.x > cell.span.columns / 2 ? 1 : 0) };
}

export function aimAtDock({ dock }: Layout, x: number, carried: readonly string[]): Target {
  const staying = dock.filter((entry) => !carried.includes(keyOf(entry))).length;
  return { type: 'insert', place: 'dock', index: clamp(Math.floor(x), 0, staying) };
}

export function aimAtFolder(folder: string, page: number, { x, y }: Spot, { folderColumns, folderRows }: Pick<GridSpec, 'folderColumns' | 'folderRows'>): Target {
  const column = clamp(Math.floor(x), 0, folderColumns - 1);
  const row = clamp(Math.floor(y), 0, folderRows - 1);
  return { type: 'inside', folder, page, index: row * folderColumns + column };
}

export const clamp = (value: number, least: number, most: number): number => Math.min(most, Math.max(least, value));
