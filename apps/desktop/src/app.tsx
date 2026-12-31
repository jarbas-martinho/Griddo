import { type ReactNode, useEffect, useLayoutEffect, useRef } from 'react';
import { Ghost } from './board/ghost';
import { Menu } from './board/menu';
import { onQuickClick } from './frame/clicks';
import { onShortcut } from './frame/shortcuts';
import { Side } from './frame/side';
import { Spoken, Toast } from './frame/toast';
import { CleanDialog } from './dialogs/clean';
import { ContactsAiDialog } from './dialogs/contacts-ai';
import { ContactsCompareDialog } from './dialogs/contacts-compare';
import { ContactsLeaveDialog } from './dialogs/contacts-leave';
import { ContactsWriteDialog } from './dialogs/contacts-write';
import { KeyDialog } from './dialogs/key';
import { LicensesDialog } from './dialogs/licenses';
import { SentDialog } from './dialogs/sent';
import { cx } from './parts/cx';
import { openCopies } from './state/copies';
import { say } from './state/messages';
import { type Contacts, type DialogId, get, set, type State, type StepId, useApp } from './state/store';
import { reviewAgain } from './state/write';
import { CleanStep } from './steps/clean';
import { ConnectStep } from './steps/connect';
import { ContactsStep } from './steps/contacts';
import { CopiesStep } from './steps/copies';
import { CopyStep } from './steps/copy';
import { HealthStep } from './steps/health';
import { HelpStep } from './steps/help';
import { PhotosStep } from './steps/photos';
import { ScreensStep } from './steps/screens';
import { SettingsStep } from './steps/settings';
import { UsageStep } from './steps/usage';
import { WriteStep } from './steps/write';

const VIEWS: Record<StepId, ReactNode> = {
  connect: <ConnectStep />, copy: <CopyStep />, usage: <UsageStep />, clean: <CleanStep />, screens: <ScreensStep />, write: <WriteStep />,
  contacts: <ContactsStep />, photos: <PhotosStep />, health: <HealthStep />, copies: <CopiesStep />, settings: <SettingsStep />, help: <HelpStep />,
};
const DIALOGS: Record<DialogId, ReactNode> = {
  key: <KeyDialog />, clean: <CleanDialog />, sent: <SentDialog />, licenses: <LicensesDialog />,
  contactsWrite: <ContactsWriteDialog />, contactsAi: <ContactsAiDialog />, contactsCompare: <ContactsCompareDialog />, contactsLeave: <ContactsLeaveDialog />,
};
/** These have no sheet at the right. */
const FULL: StepId[] = ['settings', 'help'];

/** The language and the colors that the person chose, for the whole page. */
function usePage(): void {
  const { language, theme } = useApp((state) => state.settings);
  useLayoutEffect(() => {
    const { documentElement: page } = document;
    if (language) page.lang = language;
    if (theme === 'system') delete page.dataset.theme;
    else page.dataset.theme = theme;
  }, [language, theme]);
}

const isWaiting = ({ view, running }: Contacts): boolean => running || view === 'door' || view === 'reading';

/** The step where what the person waited for is there: the dates, the suggestion, the contacts or what came of a write. */
const arrivedAt = ({ step, usage, suggestion, writing, contacts }: State): StepId | null =>
  ((step === 'usage' && usage.state === 'check') || (step === 'screens' && suggestion.state === 'ready')
    || (step === 'write' && (writing.state === 'done' || writing.state === 'failed')) || (step === 'contacts' && !isWaiting(contacts)) ? step : null);

/**
 * The keyboard goes to the title of the sheet when the button that was used is gone, and not to the top of the window.
 * Who took it somewhere else in the meantime is told the title. Nothing changes for who has not done anything yet.
 */
function useTitleFocus(step: StepId): void {
  const now = useApp(({ link, usage, clean, suggestion, writing, contacts, maker, photos, health }) => [
    link.type, usage.state, clean.state, clean.listed.length, suggestion.state, writing.state, contacts.view, contacts.reading, contacts.running, contacts.chosen.length,
    maker.view, maker.plan?.fingerprint, photos.doing, photos.result?.folder, health.measuring,
  ].join());
  const arrived = useApp(arrivedAt);
  const before = useRef({ step, arrived });
  useEffect(() => {
    // The title of a step that the person has just gone to is no news.
    const isNews = arrived !== null && before.current.step === step && before.current.arrived === null;
    before.current = { step, arrived };
    const { activeElement } = document;
    const used = !('userActivation' in navigator) || navigator.userActivation.hasBeenActive;
    const title = document.querySelector<HTMLElement>('.sheet-panel h1, .settings h1');
    if (!title || !used || get().dialog) return;
    if (!activeElement || activeElement === document.body) title.focus({ preventScroll: true });
    else if (isNews) say(title.textContent);
  }, [step, now, arrived]);
}

/**
 * What the step of now needs from an iPhone that has just been opened, for the first time or again. The Rust side starts
 * over with each connection, so a yes about something that was read before it no longer counts.
 */
function useArrival(): void {
  const device = useApp(({ link, home }) => (link.type === 'open' ? home?.device.id : undefined));
  useEffect(() => {
    if (device === undefined) return;
    const { step, dialog } = get();
    if (step === 'copies' || step === 'copy') void openCopies();
    if (dialog === 'clean') set({ dialog: null });
    void reviewAgain();
  }, [device]);
}

export function App() {
  const step = useApp((state) => state.step);
  const dialog = useApp((state) => state.dialog);
  const grid = useApp(({ home, about }) => (home ?? about).grid);
  const still = useApp(({ settings }) => settings.reduceMotion);
  usePage();
  useTitleFocus(step);
  useArrival();
  useEffect(() => {
    window.addEventListener('keydown', onShortcut);
    window.addEventListener('mousedown', onQuickClick, true);
    window.addEventListener('click', onQuickClick, true);
    return () => {
      window.removeEventListener('keydown', onShortcut);
      window.removeEventListener('mousedown', onQuickClick, true);
      window.removeEventListener('click', onQuickClick, true);
    };
  }, []);

  const full = FULL.includes(step);
  return (
    <div
      className={cx('app', `step-${step}`, full && 'is-full', still && 'no-motion')}
      style={{ '--cols': grid.columns, '--rows': grid.rows, '--folder-cols': grid.folderColumns, '--folder-rows': grid.folderRows }}
    >
      <Side />
      <div key={step} className={cx('content', full && 'is-full')}>{VIEWS[step]}</div>
      <Menu />
      <Ghost />
      <div id="fly" aria-hidden="true" />
      {dialog && DIALOGS[dialog]}
      <Toast />
      <Spoken />
    </div>
  );
}
