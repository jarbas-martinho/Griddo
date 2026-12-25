import { useState } from 'react';
import type { Root } from 'react-dom/client';
import { App } from './app';
import { preferredLanguage, translator } from './i18n';
import { Logo } from './parts/brand';
import { Button } from './parts/button';
import { toast } from './state/messages';
import { go } from './state/navigation';
import { watchCable } from './state/phone';
import { prepare } from './state/start';
import { get, open, texts } from './state/store';
import { explainRefusedClose, listenToWork } from './state/work';

/** The rest of the program did not answer, so not even the language of the person is known. */
function NotOpened({ onRetry }: { onRetry: () => Promise<void> }) {
  const { t } = translator(preferredLanguage(navigator.languages));
  const [trying, setTrying] = useState(false);
  const retry = async () => {
    setTrying(true);
    await onRetry();
    setTrying(false);
  };
  return (
    <main className="threshold" role="alert">
      <Logo size={34} height={24} />
      <h1>{t('app.failT')}</h1>
      <p className="lead">{t('app.failS')}</p>
      <Button kind="ink" size="lg" icon="arrow-counter-clockwise" disabled={trying} onClick={() => void retry()}>{t('connect.again')}</Button>
    </main>
  );
}

/** The password manager of the system may ask something before it answers. */
const Opening = () => <main className="threshold is-opening" aria-busy="true"><Logo size={34} height={24} /></main>;

/** The person may have protected apps from the cleanup, and has to know that this is gone. */
function tellLostSettings(): void {
  if (!get().about.settingsLost) return;
  const { t } = texts();
  toast(t('st.lost'), { label: t('st.lostGo'), run: () => { go('settings'); } });
}

/** Fills the window. Returns what stops everything that keeps going behind it. */
export async function start(root: Root): Promise<() => void> {
  const going: (() => void)[] = [];
  const attempt = async () => {
    try {
      open(await prepare());
    } catch {
      root.render(<NotOpened onRetry={attempt} />);
      return;
    }
    going.push(listenToWork(), explainRefusedClose(), watchCable());
    root.render(<App />);
    tellLostSettings();
  };
  root.render(<Opening />);
  await attempt();
  return () => { for (const stop of going) stop(); };
}
