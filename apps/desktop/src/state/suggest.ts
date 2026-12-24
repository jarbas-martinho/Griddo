import { ask, type ServiceError } from '../service';
import { canEdit, showDraft, undo } from './draft';
import { complain, toast } from './messages';
import { get, patch, set, type Suggestion, texts } from './store';
import { reviewAgain } from './write';

const BIG = { big: true };

/** Chooses who builds the suggestion. The AI needs a key first. */
export function chooseWho(by: Suggestion['by']): void {
  patch('suggestion', { by, state: 'idle', problem: null });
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
  const { home, ai, wishes, settings, suggestion: { by } } = get();
  if (!home || !canEdit(get())) return;
  if (by === 'ai' && !ai.ready) { set({ dialog: 'key' }); return; }
  patch('suggestion', { state: 'thinking', problem: null, summary: '', forgotten: [], before: null });
  try {
    const { draft, summary, forgotten } = by === 'ai'
      ? await ask({ type: 'aiOrganize', wishes, words: words() })
      : { draft: await ask({ type: 'organize', wishes, options: settings.organize }), summary: '', forgotten: [] };
    const before = get().home;
    if (before?.device.id !== home.device.id) return;
    const changed = JSON.stringify(before.draft.layout) !== JSON.stringify(draft.layout);
    showDraft(draft, BIG);
    patch('suggestion', { state: 'ready', summary, forgotten, before: changed ? before.draft.layout : null });
    void reviewAgain();
  } catch (error) {
    const problem = error as ServiceError;
    if (get().suggestion.state !== 'thinking') return;
    patch('suggestion', problem.code === 'ai.cancelled' ? { state: 'idle' } : { state: 'failed', problem });
  }
}

/** Gives up while the AI thinks. */
export function stopThinking(): void {
  if (get().suggestion.state === 'thinking' && get().suggestion.by === 'ai') void ask({ type: 'aiCancel' }).catch(() => undefined);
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
    patch('suggestion', { sent: await ask({ type: 'aiPreview', wishes: get().wishes, words: words() }) });
    set({ dialog: 'sent' });
  } catch (problem) {
    complain(problem as ServiceError);
  }
}
