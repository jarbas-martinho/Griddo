import type { Locator } from '@playwright/test';
import type { Language, Theme } from '../src/service/types';
import { GOOD_KEY, MODEL } from './support/ai';
import { inEachSize, looksRightHere, makeSmallest } from './support/looks';
import { expect, test } from './support/test';

/** Each language and each theme once: the colors do not change the size of the words. */
const WINDOWS: { language: Language; theme: Theme }[] = [{ language: 'en-US', theme: 'light' }, { language: 'pt-BR', theme: 'dark' }];

for (const { language, theme } of WINDOWS) {
  test(`every step in ${language}, ${theme}`, async ({ ai, desk, griddo, page }) => {
    // It looks at each step in two sizes of the window, and WebKit takes about twice as long as Chromium.
    test.slow();
    griddo.language = language;
    await desk.settle({ language, theme });
    await desk.giveKey(GOOD_KEY, MODEL);
    const look = (where: string) => test.step(where, () => inEachSize(page, () => looksRightHere(page, where)));

    await desk.iphone({ connected: false });
    await griddo.visit();
    await expect(griddo.note('connect.w1')).toBeVisible();
    await expect(page.locator('html')).toHaveAttribute('lang', language);
    await expect(page.locator('html')).toHaveAttribute('data-theme', theme);
    await griddo.button('connect.help').click();
    await look('no iPhone');
    for (const step of ['copy', 'usage', 'clean', 'screens', 'write', 'copies'] as const) {
      await griddo.go(step);
      await look(`${step} without an iPhone`);
    }
    await griddo.go('connect');
    await desk.iphone({ connected: true, readiness: 'locked' });
    await expect(griddo.note('connect.w2')).toBeVisible();
    await look('locked');
    await desk.iphone({ readiness: 'ready' });
    await griddo.titled('connect.done', { name: 'iPhone de teste' });
    await look('connected');

    await griddo.go('copy');
    await look('the copy');
    await griddo.go('usage');
    await look('the pictures of the usage');
    await griddo.button('usage.byHand').click();
    await look('the questions about the usage');

    await griddo.go('clean');
    // Nothing tells when they were used, so the person is the one who checks them.
    await griddo.titled('clean.titleM', { n: 5 });
    await page.getByRole('checkbox', { name: griddo.t('clean.cloudAll') }).check();
    await look('the cleanup');
    await griddo.button('clean.cta', { n: 5 }).click();
    await expect(griddo.dialog).toHaveAccessibleName(griddo.t('clean.dT', { n: 5 }));
    await look('the last question of the cleanup');
    await griddo.button('g.cancel').click();

    await griddo.go('screens');
    await griddo.sheet.getByText(griddo.t('ai.byAiS')).click();
    await griddo.button('ai.what').click();
    await look('the screens');
    await griddo.button('ai.sentAll').click();
    await expect(griddo.dialog).toContainText(ai.address);
    // Not in the smallest window, which has tests of its own below.
    await looksRightHere(page, 'what is sent');
    await griddo.press('Escape');
    await expect(griddo.dialog).toBeHidden();
    await griddo.button('g.change').click();
    await expect(griddo.dialog).toHaveAccessibleName(griddo.t('key.title'));
    await looksRightHere(page, 'the key');
    await griddo.press('Escape');
    await expect(griddo.dialog).toBeHidden();
    await griddo.lookAt(3);
    await griddo.folder('Utilitários').click();
    await expect(griddo.inside('Calculadora')).toBeFocused();
    await look('a folder');
    await griddo.press('Escape');
    await griddo.lookAt(4);
    // The menu closes when the window changes its size.
    await inEachSize(page, async () => {
      await griddo.rightClick(griddo.app('Duolingo'));
      await looksRightHere(page, 'the menu');
      await griddo.press('Escape');
    });
    await griddo.app('Duolingo').click();
    await look('something picked');
    await griddo.press('Escape');

    const release = ai.hold();
    await griddo.button('ai.go').click();
    await griddo.titled('ai.thT');
    await look('the AI at work');
    release();
    await griddo.titled('ai.pT');
    await look('a suggestion');
    await griddo.button('ai.use').click();

    await griddo.button('wg.make').click();
    await look('the models of widgets');
    await griddo.sheet.getByRole('button', { name: griddo.t('wm.week') }).click();
    await look('what the widget is like');
    await griddo.button('wf.next').click();
    await look('the request for Claude');
    await griddo.button('wg.made').click();
    await look('how to add a widget');
    await desk.iphone({ widgets: [{ size: 'large', choice: 'week' }] });
    await griddo.button('wg.added').click();
    await griddo.titled('wg.foundT', { n: 1 });
    await look('the new widget');
    await griddo.button('wg.done').click();
    await griddo.sheet.getByRole('button', { name: griddo.t('wg.see', { n: 0 }).slice(0, 5) }).click();
    await look('the widgets');
    await griddo.tools.getByRole('button', { name: griddo.t('g.undo') }).click();
    await expect(griddo.tools.getByRole('button', { name: griddo.t('g.undo') })).toBeDisabled();
    await griddo.button('wl.title').click();
    await look('stacks');
    await griddo.sheet.getByRole('button', { name: griddo.t('wl.copyA', { a: 'Tempo' }) }).click();
    await griddo.titled('wl.planT');
    await look('the preview of a stack');
    await griddo.button('g.cancel').click();
    await griddo.button('wl.back').click();
    await griddo.button('wg.done').click();
    await griddo.tools.getByRole('button', { name: griddo.t('g.redo') }).click();
    await expect(griddo.tools.getByRole('button', { name: griddo.t('g.undo') })).toBeEnabled();

    await griddo.review();
    await look('the review');
    await griddo.button('w.list').click();
    await look('the review as a list');
    await desk.iphone({ faults: ['locked'] });
    await griddo.write();
    await griddo.titled('w.fOther');
    await look('a write that was refused');
    await desk.iphone({ faults: ['resetsWidgets', 'renewsWidgets'] });
    await griddo.button('w.fCta').click();
    await griddo.titled('w.doneT');
    await look('the result');

    await griddo.go('copies');
    await expect(griddo.button('cp.cta')).toBeEnabled();
    await look('the copies');

    await griddo.go('photos');
    await look('before the photos are read');
    await griddo.button('ph.go').click();
    await griddo.button('ph.filters').click();
    await look('the photos');
    await griddo.button('ph.t.repeated').click();
    await griddo.button('ph.look').click();
    await griddo.button('ph.oneEach').click();
    await griddo.button('ph.export', { n: 1 }).click();
    await expect(griddo.sheet).toContainText(griddo.t('ph.checkedS'));
    await look('the photos that were copied');
    await griddo.go('health');
    await look('before the first measurement');
    await griddo.button('hl.go').click();
    await expect(griddo.button('hl.again')).toBeVisible();
    await griddo.button('hl.again').click();
    await expect(griddo.button('hl.again')).toBeVisible();
    await griddo.button('hl.advanced').click();
    await griddo.button('hl.asTable').click();
    await look('the health');

    await griddo.go('settings');
    await griddo.button('st.adv').click();
    await look('the settings');
    await griddo.go('help');
    await look('the help');
  });
}

test.describe('in the smallest window, a dialog fits with its buttons', () => {
  test.beforeEach(async ({ ai, desk, griddo, page }) => {
    await desk.giveKey(GOOD_KEY, MODEL);
    await griddo.arrange();
    await griddo.sheet.getByText(griddo.t('ai.byAiS')).click();
    await expect(griddo.sheet).toContainText(new URL(ai.address).host);
    await makeSmallest(page);
  });

  /** Once it has arrived: on its way in it is smaller. */
  const fits = async (dialog: Locator) => {
    await dialog.evaluate((element) => Promise.all(element.getAnimations().map(({ finished }) => finished)));
    await expect(dialog).toBeInViewport({ ratio: 1, timeout: 1_000 });
  };

  test('what is sent', async ({ griddo }) => {
    await griddo.button('ai.what').click();
    await griddo.button('ai.sentAll').click();
    await fits(griddo.dialog);
  });

  test('the key', async ({ griddo }) => {
    await griddo.button('g.change').click();
    await fits(griddo.dialog);
  });

  test('and what came of what was asked is in sight, below everything else', async ({ ai, griddo }) => {
    await griddo.button('g.change').click();
    const { dialog } = griddo;
    const key = dialog.getByLabel(griddo.t('key.optional'));
    await key.fill('wrong-key');
    await key.press('Enter');
    await expect(dialog.getByText(griddo.t('fail.ai.wrongKey'))).toBeInViewport({ ratio: 1 });
    await key.fill(GOOD_KEY);
    await key.press('Enter');
    await expect(dialog.getByText(griddo.t('key.ok'))).toBeInViewport({ ratio: 1 });
    await griddo.button('key.done').click();

    ai.reply = () => ({ nothing: 'useful' });
    await griddo.button('ai.go').click();
    await expect(griddo.note('fail.ai.badAnswer')).toBeInViewport({ ratio: 1 });
    await expect(griddo.button('ai.badRules')).toBeInViewport({ ratio: 1 });
  });
});

test('in the smallest window, the last question of a long cleanup shows its warnings, its box and its buttons', async ({ desk, griddo, page }) => {
  await desk.neverUsed();
  const apps = await desk.call({ type: 'cleanup' });
  const n = apps.filter(({ suggestion }) => suggestion !== null).length + 1;
  await griddo.open();
  await makeSmallest(page);
  await griddo.go('clean');
  // With a protected app it has every warning, which is as long as it gets.
  const a = apps.find(({ protection }) => protection !== null)?.name ?? '';
  await griddo.button('clean.addA', { a }).click();
  await griddo.button('clean.cta', { n }).click();
  const { dialog } = griddo;
  const warnings = [griddo.t('clean.dProt', { n: 1, a }), griddo.t('clean.nobackup')].map((words) => dialog.getByText(words));
  const answers = [dialog.getByRole('checkbox'), griddo.button('g.cancel'), griddo.button('clean.dGo', { n })];
  for (const part of [...warnings, ...answers]) await expect(part).toBeInViewport({ ratio: 1 });

  // The names are more than fit, and who has no mouse reads them all too.
  const names = dialog.getByRole('list', { name: griddo.t('clean.dList') });
  await expect(names.getByRole('listitem')).toHaveCount(n);
  await expect(names.getByRole('listitem').last()).not.toBeInViewport();
  await griddo.press('Shift+Tab', 'Shift+Tab');
  await expect(names).toBeFocused();
  await griddo.press('End');
  await expect(names.getByRole('listitem').last()).toBeInViewport({ ratio: 1 });
});

test('in the smallest window, the steps and the iPhone keep their names', async ({ griddo, page }) => {
  await griddo.open();
  await makeSmallest(page);
  await expect(griddo.steps.locator('.step-t').first()).toBeHidden();
  const quick = expect.configure({ timeout: 500 });
  await quick(griddo.steps.getByRole('button', { name: griddo.t('nav.connect') })).toHaveCount(1);
  await quick(griddo.steps.getByRole('button', { name: 'iPhone de teste' })).toHaveCount(1);
});

test('the first time, it speaks the language of the system', async ({ browser, desk }) => {
  const context = await browser.newContext({ locale: 'pt-PT' });
  const page = await context.newPage();
  await page.goto(`/?desk=${desk.name}`);
  await expect(page.locator('html')).toHaveAttribute('lang', 'pt-BR');
  await context.close();
});

test('what is chosen in the settings changes the window and stays', async ({ desk, griddo, page }) => {
  await griddo.open();
  await griddo.go('settings');
  await page.getByRole('radio', { name: griddo.t('st.look.dark') }).click();
  await expect(page.locator('html')).toHaveAttribute('data-theme', 'dark');
  await page.getByRole('radio', { name: 'Português' }).click();
  griddo.language = 'pt-BR';
  await griddo.titled('st.title');

  // A choice shows at once and is kept a little later. A page that starts again before that would miss it.
  await expect.poll(() => desk.call({ type: 'settings' })).toMatchObject({ language: 'pt-BR', theme: 'dark' });
  await page.reload();
  await expect(page.locator('html')).toHaveAttribute('data-theme', 'dark');
  await expect(page.locator('html')).toHaveAttribute('lang', 'pt-BR');
  await griddo.titled('connect.done', { name: 'iPhone de teste' });
});

test.describe('movement', () => {
  /** How many times something was made to move since the page opened. */
  const moves = 'griddoMoves';

  test.beforeEach(async ({ page }) => {
    await page.addInitScript((name) => {
      const all = window as unknown as Record<string, number>;
      all[name] = 0;
      const animate = Object.getOwnPropertyDescriptor(Element.prototype, 'animate')?.value as Element['animate'];
      Object.defineProperty(Element.prototype, 'animate', {
        value(this: Element, ...given: Parameters<Element['animate']>) {
          all[name] = (all[name] ?? 0) + 1;
          return Reflect.apply(animate, this, given);
        },
      });
    }, moves);
  });

  for (const { who, less } of [{ who: 'nobody', less: false }, { who: 'the system', less: true }, { who: 'the person', less: true }]) {
    test(`${less ? 'less' : 'usual'}, as ${who} asked`, async ({ desk, griddo, page }) => {
      if (who === 'the system') await page.emulateMedia({ reducedMotion: 'reduce' });
      if (who === 'the person') await desk.settle({ reduceMotion: true });
      await griddo.arrange();
      await griddo.app('Mail').focus();
      await griddo.press('ControlOrMeta+ArrowRight');
      await expect(griddo.names(1).nth(3)).toHaveText('Mail');
      await griddo.button('ai.go').click();
      await griddo.titled('ai.pT');
      const count = await page.evaluate((name) => (window as unknown as Record<string, number>)[name] ?? 0, moves);
      if (less) expect(count).toBe(0);
      else expect(count).toBeGreaterThan(0);
    });
  }
});
