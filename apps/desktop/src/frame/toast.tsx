import { type FocusEvent, useRef } from 'react';
import { IconButton } from '../parts/button';
import { giveFocus, onKeyboard } from '../parts/keyboard';
import { closeToast, holdToast, releaseToast } from '../state/messages';
import { useApp, useTexts } from '../state/store';

/** A short message at the foot of the window. It waits while the pointer or the keyboard is on it. */
export function Toast() {
  const { t } = useTexts();
  const toast = useApp((state) => state.toast);
  /** Where the keyboard was before it came to the message, which goes away when it is used. */
  const before = useRef<HTMLElement | null>(null);
  if (!toast) return null;
  const { id, text, action } = toast;
  const onFocus = ({ currentTarget, relatedTarget }: FocusEvent) => {
    holdToast();
    if (!currentTarget.contains(relatedTarget)) before.current = relatedTarget instanceof HTMLElement ? relatedTarget : null;
  };
  const close = () => {
    if (onKeyboard()) giveFocus(before.current);
    closeToast();
  };
  return (
    <div key={id} className="toast" onPointerEnter={holdToast} onPointerLeave={releaseToast} onFocus={onFocus} onBlur={releaseToast}>
      <span>{text}</span>
      {action && <button type="button" onClick={() => { close(); action.run(); }}>{action.label}</button>}
      <IconButton icon="x" iconSize={14} label={t('g.close')} onClick={close} />
    </div>
  );
}

/** What screen readers say when something changes. */
export const Spoken = () => <div className="sr" aria-live="polite">{useApp(({ spoken }) => spoken)}</div>;
