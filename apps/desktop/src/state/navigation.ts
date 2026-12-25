import { finishCleaning, hasCleaned, isUnsettled } from './clean';
import { openCopies } from './copies';
import { undo } from './draft';
import { closeToast } from './messages';
import { get, patch, set, type State, type StepId, WRITING } from './store';
import { stopThinking } from './suggest';
import { isUnconfirmed, propose } from './write';

/** Whether something is being done on the iPhone, which nobody should walk away from. */
export const isBusy = ({ writing, clean }: State): boolean => writing.state === 'running' || clean.state === 'running';

/** Leaves the review behind. A copy that the iPhone did not take leaves the draft too. */
function leaveReview(): void {
  const { job, state, undoable, result, written } = get().writing;
  const taken = state === 'done' && result?.outcome !== 'ignored';
  patch('writing', { ...WRITING, written });
  if (job === 'restore' && !taken && undoable) void undo({ big: true });
}

/** Goes to another step. */
export function go(step: StepId): void {
  if (isBusy(get())) return;
  closeToast();
  const unconfirmed = isUnconfirmed(get());
  if (!unconfirmed && (step !== 'write' || get().writing.state === 'done')) leaveReview();
  if (get().clean.state === 'done' && !isUnsettled(get())) finishCleaning();
  if (step === 'write') {
    // The review is about the draft of now, and an answer would put another one in its place.
    stopThinking();
    // Who goes on to write a suggestion is keeping it.
    if (get().suggestion.state === 'ready') patch('suggestion', { state: 'idle' });
  }
  patch('board', { folder: null, renaming: false, picked: [], menu: null, drag: null });
  set({ step, dialog: null });
  if (!get().home) return;
  if (step === 'write' && !unconfirmed) void propose();
  if (step === 'copies' || step === 'copy') void openCopies();
}

/** Whether a step already gave what it is for. */
export function stepDone({ home, link, apps, clean, writing }: State, step: StepId): boolean {
  switch (step) {
    case 'connect': return link.type === 'open';
    case 'copy': return Boolean(home?.copy);
    case 'usage': return apps?.some(({ lastUse }) => lastUse !== null) ?? false;
    case 'clean': return clean.state !== 'running' && hasCleaned(clean);
    case 'screens': return writing.written || (home?.draft.changed ?? false);
    case 'write': return writing.written;
    default: return false;
  }
}
