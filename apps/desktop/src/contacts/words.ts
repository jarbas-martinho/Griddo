import { isTextKey, type Translator } from '../i18n';
import type { ContactFields, ContactKind, ContactLabel, TipView } from '../service/types';
import { changesOf, type FieldChange, isHalfDay, PERSON, personOf } from '../state/contact-fields';

/** How many changes show in the row of a contact before the rest becomes a number. */
const SOME = 4;

/** Apple has names that it translates on each iPhone. Others were written by somebody, and stay as they are. */
export function labelText({ text, isKnown }: ContactLabel, texts: Translator): string {
  if (!text) return texts.t('ct.label.none');
  const key = `ct.label.${text}`;
  return isKnown && isTextKey(key) ? texts.t(key) : text;
}

const NO_YEAR = /^--(\d\d)-?(\d\d)$/;
const WRITTEN = /^(\d*|-)-\d\d-\d\d$/;
const WHOLE = /^(\d{4})-?(\d\d)-?(\d\d)/;

/** A day as the person writes it. A card may have anything there, and what is not a day shows as it is. */
export function dayText(day: string, language: string): string {
  const write = (year: number, month: string, date: string, options: Intl.DateTimeFormatOptions) =>
    new Intl.DateTimeFormat(language, { day: 'numeric', month: 'long', timeZone: 'UTC', ...options }).format(Date.UTC(year, Number(month) - 1, Number(date)));
  if (isHalfDay(day) && WRITTEN.test(day)) return '…';
  const [, month, date] = NO_YEAR.exec(day) ?? [];
  // Of a leap year, so that the 29th of February is there.
  if (month && date) return write(2000, month, date, {});
  const [, year, inYear, ofMonth] = WHOLE.exec(day) ?? [];
  return year && inYear && ofMonth ? write(Number(year), inYear, ofMonth, { year: 'numeric' }) : day;
}

/** One change, ready to be read. An empty side means that it was not there, or leaves. */
export interface ChangeText { name: string; before: string; after: string }

const KIND_NAMES: readonly string[] = ['phones', 'emails', 'addresses', 'urls', 'dates', 'related', 'social', 'messages'] satisfies ContactKind[];
const isKind = (field: FieldChange['field']): field is ContactKind => KIND_NAMES.includes(field);

export function changeText({ field, label, before, after }: FieldChange, texts: Translator): ChangeText {
  const { t, language } = texts;
  if (field === 'isCompany') {
    const which = (is: string) => t(is === 'true' ? 'ct.f.company' : 'ct.person');
    return { name: t('ct.f.isCompany'), before: which(before), after: which(after) };
  }
  const isDay = field === 'birthday' || field === 'dates';
  const show = (text: string) => (isDay && text ? dayText(text, language) : visible(text));
  if (!isKind(field)) return { name: t(`ct.f.${field}`), before: show(before), after: show(after) };
  const called = label ? labelText(label, texts) : '';
  // With the same value, what changed is what it is called.
  const value = before === after ? `${show(after)} (${called})` : show(after);
  return { name: `${t(`ct.l.${field}`)}, ${called}`, before: show(before), after: value };
}

/** Shows the spaces that are left over, which nobody would see. */
export const visible = (text: string): string => text.replace(/^ +| +$| {2,}/g, (spaces) => '␣'.repeat(spaces.length));

/** What changes in a contact, in the few lines of a list. The parts of a name go together. */
export function shortChanges(before: ContactFields, after: ContactFields, texts: Translator): string[] {
  const { t } = texts;
  const changes = changesOf(before, after).filter(({ field }) => field !== 'isCompany');
  const isOfName = ({ field }: FieldChange) => PERSON.some((part) => part === field);
  const person = personOf(after);
  const lines = changes.filter((change) => !isOfName(change)).map((change) => {
    const { name, before: was, after: now } = changeText(change, texts);
    return now ? t('ct.line', { a: name, b: now }) : t('ct.lineOut', { a: name, b: was });
  });
  if (person && changes.some(isOfName)) lines.unshift(t('ct.line', { a: t('ct.f.name'), b: person }));
  return lines.length > SOME ? [...lines.slice(0, SOME - 1), t('ct.lineMore', { n: lines.length - SOME + 1 })] : lines;
}

/** The first names of a list, and how many more there are. One more alone is worth its own name. */
export function fewOf(names: readonly string[], few: number, { t }: Translator): string {
  return names.length > few + 1 ? `${names.slice(0, few).join(', ')} ${t('ct.more', { n: names.length - few })}` : names.join(', ');
}

/** Why somebody has to look at a suggestion, or where a company was found. */
export function hintOf({ reason, company, isGuess }: TipView, { t }: Translator): string | null {
  if (company) return t(`ct.clue.${company.clue.type}`, { a: company.clue.type === 'word' ? company.clue.word : '' });
  if (isGuess && reason === 'ninthDigit') return t('ct.guess.ninthDigit');
  if (isGuess && reason === 'letters') return t('ct.guess.letters');
  return null;
}
