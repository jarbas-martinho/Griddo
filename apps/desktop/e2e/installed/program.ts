import { execFileSync, spawn } from 'node:child_process';
import { once } from 'node:events';
import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import type { BrowserType, Page } from '@playwright/test';
import { Griddo } from '../support/griddo';
import { expect, test as inBrowser } from '../support/test';

const conf = readFileSync(join(import.meta.dirname, '../../src-tauri/tauri.conf.json'), 'utf8');
const { productName, mainBinaryName } = JSON.parse(conf) as Record<'productName' | 'mainBinaryName', string>;

/** Where the installer leaves it, for the person who ran it. */
const PROGRAM = process.env.GRIDDO_PROGRAM ?? join(process.env.LOCALAPPDATA ?? '', productName, `${mainBinaryName}.exe`);
const PORT = 9222;
const DOOR = `http://127.0.0.1:${PORT}`;
/** The first time, Windows also has to get its browser ready. */
const LONGEST_WAIT = 90_000;

const canEnter = () => fetch(`${DOOR}/json/version`).then(({ ok }) => ok, () => false);

/**
 * Griddo as people have it. WebView2, which shows its page, lets a test in when the environment asks, but not when an
 * administrator runs the program. There, the registry has to ask for the same: see `.github/workflows/installers.yml`.
 */
export class Program {
  readonly #chromium: BrowserType;
  #close = () => Promise.resolve();

  constructor(chromium: BrowserType) {
    this.#chromium = chromium;
  }

  async open(): Promise<Page> {
    const griddo = spawn(PROGRAM, { env: { ...process.env, WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS: `--remote-debugging-port=${PORT}` }, stdio: 'inherit' });
    const end = once(griddo, 'exit');
    this.#close = async () => {
      this.#close = () => Promise.resolve();
      // Without /F, it is the same as the X of the window.
      if (process.platform === 'win32') execFileSync('taskkill', ['/PID', String(griddo.pid)]);
      else griddo.kill();
      await end;
      // The browser behind the page is another program, and the next window would find it half gone.
      await expect.poll(canEnter, { message: 'its browser ended', timeout: LONGEST_WAIT }).toBe(false);
    };

    const seen = (): Promise<boolean | number> => (griddo.exitCode === null ? canEnter() : Promise.resolve(griddo.exitCode));
    await expect.poll(seen, { message: 'the window opened, instead of the program ending with a code', timeout: LONGEST_WAIT }).toBe(true);
    const [context] = (await this.#chromium.connectOverCDP(DOOR)).contexts();
    if (!context) throw new Error('The window has no page.');
    return context.pages()[0] ?? await context.waitForEvent('page');
  }

  /** Closes the window, and waits until the program ends on its own. */
  close = (): Promise<void> => this.#close();
}

export const test = inBrowser.extend<{ program: Program }>({
  program: async ({ playwright }, provide) => {
    const program = new Program(playwright.chromium);
    await provide(program);
    await program.close();
  },
  page: async ({ program }, provide) => { await provide(await program.open()); },
  griddo: async ({ page }, provide) => { await provide(new Griddo(page, '')); },
});

export { expect };
