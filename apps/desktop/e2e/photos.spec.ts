import type { PhotoView } from '../src/service/types';
import type { Griddo } from './support/griddo';
import { expect, test } from './support/test';

async function analyze(griddo: Griddo): Promise<void> {
  await griddo.go('photos');
  await griddo.button('ph.go').click();
  await expect(griddo.button('ph.t.all')).toBeVisible();
}

const stage = (griddo: Griddo) => griddo.page.getByRole('main');

test('copies the originals to the computer, and the second time knows what is there', async ({ desk, griddo, page }) => {
  await griddo.arrange();
  await griddo.app('Mail').focus();
  await griddo.press('ControlOrMeta+ArrowRight');
  await expect(griddo.button('g.undo')).toBeEnabled();
  expect(await desk.call({ type: 'photos' }), 'nothing was read before the person asked').toBeNull();
  await analyze(griddo);
  const files = (await desk.call({ type: 'photos' }))?.files ?? [];
  await expect(stage(griddo).locator('.ph-tile')).toHaveCount(files.length);
  await expect(stage(griddo).locator('.ph-tile img').first()).toBeVisible();

  await test.step('the ones with the same content', async () => {
    await griddo.button('ph.t.repeated').click();
    await griddo.button('ph.look').click();
    await expect(stage(griddo).getByRole('heading', { name: griddo.t('ph.same', { n: 3 }) })).toBeVisible();
    await griddo.button('ph.oneEach').click();
    await expect(griddo.button('ph.export', { n: 1 })).toBeEnabled();
  });

  await griddo.button('ph.t.all').click();
  await griddo.button('ph.filters').click();
  // Without the long video, which takes a while with nothing else to tell.
  await page.getByRole('combobox', { name: griddo.t('ph.kind') }).selectOption('photo');
  const photos = files.filter(({ kind }) => kind === 'photo').length;
  await page.getByRole('checkbox', { name: griddo.t('ph.pickAll', { n: photos }) }).check();
  await page.getByRole('checkbox', { name: griddo.t('ph.list') }).check();
  const take = griddo.sheet.getByRole('button', { name: griddo.t('ph.export', { n: 0 }).replace('(0)', '').trim() });
  await take.click();
  const result = griddo.sheet.getByRole('region', { name: griddo.t('ph.resultT') });
  await expect(result).toContainText(griddo.t('ph.checkedS'));
  await griddo.closeToast();
  await take.click();
  await expect(result.locator('div', { has: page.getByText(griddo.t('ph.there'), { exact: true }) }).last()).toHaveText(/[1-9]\d*$/);

  // The screens wait as the person left them, and the iPhone still has every file.
  await griddo.go('screens');
  await expect(griddo.button('g.undo')).toBeEnabled();
  // Each analysis has identifiers of its own.
  const known = (all: PhotoView[]) => all.map((file) => ({ ...file, id: '' }));
  expect(known((await desk.call({ type: 'analyzePhotos' })).files)).toEqual(known(files));
});

test('stops when the person wants and when the cable goes', async ({ desk, griddo }) => {
  await griddo.open();
  await desk.iphone({ delayMs: 250 });
  await griddo.go('photos');
  await griddo.button('ph.go').click();
  await griddo.titled('ph.w.analyzing');
  await griddo.button('ph.stop').click();
  await griddo.titled('ph.title');
  await desk.iphone({ delayMs: 20, faults: [{ dropsAfterMedia: 4 }] });
  await griddo.sheet.getByRole('button', { name: /nalyze/ }).last().click();
  await expect(griddo.sheet.getByText(griddo.t('fail.device.disconnected')).first()).toBeVisible();
});
