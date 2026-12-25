import { useState } from 'react';
import { MiniDock, MiniScreen } from '../board/mini';
import { cx } from '../parts/cx';
import { Icon, type IconName } from '../parts/icon';
import type { ScreensView } from '../service/types';
import { useTexts } from '../state/store';

export type PhoneState = 'off' | 'locked' | 'trust' | 'on';

const TURNS: { by: number; name: 'prev' | 'next'; icon: IconName }[] = [
  { by: -1, name: 'prev', icon: 'caret-left' }, { by: 1, name: 'next', icon: 'caret-right' },
];

function Locked() {
  const { t, language } = useTexts();
  const [now] = useState(() => new Date());
  const time = now.toLocaleTimeString(language, { hour: 'numeric', minute: '2-digit' }).replace(/\s?[AP]M$/u, '');
  return <div className="ph-lock"><Icon name="lock-simple" weight="fill" size={26} /><b>{time}</b><span>{t('phone.locked')}</span></div>;
}

function AskingToTrust() {
  const { t } = useTexts();
  return (
    <div className="ph-lock is-blur">
      <div className="ph-alert">
        <b>{t('phone.trust')}</b><span>{t('phone.trustSub')}</span>
        <div><i>{t('phone.trustN')}</i><i className="is-main">{t('phone.trustY')}</i></div>
      </div>
      <span className="ph-tap"><Icon name="hand-tap" weight="fill" size={34} /></span>
    </div>
  );
}

function Screens({ screens, arriving }: { screens: ScreensView; arriving: boolean }) {
  const { t } = useTexts();
  const [turned, setTurned] = useState(0);
  const count = screens.layout.pages.length;
  // The screens may become fewer while this one is open.
  const page = Math.min(turned, Math.max(0, count - 1));
  return (
    <>
      <div className="ph-home" key={`${page} ${arriving}`} aria-hidden="true">
        <MiniScreen screens={screens} screen={page} className={arriving ? 'pop' : ''} />
        <div className="ph-dots">{screens.layout.pages.map((_, index) => <i key={index} className={index === page ? 'is-on' : ''} />)}</div>
        <div className="ph-dock"><MiniDock screens={screens} /></div>
      </div>
      {count > 1 && TURNS.map(({ by, name, icon }) => (
        <button
          key={name} type="button" className={`ph-nav is-${name}`} aria-label={t(`phone.${name}`)} title={t(`phone.${name}`)}
          disabled={page + by < 0 || page + by >= count} onClick={() => { setTurned(page + by); }}
        >
          <Icon name={icon} size={16} />
        </button>
      ))}
    </>
  );
}

interface PhoneProps {
  state: PhoneState;
  screens: ScreensView | null;
  /** Whether the icons fall in place one after the other, as they do after being written. */
  arriving?: boolean;
}

/** The iPhone at the end of the cable, in the state that it is in. */
export function Phone({ state, screens, arriving = false }: PhoneProps) {
  const { t } = useTexts();
  return (
    <div className={cx('phone', `ph-${state}`)}>
      <div className="ph-screen">
        <span className="ph-island" />
        {state === 'on' && screens && <Screens screens={screens} arriving={arriving} />}
        {state === 'on' && !screens && <div className="ph-lock" />}
        {state === 'locked' && <Locked />}
        {state === 'trust' && <AskingToTrust />}
        {state === 'off' && <div className="ph-lock"><Icon name="plugs" weight="regular" size={34} /><span>{t('phone.off')}</span></div>}
      </div>
    </div>
  );
}
