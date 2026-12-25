import { cx } from './cx';
import { ICON_PATHS } from './icon-paths';

type Drawing = keyof typeof ICON_PATHS;
/** The name of an icon, without its weight. */
export type IconName = Drawing extends infer Name ? Name extends `${infer Base}-${'bold' | 'fill'}` ? Base : Name : never;

interface IconProps {
  name: IconName;
  weight?: 'regular' | 'bold' | 'fill';
  size?: number;
  className?: string;
}

/** An icon of the interface. It never says anything by itself: the text next to it, or the name of the button, does. */
export function Icon({ name, weight = 'bold', size = 18, className }: IconProps) {
  const drawing: Drawing = weight === 'regular' ? name : `${name}-${weight}`;
  return (
    <svg className={cx('ic', className)} width={size} height={size} viewBox="0 0 256 256" fill="currentColor" aria-hidden="true">
      <path d={ICON_PATHS[drawing]} />
    </svg>
  );
}
