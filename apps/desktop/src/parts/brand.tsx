import { useId } from 'react';
import { squircle } from './squircle';

const FRAME = squircle(0, 0, 64, 64, 5);
const TILE = squircle(16, 10.5, 34.2, 31.5, 4.6);

/** The white piece is an app. The orange cable comes out of it and draws a "g". */
export function Mark({ size = 24 }: { size?: number }) {
  const id = useId();
  return (
    <svg className="mark" width={size} height={size} viewBox="0 0 64 64" aria-hidden="true">
      <defs><clipPath id={id}><path d={FRAME} /></clipPath></defs>
      <g clipPath={`url(#${id})`}>
        <rect width="64" height="64" className="mk-bg" />
        <path d="M46.4 26V41a11 11 0 0 1 -11 11H-2" fill="none" className="mk-cable" strokeWidth="7.6" />
        <path d={TILE} className="mk-tile" />
      </g>
    </svg>
  );
}

const STROKE = 2.9;

/** Draws "griddo": round letters are pieces, and the rest are lines of the same width. */
const WORD = (() => {
  const [power, gap, size, top, bottom, half] = [4.4, 1.7, 10, 6, 16, STROKE / 2];
  let x = 0;
  const lines: string[] = [];
  const tiles: string[] = [];
  const tile = () => tiles.push(squircle(x, top, size, size, power));

  tile();
  lines.push(`M${x + size - half} ${top + 5}V${bottom + 1.6}a2.9 2.9 0 0 1 -2.9 2.9H${x + 1.2}`);
  x += size + gap;
  lines.push(`M${x + half} ${bottom}V${top + half + 1.9}a1.9 1.9 0 0 1 1.9 -1.9H${x + 5.6}`);
  x += 5.6 + gap - 0.3;
  lines.push(`M${x + half} ${bottom}V${top}`);
  const dot = squircle(x - 0.45, 0.9, STROKE + 0.9, STROKE + 0.9, power);
  x += STROKE + gap;
  for (let letter = 0; letter < 2; letter += 1) {
    tile();
    lines.push(`M${x + size - half} ${top + 5}V.6`);
    x += size + gap;
  }
  tile();
  return { lines: lines.join(''), tiles: tiles.join(''), dot, width: x + size };
})();

export const Wordmark = ({ height = 17 }: { height?: number }) => (
  <svg className="wordmark" height={height} viewBox={`-1 -1 ${(WORD.width + 2).toFixed(2)} 23.6`} role="img" aria-label="Griddo">
    <path d={WORD.tiles} fill="currentColor" />
    <path d={WORD.lines} fill="none" stroke="currentColor" strokeWidth={STROKE} />
    <path d={WORD.dot} className="wm-dot" />
  </svg>
);

export const Logo = ({ size = 24, height = 17 }: { size?: number; height?: number }) => (
  <span className="logo"><Mark size={size} /><Wordmark height={height} /></span>
);
