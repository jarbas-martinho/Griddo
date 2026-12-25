import type { TextKey } from '../i18n';
import type { Cell, Entry, ScreensView } from '../service/types';
import { keyOf } from '../state/layout';
import { useApp, useTexts } from '../state/store';

const SIZES: Partial<Record<string, TextKey>> = { small: 'hp.rulesS', medium: 'hp.rulesM', large: 'hp.rulesL', extraLarge: 'hp.rulesXL' };

/** How many places of a screen are taken. */
export const usedSpaces = (cells: readonly (Cell | null)[] = []): number =>
  cells.reduce((sum, cell) => sum + (cell ? cell.span.columns * cell.span.rows : 0), 0);

/** The new screens in words, for who prefers to read and for who does not see the pictures. */
export function ScreensText({ screens: { layout, cells } }: { screens: ScreensView }) {
  const { t } = useTexts();
  const items = useApp((state) => state.items);
  const room = useApp(({ home }) => (home ? home.grid.columns * home.grid.rows : 0));
  const nameOf = (id: string) => items[id]?.name ?? id;

  const line = (entry: Entry) => {
    const size = entry.type === 'item' ? SIZES[items[entry.id]?.size ?? ''] : undefined;
    const more = entry.type === 'folder' ? entry.pages.flat().map(nameOf).join(', ') : size && t(size);
    return (
      <li key={keyOf(entry)} className={entry.type === 'folder' ? 'tx-folder' : size && 'tx-widget'}>
        {entry.type === 'folder' ? entry.name : nameOf(entry.id)}{more && <i>{more}</i>}
      </li>
    );
  };
  return (
    <>
      <h2 className="sr">{t('w.new')}</h2>
      <div className="as-text">
        <section>
          <h3>{t('g.dock')}</h3>
          <p>{layout.dock.map((entry) => (entry.type === 'folder' ? entry.name : nameOf(entry.id))).join(', ')}</p>
        </section>
        {layout.pages.map((page, screen) => (
          <section key={screen}>
            <h3>{t('g.screen', { n: screen + 1 })}<span>{t('g.spaces', { a: usedSpaces(cells[screen]), b: room })}</span></h3>
            <ol>{page.map(line)}</ol>
          </section>
        ))}
      </div>
    </>
  );
}
