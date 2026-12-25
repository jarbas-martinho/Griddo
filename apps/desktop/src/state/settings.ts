import { ask, type ServiceError } from '../service';
import type { AiSettings, AiView, Settings } from '../service/types';
import { reviewApps } from './apps';
import { complain } from './messages';
import { get, set, type State } from './store';
import { oneByOne } from './turns';

const inTurn = oneByOne();
/** What the Rust side has, while newer choices are on their way to it. */
let kept: Settings | undefined;
let onTheWay = 0;

/** Keeps a choice of the person. It shows at once, and goes back when it cannot be kept. */
export async function saveSettings(change: Partial<Settings>): Promise<boolean> {
  const wanted = { ...get().settings, ...change };
  if (!onTheWay) kept = get().settings;
  onTheWay += 1;
  set({ settings: wanted });
  let saved = false;
  try {
    kept = await inTurn(() => ask({ type: 'saveSettings', settings: wanted }));
    saved = true;
  } catch (problem) {
    complain(problem as ServiceError);
  }
  onTheWay -= 1;
  if (!onTheWay) set({ settings: kept });
  // These change what is suggested, or the language of what comes with it.
  if (saved && (change.cleanup ?? change.protections ?? change.language)) await reviewApps().catch(() => undefined);
  return saved;
}

let questions = 0;

/** Shows what the Rust side says about the AI. Each answer may wait for the password manager, so an older one may come last. */
async function learn(question: Promise<AiView>): Promise<void> {
  questions += 1;
  const mine = questions;
  const ai = await question;
  if (mine === questions) set((state) => ({ ai, models: ai.provider === state.ai.provider ? state.models : null }));
}

/** Changes the choices about the AI and learns what is left to set up. Returns whether the choices were kept. */
export async function changeAi(change: Partial<AiSettings>): Promise<boolean> {
  if (!await saveSettings({ ai: { ...get().settings.ai, ...change } })) return false;
  if (change.addresses) set({ models: null });
  try {
    await learn(ask({ type: 'ai' }));
  } catch (problem) {
    complain(problem as ServiceError);
  }
  return true;
}

/** A key belongs to its provider and to the address that the person wrote for it. */
const keyName = ({ settings }: State, provider: string) => [provider, settings.ai.addresses[provider]].join(' ');

/** Whether the key of a provider lasts only until the program closes. */
export const isPassing = (state: State, provider: string): boolean => state.passing.includes(keyName(state, provider));

function markPassing(provider: string, isOne: boolean): void {
  set((state) => {
    const name = keyName(state, provider);
    const others = state.passing.filter((other) => other !== name);
    return { passing: isOne ? [...others, name] : others };
  });
}

/** Asks the provider for its models, which is also the test of the key that is already there. */
export async function listModels(): Promise<ServiceError | null> {
  const { provider } = get().ai;
  try {
    const models = await ask({ type: 'aiModels' });
    if (get().ai.provider === provider) set({ models });
    return null;
  } catch (problem) {
    return problem as ServiceError;
  }
}

/** Tests a key and takes it when it works. Returns what went wrong, and then the one from before stays as it was. */
export async function saveKey(key: string, keep: boolean, isWanted = () => true): Promise<ServiceError | null> {
  const { provider } = get().ai;
  const typed = { provider, key: key.trim() };
  try {
    const models = await ask({ type: 'testAiKey', ...typed });
    // The person may have given up while the provider answered.
    if (!isWanted()) return null;
    await learn(ask({ type: 'setAiKey', ...typed, keep }));
    markPassing(provider, !keep);
    if (get().ai.provider === provider) set({ models });
    return null;
  } catch (problem) {
    return problem as ServiceError;
  }
}

export async function forgetKey(): Promise<void> {
  const { provider } = get().ai;
  try {
    await learn(ask({ type: 'forgetAiKey', provider }));
    markPassing(provider, false);
    set({ models: null });
  } catch (problem) {
    complain(problem as ServiceError);
  }
}
