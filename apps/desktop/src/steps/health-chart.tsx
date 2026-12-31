import { type PointerEvent, useState } from 'react';
import { useBox } from '../board/box';
import { Details } from '../parts/panel';
import type { SpaceAt } from '../service/types';
import { useTexts } from '../state/store';

const HEIGHT = 190;
const EDGE = { left: 62, right: 14, top: 12, bottom: 26 };
/** The lines of the grid, as parts of the whole. */
const LINES = [0, 0.5, 1];

type Point = SpaceAt & { free: number };

/** The free space of each measurement. The scale goes from nothing to the whole iPhone, so a small change looks small. */
export function SpaceChart({ space }: { space: readonly SpaceAt[] }) {
  const { t, size, stamp } = useTexts();
  const [box, measure] = useBox();
  const [near, setNear] = useState<number | null>(null);
  const points = space.filter((one): one is Point => one.free !== null);
  if (points.length < 2) return <p className="small">{t('hl.chartFew')}</p>;
  const times = points.map(({ at }) => Date.parse(at));
  const [from = 0, to = 0] = [times[0], times.at(-1)];
  const most = Math.max(...points.map(({ free, total }) => Math.max(free, total ?? 0)), 1);
  const wide = Math.max(box.width - EDGE.left - EDGE.right, 1);
  const tall = HEIGHT - EDGE.top - EDGE.bottom;
  const x = (time: number) => EDGE.left + (to > from ? (time - from) / (to - from) : 0) * wide;
  const y = (bytes: number) => EDGE.top + (1 - bytes / most) * tall;
  const line = points.map(({ free }, place) => `${place ? 'L' : 'M'}${x(times[place] ?? 0)} ${y(free)}`).join('');
  const look = ({ clientX, currentTarget }: PointerEvent<SVGSVGElement>) => {
    const at = clientX - currentTarget.getBoundingClientRect().left;
    const away = times.map((time) => Math.abs(x(time) - at));
    setNear(away.indexOf(Math.min(...away)));
  };
  const seen = near === null ? undefined : points[near];
  const seenAt = near === null ? 0 : x(times[near] ?? 0);
  return (
    <>
      <figure ref={measure} className="hl-chart">
        {box.width > 0 && (
          <svg width={box.width} height={HEIGHT} role="img" aria-label={t('hl.chartA', { n: points.length, a: size(points.at(-1)?.free ?? 0) })} onPointerMove={look} onPointerLeave={() => { setNear(null); }}>
            {LINES.map((part) => (
              <g key={part}><line x1={EDGE.left} x2={EDGE.left + wide} y1={y(most * part)} y2={y(most * part)} className="hl-grid" /><text x={EDGE.left - 8} y={y(most * part) + 4} textAnchor="end">{part ? size(most * part) : 0}</text></g>
            ))}
            <text x={EDGE.left} y={HEIGHT - 6}>{stamp(points[0]?.at ?? '')}</text>
            <text x={EDGE.left + wide} y={HEIGHT - 6} textAnchor="end">{stamp(points.at(-1)?.at ?? '')}</text>
            <path d={`${line}L${x(to)} ${y(0)}L${x(from)} ${y(0)}Z`} className="hl-area" />
            <path d={line} className="hl-line" />
            {seen && <><line x1={seenAt} x2={seenAt} y1={EDGE.top} y2={EDGE.top + tall} className="hl-cross" /><circle cx={seenAt} cy={y(seen.free)} r="5" className="hl-dot" /></>}
          </svg>
        )}
        {seen && <figcaption style={{ left: Math.min(Math.max(seenAt, 90), box.width - 90) }}><b>{t('hl.freeA', { a: size(seen.free) })}</b><span>{stamp(seen.at)}</span></figcaption>}
      </figure>
      <Details title={t('hl.asTable')}>
        <table className="hl-table">
          <thead><tr><th scope="col">{t('hl.when')}</th><th scope="col">{t('hl.free')}</th><th scope="col">{t('hl.total')}</th></tr></thead>
          <tbody>{points.toReversed().map(({ at, free, total }) => <tr key={at}><td>{stamp(at)}</td><td>{size(free)}</td><td>{total === null ? t('hl.notTold') : size(total)}</td></tr>)}</tbody>
        </table>
      </Details>
    </>
  );
}
