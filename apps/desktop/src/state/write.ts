import { ask, type ServiceError } from '../service';
import type { Aftermath, ProposalView, WriteStep } from '../service/types';
import { resumeMeasuring } from './apps';
import { edit, inTurn } from './draft';
import { complain, say } from './messages';
import { byId, see } from './phone';
import { get, patch, set, type State, texts, type Writing } from './store';

/** The iPhone stopped answering while the new screens were on their way, and they may have arrived. */
const UNSURE = 'write.unconfirmed';
/** After these, the iPhone has to be found on the cable again. */
const CUT = ['device.disconnected', UNSURE];

/** Whether the screens may be on the iPhone and nobody looked yet. Until then there is nothing else to say about a write. */
export const isUnconfirmed = ({ writing: { state, problem } }: State): boolean => state === 'failed' && problem?.code === UNSURE;

/** Whether the iPhone is only being read, to find out about those screens. The question stays open until the answer comes. */
export const isLooking = ({ writing: { state, problem } }: State): boolean => state === 'running' && problem?.code === UNSURE;

/** What a write goes through, in words. */
export const STEPS = ['w.s1', 'w.s2', 'w.s3', 'w.s4', 'w.s5'] as const;
/** Which of those the Rust side is at. The comparison comes together with the last read. */
export const AT: Record<WriteStep['type'], 0 | 1 | 2 | 3> = { reading: 0, copying: 1, writing: 2, checking: 3 };

let questions = 0;

/** What the draft would change on the iPhone, or why it cannot be written. Without either, both are the same. */
async function compare(): Promise<Pick<Writing, 'proposal' | 'problem'>> {
  try {
    // A change that is still on its way is part of the draft too.
    const proposal = await inTurn(() => ask({ type: 'propose' }));
    // What comes back is on no screen yet, and it has to be drawn.
    set(({ items }) => ({ items: { ...byId(proposal.comingBack), ...items } }));
    return { proposal, problem: null };
  } catch (error) {
    const problem = error as ServiceError;
    return { proposal: null, problem: problem.code === 'write.nothingChanged' ? null : problem };
  }
}

/** Checks the draft and says what it would change on the iPhone, for the person to say yes or no. */
export async function propose(): Promise<void> {
  questions += 1;
  const mine = questions;
  patch('writing', { state: 'checking', step: null, proposal: null, problem: null, result: null, arrived: null });
  const found = await compare();
  if (mine === questions && get().writing.state === 'checking') patch('writing', { ...found, state: 'review' });
}

/** Proposes again when what is under review is about a draft or a connection that is no longer the one of now. */
export async function reviewAgain(): Promise<void> {
  const { step, writing: { state } } = get();
  if (step === 'write' && (state === 'review' || state === 'checking')) await propose();
}

/** Tells what got in the way. Who watches the cable looks for the iPhone again when it was the connection. */
function stopped(problem: ServiceError): void {
  patch('writing', { state: 'failed', step: null, problem });
  if (CUT.includes(problem.code)) set({ link: { type: 'searching', problem: null } });
  else resumeMeasuring();
}

async function send({ fingerprint }: ProposalView): Promise<void> {
  patch('writing', { state: 'running', step: null, problem: null, result: null, arrived: null, before: get().home?.copy?.id ?? null });
  try {
    const result = await ask({ type: 'write', fingerprint });
    see(result.home);
    patch('writing', ({ written }): Partial<Writing> => ({
      state: 'done', step: null, result, before: result.backup.id, written: written || result.outcome === 'done',
    }));
  } catch (problem) {
    stopped(problem as ServiceError);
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
 * Reads the iPhone after a failure. When nothing had been sent and the change is still the same that the person said yes
 * to, it goes again. Screens that may have arrived never go a second time by themselves: this only looks for them, and
 * what is left to write waits for another yes.
 */
export async function retry(): Promise<void> {
  const { proposal: approved, problem: before } = get().writing;
  const unsure = before?.code === UNSURE;
  patch('writing', { state: 'running', step: { type: 'reading' }, problem: unsure ? before : null });
  try {
    see(await ask({ type: 'refresh' }));
  } catch (error) {
    stopped(unsure ? before : error as ServiceError);
    if (unsure) complain(error as ServiceError);
    return;
  }
  const { proposal, problem } = await compare();
  /** Something of what was sent is there, whatever is left to write. */
  const came = Boolean(get().home?.aftermath);
  const same = proposal !== null && proposal.fingerprint === approved?.fingerprint;
  if (same && !unsure) {
    await send(proposal);
  } else if (proposal ?? problem) {
    // After another change to the draft, what is left to write is not what was sent.
    const arrived = !unsure || problem || !approved ? null : came ? 'part' : 'none';
    patch('writing', { state: 'review', step: null, proposal, problem, result: null, arrived });
    if (arrived) say(texts().t(arrived === 'none' ? 'w.sentNone' : 'w.sentPart'));
  } else {
    // The iPhone may also take longer to show the new screens than Griddo waits for them.
    patch('writing', { state: 'done', step: null, proposal: approved, problem: null, result: null, arrived: came ? 'all' : null, written: true });
  }
}

/** What the iPhone did by itself with the last screens that it got: told by the write, or by the next read when nobody saw its end. */
export const aftermath = ({ writing: { result }, home }: State): Aftermath | null => result?.aftermath ?? home?.aftermath ?? null;

const NONE: string[] = [];
/** The apps that a write took out of the App Library. */
export const cameBack = (state: State): string[] => aftermath(state)?.cameBack ?? NONE;

/** Puts in a folder the apps that came back from the App Library. It is one more change, which needs its own yes. */
export async function groupCameBack(): Promise<void> {
  const items = cameBack(get());
  if (!items.length || !await edit({ type: 'createFolder', name: texts().t('w.backF'), items })) return;
  patch('writing', { grouped: true });
  await propose();
}
