import type { GridSpec } from '../service/types';
import { clamp } from './aim';

export interface Box { width: number; height: number }
type Grid = Pick<GridSpec, 'columns' | 'rows'>;

/** The sizes that the stylesheet gives to a screen, counted in icons and with a little air around. */
const screenWidth = ({ columns }: Grid) => columns * 1.36 + 0.8;
const screenHeight = ({ rows }: Grid) => rows * 1.66 + 0.94;

const ICON = { least: 24, most: 78, leastSmall: 8, clearSmall: 10 };
/** What is around the screens on the board, in pixels. */
const AROUND = { sides: 24, gap: 22, tools: 74, dock: 128, title: 34 };
const SMALL_GAP = 14;
/** Small screens take one row, and up to this many when there are a lot of them. */
const MOST_ROWS = 3;
/** The dock and the space above it, under a row of small screens. */
const DOCK = 2.3;

/** Up to this width the stylesheet hides the buttons of the size, and nobody could go back to the usual one (`.zoom` in `app.css`). */
const NO_ZOOM = 720;

const whole = (width: number) => (width < 520 ? 1 : width < 740 ? 2 : 3);

/** The size of an icon on the board, so that whole screens fit in the window. */
export function boardUnit({ width, height }: Box, grid: Grid, zoom: number): number {
  const screens = whole(width);
  const across = (width - AROUND.sides - screens * AROUND.gap - (screens > 1 ? AROUND.gap : 0)) / screens / screenWidth(grid);
  const down = (height - AROUND.tools - AROUND.dock - AROUND.title) / screenHeight(grid);
  return clamp(Math.min(across, down) * (width > NO_ZOOM ? zoom : 1), ICON.least, ICON.most);
}

/** The size of an icon on small screens, and how many of them go in a row. */
export interface SmallFit { unit: number; inRow: number }

/** Makes room for every screen, small: in one row or, when that would make them too small to tell apart, in more. */
export function smallFit({ width, height }: Box, screens: number, grid: Grid, most: number): SmallFit {
  const fit = (rows: number): SmallFit => {
    const inRow = Math.max(1, Math.ceil(screens / rows));
    const across = (width - (inRow - 1) * SMALL_GAP) / inRow / screenWidth(grid);
    const down = (height - (rows - 1) * SMALL_GAP) / (rows * screenHeight(grid) + DOCK);
    return { inRow, unit: Math.min(across, down) };
  };
  let best = fit(1);
  if (best.unit < ICON.clearSmall) {
    for (let rows = 2; rows <= MOST_ROWS; rows += 1) {
      const next = fit(rows);
      if (next.unit > best.unit) best = next;
    }
  }
  return { inRow: best.inRow, unit: clamp(best.unit, ICON.leastSmall, most) };
}
