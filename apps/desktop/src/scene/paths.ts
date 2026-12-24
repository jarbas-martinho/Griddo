import { squircle } from '../parts/squircle';

/** Sizes of the scene, in its own pixels. It is drawn once and scaled to the window. */
export const SCENE = { width: 846, height: 640, tile: 92, pitch: 104, left: 22, top: 18 };

/** What is drawn on a tile, from one side to another. */
const LINES = {
  across: 'M0 46H92',
  down: 'M46 0V92',
  leftToBottom: 'M0 46A46 46 0 0 1 46 92',
  topToRight: 'M46 0A46 46 0 0 0 92 46',
  leftToTop: 'M0 46A46 46 0 0 0 46 0',
  bottomToRight: 'M46 92A46 46 0 0 1 92 46',
} as const;

interface Tile {
  column: number;
  row: number;
  line: string;
  /** How far it is turned until the cable goes through it, in degrees. */
  turn: number;
  /** The step of the connection that puts it in place: the cable, the lock or the trust. */
  step: 0 | 1 | 2;
  /** Its place in the step, so that they fall one after the other. */
  order: number;
}

const WAY: [number, number, keyof typeof LINES, number][] = [
  [0, 1, 'across', 90], [1, 1, 'leftToBottom', -90], [1, 2, 'down', 90], [1, 3, 'topToRight', 180],
  [2, 3, 'across', 90], [3, 3, 'leftToTop', -90], [3, 2, 'bottomToRight', 180], [4, 2, 'leftToBottom', 90],
  [4, 3, 'down', -90], [4, 4, 'down', 90], [4, 5, 'topToRight', -90], [5, 5, 'across', 90], [6, 5, 'leftToTop', 180],
];

/** The pieces that the cable goes through, from the computer to the iPhone. */
export const TILES: Tile[] = WAY.map(([column, row, line, turn], index) => {
  const step = index < 4 ? 0 : index < 8 ? 1 : 2;
  return { column, row, line: LINES[line], turn: turn + (index % 3 - 1) * 5, step, order: index - step * 4 };
});

/** What joins each piece to the one before it. */
export const BRIDGES = TILES.slice(1).map((tile, index) => {
  const before = TILES[index] ?? tile;
  const flat = before.row === tile.row;
  return {
    step: tile.step,
    before: before.step,
    delay: (index % 5) * 90 + 260,
    left: SCENE.left + (flat ? Math.max(tile.column, before.column) * SCENE.pitch - 13 : tile.column * SCENE.pitch + 37),
    top: SCENE.top + (flat ? tile.row * SCENE.pitch + 37 : Math.max(tile.row, before.row) * SCENE.pitch - 13),
    width: flat ? 14 : 18,
    height: flat ? 18 : 14,
  };
});

/** Places of the table that get an app of the iPhone, when there is one. */
const WITH_APP = ['2,1', '4,0', '0,4', '3,5', '0,2', '2,4'];

/** The places of the table where the cable does not go. They start a little out of line. */
export const SLOTS = (() => {
  const taken = new Set(TILES.map(({ column, row }) => `${column},${row}`));
  let seed = 7;
  return Array.from({ length: 30 }, (_, index) => ({ column: index % 5, row: Math.floor(index / 5) }))
    .filter(({ column, row }) => !taken.has(`${column},${row}`))
    .map(({ column, row }) => {
      seed = (seed * 73 + 41) % 101;
      const app = WITH_APP.indexOf(`${column},${row}`);
      return { column, row, turn: (seed % 19) - 9 || 6, x: (seed % 13) - 6, y: (seed % 11) - 5, app: app < 0 ? null : app };
    });
})();

export const TILE_SHAPE = squircle(0, 0, SCENE.tile, SCENE.tile, 5);

/** The same way in one line, for the icons to travel along. */
export const ROUTE = 'M-120 168H126A46 46 0 0 1 172 214V330A46 46 0 0 0 218 376H334A46 46 0 0 0 380 330V318A46 46 0 0 1 426 272H438A46 46 0 0 1 484 318V538A46 46 0 0 0 530 584H646A46 46 0 0 0 692 538V500';
