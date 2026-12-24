import type { GridSpec } from '../service/types';
import { clamp } from './aim';

export interface Box { width: number; height: number }
type Grid = Pick<GridSpec, 'columns' | 'rows'>;

/** The sizes that the stylesheet gives to a screen, counted in icons and with a little air around. */
const screenWidth = ({ columns }: Grid) => columns * 1.36 + 0.8;
const screenHeight = ({ rows }: Grid) => rows * 1.66 + 0.94;

const ICON = { least: 24, most: 78, leastSmall: 8 };
/** What is around the screens on the board, in pixels. */
const AROUND = { sides: 24, gap: 22, tools: 74, dock: 128, title: 34 };
const SMALL_GAP = 14;
/** The dock and the space above it, under a row of small screens. */
const DOCK = 2.3;

const whole = (width: number) => (width < 520 ? 1 : width < 740 ? 2 : 3);

/** The size of an icon on the board, so that whole screens fit in the window. */
export function boardUnit({ width, height }: Box, grid: Grid, zoom: number): number {
  const screens = whole(width);
  const across = (width - AROUND.sides - screens * AROUND.gap - (screens > 1 ? AROUND.gap : 0)) / screens / screenWidth(grid);
  const down = (height - AROUND.tools - AROUND.dock - AROUND.title) / screenHeight(grid);
  return clamp(Math.min(across, down) * zoom, ICON.least, ICON.most);
}

/** The size of an icon on a row of small screens, so that all of them fit. */
export function rowUnit({ width, height }: Box, screens: number, grid: Grid, most: number): number {
  const across = (width - (screens - 1) * SMALL_GAP) / screens / screenWidth(grid);
  return clamp(Math.min(across, height / (screenHeight(grid) + DOCK)), ICON.leastSmall, most);
}
