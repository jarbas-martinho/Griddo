import type { ServiceRequest } from '../src/service/types';
import type { Desk } from './support/desk';
import type { Griddo } from './support/griddo';
import { expect, test } from './support/test';

/** One small change of the drawing, ready to be written. */
async function change(griddo: Griddo): Promise<void> {
  await griddo.arrange();
  await griddo.app('Mail').focus();
  await griddo.press('ControlOrMeta+ArrowRight');
  await expect(griddo.button('g.undo')).toBeEnabled();
  await griddo.review();
}

test.describe('on the way to the iPhone', () => {
  test('without a cable, it waits and opens by itself when it comes', async ({ desk, griddo }) => {
    await desk.iphone({ connected: false });
    await griddo.visit();
    await griddo.titled('connect.title');
    await expect(griddo.note('connect.w1')).toBeVisible();
    await griddo.go('screens');
    await expect(griddo.note('copy.emptyT')).toBeVisible();
    await expect(griddo.button('ai.go')).toBeDisabled();

    await griddo.sheet.getByRole('button', { name: griddo.t('nav.connect') }).click();
    await desk.iphone({ connected: true });
    await griddo.titled('connect.done', { name: 'iPhone de teste' });
  });

  test('locked, it asks for the screen to be unlocked', async ({ desk, griddo }) => {
    await desk.iphone({ readiness: 'locked' });
    await griddo.visit();
    await expect(griddo.note('connect.w2')).toBeVisible();
    await expect(griddo.sheet.getByRole('listitem').filter({ hasText: griddo.t('connect.c2') })).toHaveAttribute('aria-current', 'step');
    await desk.iphone({ readiness: 'ready' });
    await griddo.titled('connect.done', { name: 'iPhone de teste' });
  });

  test('without trust, the question only appears after a click', async ({ desk, griddo }) => {
    await desk.iphone({ readiness: 'needsTrust' });
    await griddo.visit();
    await expect(griddo.note('connect.w3ask')).toBeVisible();
    await griddo.sheet.getByRole('button', { name: griddo.t('connect.ask'), exact: true }).click();
    await expect(griddo.note('connect.w3')).toBeVisible();
    await desk.iphone({ readiness: 'ready' });
    await griddo.titled('connect.done', { name: 'iPhone de teste' });
  });

  test('with two on the cable, the person chooses', async ({ desk, griddo }) => {
    await desk.iphone({ connected: true }, 1);
    await griddo.visit();
    await griddo.titled('connect.choose');
    await griddo.sheet.getByRole('button', { name: /iPhone de trabalho/ }).click();
    await griddo.titled('connect.done', { name: 'iPhone de trabalho' });
  });

  test('with none, the demonstration opens and is left behind', async ({ desk, griddo }) => {
    await desk.iphone({ connected: false });
    await griddo.visit();
    await griddo.button('connect.demo').click();
    await expect(griddo.note('connect.demoS')).toBeVisible();
    await griddo.button('connect.leave').click();
    await griddo.titled('connect.title');
  });

  test('a cable that comes out does not lose the drawing', async ({ desk, griddo, page }) => {
    await page.clock.install();
    await griddo.arrange();
    await griddo.app('Mail').focus();
    await griddo.press('ControlOrMeta+ArrowRight');
    await expect(griddo.names(1).nth(3)).toHaveText('Mail');

    await desk.iphone({ connected: false });
    await page.clock.fastForward(5_000);
    await expect(griddo.steps).toContainText(griddo.t('side.lost'));
    await griddo.button('scr.next').click();
    await expect(griddo.note('copy.emptyT')).toBeVisible();
    await expect(griddo.button('w.cta')).toBeDisabled();

    await desk.iphone({ connected: true });
    await page.clock.fastForward(1_500);
    await expect(griddo.steps).toContainText('iPhone de teste');
    await griddo.go('screens');
    await expect(griddo.names(1).nth(3)).toHaveText('Mail');
  });
});

test.describe('while writing', () => {
  test('locked, it says so, and tries again when asked', async ({ desk, griddo }) => {
    await change(griddo);
    const wanted = await desk.proposed();
    await desk.iphone({ faults: ['locked'] });
    await griddo.write();
    await griddo.titled('w.fOther');
    await expect(griddo.note('fail.device.locked')).toBeVisible();
    await expect(griddo.note('w.fSafe')).toBeVisible();

    await desk.iphone({ faults: [] });
    await griddo.button('w.fCta').click();
    await griddo.titled('w.doneT');
    expect((await desk.screens()).slice(0, -1)).toEqual(wanted.slice(0, -1));
  });

  test('without the cable, nothing is sent', async ({ desk, griddo, page }) => {
    await change(griddo);
    // The page looks at the cable from time to time. Here it only finds out by writing.
    let lookAgain = () => {};
    const written = new Promise<void>((resolve) => { lookAgain = resolve; });
    await page.route('**/call', async (route) => {
      const { type } = route.request().postDataJSON() as ServiceRequest;
      if (type === 'devices') await written;
      await route.continue();
    });
    await desk.iphone({ connected: false });
    await griddo.write();
    await griddo.titled('w.fT');
    lookAgain();
    await expect(griddo.note('w.fS')).toBeVisible();

    await desk.iphone({ connected: true });
    await griddo.button('w.fCta').click();
    await griddo.titled('w.doneT');
  });

  test('the cable comes out before anything arrives, and only another yes sends it again', async ({ desk, griddo }) => {
    await change(griddo);
    const before = await desk.screens();
    const wanted = await desk.proposed();
    await desk.iphone({ faults: ['dropsBeforeWrite'] });
    await griddo.write();
    // From here, nobody can tell whether it arrived.
    await griddo.titled('w.sentT');

    await desk.iphone({ connected: true, faults: [] });
    await griddo.button('w.sentCta').click();
    // Looking at the iPhone never writes.
    await griddo.titled('w.title');
    expect(await desk.screens()).toEqual(before);
    // That read took the waiting proposal away from the service. This is the same one again.
    await desk.proposed();

    await griddo.write();
    await griddo.titled('w.doneT');
    expect((await desk.screens()).slice(0, -1)).toEqual(wanted.slice(0, -1));
  });

  test('the cable comes out after it was sent, and the next read tells', async ({ desk, griddo }) => {
    await change(griddo);
    const wanted = await desk.proposed();
    await desk.iphone({ faults: ['dropsAfterWrite'] });
    await griddo.write();
    await griddo.titled('w.sentT');
    await expect(griddo.note('fail.write.unconfirmed')).toBeVisible();

    await desk.iphone({ connected: true, faults: [] });
    await griddo.button('w.sentCta').click();
    await griddo.titled('w.doneT');
    expect((await desk.screens()).slice(0, -1)).toEqual(wanted.slice(0, -1));
  });

  test('the cable comes out, and the next read tells what the iPhone did meanwhile', async ({ desk, griddo }) => {
    await change(griddo);
    await desk.iphone({ faults: ['losesAWidget', 'dropsAfterWrite'] });
    await griddo.write();
    await griddo.titled('w.sentT');

    await desk.iphone({ connected: true, faults: [] });
    await griddo.button('w.sentCta').click();
    await griddo.titled('w.difT');
    await expect(griddo.sheet).toContainText('Tempo');
    await expect(griddo.note('w.difGoneS')).toBeVisible();
    await expect(griddo.note('w.cameT', { n: 4 })).toBeVisible();
    await expect(griddo.button('w.finish')).toBeVisible();
  });

  test('the cable comes out and is back at once', async ({ desk, griddo }) => {
    await change(griddo);
    await desk.iphone({ faults: ['comesBackAfterWrite'] });
    await griddo.write();
    await griddo.titled('w.doneT');
  });

  test('the answer gets lost, and the iPhone takes its time to show it', async ({ desk, griddo }) => {
    await change(griddo);
    await desk.iphone({ faults: ['losesTheAnswer', { takesReads: 2 }] });
    await griddo.write();
    await griddo.titled('w.doneT');
  });

  test('an iPhone that does nothing with it', async ({ desk, griddo }) => {
    await griddo.open();
    const before = await desk.screens();
    await change(griddo);
    await desk.iphone({ faults: ['ignoresWrites'] });
    await griddo.write();
    await griddo.titled('w.ignT');
    await expect(griddo.note('w.ignS')).toBeVisible();
    expect(await desk.screens()).toEqual(before);

    await desk.iphone({ faults: [] });
    await griddo.button('w.fCta').click();
    await griddo.titled('w.doneT');
    expect(await desk.screens()).not.toEqual(before);
  });

  test('apps that come back from the App Library go to a folder', async ({ desk, griddo }) => {
    await change(griddo);
    await expect(griddo.note('w.backT', { n: 3 })).toBeVisible();
    await griddo.write();
    await griddo.titled('w.doneT');
    await expect(griddo.note('w.cameT', { n: 4 })).toBeVisible();

    await griddo.button('w.group').click();
    await griddo.titled('w.title');
    await expect(griddo.note('w.ch.folders', { n: 1 })).toBeVisible();
    await griddo.write();
    await griddo.titled('w.doneT');
    await expect(griddo.note('w.hideFS')).toBeVisible();
    const library = (await desk.screens()).flat().find((entry) => entry[0] === griddo.t('w.backF'));
    expect(library?.[1]).toHaveLength(4);
  });

  test('something ends in another place, and is compared', async ({ desk, griddo }) => {
    await change(griddo);
    await desk.iphone({ faults: ['movesTheLastItem'] });
    await griddo.write();
    await griddo.titled('w.difT');

    await desk.iphone({ faults: [] });
    await griddo.button('w.difCta').click();
    await griddo.titled('w.title');
    await griddo.write();
    await griddo.titled('w.doneT');
  });

  test('widgets that the iPhone puts first', async ({ desk, griddo }) => {
    await griddo.arrange();
    await griddo.lookAt(4);
    await griddo.take(griddo.widget('Blocos 3D'));
    await griddo.carryTo(griddo.app('Notícias da Hora'), 'after');
    await griddo.letGo();
    await expect(griddo.names(4).nth(8)).toHaveText('Blocos 3D');
    await griddo.review();
    await expect(griddo.note('w.widget')).toBeVisible();
    await desk.iphone({ faults: ['putsWidgetsFirst'] });
    await griddo.write();
    await griddo.titled('w.doneT');
    await expect(griddo.note('w.adjT')).toBeVisible();
    await expect(griddo.sheet).toContainText(griddo.t('w.adjS', { a: griddo.t('g.screen', { n: 4 }) }));
  });

  test('widgets that forget their choice', async ({ desk, griddo }) => {
    await change(griddo);
    await desk.iphone({ faults: ['resetsWidgets', 'renewsWidgets'] });
    await griddo.write();
    await griddo.titled('w.doneT');
    await expect(griddo.sheet.getByText(/went back to the default/)).toBeVisible();
    await expect(griddo.sheet).toContainText('Tempo');
  });
});

test.describe('while removing', () => {
  /** What iOS already took away, which is all that a new iPhone gives to remove. */
  const AWAY = 5;

  /** Goes from the list to the last question, and gives the names in the order in which they leave. */
  async function askToRemove(griddo: Griddo, desk: Desk): Promise<{ n: number; names: string[]; bundles: string[] }> {
    await griddo.open();
    await griddo.go('clean');
    await griddo.page.getByRole('checkbox', { name: griddo.t('clean.cloudAll') }).check();
    const apps = griddo.page.getByRole('row').filter({ has: griddo.page.locator('.td-name') });
    await expect(apps.first()).toBeVisible();
    const names = await apps.locator('.td-name b').allTextContents();
    const n = names.length;
    await griddo.button('clean.cta', { n }).click();
    await griddo.dialog.getByRole('checkbox').check();
    const known = new Map((await desk.call({ type: 'cleanup' })).map(({ name, bundleId }) => [name, bundleId]));
    return { n, names, bundles: names.map((name) => known.get(name) ?? '') };
  }

  const rowOf = (griddo: Griddo, name = '') => griddo.page.getByRole('row').filter({ hasText: name });

  test('one refuses, and the others leave', async ({ desk, griddo }) => {
    const { n, names, bundles } = await askToRemove(griddo, desk);
    expect(n).toBe(AWAY);
    await desk.iphone({ faults: [{ refusesRemoval: bundles[1] ?? '' }] });
    await griddo.button('clean.dGo', { n }).click();
    await griddo.titled('clean.doneT', { n: n - 1 });
    await expect(rowOf(griddo, names[0])).toContainText(griddo.t('clean.gone'));
    await expect(rowOf(griddo, names[1])).toContainText(griddo.t('clean.stays'));
    expect((await desk.call({ type: 'cleanup' })).filter(({ offloaded }) => offloaded).map(({ name }) => name)).toEqual([names[1]]);
  });

  test('a refusal of the iPhone is not told as a stop of the person', async ({ desk, griddo }) => {
    const { n, bundles } = await askToRemove(griddo, desk);
    await desk.iphone({ faults: [{ refusesRemoval: bundles[1] ?? '' }] });
    await griddo.button('clean.dGo', { n }).click();
    await griddo.titled('clean.doneT', { n: n - 1 });
    await expect(griddo.note('clean.refusedS', { n: 1 })).toBeVisible();
    expect(await griddo.note('clean.stopS', { n: 1 }).count()).toBe(0);
  });

  test('stopped in the middle, the others stay', async ({ desk, griddo }) => {
    const { n } = await askToRemove(griddo, desk);
    // For there to be time to stop.
    await desk.iphone({ delayMs: 800 });
    await griddo.button('clean.dGo', { n }).click();
    await griddo.titled('clean.runT', { i: 2, n });
    await griddo.button('clean.stop').click();
    await desk.iphone({ delayMs: 0 });
    await expect(griddo.button('clean.next')).toBeVisible();

    const left = (await desk.call({ type: 'cleanup' })).filter(({ suggestion }) => suggestion !== null).length;
    expect(left).toBeGreaterThan(0);
    expect(left).toBeLessThan(n);
    await griddo.titled('clean.doneT', { n: n - left });
    await expect(griddo.note('clean.stopS', { n: left })).toBeVisible();
    await expect(griddo.page.getByRole('cell', { name: griddo.t('clean.stays'), exact: true })).toHaveCount(left);
  });

  test('the cable comes out, and it says what it does not know', async ({ desk, griddo }) => {
    const { n, names, bundles } = await askToRemove(griddo, desk);
    await desk.iphone({ faults: [{ dropsOnRemoval: bundles[1] ?? '' }] });
    await griddo.button('clean.dGo', { n }).click();
    await expect(griddo.note('clean.brokeT')).toBeVisible();
    await expect(griddo.note('clean.lost')).toBeVisible();
    await expect(rowOf(griddo, names[0])).toBeVisible();
    await expect(rowOf(griddo, names[1])).toContainText(griddo.t('clean.unsure'));
    await expect(rowOf(griddo, names[2])).toContainText(griddo.t('clean.stays'));
  });
});
