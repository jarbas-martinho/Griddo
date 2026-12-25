import { Button } from '../parts/button';
import { cx } from '../parts/cx';
import { Icon } from '../parts/icon';
import { Details, Note, Sheet } from '../parts/panel';
import { platform } from '../parts/platform';
import { CableScene } from '../scene/cable';
import { sceneOf } from '../scene/link';
import type { DetectedDevice, Home } from '../service/types';
import { countApps } from '../state/draft';
import { go } from '../state/navigation';
import { connect, hasWork, leave, lookAgain, startDemo } from '../state/phone';
import { type Link, useApp, useTexts } from '../state/store';

/** The three things that have to happen, and what to do about the one of now. */
function Checks({ link }: { link: Link }) {
  const { t } = useTexts();
  const { done } = sceneOf(link);
  // What went wrong may be none of these, and it is told above them.
  const now = link.type === 'failed' ? null : done;
  const rows = [
    { name: t('connect.c1'), how: t('connect.w1') },
    { name: t('connect.c2'), how: t('connect.w2') },
    { name: t('connect.c3'), how: t(link.type === 'asking' && !link.asked ? 'connect.w3ask' : 'connect.w3') },
  ];
  return (
    <ol className="checks">
      {rows.map(({ name, how }, index) => (
        <li key={name} className={cx(index < done && 'is-ok', index === now && 'is-now')} aria-current={index === now ? 'step' : undefined}>
          <span className="ck"><Icon name={index < done ? 'check' : 'circle'} size={14} /></span>
          <div><b>{name}<span className="sr">: {t(index < done ? 'g.did' : 'g.todo')}</span></b>{index === now && <span>{how}</span>}</div>
        </li>
      ))}
    </ol>
  );
}

function Devices({ devices }: { devices: DetectedDevice[] }) {
  const { t } = useTexts();
  return (
    <ul className="device-list">
      {devices.map((device) => (
        <li key={device.id}>
          <button type="button" onClick={() => void connect(device)}>
            <Icon name="device-mobile" size={20} />
            <span><b>{device.name ?? 'iPhone'}</b><i>{t(device.connection === 'network' ? 'connect.wifi' : 'connect.usb')}</i></span>
            <Icon name="caret-right" size={14} />
          </button>
        </li>
      ))}
    </ul>
  );
}

function Tips({ open }: { open: boolean }) {
  const { t } = useTexts();
  return (
    <Details key={String(open)} title={t('connect.help')} startOpen={open}>
      <ul className="tips">
        <li>{t('connect.t1')}</li><li>{t('connect.t2')}</li><li>{t('connect.t3')}</li><li>{t(`connect.tos.${platform()}`)}</li>
      </ul>
    </Details>
  );
}

function Facts({ home }: { home: Home }) {
  const { t, size } = useTexts();
  const items = useApp((state) => state.items);
  const condition = useApp((state) => state.condition);
  const { freeBytes: free = null, totalBytes: total = null } = condition ?? {};
  const known = free !== null && total !== null;
  return (
    <>
      <dl className="facts">
        <div><dt>{t('connect.sys')}</dt><dd>iOS {home.device.iosVersion}</dd></div>
        <div><dt>{t('connect.apps')}</dt><dd>{t('connect.appsV', { n: countApps(home.now.layout, items), p: home.now.layout.pages.length })}</dd></div>
        {home.library.length > 0 && <div><dt>{t('connect.lib')}</dt><dd>{t('connect.libV', { n: home.library.length })}</dd></div>}
        {known && <div><dt>{t('connect.free')}</dt><dd>{t('connect.freeV', { f: size(free), t: size(total) })}</dd></div>}
      </dl>
      {known && <p className="small">{t('connect.freeS')}</p>}
    </>
  );
}

/** What to do next, by how far the computer got with the iPhone. */
function Next({ link }: { link: Link }) {
  const { t } = useTexts();
  // The made-up iPhone would take the place of the one that is being arranged.
  const fresh = useApp(({ home }) => home === null);
  const demo = fresh && <Button kind="ghost" onClick={() => void startDemo()}>{t('connect.demo')}</Button>;
  const retry = <Button size="lg" icon="arrow-counter-clockwise" onClick={() => void lookAgain()}>{t('connect.retry')}</Button>;
  switch (link.type) {
    case 'open': return <Button kind="ink" size="lg" icon="archive" onClick={() => { go('copy'); }}>{t('connect.cta')}</Button>;
    case 'opening': return <Button size="lg" disabled><span className="spin" />{t('connect.reading')}</Button>;
    case 'asking': return (
      <Button kind={link.asked ? 'line' : 'ink'} size="lg" icon={link.asked ? 'check' : 'usb'} onClick={() => void connect(link.device)}>
        {t(link.asked ? 'connect.trusted' : 'connect.ask')}
      </Button>
    );
    case 'failed': return <Button size="lg" icon="arrow-counter-clockwise" onClick={() => void lookAgain()}>{t('connect.again')}</Button>;
    case 'choosing': return demo || retry;
    default: return <>{retry}{demo}</>;
  }
}

export function ConnectStep() {
  const texts = useTexts();
  const { t } = texts;
  const link = useApp((state) => state.link);
  const home = useApp((state) => state.home);
  const loses = useApp(hasWork) && link.type === 'choosing';
  const open = link.type === 'open' ? home : null;
  const back = 'device' in link && link.device.id === home?.device.id;
  const problem = link.type === 'searching' || link.type === 'failed' ? link.problem : null;
  // On Linux, nobody answers until the cable goes in: it is how every day starts there, and nothing is wrong.
  const usual = platform() === 'linux' && problem?.code === 'device.serviceUnavailable';
  const title = open ? t('connect.done', { name: open.device.name }) : link.type === 'choosing' ? t('connect.choose') : t('connect.title');
  const lead = home && loses ? t('connect.loses', { name: home.device.name })
    : t(open ? 'connect.doneSub' : link.type === 'choosing' ? 'connect.chooseSub' : 'connect.sub');

  return (
    <>
      <main className="stage"><CableScene {...sceneOf(link)} screens={open?.now ?? null} /></main>
      <Sheet label={t('nav.connect')} title={title} lead={lead} foot={<Next link={link} />}>
        {home && link.type === 'searching' && <Note icon="plugs" tone="warn" title={t('side.lost')}>{t('connect.lostS')}</Note>}
        {back && <Note icon="squares-four">{t('connect.keptS')}</Note>}
        {problem && <Note icon={usual ? 'info' : 'warning'} tone={usual ? 'plain' : link.type === 'failed' ? 'danger' : 'warn'}>{texts.failure(problem)}</Note>}
        {open?.device.connection === 'simulated' && (
          <Note icon="flask" title={t('connect.demoT')}>
            {t('connect.demoS')}
            <div className="row"><Button kind="line" size="sm" onClick={() => void leave()}>{t('connect.leave')}</Button></div>
          </Note>
        )}
        {link.type === 'choosing' ? <Devices devices={link.devices} /> : <Checks link={link} />}
        {open ? <Facts home={open} /> : link.type !== 'choosing' && <Tips open={problem !== null && !usual} />}
      </Sheet>
    </>
  );
}
