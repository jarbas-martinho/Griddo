import { expect, test } from './support/test';

test('from an idea to a widget in its place, in the demonstration', async ({ desk, griddo, page }) => {
  await desk.iphone({ connected: false });
  await griddo.visit();
  await griddo.button('connect.demo').click();
  await griddo.titled('connect.done', { name: 'iPhone Demo' });
  await griddo.go('screens');
  // A change from before has to be there in the end.
  await griddo.app('Mail').focus();
  await griddo.press('ControlOrMeta+ArrowRight');
  await expect(griddo.button('g.undo')).toBeEnabled();
  const moved = await griddo.names(1).allTextContents();

  await griddo.button('wg.make').click();
  await griddo.titled('wg.modelsT');
  await griddo.sheet.getByRole('button', { name: griddo.t('wm.morning') }).click();
  await griddo.titled('wm.morning');
  await page.getByLabel(griddo.t('wf.goal')).fill('start the day well');
  const request = page.getByLabel(griddo.t('wf.request'));
  await expect(request).toHaveValue(new RegExp(griddo.t('wm.morning.ask').slice(0, 60)));
  await expect(request).toHaveValue(/start the day well/);
  await griddo.button('wf.next').click();

  await test.step('Claude opens in the browser with nothing in the address', async () => {
    await page.context().route('https://claude.ai/**', (route) => route.fulfill({ contentType: 'text/html', body: '<title>Claude</title>' }));
    await griddo.titled('wg.claudeT');
    const [chat] = await Promise.all([page.waitForEvent('popup'), griddo.button('wg.open').click()]);
    expect(chat.url()).toBe('https://claude.ai/new');
    await chat.close();
  });

  await griddo.button('wg.made').click();
  await griddo.titled('wg.addT');
  await griddo.button('wg.demoAdd').click();
  await griddo.said('wg.demoAdded');
  await griddo.button('wg.added').click();
  await griddo.titled('wg.foundT', { n: 1 });
  const added = griddo.page.locator('.board .it.is-new');
  await expect(added).toBeInViewport();
  await expect(added).toContainText(griddo.t('wd.new'));
  expect(await griddo.names(1).allTextContents()).toEqual(moved);

  const name = page.getByRole('textbox', { name: griddo.t('wg.nickOf', { a: 'Claude' }) });
  await name.fill('Morning');
  await name.press('Enter');
  await expect(added.locator('.lb')).toHaveText('Morning');
  await griddo.closeToast();
  await griddo.button('scr.next').click();
  await griddo.titled('w.title');
  await expect(griddo.button('w.cta')).toBeEnabled();
  await griddo.write();
  await griddo.titled('w.doneT');
  await expect(griddo.sheet.getByRole('region', { name: griddo.t('wc.title') })).toContainText('Morning');
});

test('nothing is new until the person adds it, and then only what is new stands out', async ({ desk, griddo }) => {
  await griddo.arrange();
  await griddo.button('wg.make').click();
  await griddo.sheet.getByRole('button', { name: griddo.t('wm.water') }).click();
  await griddo.button('wf.next').click();
  await griddo.button('wg.made').click();
  // This one is not the demonstration: only the person can add something to it.
  await expect(griddo.button('wg.demoAdd')).toHaveCount(0);
  await griddo.button('wg.added').click();
  await griddo.titled('wg.foundNone');
  await desk.iphone({ widgets: [{ size: 'small', choice: 'water' }] });
  await griddo.button('wg.again').click();
  await griddo.titled('wg.foundT', { n: 1 });
  await expect(griddo.page.locator('.board .it.is-new')).toHaveCount(1);
  await expect(griddo.sheet.getByRole('listitem')).toContainText(griddo.t('wg.claude.unidentified'));
  await griddo.button('wg.done').click();
  await griddo.titled('scr.title');
});

test('with the iPhone out of the cable, it says so and the request is still there', async ({ desk, griddo, page }) => {
  await griddo.arrange();
  await griddo.button('wg.make').click();
  await griddo.sheet.getByRole('button', { name: griddo.t('wm.blank') }).click();
  await expect(griddo.button('wf.next')).toBeDisabled();
  await page.getByLabel(griddo.t('wf.goal')).fill('see the moon');
  await griddo.button('wf.next').click();
  await griddo.button('wg.made').click();
  await desk.iphone({ connected: false });
  await expect(griddo.note('copy.emptyT')).toBeVisible();
  await expect(griddo.button('wg.added')).toBeDisabled();
  await griddo.button('wg.backClaude').click();
  await expect(page.getByLabel(griddo.t('wf.request'))).toHaveValue(/see the moon/);
});

test('the made-up iPhone takes a copy of a widget after its preview', async ({ griddo }) => {
  await griddo.arrange();
  await griddo.sheet.getByRole('button', { name: /^See widgets/ }).click();
  await griddo.titled('wg.listT');
  await griddo.button('wl.title').click();
  await griddo.sheet.getByRole('button', { name: griddo.t('wl.copyA', { a: 'Tempo' }) }).click();
  await griddo.titled('wl.planT');
  await griddo.button('wl.write').click();
  await griddo.titled('wl.title');
  await expect(griddo.sheet.getByRole('region', { name: griddo.t('wc.title') })).toBeVisible();
  await expect(griddo.sheet.getByRole('region', { name: 'Tempo' })).toHaveCount(2);
});
