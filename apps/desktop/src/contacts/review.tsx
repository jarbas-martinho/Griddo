import { type SubmitEvent, useDeferredValue, useEffect, useId, useMemo, useState } from 'react';
import { Button } from '../parts/button';
import { Choice } from '../parts/choice';
import { Icon } from '../parts/icon';
import { giveFocus } from '../parts/keyboard';
import { Note, Sheet } from '../parts/panel';
import type { ContactsView } from '../service/types';
import { choose, fillCompany, groupsOf, type Groups, isOn, look, planWriting, showTab, takeBack, willChange } from '../state/contacts';
import { TIP_GROUPS, useApp, useTexts } from '../state/store';
import { Account } from './account';
import { PeopleBar, PeopleTable, wantedOf } from './everyone';
import { AskAi, GROUP_ICONS, TipsBar, TipsTable } from './tips';
import { fewOf } from './words';

const SOME = 5;

/** The keyboard goes back to the contact that the person has just left. */
function useWayBack(): void {
  useEffect(() => {
    const back = takeBack();
    if (back === null) return;
    const rows = [...document.querySelectorAll<HTMLElement>('[data-who]')];
    giveFocus(rows.find(({ dataset }) => dataset.who === back));
  }, []);
}

/** Puts the same company in the contacts that are chosen. */
function SameCompany({ open }: { open: ContactsView }) {
  const { t, compare } = useTexts();
  const chosen = useApp(({ contacts }) => contacts.chosen);
  const [company, setCompany] = useState('');
  const id = useId();
  const companies = useMemo(() => [...new Set(open.contacts.map((contact) => wantedOf(contact).company).filter(Boolean))].sort(compare), [open, compare]);
  const n = chosen.length;
  const submit = (event: SubmitEvent) => {
    event.preventDefault();
    if (company.trim()) void fillCompany(company.trim());
  };
  return (
    <Sheet
      label={t('nav.contacts')} title={t('ct.chosen', { n })} lead={t('ct.sameS')}
      foot={(
        <>
          <Button type="submit" form={id} kind="ink" size="lg" disabled={!company.trim()}>{t('ct.fill', { n })}</Button>
          <Button kind="ghost" size="lg" onClick={() => { choose(chosen, false); }}>{t('ct.unchoose')}</Button>
        </>
      )}
    >
      <form id={id} onSubmit={submit}>
        <label className="lbl"><span>{t('ct.f.company')}</span><input className="field" list={`${id}-all`} autoComplete="off" value={company} onChange={({ target }) => { setCompany(target.value); }} /></label>
        <datalist id={`${id}-all`}>{companies.map((name) => <option key={name} value={name} />)}</datalist>
      </form>
      <p className="small">{t('ct.sameNote')}</p>
    </Sheet>
  );
}

/** What was not done, or not understood, and the person has to know. */
function News({ open }: { open: ContactsView }) {
  const texts = useTexts();
  const { t } = texts;
  const lost = useApp(({ contacts }) => contacts.lost);
  return (
    <>
      {lost.length > 0 && <Note icon="warning" tone="warn">{t('ct.lost', { n: lost.length, a: fewOf(lost, SOME, texts) })}</Note>}
      {open.unreadable > 0 && <Note icon="info">{t('ct.unreadable', { n: open.unreadable })}</Note>}
    </>
  );
}

function Decide({ open, groups }: { open: ContactsView; groups: Groups }) {
  const { t } = useTexts();
  const planning = useApp(({ contacts }) => contacts.planning);
  const size = open.contacts.filter(willChange).length;
  const tips = TIP_GROUPS.filter((group) => group !== 'own').flatMap((group) => groups[group]);
  const gains = TIP_GROUPS.map((group) => [group, groups[group].filter(isOn).length] as const).filter(([, n]) => n > 0);
  const doubts = tips.filter((row) => row.tip?.isGuess && !isOn(row)).length;
  return (
    <Sheet
      label={t('nav.contacts')} title={t(tips.length ? 'ct.tipsT' : 'ct.tidyT', { n: tips.length })} lead={t('ct.reviewS', { n: open.contacts.length })}
      foot={<Button kind="ink" size="lg" disabled={!size || planning} onClick={() => void planWriting()}>{t(size ? 'ct.check' : 'ct.checkNone', { n: size })}</Button>}
    >
      <div className="big-num"><b>{size}</b><span>{t('ct.willChangeN', { n: size })}</span></div>
      {gains.length > 0 && <ul className="deltas">{gains.map(([group, n]) => <li key={group}><Icon name={GROUP_ICONS[group]} size={17} /><span>{t(`ct.gain.${group}`, { n })}</span></li>)}</ul>}
      <News open={open} />
      {doubts > 0 && <Note icon="eye">{t('ct.doubts', { n: doubts })}</Note>}
      <Account />
    </Sheet>
  );
}

/** Everything is as it should be: there is only the AI left to ask. */
function Tidy() {
  const { t } = useTexts();
  return <div className="empty"><Icon name="check" size={30} /><h2>{t('ct.tidy')}</h2><p>{t('ct.tidyS')}</p><AskAi /></div>;
}

export function Review({ open }: { open: ContactsView }) {
  const { t, number } = useTexts();
  const { tab, find, chosen } = useApp(({ contacts }) => contacts);
  const groups = useMemo(() => groupsOf(open.contacts), [open]);
  // Typing goes ahead of a long list.
  const wanted = useDeferredValue(find.trim());
  useWayBack();
  const count = TIP_GROUPS.reduce((sum, group) => sum + (group === 'own' ? 0 : groups[group].length), 0);
  const isTidy = tab === 'tips' && !count && !groups.own.length && !open.repeated.length && !open.withoutAreaCode;
  return (
    <>
      <main className="stage is-pad">
        <div className="paper table-paper">
          <header>
            <Choice
              label={t('ct.list')} value={tab} onPick={showTab}
              options={[['tips', <>{t('ct.tips')}<i>{number(count)}</i></>], ['all', <>{t('ct.everyone')}<i>{number(open.contacts.length)}</i></>]]}
            />
            <label className="seek">
              <Icon name="magnifying-glass" size={15} />
              <input className="field" type="search" placeholder={t('ct.find')} aria-label={t('ct.findA')} value={find} onChange={({ target }) => { look(target.value); }} />
            </label>
            {!isTidy && (tab === 'tips' ? <TipsBar groups={groups} find={wanted} /> : <PeopleBar contacts={open.contacts} />)}
          </header>
          {isTidy ? <Tidy /> : tab === 'tips' ? <TipsTable groups={groups} find={wanted} /> : <PeopleTable contacts={open.contacts} find={wanted} />}
        </div>
      </main>
      {tab === 'all' && chosen.length > 0 ? <SameCompany open={open} /> : <Decide open={open} groups={groups} />}
    </>
  );
}
