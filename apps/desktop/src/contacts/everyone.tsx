import { memo } from 'react';
import { IconButton } from '../parts/button';
import { Check } from '../parts/choice';
import { cx } from '../parts/cx';
import type { ContactFields, ContactView } from '../service/types';
import { finder, nameOf } from '../state/contact-fields';
import { choose, edit, showWho, willChange } from '../state/contacts';
import { useApp, useTexts, type WhoFilter } from '../state/store';
import { Face } from './face';
import { Head } from './tips';

/** A contact as it would be, if everything that is marked were written now. */
export const wantedOf = (contact: ContactView): ContactFields => (willChange(contact) && contact.after ? contact.after : contact.now);

const WHO: Record<WhoFilter, (fields: ContactFields) => boolean> = {
  all: () => true, withoutCompany: ({ company }) => !company, withCompany: ({ company }) => company !== '', withoutPhone: ({ phones }) => !phones.length,
};
const WHO_IDS = Object.keys(WHO) as WhoFilter[];

const PersonRow = memo(function PersonRow({ contact, on }: { contact: ContactView; on: boolean }) {
  const { t } = useTexts();
  const { id } = contact;
  const fields = wantedOf(contact);
  const name = nameOf(fields) || contact.name;
  const isNew = willChange(contact);
  const about = isNew ? t('ct.willChange') : fields.job;
  return (
    <div role="row" className={cx('tr', 'al', isNew && 'is-new')}>
      <span role="cell"><Check on={on} label={t('ct.choose', { a: name })} onChange={(yes) => { choose([id], yes); }} /></span>
      <span role="cell">
        <button type="button" className="td-app open" data-who={id} aria-label={t('ct.edit', { a: name })} onClick={() => void edit(id)}>
          <Face name={name} /><span className="td-name"><b>{name}</b>{about && <i>{about}</i>}</span>
        </button>
      </span>
      <span role="cell" className="firm-of">{fields.company}</span>
      <span role="cell" className="was">{fields.phones[0]?.value ?? t('ct.noPhone')}</span>
      <span role="cell" className="acts"><IconButton icon="pencil-simple" iconSize={16} tabIndex={-1} aria-hidden="true" label={t('ct.edit', { a: name })} onClick={() => void edit(id)} /></span>
    </div>
  );
});

export function PeopleBar({ contacts }: { contacts: ContactView[] }) {
  const { t } = useTexts();
  const who = useApp((state) => state.contacts.who);
  return (
    <div className="bar">
      <div className="chips" role="group" aria-label={t('ct.show')}>
        {WHO_IDS.map((id) => (
          <button key={id} type="button" className="chip" aria-pressed={who === id} onClick={() => { showWho(id); }}>
            {t(`ct.who.${id}`)}{id !== 'all' && <i>{contacts.filter((contact) => WHO[id](wantedOf(contact))).length}</i>}
          </button>
        ))}
      </div>
    </div>
  );
}

/** Every contact, to be opened or to be chosen for the same company. */
export function PeopleTable({ contacts, find }: { contacts: ContactView[]; find: string }) {
  const { t } = useTexts();
  const { who, chosen } = useApp((state) => state.contacts);
  const has = finder(find);
  const seen = contacts.filter((contact) => WHO[who](wantedOf(contact)) && (!find || has(contact)));
  const marked = new Set(chosen);
  const on = seen.filter(({ id }) => marked.has(id)).length;
  return (
    <div className="table" role="table" aria-label={t('ct.everyone')}>
      <div role="row" className="tr thead al">
        <span role="columnheader">
          <Check on={seen.length > 0 && on === seen.length} mixed={on > 0 && on < seen.length} disabled={!seen.length} label={t('ct.chooseAll')} onChange={(yes) => { choose(seen.map(({ id }) => id), yes); }} />
        </span>
        <Head name={t('ct.h.who')} /><Head name={t('ct.f.company')} /><Head name={t('ct.l.phones')} /><span role="columnheader" />
      </div>
      {seen.map((contact) => <PersonRow key={contact.id} contact={contact} on={marked.has(contact.id)} />)}
      {!seen.length && <p className="nothing">{t('ct.nobody')}</p>}
    </div>
  );
}
