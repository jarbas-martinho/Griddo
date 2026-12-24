import { ask, type ServiceError } from '../service';
import type { AiSettings, AiView, Settings } from '../service/types';
import { reviewApps } from './apps';
import { complain } from './messages';
import { get, set } from './store';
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

/** Asks the provider for its models, which is also the test of the key. */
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

/** Takes a key and tests it. Returns what went wrong. A key that the provider refuses is forgotten. */
export async function saveKey(key: string, keep: boolean): Promise<ServiceError | null> {
  const { provider } = get().ai;
  try {
    await learn(ask({ type: 'setAiKey', provider, key: key.trim(), keep }));
    set({ models: null });
    const problem = await listModels();
    if (problem?.code === 'ai.wrongKey') await learn(ask({ type: 'forgetAiKey', provider }));
    return problem;
  } catch (problem) {
    return problem as ServiceError;
  }
}

export async function forgetKey(): Promise<void> {
  try {
    await learn(ask({ type: 'forgetAiKey', provider: get().ai.provider }));
    set({ models: null });
  } catch (problem) {
    complain(problem as ServiceError);
  }
}
