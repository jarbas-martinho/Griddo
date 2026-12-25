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
  const [refused, untried] = [count('stillThere'), count('notTried')];
  // The person who stopped has to know about the one that the iPhone refused too.
  const why = [refused && t('clean.refusedS', { n: refused }), untried && t('clean.stopS', { n: untried })].filter(Boolean).join(' ');
  return {
    unsure,
    title: unsure ? t('clean.unsureT') : t('clean.doneT', { n: gone }),
    lead: !n ? t('clean.doneS') : unsure ? t('clean.brokeS', { n }) : stoppedBy ? t('clean.leftS', { n }) : why,
  };
}

export function sayOutcome(result: Removed): void {
  const { title, lead } = outcome(result, texts());
  say(`${title}. ${lead}`);
}

/** Says what became of the apps that a removal could not check, once the apps of the iPhone were listed again. */
export function settleRemoval(now: CleanupApp[]): void {
  const { clean: { result }, home, link } = get();
  if (!result || link.type !== 'open') return;
  const unsure = result.apps.filter(({ fate }) => fate.type === 'unknown');
  const isThere = ({ bundleId }: { bundleId: string }) => now.some((app) => app.bundleId === bundleId);
  if (result.home && unsure.every(isThere)) return;
  // Right after the removal, one that is still there may be on its way out. On an iPhone that had to come back, it stayed.
  const there: Fate = result.home ? { type: 'unknown' } : { type: 'stillThere', code: null };
  const apps = result.apps.map((app) => (unsure.includes(app) ? { ...app, fate: isThere(app) ? there : { type: 'removed' as const } } : app));
  const settled = { ...result, home, apps };
  patch('clean', { result: settled });
  sayOutcome(settled);
}
