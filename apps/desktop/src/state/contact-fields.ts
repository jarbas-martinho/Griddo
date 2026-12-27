import type { ContactAddress, ContactEntry, ContactFields, ContactKind, ContactLabel, ContactView } from '../service/types';

/** The parts of a name, in the order that they are read. */
export const PERSON = ['prefix', 'first', 'middle', 'last', 'suffix'] as const;
export const NAMES = [...PERSON, 'nickname', 'phoneticFirst', 'phoneticLast'] as const;
export const WORK = ['company', 'job', 'department'] as const;
export const KINDS = ['phones', 'emails', 'addresses', 'urls', 'dates', 'related', 'social', 'messages'] as const satisfies readonly ContactKind[];
export const PLACE = ['street', 'neighborhood', 'city', 'state', 'postalCode', 'country'] as const;
/** The ones that are always there to be filled in. */
const ALWAYS: readonly TextField[] = ['first', 'last', 'company', 'job'];

export type TextField = (typeof NAMES)[number] | (typeof WORK)[number] | 'birthday' | 'note';
/** All of them, in the order of the form. */
export const TEXTS: readonly TextField[] = [...NAMES, ...WORK, 'birthday', 'note'];

export type Entry = ContactEntry | ContactAddress;

export const isShown = (fields: ContactFields, field: TextField, asked: readonly TextField[]): boolean =>
  ALWAYS.includes(field) || asked.includes(field) || fields[field].trim() !== '';

const joined = (parts: readonly string[], between: string) => parts.map((part) => part.trim()).filter(Boolean).join(between);

/** The name of the person, which a company does not have. */
export const personOf = (fields: ContactFields): string => joined(PERSON.map((part) => fields[part]), ' ').replace(/\s+/g, ' ');

/** What to call a contact while it is being filled in. The Rust side does it for the ones that it shows. */
export const nameOf = (fields: ContactFields): string =>
  [personOf(fields), fields.company, fields.nickname, fields.phones[0]?.value, fields.emails[0]?.value].find((name) => name?.trim())?.trim() ?? '';

export const entryText = (entry: Entry): string =>
  ('value' in entry ? entry.value.trim() : joined(PLACE.map((part) => entry[part]), ', '));

const emptyOf = (label: ContactLabel) => ({ line: null, label });
export const emptyEntry = (label: ContactLabel): ContactEntry => ({ ...emptyOf(label), value: '' });
export const emptyAddress = (label: ContactLabel): ContactAddress =>
  ({ ...emptyOf(label), street: '', neighborhood: '', city: '', state: '', postalCode: '', country: '' });

/** One thing that is not the same in two versions of a contact. An empty side means that it was not there, or leaves. */
export interface FieldChange {
  field: TextField | ContactKind | 'isCompany';
  /** What the thing is called now, when there may be many of it. */
  label: ContactLabel | null;
  before: string;
  after: string;
}

const isSameLabel = (one: ContactLabel, other: ContactLabel) => one.text === other.text;
const isSameEntry = (one: Entry, other: Entry) => isSameLabel(one.label, other.label) && entryText(one) === entryText(other);

/** Finds who each entry was before. The ones left without a pair came or went. */
function pairs(before: readonly Entry[], after: readonly Entry[]): [Entry | null, Entry | null][] {
  const left = new Set(before.filter(entryText));
  const found = new Map<Entry, Entry>();
  const match = (is: (was: Entry, now: Entry) => boolean) => {
    for (const now of after) {
      if (found.has(now) || !entryText(now)) continue;
      const was = [...left].find((one) => is(one, now));
      if (!was) continue;
      left.delete(was);
      found.set(now, was);
    }
  };
  // What did not change goes first: the lines of a copy may not be in the same places.
  match(isSameEntry);
  match((was, now) => now.line !== null && was.line === now.line);
  match((was, now) => now.line !== null && isSameLabel(was.label, now.label));
  return [
    ...after.filter(entryText).map((now): [Entry | null, Entry] => [found.get(now) ?? null, now]),
    ...[...left].map((was): [Entry, null] => [was, null]),
  ];
}

/** Everything that is different between two versions of a contact, in the order of the form. */
export function changesOf(before: ContactFields, after: ContactFields): FieldChange[] {
  const texts = TEXTS.filter((field) => before[field] !== after[field])
    .map((field): FieldChange => ({ field, label: null, before: before[field], after: after[field] }));
  const isCompany: FieldChange[] = before.isCompany === after.isCompany ? []
    : [{ field: 'isCompany', label: null, before: String(before.isCompany), after: String(after.isCompany) }];
  const lists = KINDS.flatMap((kind) => pairs(before[kind], after[kind])
    .filter(([was, now]) => !was || !now || !isSameEntry(was, now))
    .map(([was, now]): FieldChange => ({
      field: kind, label: (now ?? was)?.label ?? null, before: was ? entryText(was) : '', after: now ? entryText(now) : '',
    })));
  return [...texts, ...isCompany, ...lists];
}

/** Whether something leaves the contact, and will only be in the copy. The parts of a name go from one to another. */
export const losesSomething = (changes: readonly FieldChange[]): boolean =>
  changes.some(({ field, before, after }) => before.trim() !== '' && after.trim() === '' && !PERSON.some((part) => part === field));

/** Without any of these, nobody would find the contact later. */
export const hasName = ({ first, middle, last, company }: ContactFields): boolean => joined([first, middle, last, company], '') !== '';

const FEWEST_DIGITS = 3;
/** The first thing that looks unfinished. It is only a warning: the person may know better. */
export function unfinished({ emails, phones }: ContactFields): string | null {
  const email = emails.find(({ value }) => value.trim() && !/^\S+@\S+\.\S+$/.test(value.trim()));
  const phone = phones.find(({ value }) => value.trim() && value.replace(/\D/g, '').length < FEWEST_DIGITS);
  return (email ?? phone)?.value.trim() ?? null;
}

/** Cuts what is around a company written in a name, such as a dash or the parentheses. */
export const asCompany = (text: string): string => text.replace(/^[\s(/|-]+|[\s)]+$/g, '').replace(/\s+/g, ' ');

/** Splits a phone into what it gained and what it had. Only digits count, and they are the same from the end. */
export function gained(before: string, after: string): { text: string; isNew: boolean }[] {
  const old = before.replace(/\D/g, '');
  let left = old.length;
  const signs = Array.from(after).reverse().map((sign) => {
    if (!/\d/.test(sign)) return { sign, isNew: null };
    if (left > 0 && old[left - 1] === sign) {
      left -= 1;
      return { sign, isNew: false };
    }
    return { sign, isNew: true };
  }).reverse();
  const parts: { text: string; isNew: boolean }[] = [];
  signs.forEach(({ sign, isNew }, place) => {
    const last = parts.at(-1);
    // What is between two numbers goes with them only when both are new.
    const next = signs.slice(place).find((one) => one.isNew !== null)?.isNew ?? false;
    const is = isNew ?? (next && (last?.isNew ?? true));
    if (last?.isNew === is) last.text += sign;
    else parts.push({ text: sign, isNew: is });
  });
  return parts;
}

const plain = (text: string) => text.normalize('NFD').replace(/\p{M}/gu, '').toLowerCase();
const words = new WeakMap<ContactView, string>();

/** What finds a contact: names, company, job, phones and e-mails, as they are and as they would be. */
function wordsOf(contact: ContactView): string {
  const known = words.get(contact);
  if (known !== undefined) return known;
  const all = [contact.now, ...(contact.after ? [contact.after] : [])].flatMap((fields) => [
    personOf(fields), fields.nickname, fields.company, fields.job, ...fields.phones.map(({ value }) => value), ...fields.emails.map(({ value }) => value),
  ]);
  // Who types only the digits of a phone finds it too.
  const digits = contact.now.phones.map(({ value }) => value.replace(/\D/g, ''));
  const text = plain([contact.name, ...all, ...contact.tips.map(({ after }) => after), ...digits].join('\n'));
  words.set(contact, text);
  return text;
}

/** Tells whether a contact has what the person looks for, without caring for accents or capitals. */
export function finder(find: string): (contact: ContactView) => boolean {
  const wanted = plain(find.trim());
  return (contact) => wordsOf(contact).includes(wanted);
}

/** The three parts of a day, as they are filled in. The year may be left out. */
export interface DayParts { year: string; month: string; day: string }

export function dayParts(text: string): DayParts {
  const [, year = '', month = '', day = ''] = /^(\d*|-)-(\d\d)-(\d\d)$/.exec(text) ?? [];
  const known = (part: string) => (part === '00' ? '' : part);
  return { year: year === '-' ? '' : year, month: known(month), day: known(day) };
}

export const dayOf = ({ year, month, day }: DayParts): string => (year || month || day ? `${year || '-'}-${month || '00'}-${day || '00'}` : '');

const YEAR_DIGITS = 4;
/** Whether something is missing in a day that the person started to fill in. */
export function isHalfDay(text: string): boolean {
  const { year, month, day } = dayParts(text);
  return text !== '' && (!month || !day || (year !== '' && year.length !== YEAR_DIGITS));
}
