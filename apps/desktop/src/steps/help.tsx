import { Fragment } from 'react';
import { PathLine, Section } from '../parts/panel';
import { commandKey, moveKey } from '../parts/platform';
import type { Span } from '../service/types';
import { useApp, useTexts } from '../state/store';

const CANNOT = [1, 2, 3, 4, 5] as const;
/** The sizes of widget that have a name here, from the smallest. */
const SIZES = [['small', 'hp.rulesS'], ['medium', 'hp.rulesM'], ['large', 'hp.rulesL'], ['extraLarge', 'hp.rulesXL']] as const;
const ICON: Span = { columns: 1, rows: 1 };
/** The side of a space in the drawing, and what is left around the square in it. */
const SPACE = 11;
const GAP = 1;

/** A small screen with the spaces that something takes. */
function Spaces({ span, screen }: { span: Span; screen: Span }) {
  const places = Array.from({ length: screen.columns * screen.rows }, (_, place) => ({ column: place % screen.columns, row: Math.floor(place / screen.columns) }));
  return (
    <svg viewBox={`0 0 ${screen.columns * SPACE} ${screen.rows * SPACE}`} aria-hidden="true">
      {places.map(({ column, row }) => (
        <rect
          key={`${column}-${row}`} x={column * SPACE + GAP} y={row * SPACE + GAP} width={SPACE - 2 * GAP} height={SPACE - 2 * GAP} rx="2.6"
          className={column < span.columns && row < span.rows ? 'on' : undefined}
        />
      ))}
    </svg>
  );
}

const Keys = ({ keys }: { keys: string[] }) => <span className="kbs">{keys.map((key) => <kbd key={key}>{key}</kbd>)}</span>;

export function HelpStep() {
  const { t } = useTexts();
  const grid = useApp(({ home, about }) => (home ?? about).grid);
  const spans = [
    { span: ICON, text: t('hp.rules1') },
    ...SIZES.flatMap(([size, text]) => {
      const span = grid.widgetSpans[size];
      return span ? [{ span, text: t(text) }] : [];
    }),
  ];
  const command = commandKey();
  const shortcuts: [string[][], string][] = [
    [[[command, 'Z'], [command, 'Shift', 'Z']], t('hp.k1')],
    [[[command, 'F']], t('hp.k2')],
    [[['←', '↑', '↓', '→']], t('hp.k3')],
    [[[moveKey(), '←', '→']], t('hp.k4')],
    [[['Enter']], t('hp.k5')],
    [[[t('hp.space')], [command, t('hp.click')]], t('hp.k6')],
  ];
  return (
    <main className="stage is-scroll is-full">
      <div className="paper settings">
        <h1 tabIndex={-1}>{t('hp.title')}</h1>
        <p className="lead">{t('hp.sub')}</p>
        <ul className="cant">
          {CANNOT.map((n) => (
            <li key={n}><b>{t(`hp.${n}`)}</b><div><PathLine text={t(`hp.${n}p`)} />{n === 4 && <p className="small">{t('hp.4s')}</p>}</div></li>
          ))}
        </ul>
        <Section title={t('hp.rules')}>
          <div className="spans">
            {spans.map(({ span, text }) => (
              <figure key={text}><Spaces span={span} screen={grid} /><figcaption><b>{span.columns * span.rows}</b>{text}</figcaption></figure>
            ))}
          </div>
          <p className="small">{t('hp.rulesP', { n: grid.columns * grid.rows, f: grid.folderColumns * grid.folderRows })}</p>
        </Section>
        <Section title={t('hp.keys')}>
          <dl className="keys">
            {shortcuts.map(([combinations, what]) => (
              <Fragment key={what}>
                <dt>{combinations.map((keys, index) => <Fragment key={keys.join()}>{index > 0 && ' '}<Keys keys={keys} /></Fragment>)}</dt>
                <dd>{what}</dd>
              </Fragment>
            ))}
          </dl>
        </Section>
      </div>
    </main>
  );
}
