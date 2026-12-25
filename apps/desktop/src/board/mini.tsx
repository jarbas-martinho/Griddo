import { cx } from '../parts/cx';
import type { Cell, Entry, ScreensView } from '../service/types';
import { keyOf } from '../state/layout';
import { cellStyle, Face } from './face';
import type { SmallFit } from './fit';

export const dockCell = (column: number): Cell => ({ column, row: 0, span: { columns: 1, rows: 1 } });

interface MiniGridProps {
  entries: readonly Entry[];
  cells: readonly (Cell | null)[];
  className?: string;
  /** Keys of what deserves attention. */
  marked?: readonly string[];
}

function MiniGrid({ entries, cells, className, marked = [] }: MiniGridProps) {
  return (
    <div className={cx('grid', className)}>
      {entries.map((entry, index) => {
        const cell = cells[index];
        const key = keyOf(entry);
        return cell && <span key={key} className={cx('it', marked.includes(key) && 'is-back')} style={cellStyle(cell)}><Face entry={entry} /></span>;
      })}
    </div>
  );
}

interface MiniProps extends Pick<MiniGridProps, 'className' | 'marked'> {
  screens: ScreensView;
}

export const MiniScreen = ({ screens, screen, ...rest }: MiniProps & { screen: number }) => (
  <MiniGrid entries={screens.layout.pages[screen] ?? []} cells={screens.cells[screen] ?? []} {...rest} />
);

export const MiniDock = ({ screens: { layout }, ...rest }: MiniProps) => (
  <MiniGrid entries={layout.dock} cells={layout.dock.map((_, column) => dockCell(column))} {...rest} />
);

interface ScreensRowProps extends MiniProps {
  fit: SmallFit;
  /** What the picture is, for who does not see it. Without this, something beside it tells. */
  label?: string;
}

/** Every screen, small, with the dock below. Only to be seen. */
export const ScreensRow = ({ screens, fit: { unit, inRow }, className, marked, label }: ScreensRowProps) => (
  <div
    className={cx('prow', className)} style={{ '--u': `${unit.toFixed(2)}px`, '--in-row': inRow }}
    role={label ? 'img' : undefined} aria-label={label} aria-hidden={label ? undefined : true}
  >
    <div className="prow-pages">
      {screens.layout.pages.map((_, index) => (
        <div key={index} className="sheet is-mini is-in"><MiniScreen screens={screens} screen={index} marked={marked} /></div>
      ))}
    </div>
    <div className="dock is-mini is-in"><MiniDock screens={screens} marked={marked} /></div>
  </div>
);
