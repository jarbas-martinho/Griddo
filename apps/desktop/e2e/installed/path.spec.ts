import type { Language } from '../../src/service/types';
import { Griddo } from '../support/griddo';
import { keptLanguage } from './kept';
import { complaintsSoFar, expect, test } from './program';

/** What the window shows, small. It goes to the log too, which is what can be read from anywhere. */
async function picture({ page }: Griddo, name: string): Promise<void> {
  const shot = await page.screenshot({ path: test.info().outputPath(`${name}.jpg`), type: 'jpeg', quality: 50, animations: 'disabled' });
  console.log(`::group::${name}: the window, as a JPEG in base64\n${shot.toString('base64').replaceAll(/.{200}/g, '$&\n')}\n::endgroup::`);
}

/** Chooses a language, whatever the one that the last run left. */
async function speak(griddo: Griddo, language: Language, name: string): Promise<void> {
  await expect(griddo.page.getByRole('navigation')).toBeVisible();
  griddo.language = await griddo.page.locator('html').getAttribute('lang') as Language;
  await griddo.go('settings');
  await griddo.page.getByRole('radio', { name }).click();
  griddo.language = language;
  await expect(griddo.step('settings')).toBeVisible();
}

test('the demonstration goes from the start to the screens restored', async ({ griddo, page }) => {
  await speak(griddo, 'pt-BR', 'Português');
  expect(await complaintsSoFar(page), 'nothing went wrong while the page opened').toEqual([]);

  await test.step('the made-up iPhone is read and copied', async () => {
    await griddo.go('connect');
    await expect(griddo.button('connect.demo')).toBeVisible();
    await picture(griddo, '1-start');
    await griddo.button('connect.demo').click();
    await expect(griddo.button('connect.leave')).toBeVisible();
    await picture(griddo, '2-connected');
    await griddo.button('connect.cta').click();
    await griddo.titled('copy.done');
    await picture(griddo, '3-copied');
  });

  await test.step('two apps are removed', async () => {
    await griddo.button('copy.next').click();
    await griddo.button('usage.byHand').click();
    await griddo.button('usage.next').click();
    await page.getByRole('checkbox', { name: griddo.t('clean.all'), exact: true }).uncheck();
    for (const name of ['Booking', 'Shazam']) await page.getByRole('checkbox', { name, exact: true }).check();
    await picture(griddo, '4-cleanup');

    await griddo.button('clean.cta', { n: 2 }).click();
    await griddo.dialog.getByRole('checkbox', { name: griddo.t('clean.dC', { n: 2 }) }).check();
    await picture(griddo, '5-last-question');
    await griddo.button('clean.dGo', { n: 2 }).click();
    await griddo.titled('clean.doneT', { n: 2 });
  });

  await test.step('the screens are arranged, written and checked', async () => {
    await griddo.button('clean.next').click();
    await griddo.button('ai.go').click();
    await griddo.titled('ai.pT');
    await picture(griddo, '6-suggestion');
    await griddo.button('ai.use').click();
    await griddo.review();
    await picture(griddo, '7-review');
    await griddo.write();
    await griddo.titled('w.doneT');
    await picture(griddo, '8-written');
  });

  await test.step('the copy brings the old order back', async () => {
    await griddo.go('copies');
    await page.getByRole('radio', { name: griddo.t('cp.orig') }).click();
    await griddo.button('cp.cta').click();
    await griddo.titled('cp.check');
    await griddo.button('cp.write').click();
    await griddo.titled('cp.rDone');
    await picture(griddo, '9-restored');
  });
});

test('the licenses of the libraries are inside the program', async ({ griddo }) => {
  await speak(griddo, 'pt-BR', 'Português');
  await griddo.button('lic.title').click();
  await expect(griddo.dialog.getByRole('region')).toContainText('https://crates.io/crates/idevice/');
});

test('what was chosen is there when the program opens again', async ({ griddo, program }) => {
  await speak(griddo, 'en-US', 'English');
  await expect.poll(keptLanguage).not.toBe('pt-BR');
  await speak(griddo, 'pt-BR', 'Português');
  await expect.poll(keptLanguage).toBe('pt-BR');
  await program.close();

  const again = new Griddo(await program.open(), '');
  again.language = 'pt-BR';
  await expect(again.page.getByRole('navigation')).toBeVisible();
  await expect(again.page.locator('html')).toHaveAttribute('lang', 'pt-BR');
  await expect(again.step('settings')).toBeVisible();
});

test('neither the menu nor the keys of a browser take the person back to the start', async ({ griddo, page, program }) => {
  test.skip(process.platform !== 'win32', 'only the Windows of the tests has a keyboard to press');
  await speak(griddo, 'pt-BR', 'Português');
  const asked = page.evaluate(() => new Promise<boolean>((resolve) => { addEventListener('contextmenu', ({ defaultPrevented }) => { resolve(defaultPrevented); }); }));
  await griddo.title.click({ button: 'right' });
  expect(await asked, 'the menu of the browser stayed closed').toBe(true);

  // The page has to be listening already: while the key goes down, nothing else runs here.
  const heard = await page.evaluateHandle(() => ({ key: new Promise<string>((resolve) => { addEventListener('keydown', ({ key }) => { resolve(key); }); }) }));
  program.press('{F5}');
  expect(await heard.evaluate(({ key }) => key)).toBe('F5');

  // A page that starts again takes a moment to show it.
  await page.waitForTimeout(1500);
  await griddo.titled('st.title');

  // It is one of the keys of a browser too, but the page needs it.
  await griddo.button('lic.title').click();
  await expect(griddo.dialog).toBeVisible();
  program.press('{ESC}');
  await expect(griddo.dialog).toBeHidden();
});
