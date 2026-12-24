import { preferredLanguage } from '../i18n';
import { ask } from '../service';
import type { Boot } from './store';

/** Asks for what has to be known before the first screen. */
export async function prepare(): Promise<Boot> {
  const [chosen, { version }, ai] = await Promise.all([ask({ type: 'settings' }), ask({ type: 'about' }), ask({ type: 'ai' })]);
  if (chosen.language) return { settings: chosen, version, ai };
  const settings = { ...chosen, language: preferredLanguage(navigator.languages) };
  // The Rust side names folders and subjects, so it has to know the language too.
  void ask({ type: 'saveSettings', settings }).catch(() => undefined);
  return { settings, version, ai };
}
