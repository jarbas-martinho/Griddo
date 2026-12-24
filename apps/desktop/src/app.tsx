import { type ReactNode, useEffect, useLayoutEffect } from 'react';
import { Ghost } from './board/ghost';
import { Menu } from './board/menu';
import { onShortcut } from './frame/shortcuts';
import { Side } from './frame/side';
import { Spoken, Toast } from './frame/toast';
import { CleanDialog } from './dialogs/clean';
import { KeyDialog } from './dialogs/key';
import { SentDialog } from './dialogs/sent';
import { cx } from './parts/cx';
import { type DialogId, get, type StepId, useApp } from './state/store';
import { CleanStep } from './steps/clean';
import { ConnectStep } from './steps/connect';
import { CopiesStep } from './steps/copies';
import { CopyStep } from './steps/copy';
import { HelpStep } from './steps/help';
import { ScreensStep } from './steps/screens';
import { SettingsStep } from './steps/settings';
import { UsageStep } from './steps/usage';
import { WriteStep } from './steps/write';

const VIEWS: Record<StepId, ReactNode> = {
  connect: <ConnectStep />, copy: <CopyStep />, usage: <UsageStep />, clean: <CleanStep />, screens: <ScreensStep />, write: <WriteStep />,
  copies: <CopiesStep />, settings: <SettingsStep />, help: <HelpStep />,
};
const DIALOGS: Record<DialogId, ReactNode> = { key: <KeyDialog />, clean: <CleanDialog />, sent: <SentDialog /> };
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

/**
 * The keyboard goes to the title of the sheet when the button that was used is gone, and not to the top of the window.
 * Nothing changes for who has not done anything yet.
 */
function useTitleFocus(): void {
  const now = useApp(({ step, link, usage, clean, suggestion, writing }) =>
    [step, link.type, usage.state, clean.state, suggestion.state, writing.state].join());
  useEffect(() => {
    const { activeElement } = document;
    const used = !('userActivation' in navigator) || navigator.userActivation.hasBeenActive;
    if (!used || get().dialog || (activeElement && activeElement !== document.body)) return;
    document.querySelector<HTMLElement>('.sheet-panel h1, .settings h1')?.focus({ preventScroll: true });
  }, [now]);
}

export function App() {
  const step = useApp((state) => state.step);
  const dialog = useApp((state) => state.dialog);
  const grid = useApp(({ home, about }) => (home ?? about).grid);
  const still = useApp(({ settings }) => settings.reduceMotion);
  usePage();
  useTitleFocus();
  useEffect(() => {
    window.addEventListener('keydown', onShortcut);
    return () => { window.removeEventListener('keydown', onShortcut); };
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
