import { type ReactNode, type SubmitEvent, useEffect, useRef, useState } from 'react';
import { Logo } from '../parts/brand';
import { Button } from '../parts/button';
import { Choice, Select, Switch } from '../parts/choice';
import { cx } from '../parts/cx';
import { Icon } from '../parts/icon';
import { Details, Note, Section } from '../parts/panel';
import { Typed } from '../parts/typed';
import type { TextKey } from '../i18n';
import { ask, openCopiesFolder, type ServiceError } from '../service';
import type { AiSettings, CableSettings, ContactSettings, Effort, ModelChoice, PhotoSettings, Protection } from '../service/types';
import { aiPlace } from '../state/ai';
import { changeContacts } from '../state/contacts';
import { rememberHealth } from '../state/health';
import { complain } from '../state/messages';
import { changeAi, saveSettings } from '../state/settings';
import { get, set, useApp, useTexts } from '../state/store';
import { protect } from '../state/usage';
import { ProtectedApps } from './protected-apps';
import { WeekPick } from './week-pick';

/** The kinds of app that Griddo never suggests removing, from the most to the least serious. */
const KINDS: Exclude<Protection, 'chosen'>[] = ['password', 'document', 'bank', 'health', 'message', 'media'];
const EFFORTS: Effort[] = ['low', 'medium', 'high'];
const WAITS: Exclude<keyof CableSettings, 'address'>[] = [
  'detectionSeconds', 'requestSeconds', 'pairingSeconds', 'appsSeconds', 'removalSeconds', 'writeReplySeconds',
];

interface RowProps {
  title: string;
  sub?: ReactNode;
  /** The control goes under the title, with the whole width. */
  under?: boolean;
  children: ReactNode;
}

const Row = ({ title, sub, under, children }: RowProps) => (
  <div className={cx('set-row', under && 'is-stack')}>
    <div><b>{title}</b>{sub && <span>{sub}</span>}</div>
    <div className="set-ctl">{children}</div>
  </div>
);

interface NumberRowProps { title: string; sub?: string; unit: TextKey; value: number; onSave: (value: number) => void }

/** A whole number. The Rust side knows the limits and brings back what goes past them. */
function NumberRow({ title, sub, unit, value, onSave }: NumberRowProps) {
  const { t } = useTexts();
  return (
    <Row title={title} sub={sub}>
      <Typed className="is-number" label={title} value={value} unit={t(unit, { n: value })} onSave={(text) => { if (/^\d+$/.test(text)) onSave(Number(text)); }} />
    </Row>
  );
}

function General() {
  const { t } = useTexts();
  const { language, theme, reduceMotion } = useApp(({ settings }) => settings);
  return (
    <Section title={t('st.general')}>
      <Row title={t('st.lang')}>
        <Choice label={t('st.lang')} value={language ?? 'en-US'} options={[['pt-BR', 'Português'], ['en-US', 'English']]} onPick={(picked) => void saveSettings({ language: picked })} />
      </Row>
      <Row title={t('st.look')}>
        <Choice
          label={t('st.look')} value={theme} options={[['system', t('st.look.system')], ['light', t('st.look.light')], ['dark', t('st.look.dark')]]}
          onPick={(picked) => void saveSettings({ theme: picked })}
        />
      </Row>
      <Row title={t('st.motion')} sub={t('st.motionS')}>
        <Switch label={t('st.motion')} on={reduceMotion} onChange={(on) => void saveSettings({ reduceMotion: on })} />
      </Row>
    </Section>
  );
}

function Ai() {
  const { t } = useTexts();
  const ai = useApp((state) => state.ai);
  const settings = useApp((state) => state.settings.ai);
  const { name, here } = aiPlace(ai, settings);
  const inUse = [ai.model, here ? t('key.local') : null].filter(Boolean).join('. ');
  const started = ai.ready || ai.hasKey;
  return (
    <Section title={t('st.ai')}>
      <Row title={started ? name : t('st.noKey')} sub={ai.ready ? inUse : t(started ? 'st.noModel' : 'st.aiS')}>
        <Button size="sm" icon="key" onClick={() => { set({ dialog: 'key' }); }}>{t(started ? 'g.change' : 'ai.addKey')}</Button>
      </Row>
      <Row title={t('st.effort')} sub={t('st.effortS')}>
        <Choice label={t('st.effort')} value={settings.effort} options={EFFORTS.map((effort) => [effort, t(`st.effort.${effort}`)])} onPick={(effort) => void changeAi({ effort })} />
      </Row>
    </Section>
  );
}

function Suggestions() {
  const { t } = useTexts();
  const organize = useApp(({ settings }) => settings.organize);
  return (
    <Section title={t('st.sug')}>
      <Row title={t('st.keep')} sub={t('st.keepS')}>
        <Switch label={t('st.keep')} on={organize.keepFolders} onChange={(keepFolders) => void saveSettings({ organize: { ...organize, keepFolders } })} />
      </Row>
      <NumberRow
        title={t('st.small')} sub={t('st.smallS')} unit="st.u.apps" value={organize.smallestFolder}
        onSave={(smallestFolder) => void saveSettings({ organize: { ...organize, smallestFolder } })}
      />
    </Section>
  );
}

/** Something on a list that leaves with a click. */
const Leaving = ({ text, label, onClick }: { text: string; label: string; onClick: () => void }) => (
  <button type="button" className="chip" aria-label={label} title={label} onClick={onClick}>{text}<Icon name="x" size={12} /></button>
);

function Words() {
  const { t } = useTexts();
  const words = useApp(({ settings }) => settings.protections.words);
  const [word, setWord] = useState('');
  const input = useRef<HTMLInputElement>(null);
  const keep = (list: string[]) => void saveSettings({ protections: { ...get().settings.protections, words: list } });
  const add = (event: SubmitEvent) => {
    event.preventDefault();
    // Several may come at once, with a comma between them, as in any list.
    const list = [...words];
    for (const typed of word.split(/[,;]/).map((part) => part.trim())) {
      if (typed && !list.some((other) => other.toLocaleLowerCase() === typed.toLocaleLowerCase())) list.push(typed);
    }
    if (list.length > words.length) keep(list);
    setWord('');
    // The button turns off without a word, and would lose the keyboard.
    input.current?.focus();
  };
  return (
    <div className="words">
      {words.length > 0 && (
        <div className="chips">
          {words.map((one) => (
            <Leaving
              key={one} text={one} label={t('st.wordDrop', { a: one })}
              onClick={() => {
                keep(words.filter((other) => other !== one));
                // The button that was used is gone.
                input.current?.focus();
              }}
            />
          ))}
        </div>
      )}
      <form className="row" onSubmit={add}>
        <input ref={input} className="field" type="text" aria-label={t('st.word')} placeholder={t('st.word')} value={word} onChange={(event) => { setWord(event.target.value); }} />
        <Button type="submit" icon="plus" disabled={!word.trim()}>{t('st.wordAdd')}</Button>
      </form>
    </div>
  );
}

function Cleanup() {
  const { t } = useTexts();
  const { cleanup, protections } = useApp(({ settings }) => settings);
  const apps = useApp((state) => state.apps);
  const elsewhere = protections.bundleIds.filter((id) => !apps?.some(({ bundleId }) => bundleId === id));
  return (
    <Section title={t('st.clean')}>
      <Row title={t('st.weeks')}><WeekPick label={t('st.weeks')} /></Row>
      <Row title={t('st.off')} sub={t('st.offS')}>
        <Switch label={t('st.off')} on={cleanup.offloaded} onChange={(offloaded) => void saveSettings({ cleanup: { ...cleanup, offloaded } })} />
      </Row>
      <Row under title={t('st.prot')} sub={t('st.protS')}>
        <ul className="chips" aria-label={t('st.prot')}>
          {KINDS.map((kind) => <li key={kind} className="chip is-still">{t(kind === 'media' ? 'st.media' : `prot.${kind}`)}</li>)}
        </ul>
      </Row>
      {apps && <Row under title={t('st.protMine')}><ProtectedApps label={t('st.protMine')} /></Row>}
      {elsewhere.length > 0 && (
        <Row under title={t('st.protElse')}>
          <div className="chips">
            {elsewhere.map((id) => <Leaving key={id} text={id} label={t('st.unprotect', { a: id })} onClick={() => void protect(id, false)} />)}
          </div>
        </Row>
      )}
      <Row under title={t('st.words')} sub={t('st.wordsS')}><Words /></Row>
    </Section>
  );
}

/** The model that reads the names of people. It may have to be another one, that does not keep what it gets. */
function PeopleModel() {
  const { t } = useTexts();
  const ai = useApp((state) => state.ai);
  const { modelsForPeople } = useApp(({ settings }) => settings.ai);
  const usual = ai.providers.find(({ id }) => id === ai.provider)?.modelForPeople ?? '';
  const [found, setFound] = useState<{ provider: string; models: ModelChoice[] } | null>(null);
  const models = found?.provider === ai.provider ? found.models : [];
  useEffect(() => {
    if (!ai.ready) return undefined;
    let here = true;
    // Without the list, the one of now still shows.
    ask({ type: 'modelsForPeople' }).then((list) => { if (here) setFound({ provider: ai.provider, models: list }); }, () => undefined);
    return () => { here = false; };
  }, [ai.ready, ai.provider]);
  if (!ai.ready) return null;
  const now = modelsForPeople[ai.provider] ?? usual;
  const options = models.map(({ id, name }) => [id, name] as const);
  return (
    <Row title={t('st.people')} sub={t('st.peopleS')}>
      <Select
        label={t('st.people')} value={now} options={options.some(([id]) => id === now) ? options : [[now, now || t('st.peopleNone')], ...options]}
        onPick={(model) => void changeAi({ modelsForPeople: { ...get().settings.ai.modelsForPeople, [ai.provider]: model } })}
      />
    </Row>
  );
}

function ContactRules() {
  const { t, language } = useTexts();
  const { region, areaCode } = useApp(({ settings }) => settings.contacts);
  return (
    <Section title={t('nav.contacts')}>
      <Row title={t('st.region')} sub={t('st.regionS', { a: new Intl.DisplayNames(language, { type: 'region' }).of(region) ?? region })}>
        <Typed className="is-code" label={t('st.region')} value={region} onSave={(text) => void changeContacts({ region: text.toUpperCase() })} />
      </Row>
      <Row title={t('ct.areaCode')} sub={t('st.areaCodeS')}>
        <Typed className="is-code" label={t('ct.areaCode')} value={areaCode} onSave={(text) => void changeContacts({ areaCode: text })} />
      </Row>
      <PeopleModel />
    </Section>
  );
}

function ContactsAdvanced() {
  const { t } = useTexts();
  const contacts = useApp(({ settings }) => settings.contacts);
  // The account that is open was read from the server of now.
  const isOpen = useApp((state) => state.contacts.open !== null || state.contacts.reading);
  const change = (name: Exclude<keyof ContactSettings, 'region' | 'areaCode' | 'address'>) => (value: number) => void changeContacts({ [name]: value });
  return (
    <Section title={t('nav.contacts')}>
      <Row title={t('st.server')} sub={t(isOpen ? 'st.serverOpen' : 'st.serverS')}>
        <Typed className="is-address" label={t('st.server')} disabled={isOpen} value={contacts.address} onSave={(address) => void changeContacts({ address })} />
      </Row>
      <NumberRow title={t('st.accountWait')} unit="st.u.s" value={contacts.timeoutSeconds} onSave={change('timeoutSeconds')} />
      <NumberRow title={t('st.batch')} unit="st.u.contacts" value={contacts.batch} onSave={change('batch')} />
      <NumberRow title={t('st.contactReads')} unit="st.u.reads" value={contacts.reads} onSave={change('reads')} />
      <NumberRow title={t('st.contactWait')} unit="st.u.ms" value={contacts.waitMs} onSave={change('waitMs')} />
    </Section>
  );
}

function Photos() {
  const { t } = useTexts();
  const photos = useApp(({ settings }) => settings.photos);
  const change = (key: keyof PhotoSettings) => (value: number) => void saveSettings({ photos: { ...photos, [key]: value } });
  return (
    <Section title={t('nav.photos')}>
      <NumberRow title={t('st.largeVideo')} unit="st.u.mb" value={photos.largeVideoMb} onSave={change('largeVideoMb')} />
      <NumberRow title={t('st.photoPage')} unit="st.u.photos" value={photos.page} onSave={change('page')} />
    </Section>
  );
}

function Health() {
  const { t } = useTexts();
  const health = useApp(({ settings }) => settings.health);
  return (
    <Section title={t('nav.health')}>
      <Row title={t('hl.keep')} sub={t('st.keepHistoryS')}>
        <Switch label={t('hl.keep')} on={health.keepHistory} onChange={(on) => void rememberHealth(on)} />
      </Row>
      <NumberRow title={t('st.keepDays')} sub={t('st.keepDaysS')} unit="st.u.days" value={health.keepDays} onSave={(keepDays) => void saveSettings({ health: { ...health, keepDays } })} />
    </Section>
  );
}

function Copies() {
  const { t } = useTexts();
  const folder = useApp(({ copies }) => copies.view?.folder);
  return (
    <Section title={t('st.copies')}>
      <Row title={t('st.folder')} sub={folder ? <code>{folder}</code> : t('st.folderS')}>
        <Button size="sm" icon="folder-open" onClick={() => { openCopiesFolder().catch((problem: unknown) => { complain(problem as ServiceError); }); }}>{t('copy.open')}</Button>
      </Row>
    </Section>
  );
}

/** What only somebody with a problem, or with an iPhone out of the ordinary, has to change. */
function Advanced() {
  const { t } = useTexts();
  const { cable, patience, pictures, photos, health, ai } = useApp(({ settings }) => settings);
  const change = (name: keyof AiSettings) => (value: number) => void changeAi({ [name]: value });
  return (
    <section>
      <Details title={t('st.adv')}>
        <p className="small">{t('st.advS')}</p>
        <Section title={t('st.cable')}>
          <Row title={t('st.addr')} sub={t('st.addrS')}>
            <Typed className="is-address" label={t('st.addr')} value={cable.address} onSave={(address) => void saveSettings({ cable: { ...cable, address } })} />
          </Row>
          {WAITS.map((name) => (
            <NumberRow key={name} title={t(`st.t.${name}`)} unit="st.u.s" value={cable[name]} onSave={(value) => void saveSettings({ cable: { ...cable, [name]: value } })} />
          ))}
        </Section>
        <Section title={t('st.check')}>
          <NumberRow title={t('st.reads')} unit="st.u.reads" value={patience.reads} onSave={(reads) => void saveSettings({ patience: { ...patience, reads } })} />
          <NumberRow title={t('st.waitMs')} unit="st.u.ms" value={patience.waitMs} onSave={(waitMs) => void saveSettings({ patience: { ...patience, waitMs } })} />
        </Section>
        <Section title={t('st.pics')}>
          <Row title={t('st.fromIphone')} sub={t('st.fromIphoneS')}>
            <Switch label={t('st.fromIphone')} on={pictures.fromIphone} onChange={(fromIphone) => void saveSettings({ pictures: { ...pictures, fromIphone } })} />
          </Row>
          <NumberRow title={t('st.lookEvery')} unit="st.u.s" value={pictures.lookSeconds} onSave={(lookSeconds) => void saveSettings({ pictures: { ...pictures, lookSeconds } })} />
          <NumberRow title={t('st.side')} unit="st.u.px" value={pictures.longestSide} onSave={(longestSide) => void saveSettings({ pictures: { ...pictures, longestSide } })} />
          <NumberRow title={t('st.most')} unit="st.u.prints" value={pictures.most} onSave={(most) => void saveSettings({ pictures: { ...pictures, most } })} />
        </Section>
        <ContactsAdvanced />
        <Section title={t('st.photoCable')}>
          <NumberRow title={t('st.photoPiece')} unit="st.u.kb" value={photos.pieceKb} onSave={(pieceKb) => void saveSettings({ photos: { ...photos, pieceKb } })} />
          <NumberRow title={t('st.photoPreview')} unit="st.u.mb" value={photos.previewMb} onSave={(previewMb) => void saveSettings({ photos: { ...photos, previewMb } })} />
          <NumberRow title={t('st.healthBatch')} unit="st.u.apps" value={health.batch} onSave={(batch) => void saveSettings({ health: { ...health, batch } })} />
        </Section>
        <Section title={t('st.answer')}>
          <NumberRow title={t('st.tokens')} unit="st.u.tokens" value={ai.maxOutputTokens} onSave={change('maxOutputTokens')} />
          <NumberRow title={t('st.timeout')} unit="st.u.s" value={ai.timeoutSeconds} onSave={change('timeoutSeconds')} />
        </Section>
      </Details>
    </section>
  );
}

export function SettingsStep() {
  const { t } = useTexts();
  const { version, settingsLost } = useApp(({ about }) => about);
  return (
    <main className="stage is-scroll is-full">
      <div className="paper settings">
        <h1 tabIndex={-1}>{t('st.title')}</h1>
        {settingsLost && <Note icon="warning" tone="warn">{t('st.lostS')}</Note>}
        <General /><Ai /><Suggestions /><Cleanup /><ContactRules /><Photos /><Health /><Copies /><Advanced />
        <section className="about">
          <Logo />
          <p>
            {t('app.tagline')} {t('st.aboutS')}<span>{t('st.version', { v: version })}</span>
            <button type="button" className="link" onClick={() => { set({ dialog: 'licenses' }); }}>{t('lic.title')}</button>
          </p>
        </section>
      </div>
    </main>
  );
}
