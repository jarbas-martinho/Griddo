import type { ButtonHTMLAttributes, Ref } from 'react';
import { cx } from './cx';
import { Icon, type IconName } from './icon';

type Native = ButtonHTMLAttributes<HTMLButtonElement> & { ref?: Ref<HTMLButtonElement> };

interface ButtonProps extends Native {
  /** `cable` is only for what reaches the iPhone, and the red ones for what cannot be undone. */
  kind?: 'line' | 'ghost' | 'ink' | 'cable' | 'danger' | 'danger-line';
  size?: 'sm' | 'lg';
  icon?: IconName;
}

/** The button of the next step comes to the same place, and the second click of a double click would press it too. */
const onlyFirst = (onClick: Native['onClick']): Native['onClick'] => onClick && ((event) => { if (event.detail < 2) onClick(event); });

export function Button({ kind = 'line', size, icon, className, children, onClick, ...rest }: ButtonProps) {
  return (
    <button type="button" className={cx('btn', `btn-${kind}`, size && `btn-${size}`, className)} onClick={onlyFirst(onClick)} {...rest}>
      {icon && <Icon name={icon} size={size === 'lg' ? 19 : 17} />}
      <span>{children}</span>
    </button>
  );
}

interface IconButtonProps extends Native {
  icon: IconName;
  /** Its name, for who does not see the icon and for who stops the pointer over it. */
  label: string;
  /** For a button that stays pressed. */
  on?: boolean;
  iconSize?: number;
}

export function IconButton({ icon, label, on, iconSize = 18, className, ...rest }: IconButtonProps) {
  return (
    <button type="button" className={cx('icon-btn', on && 'is-on', className)} aria-label={label} title={label} aria-pressed={on} {...rest}>
      <Icon name={icon} size={iconSize} />
    </button>
  );
}
