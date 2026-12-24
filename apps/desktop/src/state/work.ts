import { listen } from '../service';
import { get, patch } from './store';

/** Follows what the Rust side does during a write or a removal, until the returned function is called. */
export const listenToWork = (): (() => void) => listen(({ type, step }) => {
  if (type === 'write' && get().writing.state === 'running') patch('writing', { step });
  if (type === 'removal' && get().clean.state === 'running') patch('clean', { step });
});
