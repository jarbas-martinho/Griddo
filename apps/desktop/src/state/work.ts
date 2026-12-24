import { listen, onCloseRefused } from '../service';
import { toast } from './messages';
import { get, patch, texts } from './store';

/** Follows what the Rust side does during a write or a removal, until the returned function is called. */
export const listenToWork = (): (() => void) => listen(({ type, step }) => {
  if (type === 'write' && get().writing.state === 'running') patch('writing', { step });
  if (type === 'removal' && get().clean.state === 'running') patch('clean', { step });
});

/** Says why the window is still there when someone closes it in the middle of a change. Returns what stops it. */
export const explainRefusedClose = (): (() => void) => onCloseRefused(() => { toast(texts().t('app.stays')); });
