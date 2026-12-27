import { type ReactNode, useRef, useState } from 'react';
import { Button, IconButton } from '../parts/button';
import { Check, Select } from '../parts/choice';
import { Icon, type IconName } from '../parts/icon';
import { giveFocus } from '../parts/keyboard';
import { Note, Sheet } from '../parts/panel';
import type { ContactAddress, ContactEntry, ContactFields, ContactKind, ContactView } from '../service/types';
import {
  asCompany, changesOf, dayOf, dayParts, emptyAddress, emptyEntry, type Entry, hasName, isHalfDay, isShown, KINDS, losesSomething, nameOf, NAMES, PLACE, TEXTS,
  type TextField, unfinished, WORK,
} from '../state/contact-fields';
import { fillIn, keepEdit, showContacts } from '../state/contacts';
import { useApp, useTexts } from '../state/store';
import { Face } from './face';
import { changeText, labelText } from './words';

const ICONS: Record<ContactKind, IconName> = {
  phones: 'phone', emails: 'envelope-simple', addresses: 'map-pin', urls: 'globe-simple', dates: 'cake', related: 'users-three', social: 'globe-simple', messages: 'paper-plane-tilt',
};
/** The keyboard that a tablet shows. */
const KEYS: Partial<Record<ContactKind, 'tel' | 'email' | 'url'>> = { phones: 'tel', emails: 'email', urls: 'url' };
const DAYS = Array.from({ length: 31 }, (_, place) => String(place + 1).padStart(2, '0'));
const MONTHS = DAYS.slice(0, 12);

interface DayProps { label: string; value: string; autoFocus: boolean; onChange: (day: string) => void }

/** A day, where the year may be left out. The field of the system for dates always asks for one. */
function Day({ label, value, autoFocus, onChange }: DayProps) {
  const { t, language } = useTexts();
  const parts = dayParts(value);
  const name = new Intl.DateTimeFormat(language, { month: 'long', timeZone: 'UTC' });
  const change = (part: Partial<typeof parts>) => { onChange(dayOf({ ...parts, ...part })); };
  return (
    <span className="day" role="group" aria-label={label}>
      <Select label={t('ct.day')} value={parts.day} options={[['', t('ct.day')], ...DAYS.map((day) => [day, String(Number(day))] as const)]} onPick={(day) => { change({ day }); }} />
      <Select label={t('ct.month')} value={parts.month} options={[['', t('ct.month')], ...MONTHS.map((month) => [month, name.format(Date.UTC(2000, Number(month) - 1, 1))] as const)]} onPick={(month) => { change({ month }); }} />
      <input
        className="field" type="text" inputMode="numeric" maxLength={4} aria-label={t('ct.year')} placeholder={t('ct.year')} autoComplete="off" autoFocus={autoFocus}
        value={parts.year} onChange={({ target }) => { change({ year: target.value.replace(/\D/g, '') }); }}
      />
    </span>
  );
}

const Part = ({ title, icon, children }: { title: string; icon: IconName; children: ReactNode }) => <section><h2><Icon name={icon} size={16} />{title}</h2>{children}</section>;

interface ListProps { kind: ContactKind; fields: ContactFields; labels: string[]; fresh: string | null; onGone: () => void }

/** The phones, the e-mails or another thing that a contact may have many of. */
function List({ kind, fields, labels, fresh, onGone }: ListProps) {
  const texts = useTexts();
  const { t } = texts;
  const entries: Entry[] = fields[kind];
  if (!entries.length) return null;
  const name = t(`ct.l.${kind}`);
  const put = (next: Entry[]) => { fillIn({ [kind]: next }); };
  const change = (place: number, part: Partial<ContactEntry> | Partial<ContactAddress>) => { put(entries.map((entry, index) => (index === place ? { ...entry, ...part } : entry))); };
  return (
    <Part title={name} icon={ICONS[kind]}>
      {entries.map((entry, place) => {
        const { label } = entry;
        const known = labels.map((text) => ({ text, isKnown: true }));
        const all = known.some(({ text }) => text === label.text) ? known : [label, ...known];
        const isFresh = fresh === `${kind} ${String(place)}`;
        const called = `${name} ${String(place + 1)}`;
        return (
          <div key={place} className={'value' in entry ? 'item' : 'item is-place'}>
            <Select
              className="is-field" label={t('ct.kindOf', { a: called })} value={label.text} options={all.map((one) => [one.text, labelText(one, texts)] as const)}
              onPick={(text) => { change(place, { label: all.find((one) => one.text === text) ?? label }); }}
            />
            {!('value' in entry) ? (
              <div className="fields">
                {PLACE.map((part, index) => (
                  <label key={part} className="lbl"><span>{t(`ct.a.${part}`)}</span><input className="field" type="text" autoComplete="off" autoFocus={isFresh && index === 0} value={entry[part]} onChange={({ target }) => { change(place, { [part]: target.value }); }} /></label>
                ))}
              </div>
            ) : kind === 'dates'
              ? <Day label={called} value={entry.value} autoFocus={isFresh} onChange={(value) => { change(place, { value }); }} />
              : <input className="field" type="text" inputMode={KEYS[kind]} spellCheck={false} autoComplete="off" autoFocus={isFresh} aria-label={called} value={entry.value} onChange={({ target }) => { change(place, { value: target.value }); }} />}
            <IconButton icon="minus-circle" iconSize={17} label={t('ct.less', { a: called })} onClick={() => { put(entries.filter((_, index) => index !== place)); onGone(); }} />
          </div>
        );
      })}
    </Part>
  );
}

/** Every change so far, before it goes to the list. */
function Changes({ contact, fields }: { contact: ContactView; fields: ContactFields }) {
  const texts = useTexts();
  const { t } = texts;
  const changes = changesOf(contact.now, fields);
  const odd = unfinished(fields);
  const isNamed = hasName(fields);
  const isHalf = [fields.birthday, ...fields.dates.map(({ value }) => value)].some(isHalfDay);
  return (
    <Sheet
      label={t('nav.contacts')} title={t(changes.length ? 'ct.ed.changes' : 'ct.ed.title')} lead={t(changes.length ? 'ct.ed.changesS' : 'ct.ed.s')}
      foot={(
        <>
          <Button kind="ink" size="lg" disabled={!isNamed || isHalf || (!changes.length && !contact.isEdited)} onClick={() => void keepEdit()}>{t('ct.ed.keep')}</Button>
          <Button kind="ghost" size="lg" onClick={() => { showContacts('review'); }}>{t('g.cancel')}</Button>
        </>
      )}
    >
      {!isNamed && <Note icon="warning" tone="danger">{t('ct.ed.noName')}</Note>}
      {isHalf && <Note icon="warning" tone="danger">{t('ct.ed.halfDay')}</Note>}
      {odd && <Note icon="warning" tone="warn">{t('ct.ed.odd', { a: odd })}</Note>}
      {changes.length > 0 && (
        <ul className="diff">
          {changes.map((change, place) => {
            const { name, before, after } = changeText(change, texts);
            return <li key={place}><b>{name}</b>{before && <del>{before}</del>}{after ? <ins>{after}</ins> : <span>{t('ct.ed.leaves')}</span>}</li>;
          })}
        </ul>
      )}
      {losesSomething(changes) && <Note icon="archive">{t('ct.ed.inCopy')}</Note>}
    </Sheet>
  );
}

/** One contact with everything that it has. */
export function Edit({ contact, fields }: { contact: ContactView; fields: ContactFields }) {
  const { t } = useTexts();
  const labels = useApp(({ contacts }) => contacts.open?.labels) ?? {};
  const [asked, setAsked] = useState<TextField[]>([]);
  /** What the person has just added, which gets the keyboard. */
  const [fresh, setFresh] = useState<string | null>(null);
  const more = useRef<HTMLDivElement>(null);
  const company = useRef<HTMLInputElement>(null);
  const name = nameOf(fields) || contact.name;
  const has = (field: TextField) => isShown(fields, field, asked);
  const ask = (field: TextField) => { setAsked([...asked, field]); setFresh(field); };
  const add = (kind: ContactKind) => {
    const label = { text: labels[kind]?.[0] ?? '', isKnown: labels[kind]?.[0] !== undefined };
    fillIn({ [kind]: [...fields[kind], kind === 'addresses' ? emptyAddress(label) : emptyEntry(label)] });
    setFresh(`${kind} ${String(fields[kind].length)}`);
  };
  const toCompany = (field: 'first' | 'last') => {
    const rest = { ...fields, [field]: '' };
    // With no name left, the contact is the company.
    fillIn({ [field]: '', company: asCompany(fields[field]), isCompany: !rest.first.trim() && !rest.middle.trim() && !rest.last.trim() });
    giveFocus(company.current);
  };
  const text = (field: TextField) => (
    <div key={field} className="with-move">
      <label className="lbl">
        <span>{t(`ct.f.${field}`)}</span>
        <input ref={field === 'company' ? company : undefined} className="field" type="text" autoComplete="off" autoFocus={fresh === field} value={fields[field]} onChange={({ target }) => { fillIn({ [field]: target.value }); }} />
      </label>
      {(field === 'first' || field === 'last') && fields[field].trim() !== '' && !fields.company.trim() && (
        <button type="button" className="link" aria-label={t('ct.toCompanyA', { a: fields[field] })} onClick={() => { toCompany(field); }}>{t('ct.toCompany')}</button>
      )}
    </div>
  );
  return (
    <>
      <main className="stage is-pad">
        <div className="paper form-paper">
          <div className="who-is"><Face name={name} /><div><b>{name}</b><span>{contact.lists.length > 0 && `${t('ct.lists', { a: contact.lists.join(', ') })} `}{t('ct.ed.stays')}</span></div></div>
          <Part title={t('ct.f.name')} icon="user"><div className="fields">{NAMES.filter(has).map(text)}</div></Part>
          <Part title={t('ct.work')} icon="buildings">
            <div className="fields">{WORK.filter(has).map(text)}</div>
            <Check on={fields.isCompany && fields.company.trim() !== ''} disabled={!fields.company.trim()} onChange={(isCompany) => { fillIn({ isCompany }); }}>{t('ct.isCompany')}</Check>
          </Part>
          {KINDS.map((kind) => <List key={kind} kind={kind} fields={fields} labels={labels[kind] ?? []} fresh={fresh} onGone={() => { giveFocus(more.current?.querySelector('button')); }} />)}
          {has('birthday') && <Part title={t('ct.f.birthday')} icon="cake"><Day label={t('ct.f.birthday')} value={fields.birthday} autoFocus={fresh === 'birthday'} onChange={(birthday) => { fillIn({ birthday }); }} /></Part>}
          {has('note') && <Part title={t('ct.f.note')} icon="note-pencil"><textarea className="field" rows={3} aria-label={t('ct.f.note')} autoFocus={fresh === 'note'} value={fields.note} onChange={({ target }) => { fillIn({ note: target.value }); }} /></Part>}
          <Part title={t('ct.add')} icon="plus">
            <div ref={more} className="chips">
              {KINDS.map((kind) => <button key={kind} type="button" className="chip" onClick={() => { add(kind); }}>{t(`ct.l.${kind}`)}</button>)}
              {TEXTS.filter((field) => !has(field)).map((field) => <button key={field} type="button" className="chip" onClick={() => { ask(field); }}>{t(`ct.f.${field}`)}</button>)}
            </div>
          </Part>
        </div>
      </main>
      <Changes contact={contact} fields={fields} />
    </>
  );
}
