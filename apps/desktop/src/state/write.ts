import { ask, type ServiceError } from '../service';
import type { ProposalView } from '../service/types';
import { resumeMeasuring } from './apps';
import { edit, inTurn } from './draft';
import { byId, see } from './phone';
import { get, patch, set, texts, type Writing } from './store';

let questions = 0;

/** Checks the draft and says what it would change on the iPhone, for the person to say yes or no. */
export async function propose(): Promise<void> {
  questions += 1;
  const mine = questions;
  patch('writing', { state: 'checking', step: null, proposal: null, problem: null, result: null });
  let found: Partial<Writing>;
  try {
    // A change that is still on its way is part of the draft too.
    const proposal = await inTurn(() => ask({ type: 'propose' }));
    // What comes back is on no screen yet, and it has to be drawn.
    set(({ items }) => ({ items: { ...byId(proposal.comingBack), ...items } }));
    found = { proposal };
  } catch (error) {
    const problem = error as ServiceError;
    found = { problem: problem.code === 'write.nothingChanged' ? null : problem };
  }
  if (mine === questions && get().writing.state === 'checking') patch('writing', { ...found, state: 'review' });
}

/** Proposes again when what is under review is about a draft or a connection that is no longer the one of now. */
export async function reviewAgain(): Promise<void> {
  const { step, writing: { state } } = get();
  if (step === 'write' && (state === 'review' || state === 'checking')) await propose();
}

async function send({ fingerprint }: ProposalView): Promise<void> {
  patch('writing', { state: 'running', step: null, problem: null, result: null });
  try {
    const result = await ask({ type: 'write', fingerprint });
    see(result.home);
    patch('writing', ({ written }): Partial<Writing> => ({ state: 'done', step: null, result, written: written || result.outcome === 'done' }));
  } catch (problem) {
    patch('writing', { state: 'failed', step: null, problem: problem as ServiceError });
    resumeMeasuring();
  }
}

/** Writes what the person has just seen and said yes to. */
export async function write(): Promise<void> {
  const { writing: { proposal, state }, suggestion } = get();
  if (!proposal || state !== 'review') return;
  // Who writes a suggestion is keeping it.
  if (suggestion.state === 'ready') patch('suggestion', { state: 'idle' });
  await send(proposal);
}

/**
 * Reads the iPhone after a failure. When the change is still the same that the person said yes to, it goes again.
 * Otherwise, it is up to the person.
 */
export async function retry(): Promise<void> {
  const approved = get().writing.proposal;
  patch('writing', { state: 'running', step: { type: 'reading' }, problem: null });
  try {
    see(await ask({ type: 'refresh' }));
  } catch (problem) {
    patch('writing', { state: 'failed', step: null, problem: problem as ServiceError });
    resumeMeasuring();
    return;
  }
  await propose();
  const { proposal, problem } = get().writing;
  if (problem) return;
  if (!proposal) patch('writing', { state: 'done', written: true });
  else if (proposal.fingerprint === approved?.fingerprint) await send(proposal);
}

/** Puts in a folder the apps that came back from the App Library. It is one more change, which needs its own yes. */
export async function groupCameBack(): Promise<void> {
  const items = get().writing.result?.cameBack ?? [];
  if (!items.length || !await edit({ type: 'createFolder', name: texts().t('w.backF'), items })) return;
  patch('writing', { grouped: true });
  await propose();
}
