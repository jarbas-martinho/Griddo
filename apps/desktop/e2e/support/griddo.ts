import { expect, type Locator, type Page } from '@playwright/test';
import type { TextKey } from '../../src/i18n';
import type { Values } from '../../src/i18n/format';
import type { Language } from '../../src/service/types';
import type { StepId } from '../../src/state/store';
import { textOf } from './texts';

/** Where on an icon the pointer goes: the middle makes a folder, and a side puts something next to it. */
type Part = 'middle' | 'before' | 'after';
const ACROSS: Record<Part, number> = { middle: 0.5, before: 0.06, after: 0.94 };

const escaped = (words: string) => words.replace(/[.*+?^${}()|[\]\\]/g, '\\$&');

/** The window as a person finds things in it: by what each one is and what it is called. */
export class Griddo {
  readonly page: Page;
  readonly #address: string;
  language: Language = 'en-US';

  constructor(page: Page, desk: string) {
    this.page = page;
    this.#address = `/?desk=${desk}`;
  }

  t = (key: TextKey, values?: Values): string => textOf(this.language, key, values);

  get steps(): Locator { return this.page.getByRole('navigation', { name: this.t('nav.label') }); }
  get sheet(): Locator { return this.page.getByRole('complementary'); }
  get title(): Locator { return this.page.getByRole('heading', { level: 1 }); }
  get dialog(): Locator { return this.page.getByRole('dialog'); }
  get menu(): Locator { return this.page.getByRole('menu'); }
  get toast(): Locator { return this.page.locator('.toast'); }
  get search(): Locator { return this.page.getByRole('searchbox', { name: this.t('scr.find') }); }
  get tools(): Locator { return this.page.getByRole('toolbar', { name: this.t('scr.tools') }); }

  button = (key: TextKey, values?: Values): Locator => this.page.getByRole('button', { name: this.t(key, values), exact: true });
  choice = (key: TextKey): Locator => this.menu.getByRole('menuitem', { name: this.t(key) });
  /** The words in the sheet at the right. */
  note = (key: TextKey, values?: Values): Locator => this.sheet.getByText(this.t(key, values));

  async titled(key: TextKey, values?: Values): Promise<void> {
    await expect(this.title).toHaveText(this.t(key, values));
  }

  async said(key: TextKey, values?: Values): Promise<void> {
    await expect(this.toast).toContainText(this.t(key, values));
  }

  /** The message covers what is behind it for some seconds. */
  async closeToast(): Promise<void> {
    await this.toast.getByRole('button', { name: this.t('g.close') }).click();
  }

  async visit(): Promise<void> {
    await this.page.goto(this.#address);
  }

  /** Opens the window and waits for the iPhone that is on the cable. */
  async open(): Promise<void> {
    await this.visit();
    await expect(this.title).toHaveText(/iPhone de teste/);
  }

  step = (step: StepId): Locator => this.steps.getByRole('button', { name: new RegExp(`^${escaped(this.t(`nav.${step}`))}(\\W|\\d|$)`) });

  async go(step: StepId): Promise<void> {
    await this.step(step).click();
  }

  /** The window with the drawing of the screens open. */
  async arrange(): Promise<void> {
    await this.open();
    await this.go('screens');
    await expect(this.screen(1)).toBeVisible();
  }

  // The drawing of the screens.

  /** What is in the hand. It only exists while something is carried, and has no size of its own. */
  get ghost(): Locator { return this.page.locator('#ghost'); }
  screen = (number: number): Locator => this.page.getByRole('region', { name: this.t('g.screen', { n: number }), exact: true });
  get dock(): Locator { return this.page.getByRole('group', { name: this.t('g.dock'), exact: true }); }
  /** What is on a screen or in the dock, by name and in order. */
  names = (place: number | 'dock'): Locator => (place === 'dock' ? this.dock : this.screen(place)).locator('.lb');
  sheetOf = (number: number): Locator => this.screen(number).locator('.sheet');

  #placed(name: string): Locator {
    const place = `(${escaped(this.t('scr.posDock', { a: '' }))}|${escaped(this.t('scr.pos', { a: '', n: 0 })).replace('0', '\\d+')})`;
    return this.page.locator('.board').getByRole('button', { name: new RegExp(`^${name}${place}$`) });
  }

  /** An app or a site that is loose on a screen or in the dock. */
  app = (name: string): Locator => this.#placed(`(${escaped(name)}|${escaped(this.t('scr.cloudA', { a: name }))})`);
  widget = (name: string): Locator => this.#placed(escaped(this.t('wd.name', { a: name })));
  folder = (name: string): Locator => this.#placed(escaped(this.t('scr.folderA', { a: name, n: 0 })).replace('0', '\\d+'));
  /** The same app inside the folder that is open. */
  inside = (name: string): Locator => this.dialog.locator('.it').filter({ has: this.page.locator('.lb').getByText(name, { exact: true }) });

  chip = (number: number): Locator => this.tools.getByRole('button', { name: this.t('g.screen', { n: number }), exact: true });

  /** Brings a screen into sight, and waits until the board stops. */
  async lookAt(number: number): Promise<void> {
    await this.chip(number).click();
    await expect(this.chip(number)).toHaveClass(/is-on/);
    await this.still(this.screen(number));
  }

  /** Waits until something stops moving, and everything else on the board with it. */
  async still(what: Locator): Promise<void> {
    await expect.poll(() => what.evaluate(async (element) => {
      const place = () => JSON.stringify(element.getBoundingClientRect());
      const before = place();
      // The frames count, and not the time: a busy computer may draw none for a while.
      for (let frame = 0; frame < 4; frame += 1) await new Promise(requestAnimationFrame);
      const moving = document.querySelector('.board')?.getAnimations({ subtree: true }).some(({ playState }) => playState === 'running');
      return !moving && place() === before;
    }), { intervals: [20] }).toBe(true);
  }

  async #middleOf(what: Locator, part: Part = 'middle'): Promise<{ x: number; y: number }> {
    const box = await what.boundingBox();
    if (!box) throw new Error('It is not on the page.');
    return { x: box.x + box.width * ACROSS[part], y: box.y + box.height * 0.4 };
  }

  /** Takes something with the mouse, without letting go. */
  async take(what: Locator): Promise<void> {
    await what.scrollIntoViewIfNeeded();
    await this.still(what);
    const { x, y } = await this.#middleOf(what);
    await this.page.mouse.move(x, y);
    await this.page.mouse.down();
    await this.page.mouse.move(x + 4, y + 8);
    await expect(this.ghost).toBeAttached();
    await expect(what).toHaveClass(/is-hole/);
  }

  /**
   * Takes what is in the hand to a place, still without letting go. It stops nowhere on the way: on a busy computer that
   * would be a rest, which opens a gap there and moves the place away. The first of the two moves is the one that leaves a folder.
   */
  async carryTo(what: Locator, part: Part = 'middle'): Promise<void> {
    const { x, y } = await this.#middleOf(what, part);
    await this.page.mouse.move(x + 1, y);
    await this.page.mouse.move(x, y);
  }

  async letGo(): Promise<void> {
    await this.page.mouse.up();
    await expect(this.ghost).not.toBeAttached();
  }

  async rightClick(what: Locator): Promise<void> {
    await what.click({ button: 'right' });
    await expect(this.menu).toBeVisible();
  }

  // The keyboard.

  async press(...keys: string[]): Promise<void> {
    for (const key of keys) await this.page.keyboard.press(key);
  }

  // The last step.

  async review(): Promise<void> {
    await this.button('scr.next').click();
    await this.titled('w.title');
    await expect(this.button('w.cta')).toBeEnabled();
  }

  async write(): Promise<void> {
    await this.button('w.cta').click();
  }
}
