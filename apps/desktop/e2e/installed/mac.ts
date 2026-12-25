import { type ChildProcess, execFileSync, spawn } from 'node:child_process';
import { once } from 'node:events';
import { mkdirSync, readFileSync } from 'node:fs';
import { join } from 'node:path';
import { createInterface, type Interface } from 'node:readline';
import { expect, test as plain } from '@playwright/test';
import type { TextKey } from '../../src/i18n';
import type { Values } from '../../src/i18n/format';
import type { Language } from '../../src/service/types';
import { textOf } from '../support/texts';

const conf = readFileSync(join(import.meta.dirname, '../../src-tauri/tauri.conf.json'), 'utf8');
const { productName, mainBinaryName } = JSON.parse(conf) as Record<'productName' | 'mainBinaryName', string>;
const PROGRAM = process.env.GRIDDO_PROGRAM ?? `/Applications/${productName}.app`;
/** What fits in the log and still can be read. */
const PICTURE_WIDTH = 1000;

/** Something in the window, as the system tells it to a screen reader. */
interface Thing { number: number; role: string; subrole: string; name: string; value: number | null; enabled: boolean }
type Answer = { things?: Thing[]; problem?: string };

/** What each thing is called here, and there. A button that stays pressed is a check box for macOS. */
const ROLES = {
  button: ['AXButton', 'AXPopUpButton'], checkbox: ['AXCheckBox'], radio: ['AXRadioButton'], heading: ['AXHeading'],
} as const;
type Role = keyof typeof ROLES;

const oneLine = (words: string) => words.replaceAll(/\s+/g, ' ').trim();

/** Griddo as people have it on a Mac. Its browser lets no test in, so this one sees and uses what a screen reader would. */
export class Mac {
  language: Language = 'en-US';
  readonly #reader: ChildProcess;
  readonly #lines: Interface;
  #end: Promise<unknown> = Promise.resolve();

  constructor(reader: string) {
    this.#reader = spawn(reader, { stdio: ['pipe', 'pipe', 'inherit'] });
    if (!this.#reader.stdout) throw new Error('The reader has no answers.');
    this.#lines = createInterface(this.#reader.stdout);
  }

  t = (key: TextKey, values?: Values): string => textOf(this.language, key, values);

  async #ask(request: { read: number } | { press: number }): Promise<Thing[]> {
    const answer = once(this.#lines, 'line');
    this.#reader.stdin?.write(`${JSON.stringify(request)}\n`);
    const { things = [], problem } = JSON.parse(String((await answer)[0])) as Answer;
    if (problem) throw new Error(problem);
    return things;
  }

  /** Opens it as the Finder does. */
  async open(): Promise<void> {
    this.#end = once(spawn('open', ['-W', PROGRAM], { stdio: 'inherit' }), 'exit');
    await expect.poll(() => this.#process(), { message: 'the program started' }).not.toBeNull();
  }

  #process(): number | null {
    try {
      return Number(execFileSync('pgrep', ['-x', mainBinaryName], { encoding: 'utf8' }).trim().split('\n')[0]);
    } catch {
      return null;
    }
  }

  /** Everything in the window now. */
  async things(): Promise<Thing[]> {
    const process = this.#process();
    if (process === null) throw new Error('The program ended.');
    return this.#ask({ read: process });
  }

  async #find(role: Role, name: string | RegExp): Promise<Thing | undefined> {
    const isIt = (words: string) => (typeof name === 'string' ? words === oneLine(name) : name.test(words));
    return (await this.things()).find((thing) => (ROLES[role] as readonly string[]).includes(thing.role) && isIt(oneLine(thing.name)));
  }

  async sees(role: Role, name: string | RegExp): Promise<void> {
    await expect.poll(async () => Boolean(await this.#find(role, name)), { message: `there is a ${role}: ${String(name)}` }).toBe(true);
  }

  async titled(key: TextKey, values?: Values): Promise<void> {
    await this.sees('heading', this.t(key, values));
  }

  /** Waits until it can be used, and uses it. */
  async press(role: Role, name: string | RegExp): Promise<void> {
    await expect.poll(async () => (await this.#find(role, name))?.enabled, { message: `${String(name)} can be used` }).toBe(true);
    const thing = await this.#find(role, name);
    if (!thing) throw new Error(`${String(name)} went away.`);
    await this.#ask({ press: thing.number });
  }

  button = (key: TextKey, values?: Values): Promise<void> => this.press('button', this.t(key, values));

  /** Leaves a box as it should be, and sees that it stayed. */
  async check(name: string, on = true): Promise<void> {
    await this.sees('checkbox', name);
    if (((await this.#find('checkbox', name))?.value === 1) !== on) await this.press('checkbox', name);
    await expect.poll(async () => (await this.#find('checkbox', name))?.value === 1, { message: `${name}: ${on ? 'on' : 'off'}` }).toBe(on);
  }

  /** What is on the screen, small. It goes to the log too, which is what can be read from anywhere. */
  picture(name: string): void {
    const [whole, small] = ['png', 'jpg'].map((ending) => plain.info().outputPath(`${name}.${ending}`)) as [string, string];
    execFileSync('screencapture', ['-x', whole]);
    execFileSync('sips', ['--resampleWidth', String(PICTURE_WIDTH), '-s', 'format', 'jpeg', '-s', 'formatOptions', '50', whole, '--out', small], { stdio: 'ignore' });
    console.log(`::group::${name}: the screen, as a JPEG in base64\n${readFileSync(small, 'base64').replaceAll(/.{200}/g, '$&\n')}\n::endgroup::`);
  }

  /** Uses the red button of the window, and waits until the program ends on its own. */
  async close(): Promise<void> {
    if (this.#process() === null) return;
    const button = (await this.things()).find(({ subrole }) => subrole === 'AXCloseButton');
    if (!button) throw new Error('The window has no button to close it.');
    await this.#ask({ press: button.number });
    await this.#end;
  }

  async leave(): Promise<void> {
    // What it showed says why a test gave up.
    if (plain.info().status !== plain.info().expectedStatus) {
      this.picture('last');
      const things = await this.things().catch(() => []);
      console.log(things.filter(({ name }) => name).map(({ role, name, value, enabled }) => `${role} ${JSON.stringify(name.slice(0, 120))} ${String(value)}${enabled ? '' : ' off'}`).join('\n'));
    }
    await this.close();
    this.#reader.kill();
  }
}

export const test = plain.extend<{ mac: Mac }, { reader: string }>({
  // Playwright wants to see which fixtures it needs, even when there is none.
  // eslint-disable-next-line no-empty-pattern
  reader: [async ({}, provide, info) => {
    const folder = join(info.project.outputDir, '..');
    mkdirSync(folder, { recursive: true });
    const reader = join(folder, 'mac-reader');
    execFileSync('swiftc', ['-O', join(import.meta.dirname, 'mac.swift'), '-o', reader], { stdio: 'inherit' });
    await provide(reader);
  }, { scope: 'worker', timeout: 120_000 }],
  mac: async ({ reader }, provide) => {
    const mac = new Mac(reader);
    await mac.open();
    await provide(mac);
    await mac.leave();
  },
});
