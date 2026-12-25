import type { Translator } from '../i18n';
import type { CleanupApp, Fate, Removed } from '../service/types';
import { say } from './messages';
import { get, patch, texts } from './store';

/** What became of a removal, in words. Nothing is said to be gone, or still there, before it was checked. */
export function outcome({ apps, stoppedBy }: Removed, { t }: Translator): { title: string; lead: string; unsure: boolean } {
  const count = (fate: Fate['type']) => apps.filter((app) => app.fate.type === fate).length;
  const gone = count('removed');
  const n = apps.length - gone;
  const unsure = count('unknown') > 0;
  return {
    unsure,
    title: unsure ? t('clean.unsureT') : t('clean.doneT', { n: gone }),
    lead: !n ? t('clean.doneS')
      : stoppedBy || unsure ? t('clean.brokeS', { n })
        : count('notTried') ? t('clean.stopS', { n }) : t('clean.refusedS', { n }),
  };
}

export function sayOutcome(result: Removed): void {
  const { title, lead } = outcome(result, texts());
  say(`${title}. ${lead}`);
}

/** Says what became of the apps that a removal could not check, once the iPhone is back and its apps were listed again. */
export function settleRemoval(now: CleanupApp[]): void {
  const { clean: { result }, home, link } = get();
  if (!result || result.home || link.type !== 'open') return;
  const fateOf = (id: string): Fate => (now.some(({ bundleId }) => bundleId === id) ? { type: 'stillThere', code: null } : { type: 'removed' });
  const apps = result.apps.map((app) => (app.fate.type === 'unknown' ? { ...app, fate: fateOf(app.bundleId) } : app));
  const settled = { ...result, home, apps };
  patch('clean', { result: settled });
  sayOutcome(settled);
}
