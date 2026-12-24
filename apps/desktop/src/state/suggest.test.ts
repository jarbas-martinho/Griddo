import { beforeEach, describe, expect, test } from 'vitest';
import type { AiSuggestion } from '../service/types';
import { AI, draftOf, fails, FakeService, homeOf, layoutOf, settle } from '../test/fake';
import { canEdit } from './draft';
import { arrive } from './phone';
import { get, patch, set } from './store';
import { chooseWho, dropSuggestion, keepSuggestion, showWhatIsSent, stopThinking, suggest } from './suggest';

const old = homeOf().draft.layout;
const tidy = layoutOf(['phone', 'mail'], ['maps', ['Work', 'chess', 'cards'], 'bank']);
const next = draftOf(tidy, { changed: true, canUndo: true });
const answer: AiSuggestion = { draft: next, summary: 'All in order.', forgotten: ['bank'], tokens: { input: 1, output: 1 } };
let service: FakeService;

beforeEach(async () => {
  service = new FakeService({ organize: next, aiOrganize: answer, undo: draftOf(old), aiCancel: null });
  arrive(homeOf());
  await settle();
  set({ step: 'screens' });
});

describe('the rules', () => {
  test('put a suggestion on the board, which waits to be kept or dropped', async () => {
    patch('wishes', { daily: ['mail'] });
    await suggest();
    expect(service.requests('organize')).toEqual([{ type: 'organize', wishes: { dock: [], daily: ['mail'], work: [] }, options: get().settings.organize }]);
    expect(get()).toMatchObject({ suggestion: { state: 'ready', before: old, summary: '' }, home: { draft: { layout: tidy } } });
    expect(canEdit(get())).toBe(false);
  });

  test('do not send anything to the AI', async () => {
    await suggest();
    expect(service.requests('aiOrganize')).toEqual([]);
  });

  test('say why when they could not do it', async () => {
    service.answers.organize = fails('core.noRoom');
    await suggest();
    expect(get().suggestion).toMatchObject({ state: 'failed', problem: { code: 'core.noRoom' } });
    expect(canEdit(get())).toBe(true);
  });
});

describe('a suggestion', () => {
  test('that is kept stays in the draft, and can still be undone', async () => {
    await suggest();
    keepSuggestion();
    expect(get().suggestion.state).toBe('idle');
    expect(canEdit(get())).toBe(true);
    expect(get().toast).toMatchObject({ text: 'Sugestão aplicada', action: { label: 'Desfazer' } });
    get().toast?.action?.run();
    await settle();
    expect(service.requests('undo')).toHaveLength(1);
  });

  test('that is dropped leaves the draft as it was', async () => {
    await suggest();
    await dropSuggestion();
    expect(service.requests('undo')).toHaveLength(1);
    expect(get()).toMatchObject({ suggestion: { state: 'idle' }, home: { draft: { layout: old } } });
  });

  test('that changed nothing does not undo what came before it', async () => {
    service.answers.organize = draftOf(old, { canUndo: true });
    await suggest();
    expect(get().suggestion).toMatchObject({ state: 'ready', before: null });
    await dropSuggestion();
    expect(service.requests('undo')).toEqual([]);
    expect(get().suggestion.state).toBe('idle');
  });
});

describe('the AI', () => {
  beforeEach(() => {
    set({ ai: { ...AI, hasKey: true, ready: true } });
    chooseWho('ai');
  });

  test('is chosen only with a key, which is asked for', () => {
    chooseWho('rules');
    set({ ai: AI });
    chooseWho('ai');
    expect(get()).toMatchObject({ dialog: 'key', suggestion: { by: 'ai' } });
  });

  test('gets what the person wrote, with the question that it answers', async () => {
    set({ work: ' Sales ' });
    patch('suggestion', { words: 'Banks first' });
    await suggest();
    expect(service.requests('aiOrganize')).toEqual([
      { type: 'aiOrganize', wishes: { dock: [], daily: [], work: [] }, words: 'Com o que você trabalha? Sales\nBanks first' },
    ]);
    expect(get().suggestion).toMatchObject({ state: 'ready', summary: 'All in order.', forgotten: ['bank'], before: old });
  });

  test('without a key is not asked', async () => {
    set({ ai: AI });
    await suggest();
    expect(get().dialog).toBe('key');
    expect(service.requests('aiOrganize')).toEqual([]);
    expect(get().suggestion.state).toBe('idle');
  });

  test('can be told to stop while it thinks', async () => {
    let refuse: () => void = () => undefined;
    service.answers.aiOrganize = () => new Promise((_, reject) => { refuse = () => { try { fails('ai.cancelled')(); } catch (error) { reject(error as Error); } }; });
    const asking = suggest();
    expect(get().suggestion.state).toBe('thinking');
    expect(canEdit(get())).toBe(false);
    stopThinking();
    expect(service.requests('aiCancel')).toHaveLength(1);
    refuse();
    await asking;
    expect(get().suggestion).toMatchObject({ state: 'idle', problem: null });
  });

  test('that failed says why, and the words are still there', async () => {
    patch('suggestion', { words: 'Banks first' });
    service.answers.aiOrganize = fails('ai.wrongKey');
    await suggest();
    expect(get().suggestion).toMatchObject({ state: 'failed', problem: { code: 'ai.wrongKey' }, words: 'Banks first' });
  });

  test('shows everything that would be sent, without sending it', async () => {
    service.answers.aiPreview = { provider: 'One', address: 'https://one.example', model: 'model-1', instructions: 'Do', text: 'Apps' };
    patch('suggestion', { words: 'Banks first' });
    await showWhatIsSent();
    expect(service.requests('aiPreview')).toEqual([{ type: 'aiPreview', wishes: { dock: [], daily: [], work: [] }, words: 'Banks first' }]);
    expect(get()).toMatchObject({ dialog: 'sent', suggestion: { sent: { text: 'Apps' } } });
    expect(service.requests('aiOrganize')).toEqual([]);
  });
});
