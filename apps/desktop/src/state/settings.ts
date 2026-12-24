import { ask, type ServiceError } from '../service';
import type { AiSettings, Settings } from '../service/types';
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

/** Changes the choices about the AI and learns what is left to set up. */
export async function changeAi(change: Partial<AiSettings>): Promise<void> {
  const { provider } = get().settings.ai;
  if (!await saveSettings({ ai: { ...get().settings.ai, ...change } })) return;
  try {
    const ai = await ask({ type: 'ai' });
    set({ ai, ...(ai.provider === provider ? {} : { models: null }) });
  } catch (problem) {
    complain(problem as ServiceError);
  }
}

/** Asks the provider for its models, which is also the test of the key. */
export async function listModels(): Promise<ServiceError | null> {
  try {
    set({ models: await ask({ type: 'aiModels' }) });
    return null;
  } catch (problem) {
    return problem as ServiceError;
  }
}

/** Takes a key and tests it. Returns what went wrong. A key that the provider refuses is forgotten. */
export async function saveKey(key: string, keep: boolean): Promise<ServiceError | null> {
  const { provider } = get().ai;
  try {
    set({ ai: await ask({ type: 'setAiKey', provider, key: key.trim(), keep }), models: null });
    const problem = await listModels();
    if (problem?.code === 'ai.wrongKey') set({ ai: await ask({ type: 'forgetAiKey', provider }) });
    return problem;
  } catch (problem) {
    return problem as ServiceError;
  }
}

export async function forgetKey(): Promise<void> {
  try {
    set({ ai: await ask({ type: 'forgetAiKey', provider: get().ai.provider }), models: null });
  } catch (problem) {
    complain(problem as ServiceError);
  }
}
