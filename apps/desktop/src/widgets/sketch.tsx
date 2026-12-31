import type { ReactNode } from 'react';
import { useApp } from '../state/store';
import type { WidgetModelId, WidgetSize } from './models';

const CELL = 20;

const lines = (count: number, done: number, width: number, top: number, step: number): ReactNode =>
  Array.from({ length: count }, (_, row) => (
    <g key={row} transform={`translate(0 ${top + row * step})`} className={row < done ? 'wk-done' : undefined}>
      <rect x="6" width="5" height="5" rx="1.6" className={row < done ? 'wk-on' : 'wk-off'} />
      <rect x="14" y="1" width={(width - 22) * (row % 2 ? 0.66 : 0.86)} height="3" rx="1.5" className="wk-line" />
    </g>
  ));

/** What each kind draws in the space that it has. The numbers are made up. */
const DRAW: Record<WidgetModelId, (width: number, height: number) => ReactNode> = {
  morning: (width, height) => lines(3, 1, width, height * 0.2, height * 0.24),
  shopping: (width, height) => (
    <>
      {lines(5, 2, width - 12, height * 0.12, height * 0.165)}
      <text x={width - 6} y={height * 0.12 + 7} textAnchor="end" className="wk-num" fontSize="10">3</text>
    </>
  ),
  countdown: (width, height) => (
    <>
      <text x={width / 2} y={height * 0.6} textAnchor="middle" className="wk-num" fontSize={Math.min(width, height) * 0.5}>12</text>
      <rect x={width * 0.28} y={height * 0.74} width={width * 0.44} height="3" rx="1.5" className="wk-line" />
    </>
  ),
  water: (width, height) => {
    const radius = Math.min(width, height) * 0.33;
    const around = 2 * Math.PI * radius;
    return (
      <g transform={`translate(${width / 2} ${height / 2})`}>
        <circle r={radius} className="wk-ring" />
        <circle r={radius} className="wk-ring is-full" strokeDasharray={`${around * 0.625} ${around}`} transform="rotate(-90)" />
        <text y="3.4" textAnchor="middle" className="wk-num" fontSize="10">5/8</text>
      </g>
    );
  },
  week: (width, height) => Array.from({ length: 5 }, (_, day) => {
    const step = (height - 8) / 5;
    return (
      <g key={day} transform={`translate(4 ${4 + day * step})`}>
        {day === 2 && <rect width={width - 8} height={step - 1.5} rx="3" className="wk-today" />}
        <circle cx="6" cy={(step - 1.5) / 2} r="2.4" className={day < 2 ? 'wk-on' : 'wk-off'} />
        <rect x="12" y={(step - 1.5) / 2 - 1.5} width={(width - 26) * (day % 2 ? 0.6 : 0.85)} height="3" rx="1.5" className="wk-line" />
      </g>
    );
  }),
  meeting: (width, height) => (
    <>
      <rect x="6" y={height * 0.18} width="3" height={height * 0.64} rx="1.5" className="wk-on" />
      <rect x="13" y={height * 0.24} width={(width - 20) * 0.62} height="4" rx="2" className="wk-line" />
      <text x="13" y={height * 0.76} className="wk-num" fontSize="11">25 min</text>
    </>
  ),
  blank: (width, height) => (
    <path d={`M${width / 2 - 5} ${height / 2}h10M${width / 2} ${height / 2 - 5}v10`} className="wk-plus" />
  ),
};

/** A drawing of how a widget may be laid out, in the size that it takes among the icons. It promises nothing: the words beside it say what it is. */
export function WidgetSketch({ model, size }: { model: WidgetModelId; size: WidgetSize }) {
  const span = useApp(({ home, about }) => (home ?? about).grid.widgetSpans[size]);
  const [width, height] = [(span?.columns ?? 2) * CELL, (span?.rows ?? 2) * CELL];
  return (
    <svg className="wk" viewBox={`0 0 ${width} ${height}`} width={width} height={height} aria-hidden="true">
      <rect x=".75" y=".75" width={width - 1.5} height={height - 1.5} rx="8" className={model === 'blank' ? 'wk-page is-blank' : 'wk-page'} />
      {DRAW[model](width, height)}
    </svg>
  );
}
