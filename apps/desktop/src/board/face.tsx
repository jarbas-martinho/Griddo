import type { CSSProperties } from 'react';
import { AppIcon, ItemIcon } from '../parts/app-icon';
import { Icon } from '../parts/icon';
import type { Cell, Entry, Folder, ItemView } from '../service/types';
import { useApp, useTexts } from '../state/store';

export const isWidget = (item: ItemView | undefined): boolean => item?.kind === 'widget' || item?.kind === 'widgetStack';

export const cellStyle = ({ column, row, span }: Cell): CSSProperties => ({
  left: `calc(${column} * var(--cw))`,
  top: `calc(${row} * var(--ch))`,
  width: `calc(${span.columns} * var(--cw))`,
  height: `calc(${span.rows} * var(--ch))`,
});

/** The iPhone tells the app and the size of a widget, and never what is on it. */
function WidgetCard({ icon, stack }: { icon: string | null; stack: boolean }) {
  const { t } = useTexts();
  return (
    <span className="wd" aria-hidden="true">
      {icon ? <><AppIcon id={icon} className="wd-glow" /><AppIcon id={icon} /></> : <span className="wd-no"><Icon name="squares-four" weight="fill" /></span>}
      <i>{t(stack ? 'wd.stack' : 'wd.word')}</i>
    </span>
  );
}

function FolderBox({ folder: { pages } }: { folder: Folder }) {
  const most = useApp(({ home }) => (home ? home.grid.folderColumns * home.grid.folderRows : 0));
  return <span className="folder-box">{pages[0]?.slice(0, most).map((id) => <ItemIcon key={id} id={id} />)}</span>;
}

/** The picture of something on the screens: an app, a folder or a widget. */
export function Face({ entry }: { entry: Entry }) {
  const item = useApp(({ items }) => (entry.type === 'item' ? items[entry.id] : undefined));
  if (entry.type === 'folder') return <FolderBox folder={entry} />;
  return isWidget(item) ? <WidgetCard icon={item?.icon ?? null} stack={item?.kind === 'widgetStack'} /> : <AppIcon id={item?.icon ?? null} />;
}
