import { useIcon } from '../state/icons';
import { useApp } from '../state/store';
import { cx } from './cx';
import { Icon } from './icon';

/** The icon of an app, as the iPhone draws it. Its place is there before the picture. */
export function AppIcon({ id, className }: { id: string | null; className?: string }) {
  const source = useIcon(id);
  return source === null
    ? <span className={cx('app-ico', 'is-blank', className)} aria-hidden="true" />
    : <img className={cx('app-ico', className)} src={source} alt="" aria-hidden="true" draggable={false} />;
}

/** The icon of something on the screens. */
export function ItemIcon({ id, className }: { id: string; className?: string }) {
  const icon = useApp(({ items }) => items[id]?.icon ?? null);
  return <AppIcon id={icon} className={className} />;
}

/** The mark that iOS gives to an app that it took away to free space. */
export const CloudMark = ({ size = 14 }: { size?: number }) => <Icon name="cloud-arrow-down" size={size} className="cloud" />;
