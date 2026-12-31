import type { Translator } from '../i18n';
import { Icon } from '../parts/icon';
import { Section } from '../parts/panel';
import type { WidgetCheckView } from '../service/types';
import { useTexts } from '../state/store';

/** What the last read tells about a widget, and what only a look at the iPhone can. */
function story({ position, content, had, has, reordered }: WidgetCheckView, { t }: Translator): string {
  if (position === 'missing') return t('wc.missing');
  return [
    position !== 'confirmed' && t(`wc.p.${position}`),
    had !== has && t('wc.members', { a: had, b: has }),
    reordered && t('wc.reordered'),
    content !== 'kept' && t(`wc.c.${content}`),
  ].filter(Boolean).join(' ');
}

/** What became of each widget after a write. The ones that need a look come one by one, and the others in one line. */
export function WidgetChecks({ checks }: { checks: readonly WidgetCheckView[] }) {
  const texts = useTexts();
  const { t } = texts;
  if (!checks.length) return null;
  const sure = checks.filter(({ confirmed }) => confirmed);
  const others = checks.filter(({ confirmed }) => !confirmed);
  return (
    <Section title={t('wc.title')}>
      <ol className="checks is-tight">
        {sure.length > 0 && (
          <li className="is-ok">
            <span className="ck"><Icon name="check" size={14} /></span>
            <div><b>{t('wc.sure', { n: sure.length })}</b><span>{sure.map(({ name }) => name).join(', ')}</span></div>
          </li>
        )}
        {others.map((check, place) => (
          <li key={check.id ?? place} className={check.position === 'missing' || check.had !== check.has ? 'is-bad' : 'is-now'}>
            <span className="ck"><Icon name={check.position === 'missing' ? 'x' : 'eye'} size={14} /></span>
            <div><b>{check.name}</b><span>{story(check, texts)}</span></div>
          </li>
        ))}
      </ol>
    </Section>
  );
}
