import { type ReactNode, useEffect, useState } from 'react';
import type { Translator } from '../i18n';
import { AppIcon, CloudMark } from '../parts/app-icon';
import { Button } from '../parts/button';
import { Switch } from '../parts/choice';
import { Icon, type IconName } from '../parts/icon';
import { Details, Note, Section, Sheet } from '../parts/panel';
import { ServiceError } from '../service';
import type { AppChange, AppHealth, HealthView, KeptHistory, Told } from '../service/types';
import { forgetHealth, isChange, measureHealth, openHealth, rememberHealth, reviewInCleanup, stopHealth } from '../state/health';
import { useApp, useTexts } from '../state/store';
import { SpaceChart } from './health-chart';
import { NeedIphone } from './need-iphone';

/** How many of the ones that grew show before the person asks for the rest. */
const SOME = 6;

/** A value of the iPhone, or why there is none. Nothing missing becomes a zero. */
function told<T, V>(answer: Told<T> | undefined, pick: (value: T) => V | null, write: (value: V) => string, { t }: Translator): string {
  if (!answer) return t('hl.notYet');
  if (answer.type === 'failed') return t('hl.failed');
  if (answer.type === 'notValidated') return t('hl.notValidated');
  const value = pick(answer.value);
  return value === null ? t('hl.notTold') : write(value);
}

const Mark = ({ icon, name, value, note }: { icon: IconName; name: string; value: string; note?: string | null }) => (
  <div className="hl-mark"><dt><Icon name={icon} size={16} />{name}</dt><dd>{value}</dd>{note && <dd className="small">{note}</dd>}</div>
);

function Panel({ view }: { view: HealthView | null }) {
  const texts = useTexts();
  const { t, size } = texts;
  const device = useApp(({ home }) => home?.device);
  const condition = view?.condition;
  const percent = (value: number) => t('hl.percent', { n: value });
  const more = view?.diagnostics;
  return (
    <>
      <dl className="hl-marks">
        <Mark icon="device-mobile" name={t('hl.model')} value={device?.productType ?? t('hl.notYet')} note={device && t('hl.modelA', { b: device.iosVersion })} />
        <Mark icon="battery-high" name={t('hl.charge')} value={told(condition, ({ batteryPercent }) => batteryPercent, percent, texts)} note={t('hl.chargeS')} />
        <Mark icon="database" name={t('hl.total')} value={told(condition, ({ totalBytes }) => totalBytes, size, texts)} />
        <Mark icon="database" name={t('hl.free')} value={told(condition, ({ freeBytes }) => freeBytes, size, texts)} note={t('hl.freeS')} />
      </dl>
      <Details title={t('hl.advanced')}>
        <dl className="facts">
          <div><dt>{t('hl.capacity')}</dt><dd>{told(more, ({ capacityPercent }) => capacityPercent, percent, texts)}</dd></div>
          <div><dt>{t('hl.cycles')}</dt><dd>{told(more, ({ cycles }) => cycles, texts.number, texts)}</dd></div>
          <div><dt>{t('hl.heat')}</dt><dd>{told(more, ({ temperatureTenths }) => temperatureTenths, (tenths) => t('hl.degrees', { a: (tenths / 10).toLocaleString(texts.language) }), texts)}</dd></div>
          <div><dt>{t('hl.charging')}</dt><dd>{told(more, ({ isCharging }) => isCharging, (is) => t(is ? 'hl.yes' : 'hl.no'), texts)}</dd></div>
        </dl>
        <p className="small">{t('hl.advancedS')}</p>
      </Details>
    </>
  );
}

/** What happened to an app, in one or two sentences. The data and the app are told apart. */
function story({ presence, data, app }: AppChange, { t, size }: Translator): string {
  if (presence !== 'stayed') return t(`hl.p.${presence}`);
  const change = (bytes: number | null, up: 'hl.dataUp' | 'hl.appUp', down: 'hl.dataDown' | 'hl.appDown') =>
    (bytes ? t(bytes > 0 ? up : down, { a: size(Math.abs(bytes)) }) : null);
  return [change(data, 'hl.dataUp', 'hl.dataDown'), change(app, 'hl.appUp', 'hl.appDown'), data === null && t('hl.dataUnknown')].filter(Boolean).join(' ');
}

function Growth({ view }: { view: HealthView }) {
  const texts = useTexts();
  const { t, size, stamp } = texts;
  const [all, setAll] = useState(false);
  const { growth, apps } = view;
  if (!growth) return <p className="small">{t(view.complete ? 'hl.firstTime' : 'hl.growthWaits')}</p>;
  const names = new Map(apps.map(({ bundleId, name }) => [bundleId, name]));
  const changes = growth.apps.filter(isChange);
  return (
    <>
      <p className="small">
        {t('hl.since', { a: stamp(growth.since) })}
        {growth.free !== null && growth.free !== 0 && ` ${t(growth.free > 0 ? 'hl.freeUp' : 'hl.freeDown', { a: size(Math.abs(growth.free)) })}`}
      </p>
      {changes.length === 0 ? <p>{t('hl.same')}</p> : (
        <ol className="hl-grew">
          {changes.slice(0, all ? undefined : SOME).map((change) => (
            <li key={change.bundleId}><AppIcon id={change.presence === 'removed' ? null : change.bundleId} /><div><b>{names.get(change.bundleId) ?? change.bundleId}</b><span>{story(change, texts)}</span></div></li>
          ))}
        </ol>
      )}
      {!all && changes.length > SOME && <Button size="sm" onClick={() => { setAll(true); }}>{t('hl.showAll', { n: changes.length })}</Button>}
    </>
  );
}

function sizes({ appBytes, dataBytes, reading }: AppHealth, { t, size }: Translator): [string, string] {
  const app = appBytes === null ? t('hl.notTold') : size(appBytes);
  if (dataBytes !== null) return [app, size(dataBytes)];
  return [app, t(reading === 'waiting' ? 'hl.waiting' : reading === 'failed' ? 'hl.failed' : 'hl.notTold')];
}

function Apps({ view: { apps, measured } }: { view: HealthView }) {
  const texts = useTexts();
  const { t } = texts;
  return (
    <>
      <p className="small">{t('hl.appsS', { i: measured, n: apps.length })}</p>
      <div className="hl-scroll">
        <table className="hl-table">
          <thead><tr><th scope="col">{t('hl.app')}</th><th scope="col">{t('hl.appSize')}</th><th scope="col">{t('hl.dataSize')}</th></tr></thead>
          <tbody>
            {apps.map((app) => {
              const [size, data] = sizes(app, texts);
              return <tr key={app.bundleId}><th scope="row"><span className="hl-app"><AppIcon id={app.bundleId} /><span>{app.name}{app.offloaded && <i><CloudMark /> {t('hl.offloaded')}</i>}</span></span></th><td>{size}</td><td>{data}</td></tr>;
            })}
          </tbody>
        </table>
      </div>
    </>
  );
}

const Part = ({ title, children }: { title: string; children: ReactNode }) => <Section className="hl-part" title={title}>{children}</Section>;

/** The history of one iPhone. Erasing has no way back, so it asks once more. */
function Kept({ kept: { key, count, last }, isThis }: { kept: KeptHistory; isThis: boolean }) {
  const { t, stamp } = useTexts();
  const [sure, setSure] = useState(false);
  // What is being measured is saved when it ends, and would come back right after it was erased.
  const measuring = useApp(({ health }) => health.measuring);
  return (
    <li>
      <b>{t(isThis ? 'hl.this' : 'hl.other')}</b>
      <span>{t('hl.count', { n: count })}{last && `, ${t('hl.last', { a: stamp(last) })}`}</span>
      {sure ? (
        <div className="row"><Button size="sm" kind="danger-line" icon="trash" disabled={measuring} onClick={() => void forgetHealth(key)}>{t('hl.erase')}</Button><Button size="sm" kind="ghost" onClick={() => { setSure(false); }}>{t('g.cancel')}</Button></div>
      ) : <Button size="sm" kind="ghost" icon="trash" disabled={measuring} onClick={() => { setSure(true); }}>{t('hl.forget')}</Button>}
    </li>
  );
}

function History() {
  const { t } = useTexts();
  const history = useApp(({ health }) => health.history);
  const { keepHistory, keepDays } = useApp(({ settings }) => settings.health);
  return (
    <>
      <div className="hl-switch"><b>{t('hl.keep')}</b><Switch label={t('hl.keep')} on={keepHistory} onChange={(on) => void rememberHealth(on)} /></div>
      <p className="small">{t(keepHistory ? 'hl.keepOn' : 'hl.keepOff', { n: keepDays })}</p>
      <Details title={t('hl.whatKept')}><p className="small">{t('hl.whatKeptS')}</p></Details>
      {history && history.kept.length > 0 && <ul className="hl-kept">{history.kept.map((kept) => <Kept key={kept.key} kept={kept} isThis={kept.key === history.this} />)}</ul>}
    </>
  );
}

export function HealthStep() {
  const { t, stamp, failure } = useTexts();
  const { view, history, measuring, stopping, problem } = useApp(({ health }) => health);
  const ready = useApp(({ link }) => link.type === 'open');
  const owner = useApp(({ home }) => home?.device.id);
  useEffect(() => { void openHealth(); }, [owner]);
  return (
    <>
      <main className="stage is-scroll">
        <div className="paper hl-paper">
          <Panel view={view} />
          {view && <Part title={t('hl.grew')}><Growth view={view} /></Part>}
          {view && <Part title={t('hl.space')}><SpaceChart space={history?.space ?? []} /></Part>}
          {view && <Part title={t('hl.apps')}><Apps view={view} /></Part>}
        </div>
      </main>
      <Sheet
        label={t('nav.health')} title={t('hl.title')} lead={t('hl.sub')}
        foot={(
          <>
            {measuring
              ? <Button size="lg" icon="stop-circle" disabled={stopping} onClick={stopHealth}>{t(stopping ? 'ph.stopping' : 'ph.stop')}</Button>
              : <Button size="lg" kind="ink" icon="gauge" disabled={!ready} onClick={() => void measureHealth()}>{t(view ? 'hl.again' : 'hl.go')}</Button>}
            <Button size="lg" kind="ghost" icon="broom" disabled={!ready} onClick={reviewInCleanup}>{t('hl.clean')}</Button>
          </>
        )}
      >
        {!ready && <NeedIphone />}
        {problem && <Note icon="warning" tone="danger" isAnswer>{failure(problem)}</Note>}
        {measuring && <div className="work"><progress aria-label={t('hl.measuring')} value={view?.apps.length ? view.measured / view.apps.length : undefined} /><p>{view?.apps.length ? t('hl.measuringN', { i: view.measured, n: view.apps.length }) : t('hl.measuring')}</p></div>}
        {view && !measuring && <p className="small">{t(view.complete ? 'hl.at' : 'hl.atPart', { a: stamp(view.at) })}</p>}
        {view?.stoppedBy && !measuring && <Note icon="warning" tone="warn" title={t('hl.partT')}>{failure(new ServiceError({ code: view.stoppedBy, detail: '' }))} {t('hl.partS')}</Note>}
        <History />
        <p className="small">{t('hl.cleanS')}</p>
      </Sheet>
    </>
  );
}
