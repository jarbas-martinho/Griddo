import { Logo } from '../parts/brand';
import { cx } from '../parts/cx';
import { Icon, type IconName } from '../parts/icon';
import type { Translator } from '../i18n';
import { go, isBusy, stepDone } from '../state/navigation';
import { EXTRA, LOOKS, type State, type StepId, STEPS, useApp, useTexts } from '../state/store';
import { isLooking } from '../state/write';

const ICON: Record<StepId, IconName> = {
  connect: 'usb', copy: 'archive', usage: 'clock', clean: 'broom', screens: 'squares-four', write: 'device-mobile',
  contacts: 'address-book', photos: 'images', health: 'gauge', copies: 'arrow-counter-clockwise', settings: 'gear-six', help: 'question',
};

/** What the computer and the iPhone are doing with each other, in two or three words. */
function status(state: State, { t }: Translator): string {
  const { link, home, condition, writing, clean } = state;
  if (writing.state === 'running') return t(isLooking(state) ? 'side.reading' : 'side.writing');
  if (clean.state === 'running') return t('side.removing');
  if (link.type === 'searching') return t('nav.connect');
  if (link.type === 'opening') return t('side.reading');
  if (link.type === 'failed') return t('side.failed');
  if (link.type !== 'open' || !home) return t('side.wait');
  const { connection } = home.device;
  const where = t(connection === 'simulated' ? 'connect.demoT' : connection === 'network' ? 'connect.wifi' : 'connect.usb');
  const battery = condition?.batteryPercent ?? null;
  return battery === null ? where : t('side.on', { a: where, b: battery });
}

/** The iPhone that is on the cable, or what there is in its place. */
function phoneName({ link, home }: State, { t }: Translator): string {
  if (link.type === 'searching') return t(home ? 'side.lost' : 'side.off');
  if (link.type === 'choosing') return t('connect.choose');
  return (link.type === 'open' ? home?.device.name : link.device.name) ?? 'iPhone';
}

function StepButton({ id }: { id: StepId }) {
  const { t } = useTexts();
  const here = useApp(({ step }) => step === id);
  const done = useApp((state) => stepDone(state, id));
  const name = t(`nav.${id}`);
  return (
    <li>
      {/* A narrow window hides the text, and the name has to stay. */}
      <button
        type="button" className={cx('step', here && 'is-here', done && 'is-done')} title={name} aria-label={done ? `${name}, ${t('nav.done')}` : name}
        aria-current={here ? 'step' : undefined} onClick={() => { go(id); }}
      >
        <span className="node">
          <Icon name={ICON[id]} weight={here ? 'fill' : 'bold'} size={17} />
          {done && <i><Icon name="check" size={9} /></i>}
        </span>
        <span className="step-t">{name}</span>
      </button>
    </li>
  );
}

function ExtraButton({ id }: { id: StepId }) {
  const { t } = useTexts();
  const here = useApp(({ step }) => step === id);
  const count = useApp(({ copies }) => (id === 'copies' ? (copies.view?.backups.length ?? 0) : 0));
  const name = t(`nav.${id}`);
  return (
    <li>
      <button
        type="button" className={cx('xtra', here && 'is-here')} title={name} aria-label={count > 0 ? `${name}, ${count}` : name}
        aria-current={here ? 'page' : undefined} onClick={() => { go(id); }}
      >
        <Icon name={ICON[id]} weight={here ? 'fill' : 'bold'} size={17} />
        <span className="step-t">{name}</span>
        {count > 0 && <em>{count}</em>}
      </button>
    </li>
  );
}

/** The cable goes down beside the steps and ends at the iPhone. */
export function Side() {
  const texts = useTexts();
  const { t } = texts;
  const text = useApp((state) => status(state, texts));
  const busy = useApp(isBusy);
  const looking = useApp(isLooking);
  const link = useApp((state) => state.link.type);
  const phone = useApp((state) => phoneName(state, texts));
  return (
    <>
      <div className="brand"><Logo size={26} height={18} /></div>
      <nav
        className={cx('side', link !== 'searching' && 'is-live', link === 'open' && 'is-on', busy && !looking && 'is-down', (link === 'opening' || looking) && 'is-up')}
        aria-label={t('nav.label')}
      >
        <div className="cable" aria-hidden="true">
          <svg className="cable-end" viewBox="0 0 60 62" width="60" height="62"><path d="M14 -2V38a12 12 0 0 0 24 0V31" /></svg>
        </div>
        <ol className="steps">{STEPS.map((id) => <StepButton key={id} id={id} />)}</ol>
        <button type="button" className="device" title={`${phone}, ${text}`} aria-label={`${phone}, ${text}`} onClick={() => { go('connect'); }}>
          <span className="dev-phone"><i /></span>
          <span><b>{phone}</b><i>{text}</i></span>
        </button>
        <ul className="extra is-own" aria-label={t('nav.looks')}>{LOOKS.map((id) => <ExtraButton key={id} id={id} />)}</ul>
        {/* These come from an account, and not through the cable. */}
        <ul className="extra is-own" aria-label={t('nav.account')}><ExtraButton id="contacts" /></ul>
        <span className="grow" />
        <ul className="extra" aria-label={t('nav.more')}>{EXTRA.map((id) => <ExtraButton key={id} id={id} />)}</ul>
      </nav>
    </>
  );
}
