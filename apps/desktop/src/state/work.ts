import { listen, onCloseRefused } from '../service';
import { say, toast } from './messages';
import { get, patch, texts } from './store';
import { AT, STEPS } from './write';

/** Follows what the Rust side does during a write or a removal, until the returned function is called. */
export const listenToWork = (): (() => void) => listen(({ type, step }) => {
  if (type === 'write' && get().writing.state === 'running') {
    const before = get().writing.step?.type;
    patch('writing', { step });
    // The iPhone is read again and again until it shows the new screens.
    if (step.type !== before) say(texts().t(STEPS[AT[step.type]]));
  }
  if (type === 'removal' && get().clean.state === 'running') {
    patch('clean', { step });
    if (step.type === 'removing') say(texts().t('clean.runA', { a: step.name, i: step.number, n: step.total }));
  }
});

/** Says why the window is still there when someone closes it in the middle of a change. Returns what stops it. */
export const explainRefusedClose = (): (() => void) => onCloseRefused(() => { toast(texts().t('app.stays')); });
