import { beforeEach, describe, expect, test } from 'vitest';
import type { AiSuggestion, ProposalView } from '../service/types';
import { AI, COPY, draftOf, fails, failure, FakeService, homeOf, layoutOf, settle, viewOf } from '../test/fake';
import { canEdit } from './draft';
import { toast } from './messages';
import { go } from './navigation';
import { arrive } from './phone';
import { get, patch, set } from './store';
import { chooseWho, dropSuggestion, keepSuggestion, showWhatIsSent, stopThinking, suggest } from './suggest';
import { write } from './write';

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

  test('takes away the message of the last change, which would undo the suggestion', async () => {
    toast('Mail moved', { label: 'Desfazer', run: () => undefined });
    await suggest();
    expect(get().toast).toBeNull();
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
    service.answers.aiOrganize = () => new Promise((_, reject) => { refuse = () => { reject(failure('ai.cancelled')); }; });
    const asking = suggest();
    expect(get().suggestion.state).toBe('thinking');
    expect(canEdit(get())).toBe(false);
    stopThinking();
    expect(service.requests('aiCancel')).toHaveLength(1);
    refuse();
    await asking;
    expect(get().suggestion).toMatchObject({ state: 'idle', problem: null });
  });

  describe('that answers after the person went on to write', () => {
    const proposal = (fingerprint: string): ProposalView => ({ fingerprint, changes: [], widgets: [], comingBack: [], after: viewOf(tidy) });
    let answers: (value: AiSuggestion) => void;
    let asking: Promise<void>;

    beforeEach(async () => {
      service.answers.aiOrganize = () => new Promise((resolve) => { answers = resolve; });
      service.answers.propose = proposal('before');
      asking = suggest();
      go('write');
      await settle();
    });
    const answered = async () => {
      service.answers.propose = proposal('after');
      answers(answer);
      await asking;
      await settle();
    };

    test('has its draft reviewed, and not an empty one', async () => {
      expect(get().writing.proposal?.fingerprint).toBe('before');
      await answered();
      expect(get()).toMatchObject({ suggestion: { state: 'ready' }, writing: { state: 'review', proposal: { fingerprint: 'after' } } });
    });

    test('does not take away the result of the write', async () => {
      service.answers.write = {
        outcome: 'done', differences: [], missing: [], unexpected: [], cameBack: [], adjusted: [], reset: [], backup: COPY, home: homeOf(),
      };
      await write();
      await answered();
      expect(get().writing).toMatchObject({ state: 'done', result: { outcome: 'done' } });
      expect(service.requests('propose')).toHaveLength(1);
    });

    test('is kept when it is what the person writes', async () => {
      await answered();
      service.answers.write = () => new Promise(() => undefined);
      void write();
      expect(get()).toMatchObject({ writing: { state: 'running' }, suggestion: { state: 'idle' } });
    });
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
