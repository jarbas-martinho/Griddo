import { platform } from '../parts/platform';
import type { ServiceError } from '../service';
import type { Language, LastUse } from '../service/types';
import enUS from './en-US.json';
import { format, type Values } from './format';
import ptBR from './pt-BR.json';

export type TextKey = keyof typeof ptBR;

const TEXTS: Record<Language, Record<TextKey, string>> = { 'pt-BR': ptBR, 'en-US': enUS };

/** Whether there is a text with this name, for the names that come from outside. */
export const isTextKey = (key: string): key is TextKey => Object.hasOwn(ptBR, key);

/** Writes everything that depends on the language. */
export interface Translator {
  readonly language: Language;
  readonly t: (key: TextKey, values?: Values) => string;
  readonly number: (value: number) => string;
  /** Storage, in the units that the iPhone shows. */
  readonly size: (bytes: number) => string;
  /** The moment of a copy. */
  readonly stamp: (moment: string, now?: Date) => string;
  /** How long ago an app was opened. */
  readonly ago: (use: LastUse | null, today?: Date) => string;
  readonly failure: (problem: ServiceError) => string;
  readonly compare: (one: string, other: string) => number;
}

const DAY = 24 * 60 * 60 * 1000;
/** From this many bytes on, one decimal place already rounds to a whole unit of the next one. */
const GIGABYTE = 999_500_000;
const MEGABYTE = 999_500;

function create(language: Language): Translator {
  const texts = TEXTS[language];
  const t = (key: TextKey, values: Values = {}) => format(texts[key], values, language);

  const unit = (name: string, maximumFractionDigits: number) =>
    new Intl.NumberFormat(language, { style: 'unit', unit: name, unitDisplay: 'short', maximumFractionDigits });
  const gigabytes = unit('gigabyte', 1);
  const megabytes = unit('megabyte', 0);
  const fewMegabytes = unit('megabyte', 1);
  const names = new Intl.Collator(language, { numeric: true });
  const parts = new Intl.DateTimeFormat(language, { day: 'numeric', month: 'short', hour: '2-digit', minute: '2-digit' });
  const time = new Intl.DateTimeFormat(language, { hour: language === 'pt-BR' ? '2-digit' : 'numeric', minute: '2-digit' });

  return {
    language,
    t,
    number: (value) => value.toLocaleString(language),
    size(bytes) {
      if (bytes >= GIGABYTE) return gigabytes.format(bytes / 1e9);
      if (bytes >= 1e7) return megabytes.format(bytes / 1e6);
      if (bytes >= MEGABYTE) return fewMegabytes.format(bytes / 1e6);
      // The system calls it "kB", and the iPhone writes "KB".
      return `${Math.round(bytes / 1000).toLocaleString(language)} KB`;
    },
    stamp(moment, now = new Date()) {
      const date = new Date(moment);
      const part = (type: string) => parts.formatToParts(date).find((found) => found.type === type)?.value ?? '';
      const month = part('month').replace('.', '');
      const day = language === 'pt-BR' ? `${part('day')} ${month}` : `${month} ${part('day')}`;
      const year = date.getFullYear() === now.getFullYear() ? '' : ` ${String(date.getFullYear())}`;
      return `${day}${year}, ${time.format(date)}`;
    },
    ago(use, today = new Date()) {
      if (!use) return t('d.none');
      if (use.type === 'never') return t('d.never');
      const [year = 0, month = 1, day = 1] = use.date.split('-').map(Number);
      // Both at noon in the same time zone, so that the hour of the summer time does not count.
      const from = Date.UTC(year, month - 1, day);
      const days = Math.round((Date.UTC(today.getFullYear(), today.getMonth(), today.getDate()) - from) / DAY);
      if (days <= 0) return t('d.today');
      if (days === 1) return t('d.yest');
      if (days < 21) return t('d.days', { n: days });
      if (days < 60) return t('d.weeks', { n: Math.floor(days / 7) });
      if (days <= 365) return t('d.months', { n: Math.floor(days / 30) });
      return t('d.years');
    },
    failure({ code }) {
      // Some mean something else on one system.
      const key = [`fail.${code}.${platform()}`, `fail.${code}`].find((one) => one in texts);
      return key ? t(key as TextKey) : t('fail.unknown', { code });
    },
    compare: names.compare,
  };
}

const translators: Record<Language, Translator> = { 'pt-BR': create('pt-BR'), 'en-US': create('en-US') };

export const translator = (language: Language): Translator => translators[language];

/** The first language of the system that Griddo speaks, or English. */
export function preferredLanguage(languages: readonly string[]): Language {
  for (const language of languages) {
    if (/^pt\b/i.test(language)) return 'pt-BR';
    if (/^en\b/i.test(language)) return 'en-US';
  }
  return 'en-US';
}
