import { type SubmitEvent, useId, useState } from 'react';
import { Button } from '../parts/button';
import { Check } from '../parts/choice';
import { Icon } from '../parts/icon';
import { Details, Note, PathLine, Sheet } from '../parts/panel';
import { platform } from '../parts/platform';
import { openPasswordPage, type ServiceError } from '../service';
import { enter, stopReading } from '../state/contacts';
import { complain } from '../state/messages';
import { useApp, useTexts } from '../state/store';
import { Face } from './face';

/** Nobody has these names or this phone. */
const SAMPLE = { before: 'ANA BEATRIZ PRADO', after: 'Ana Beatriz Prado', old: '(61) 90000-0012', gained: '+55', phone: '61 90000-0012' };

/** What Griddo does with a contact, before it knows any. */
function Sample() {
  const { t } = useTexts();
  return (
    <main className="stage demo">
      <div className="pair" role="img" aria-label={t('ct.demoA')}>
        <div className="vcard is-old"><Face name={SAMPLE.before} /><h2>{SAMPLE.before}</h2><dl><div><dt>{t('ct.label.Mobile')}</dt><dd>{SAMPLE.old}</dd></div></dl></div>
        <Icon name="arrow-right" size={26} />
        <div className="vcard">
          <Face name={SAMPLE.after} /><h2>{SAMPLE.after}</h2>
          <dl><div><dt>{t('ct.label.Mobile')}</dt><dd><span className="new">{SAMPLE.gained}</span> {SAMPLE.phone}</dd></div></dl>
        </div>
      </div>
      <p>{t('ct.demoS')}</p>
    </main>
  );
}

const openPage = () => { openPasswordPage().catch((problem: unknown) => { complain(problem as ServiceError); }); };

function HowTo() {
  const { t } = useTexts();
  return (
    <Details title={t('ct.howT')} startOpen>
      <ol className="howto">
        <li><span>{t('ct.how1')} <button type="button" className="link" onClick={openPage}>account.apple.com</button></span></li>
        <li><span>{t('ct.how2')} <PathLine text={t('ct.howPath')} /></span></li>
        <li><span>{t('ct.how3')}</span></li>
      </ol>
    </Details>
  );
}

/**
 * Where the person enters the account. The password lives only in this form, until the Rust side takes it: whoever
 * mistypes it can correct it, and it never goes to the state of the page.
 */
export function Door() {
  const { t, failure } = useTexts();
  const { door, reading, problem } = useApp(({ contacts }) => contacts);
  const own = useApp(({ settings }) => settings.contacts.address);
  const [another, setAnother] = useState(false);
  const [email, setEmail] = useState('');
  const [password, setPassword] = useState('');
  const [keep, setKeep] = useState(true);
  const id = useId();
  const kept = another ? null : door?.kept;
  const canKeep = door?.canKeep ?? true;
  const ready = door !== null && !reading && (kept !== null || (email.trim() !== '' && password.trim() !== ''));
  const submit = (event: SubmitEvent) => {
    event.preventDefault();
    if (ready) void enter(kept ? null : { email, password }, kept ? true : keep && canKeep);
  };
  return (
    <>
      <Sample />
      <Sheet
        label={t('nav.contacts')} title={t('ct.doorT')} lead={t(kept ? 'ct.doorKept' : 'ct.doorS')}
        foot={(
          <>
            <Button type="submit" form={id} kind="ink" size="lg" disabled={!ready}>{t(reading ? 'ct.entering' : 'ct.enter')}</Button>
            {reading && <Button kind="ghost" size="lg" onClick={stopReading}>{t('g.cancel')}</Button>}
            {!reading && kept && <Button kind="ghost" size="lg" onClick={() => { setAnother(true); }}>{t('ct.another')}</Button>}
          </>
        )}
      >
        {/* The problem goes before the fields: under them, a small window would hide it. */}
        {problem && <Note icon="warning" tone="danger" isAnswer>{failure(problem)}</Note>}
        <form id={id} className="door" onSubmit={submit}>
          {kept
            ? <dl className="facts"><div><dt>{t('ct.account')}</dt><dd>{kept}</dd></div></dl>
            : (
              <>
                <label className="lbl">
                  <span>{t(own ? 'ct.user' : 'ct.email')}</span>
                  <input className="field" type="text" inputMode="email" spellCheck={false} autoComplete="off" value={email} readOnly={reading} onChange={({ target }) => { setEmail(target.value); }} />
                </label>
                <div className="lbl">
                  <span><label htmlFor={`${id}-password`}>{t('ct.password')}</label></span>
                  <input
                    id={`${id}-password`} className="field" type="password" spellCheck={false} autoComplete="off" aria-describedby={`${id}-why`}
                    value={password} readOnly={reading} onChange={({ target }) => { setPassword(target.value); }}
                  />
                  <p className="small" id={`${id}-why`}>{t('ct.passwordS')}</p>
                </div>
                {canKeep
                  ? <Check on={keep} onChange={setKeep} disabled={reading}>{t('ct.keep')}<span className="small">{t(`ct.keep.${platform()}`)}</span></Check>
                  : <p className="small">{t('ct.noVault')}</p>}
              </>
            )}
        </form>
        {!kept && <HowTo />}
      </Sheet>
    </>
  );
}
