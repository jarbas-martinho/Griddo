import { ask, type ServiceError } from '../service';
import { canEdit, showDraft, travel, undo } from './draft';
import { closeToast, complain, say, toast } from './messages';
import { get, patch, set, type Suggestion, texts } from './store';
import { answered } from './usage';
import { reviewAgain } from './write';

const BIG = { big: true };

let asked = 0;

/** Chooses who builds the next suggestion. The AI needs a key first. */
export function chooseWho(by: Suggestion['by']): void {
  stopThinking();
  patch('suggestion', ({ state }): Partial<Suggestion> => (state === 'ready' ? { by } : { by, state: 'idle', problem: null }));
  if (by === 'ai' && !get().ai.ready) set({ dialog: 'key' });
}

/** What the person wrote. The work goes with its question, or the AI would not know what it is about. */
function words(): string {
  const { work, suggestion } = get();
  const job = work.trim() && `${texts().t('usage.q1')} ${work.trim()}`;
  return [job, suggestion.words.trim()].filter(Boolean).join('\n');
}

/** Builds a suggestion and puts it on the board, where it waits to be kept or dropped. */
export async function suggest(): Promise<void> {
  const { home, ai, settings, suggestion: { by } } = get();
  if (!home) return;
  if (by === 'ai' && !ai.ready) { set({ dialog: 'key' }); return; }
  // It is seen on the draft, with nothing over it or faded.
  patch('board', { view: 'draft', folder: null, renaming: false, picked: [], find: '' });
  if (!canEdit(get())) return;
  closeToast();
  asked += 1;
  const mine = asked;
  const isAwaited = () => mine === asked && get().suggestion.state === 'thinking';
  const wishes = answered(get());
  patch('suggestion', { state: 'thinking', problem: null, summary: '', forgotten: [], before: null });
  try {
    const { draft, summary, forgotten } = by === 'ai'
      ? await ask({ type: 'aiOrganize', wishes, words: words() })
      : { draft: await ask({ type: 'organize', wishes, options: settings.organize }), summary: '', forgotten: [] };
    const before = get().home;
    if (before?.device.id !== home.device.id) return;
    const changed = JSON.stringify(before.draft.layout) !== JSON.stringify(draft.layout);
    if (!isAwaited()) {
      // It went into the draft just before the person gave up on it.
      if (changed) {
        await travel('undo');
        void reviewAgain();
      }
      return;
    }
    showDraft(draft, BIG);
    patch('suggestion', { state: 'ready', summary, forgotten, before: changed ? before.draft.layout : null });
  } catch (error) {
    if (!isAwaited()) return;
    const problem = error as ServiceError;
    if (problem.code === 'ai.cancelled') { patch('suggestion', { state: 'idle' }); return; }
    patch('suggestion', { state: 'failed', problem });
    say(texts().failure(problem));
  }
}

/** Gives up on the suggestion that is being built. The person goes on at once, without waiting for an answer. */
export function stopThinking(): void {
  const { state, by } = get().suggestion;
  if (state !== 'thinking') return;
  patch('suggestion', { state: 'idle' });
  if (by === 'ai') void ask({ type: 'aiCancel' }).catch(() => undefined);
}

/** Keeps the suggestion in the draft. The iPhone is still as it was. */
export function keepSuggestion(): void {
  const { state, before } = get().suggestion;
  if (state !== 'ready') return;
  patch('suggestion', { state: 'idle' });
  if (before) toast(texts().t('scr.t.applied'), { label: texts().t('g.undo'), run: () => void undo(BIG) });
}

/** Puts the draft back as it was before the suggestion. */
export async function dropSuggestion(): Promise<void> {
  const { state, before } = get().suggestion;
  if (state !== 'ready') return;
  patch('suggestion', { state: 'idle', before: null });
  if (before) await undo(BIG);
}

/** Shows everything that the AI would get. Nothing is sent. */
export async function showWhatIsSent(): Promise<void> {
  try {
    patch('suggestion', { sent: await ask({ type: 'aiPreview', wishes: answered(get()), words: words() }) });
    set({ dialog: 'sent' });
  } catch (problem) {
    complain(problem as ServiceError);
  }
}
