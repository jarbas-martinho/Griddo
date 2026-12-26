import { memo, type ReactNode } from 'react';
import { Button, IconButton } from '../parts/button';
import { Check } from '../parts/choice';
import { cx } from '../parts/cx';
import { Icon, type IconName } from '../parts/icon';
import { Typed } from '../parts/typed';
import type { ContactView, RepeatedView, TipView } from '../service/types';
import { changesOf, finder, gained, nameOf } from '../state/contact-fields';
import {
  askAboutAi, changeContacts, compare, dropEdit, edit, FILTERS, filterTips, fold, foldAll, type Groups, isOn, pick, picksOf, type Row, stopAi,
} from '../state/contacts';
import { TIP_GROUPS, type TipFilter, type TipGroup, useApp, useTexts } from '../state/store';
import { Face } from './face';
import { changeText, hintOf, visible } from './words';

/** How many changes of a contact written by hand are named in its row. */
const NAMED = 3;
const FILTER_IDS: readonly TipFilter[] = ['all', 'phones', 'companies', 'names', 'repeated'];
export const GROUP_ICONS: Record<TipGroup, IconName> = {
  own: 'pencil-simple', country: 'phone', ninthDigit: 'phone', areaCode: 'phone', company: 'buildings', name: 'user', repeated: 'copy-simple',
};

/** What a suggestion would leave in the contact. */
function Will({ tip }: { tip: TipView }) {
  if (tip.company) {
    return <>{tip.after && <>{tip.after}<br /></>}<span className="firm"><Icon name="buildings" size={14} /><span className="new">{tip.company.name}</span></span></>;
  }
  if (tip.reason === 'letters' || tip.reason === 'spaces') return tip.after;
  return gained(tip.before, tip.after).map(({ text, isNew }, place) => (isNew ? <span key={place} className="new">{text}</span> : text));
}

/** Everything that the person changed by hand, by name. */
function OwnChanges({ contact: { now, after } }: { contact: ContactView }) {
  const texts = useTexts();
  if (!after) return null;
  const names = [...new Set(changesOf(now, after).map((change) => changeText(change, texts).name))];
  const more = names.length - NAMED;
  return <>{nameOf(after)}<span className="hint">{names.slice(0, NAMED).join('; ')}{more > 0 && ` ${texts.t('ct.more', { n: more })}`}</span></>;
}

const TipRow = memo(function TipRow({ contact, tip }: Row) {
  const texts = useTexts();
  const { t } = texts;
  const { id, name } = contact;
  const on = isOn({ contact, tip });
  const hint = tip && hintOf(tip, texts);
  return (
    <div role="row" className={cx('tr', 'ct', !on && 'is-unsel')}>
      <span role="cell"><Check on={on} label={t('ct.pick', { a: name })} onChange={(yes) => void pick(picksOf([{ contact, tip }]), yes)} /></span>
      <span role="cell" className="td-app"><Face name={name} /><b>{name}</b></span>
      <span role="cell" className="was">{tip ? visible(tip.before) : t('ct.byHand')}</span>
      <span role="cell" className="will">
        {tip ? <Will tip={tip} /> : <OwnChanges contact={contact} />}
        {hint && <span className="hint">{tip.company?.clue.type === 'ai' && <Icon name="sparkle" size={12} />}{hint}</span>}
      </span>
      <span role="cell" className="acts">
        {!tip && <IconButton icon="arrow-u-up-left" iconSize={16} label={t('ct.drop', { a: name })} onClick={() => void dropEdit(id)} />}
        <IconButton icon="pencil-simple" iconSize={16} data-who={id} label={t('ct.edit', { a: name })} onClick={() => void edit(id, tip?.id)} />
      </span>
    </div>
  );
});

interface GroupHeadProps { group: TipGroup; open: boolean; count: string; check?: ReactNode; children?: ReactNode }

function GroupHead({ group, open, count, check, children }: GroupHeadProps) {
  const { t } = useTexts();
  return (
    <div role="row" className={cx('tr', 'tr-group', open && 'is-open')}>
      <span role="cell">{check}</span>
      <div role="cell" aria-colspan={4}>
        <button type="button" className="fold" aria-expanded={open} onClick={() => { fold(group); }}>
          <b><Icon name={GROUP_ICONS[group]} size={17} />{t(`ct.g.${group}`)}</b><em>{count}</em><Icon name="caret-down" size={14} />
        </button>
        <div className="group-in"><p>{t(`ct.g.${group}.s`)}</p>{open && children}</div>
      </div>
    </div>
  );
}

/** Only the person knows from what city the numbers without an area code are. */
function AreaCode() {
  const { t } = useTexts();
  const { areaCode } = useApp(({ settings }) => settings.contacts);
  const missing = useApp(({ contacts }) => contacts.open?.withoutAreaCode ?? 0);
  return (
    <>
      <span className="ddd">
        <span aria-hidden="true">{t('ct.areaCode')}</span>
        <Typed className="is-code" label={t('ct.areaCode')} value={areaCode} onSave={(text) => void changeContacts({ areaCode: text })} />
      </span>
      {missing > 0 && <p>{t('ct.withoutCode', { n: missing })}</p>}
    </>
  );
}

export function AskAi() {
  const { t } = useTexts();
  const ai = useApp(({ contacts }) => contacts.ai);
  if (ai === 'asked') return <p className="after-ai">{t('ct.ai.after')}</p>;
  if (ai === 'asking') return <span className="row"><span className="spin" />{t('ct.ai.asking')} <button type="button" className="link" onClick={stopAi}>{t('g.cancel')}</button></span>;
  return <Button size="sm" icon="sparkle" onClick={() => void askAboutAi()}>{t('ct.ai.cta')}</Button>;
}

function Group({ group, rows, open, hasMore }: { group: Exclude<TipGroup, 'repeated'>; rows: Row[]; open: boolean; hasMore: boolean }) {
  const { t } = useTexts();
  // The ones that are not suggestions yet wait for the area code, or for the AI.
  if (!rows.length && !hasMore) return null;
  const on = rows.filter(isOn).length;
  return (
    <>
      <GroupHead
        group={group} open={open} count={rows.length ? t('ct.marked', { a: on, n: rows.length }) : t('ct.noneYet')}
        check={rows.length > 0 && (
          <Check on={on === rows.length} mixed={on > 0 && on < rows.length} label={t('ct.pickAll', { a: t(`ct.g.${group}`) })} onChange={(yes) => void pick(picksOf(rows), yes)} />
        )}
      >
        {group === 'areaCode' && <AreaCode />}
        {group === 'company' && <AskAi />}
      </GroupHead>
      {open && rows.map(({ contact, tip }) => <TipRow key={`${contact.id} ${tip?.id ?? ''}`} contact={contact} tip={tip} />)}
    </>
  );
}

type Couple = [repeated: RepeatedView, contacts: ContactView[]];

function Repeated({ couples, open }: { couples: Couple[]; open: boolean }) {
  const { t } = useTexts();
  if (!couples.length) return null;
  return (
    <>
      <GroupHead group="repeated" open={open} count={t('ct.groups', { n: couples.length })} />
      {open && couples.map(([repeated, contacts]) => {
        const names = [...new Set(contacts.map(({ name }) => name))];
        const [only] = names;
        return (
          <div key={repeated.contacts.join()} role="row" className="tr rp">
            <span role="cell" />
            <span role="cell" className="td-app">
              <span className="faces">{contacts.slice(0, NAMED).map(({ id, name }) => <Face key={id} name={name} />)}</span>
              <b>{names.length === 1 && only ? t('ct.times', { a: only, n: contacts.length }) : names.join(', ')}</b>
            </span>
            <span role="cell" className="common">{repeated.common.map((what) => t(`ct.same.${what}`)).join(', ')}</span>
            <span role="cell"><Button size="sm" aria-label={t('ct.compareA', { a: names.join(', ') })} onClick={() => { compare(repeated); }}>{t('ct.compare')}</Button></span>
          </div>
        );
      })}
    </>
  );
}

/** What to show of the suggestions, with how many there are of each kind. */
export function TipsBar({ groups, find }: { groups: Groups; find: string }) {
  const { t } = useTexts();
  const filter = useApp(({ contacts }) => contacts.filter);
  const isOpen = useApp(({ contacts }) => contacts.unfolded.length > 0);
  const repeated = useApp(({ contacts }) => contacts.open?.repeated.length ?? 0);
  const count = (id: TipFilter) => FILTERS[id].reduce((sum, group) => sum + (group === 'repeated' ? repeated : groups[group].length), 0);
  return (
    <div className="bar">
      <div className="chips" role="group" aria-label={t('ct.show')}>
        {FILTER_IDS.map((id) => (
          <button key={id} type="button" className="chip" aria-pressed={filter === id} onClick={() => { filterTips(id); }}>{t(`ct.filter.${id}`)}{id !== 'all' && <i>{count(id)}</i>}</button>
        ))}
      </div>
      {filter === 'all' && !find && <button type="button" className="link" onClick={foldAll}>{t(isOpen ? 'ct.foldAll' : 'ct.unfoldAll')}</button>}
    </div>
  );
}

export const Head = ({ name }: { name: string }) => <span role="columnheader" className="th is-still">{name}</span>;

export function TipsTable({ groups, find }: { groups: Groups; find: string }) {
  const { t } = useTexts();
  const { filter, unfolded, open } = useApp(({ contacts }) => contacts);
  if (!open) return null;
  const has = finder(find);
  const isOpen = (group: TipGroup) => find !== '' || unfolded.includes(group);
  const wanted = TIP_GROUPS.filter((group) => FILTERS[filter].includes(group));
  const seen = wanted.map((group) => {
    const rows = find ? groups[group].filter(({ contact }) => has(contact)) : groups[group];
    return { group, rows, hasMore: !find && (group === 'company' || (group === 'areaCode' && open.withoutAreaCode > 0)) };
  });
  const byId = new Map(open.contacts.map((contact) => [contact.id, contact]));
  const couples = !FILTERS[filter].includes('repeated') ? [] : open.repeated
    .map((repeated): Couple => [repeated, repeated.contacts.flatMap((id) => byId.get(id) ?? [])])
    .filter(([, contacts]) => contacts.length > 1 && (!find || contacts.some(has)));
  const isEmpty = !couples.length && seen.every(({ rows, hasMore }) => !rows.length && !hasMore);
  return (
    <div className="table" role="table" aria-label={t('ct.tips')}>
      {seen.some(({ group, rows }) => rows.length > 0 && isOpen(group)) && (
        <div role="row" className="tr thead ct"><span role="columnheader" /><Head name={t('ct.h.who')} /><Head name={t('ct.h.now')} /><Head name={t('ct.h.will')} /><span role="columnheader" /></div>
      )}
      {seen.map(({ group, rows, hasMore }) => <Group key={group} group={group} rows={rows} open={isOpen(group)} hasMore={hasMore} />)}
      <Repeated couples={couples} open={isOpen('repeated')} />
      {isEmpty && <p className="nothing">{t(find ? 'ct.noTip' : 'ct.noTipHere')}</p>}
    </div>
  );
}
