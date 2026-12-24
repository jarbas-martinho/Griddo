import { IconButton } from '../parts/button';
import { closeToast, holdToast, releaseToast } from '../state/messages';
import { useApp, useTexts } from '../state/store';

/** A short message at the foot of the window. It waits while the pointer or the keyboard is on it. */
export function Toast() {
  const { t } = useTexts();
  const toast = useApp((state) => state.toast);
  if (!toast) return null;
  const { id, text, action } = toast;
  return (
    <div key={id} className="toast" onPointerEnter={holdToast} onPointerLeave={releaseToast} onFocus={holdToast} onBlur={releaseToast}>
      <span>{text}</span>
      {action && <button type="button" onClick={() => { closeToast(); action.run(); }}>{action.label}</button>}
      <IconButton icon="x" iconSize={14} label={t('g.close')} onClick={closeToast} />
    </div>
  );
}

/** What screen readers say when something changes. */
export const Spoken = () => <div className="sr" aria-live="polite">{useApp(({ spoken }) => spoken)}</div>;
