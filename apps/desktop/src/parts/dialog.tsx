import { type KeyboardEvent, type ReactNode, useEffect, useRef } from 'react';
import { cx } from './cx';

const FIRST = 'button:not(:disabled), input:not(:disabled), select:not(:disabled), textarea:not(:disabled)';

interface DialogProps {
  title: string;
  onClose: () => void;
  foot: ReactNode;
  children: ReactNode;
  className?: string;
}

/**
 * Stops everything else until the person decides. The focus starts on the element with `data-autofocus` or on the first
 * one, stays inside and goes back to where it was.
 */
export function Dialog({ title, onClose, foot, children, className }: DialogProps) {
  const box = useRef<HTMLDivElement>(null);

  useEffect(() => {
    const before = document.activeElement;
    (box.current?.querySelector<HTMLElement>('[data-autofocus]') ?? box.current?.querySelector<HTMLElement>(FIRST))?.focus();
    return () => { if (before instanceof HTMLElement && before.isConnected) before.focus(); };
  }, []);

  // The focus falls to the page when the button that has it turns off or goes away, and the box no longer hears the keys.
  useEffect(() => {
    const onEscape = ({ key, target }: globalThis.KeyboardEvent) => { if (key === 'Escape' && target === document.body) onClose(); };
    window.addEventListener('keydown', onEscape);
    return () => { window.removeEventListener('keydown', onEscape); };
  }, [onClose]);

  const onKeyDown = (event: KeyboardEvent) => {
    if (event.key === 'Escape') {
      event.stopPropagation();
      onClose();
    }
    if (event.key !== 'Tab') return;
    const stops = [...(box.current?.querySelectorAll<HTMLElement>(FIRST) ?? [])].filter(({ tabIndex }) => tabIndex >= 0);
    const [edge, other] = event.shiftKey ? [stops[0], stops.at(-1)] : [stops.at(-1), stops[0]];
    if (document.activeElement !== edge && document.activeElement !== box.current) return;
    event.preventDefault();
    other?.focus();
  };

  return (
    <div className="scrim" onMouseDown={(event) => { if (event.target === event.currentTarget) onClose(); }}>
      {/* It takes the focus of a click on its own text, or the keys would go to the page behind it. */}
      <div ref={box} className={cx('dialog', className)} role="dialog" aria-modal="true" aria-label={title} tabIndex={-1} onKeyDown={onKeyDown}>
        <h2>{title}</h2>
        <div className="dialog-body">{children}</div>
        <div className="dialog-foot">{foot}</div>
      </div>
    </div>
  );
}
