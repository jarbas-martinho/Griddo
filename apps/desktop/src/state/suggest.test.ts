import { beforeEach, describe, expect, test } from 'vitest';
import type { AiSuggestion, ProposalView } from '../service/types';
import { aftermathOf, AI, COPY, draftOf, fails, failure, FakeService, homeOf, installed, layoutOf, settle, viewOf } from '../test/fake';
import { canEdit } from './draft';
import { toast } from './messages';
import { go } from './navigation';
import { arrive } from './phone';
import { get, patch, set, texts } from './store';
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

test('an app that is about to leave has no place of its own in a suggestion', async () => {
  const wishes = { dock: ['phone'], daily: ['maps'], work: [] };
  patch('wishes', { ...wishes, daily: ['mail', 'maps'] });
  set({ apps: [installed('mail', { suggestion: { type: 'neverUsed' } }), installed('maps')], ai: { ...AI, hasKey: true, ready: true } });
  service.answers.aiPreview = { provider: 'One', address: 'https://one.example', model: 'model-1', instructions: 'Do', text: 'Apps' };
  await showWhatIsSent();
  await suggest();
  await dropSuggestion();
  chooseWho('ai');
  await suggest();
  expect(service.asked.filter((request) => 'wishes' in request)).toMatchObject([
    { type: 'aiPreview', wishes }, { type: 'organize', wishes }, { type: 'aiOrganize', wishes },
  ]);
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
    const problem = failure('write.nothingChanged');
    service.answers.organize = fails(problem.code);
    await suggest();
    expect(get()).toMatchObject({ suggestion: { state: 'failed', problem: { code: problem.code } }, spoken: texts().failure(problem) });
    expect(canEdit(get())).toBe(true);
  });

  test('are seen on the draft, with nothing over it or faded', async () => {
    patch('board', { view: 'now', folder: 'Play#1', renaming: true, picked: ['item:mail'], find: 'ma' });
    await suggest();
    expect(get()).toMatchObject({ suggestion: { state: 'ready' }, board: { view: 'draft', folder: null, renaming: false, picked: [], find: '' } });
  });

  test('are not asked away from the screens', async () => {
    set({ step: 'clean' });
    await suggest();
    expect(service.requests('organize')).toEqual([]);
    expect(get().suggestion.state).toBe('idle');
  });
});

describe('a suggestion', () => {
  test('that is kept stays in the draft, and can still be undone', async () => {
    await suggest();
    keepSuggestion();
    expect(get().suggestion.state).toBe('idle');
    expect(canEdit(get())).toBe(true);
    expect(get().toast).toMatchObject({ text: 'A sugestão virou o seu desenho', action: { label: 'Desfazer' } });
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

  test('still waits when the person chooses who builds the next one', async () => {
    await suggest();
    chooseWho('ai');
    expect(get().suggestion).toMatchObject({ by: 'ai', state: 'ready', before: old });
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

  describe('that is told to stop while it thinks', () => {
    interface Asked { answer: (value: AiSuggestion) => void; refuse: (code: string) => void; done: Promise<void> }
    const start = (): Asked => {
      let [give, take]: [Asked['answer'], Asked['refuse']] = [() => undefined, () => undefined];
      service.answers.aiOrganize = () => new Promise((resolve, reject) => { [give, take] = [resolve, (code) => { reject(failure(code)); }]; });
      const done = suggest();
      return { answer: give, refuse: take, done };
    };

    test('stops at once', async () => {
      const { refuse, done } = start();
      expect(get().suggestion.state).toBe('thinking');
      expect(canEdit(get())).toBe(false);
      stopThinking();
      expect(service.requests('aiCancel')).toHaveLength(1);
      expect(get().suggestion.state).toBe('idle');
      expect(canEdit(get())).toBe(true);
      refuse('ai.cancelled');
      await done;
      expect(get().suggestion).toMatchObject({ state: 'idle', problem: null });
    });

    test('stops when the person chooses the rules', () => {
      start();
      chooseWho('rules');
      expect(service.requests('aiCancel')).toHaveLength(1);
      expect(get().suggestion).toMatchObject({ by: 'rules', state: 'idle' });
    });

    test('has what it answers in spite of that taken back', async () => {
      const { answer: give, done } = start();
      stopThinking();
      give(answer);
      await done;
      expect(service.requests('undo')).toHaveLength(1);
      expect(get()).toMatchObject({ suggestion: { state: 'idle' }, home: { draft: { layout: old } } });
    });

    test('has nothing taken back when its answer changed nothing', async () => {
      const { answer: give, done } = start();
      stopThinking();
      give({ ...answer, draft: draftOf(old, { canUndo: true }) });
      await done;
      expect(service.requests('undo')).toEqual([]);
    });

    test('says nothing about a problem that came after it', async () => {
      const { refuse, done } = start();
      stopThinking();
      refuse('ai.wrongKey');
      await done;
      expect(get().suggestion).toMatchObject({ state: 'idle', problem: null });
    });

    test('leaves the next one alone', async () => {
      const first = start();
      stopThinking();
      const second = start();
      first.refuse('ai.cancelled');
      await first.done;
      expect(get().suggestion.state).toBe('thinking');
      second.answer(answer);
      await second.done;
      expect(service.requests('undo')).toEqual([]);
      expect(get()).toMatchObject({ suggestion: { state: 'ready' }, home: { draft: { layout: tidy } } });
    });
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

    test('is taken back, and what the person arranged is reviewed', async () => {
      expect(service.requests('aiCancel')).toHaveLength(1);
      expect(get().writing.proposal?.fingerprint).toBe('before');
      await answered();
      expect(service.requests('undo')).toHaveLength(1);
      expect(get()).toMatchObject({
        suggestion: { state: 'idle' }, home: { draft: { layout: old } }, writing: { state: 'review', proposal: { fingerprint: 'after' } },
      });
    });

    test('does not take away the result of the write', async () => {
      service.answers.write = { outcome: 'done', differences: [], aftermath: aftermathOf(), backup: COPY, home: homeOf() };
      await write();
      await answered();
      expect(get().writing).toMatchObject({ state: 'done', result: { outcome: 'done' } });
      expect(service.requests('propose')).toHaveLength(1);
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
