import { expect, test } from './support/test';

/** Only in the App Library. Any write brings them to the end of the last screen. */
const IN_LIBRARY = ['Loja de Sapatos', 'Quiz da Firma', 'Clube de Vinhos'];
/** An app of iOS that does the same, and that nothing tells beforehand. */
const OF_IOS = 'Dicas';

test('from the cable to the screens restored', async ({ desk, griddo, page }) => {
  await griddo.open();
  await griddo.titled('connect.done', { name: 'iPhone de teste' });
  const before = await desk.screens();

  await test.step('the copy is already there', async () => {
    await griddo.button('connect.cta').click();
    await griddo.titled('copy.done');
    await expect(griddo.step('copies')).toHaveText(/1$/);
  });

  await test.step('what is used, answered without pictures', async () => {
    await griddo.button('copy.next').click();
    await griddo.titled('usage.title');
    await griddo.button('usage.byHand').click();
    const booking = page.getByRole('group', { name: 'Booking', exact: true });
    await booking.getByRole('button', { name: griddo.t('usage.m0'), exact: true }).click();
    await expect(booking.getByRole('button', { name: griddo.t('usage.m0'), exact: true })).toHaveAttribute('aria-pressed', 'true');
    await griddo.button('usage.next').click();
  });

  await test.step('one app is removed, after a clear yes', async () => {
    await expect(page.getByRole('checkbox', { name: 'Booking' })).toBeChecked();
    // iOS took these away, and nothing tells when they were used: they only leave if the person checks them.
    await expect(page.getByRole('checkbox', { name: griddo.t('clean.cloudAll') })).not.toBeChecked();
    await griddo.button('clean.cta', { n: 1 }).click();

    await expect(griddo.dialog).toHaveAccessibleName(griddo.t('clean.dT', { n: 1 }));
    await expect(griddo.button('clean.dGo', { n: 1 })).toBeDisabled();
    await griddo.dialog.getByRole('checkbox', { name: griddo.t('clean.dC', { n: 1 }) }).check();
    await griddo.button('clean.dGo', { n: 1 }).click();
    await griddo.titled('clean.doneT', { n: 1 });
    await expect(griddo.note('clean.doneS')).toBeVisible();
    expect((await desk.screens()).flat()).not.toContain('Booking');
  });

  await test.step('the rules suggest an arrangement', async () => {
    await griddo.button('clean.next').click();
    await griddo.titled('scr.title');
    await griddo.button('ai.go').click();
    await griddo.titled('ai.pT');
    await griddo.button('ai.use').click();
    await griddo.said('scr.t.applied');
  });

  await test.step('it is reviewed, written and checked', async () => {
    await griddo.review();
    await expect(griddo.note('w.k4')).toBeVisible();
    const wanted = await desk.proposed();
    await griddo.write();
    await griddo.titled('w.doneT');
    await expect(griddo.note('w.doneS')).toBeVisible();
    await expect(griddo.note('w.cameT', { n: IN_LIBRARY.length + 1 })).toBeVisible();
    expect(await desk.screens()).toEqual(wanted.with(-1, [...wanted.at(-1) ?? [], OF_IOS]));
    expect(wanted).not.toEqual(before);
  });

  await test.step('the copy brings the old order back', async () => {
    await griddo.go('copies');
    await page.getByRole('radio', { name: griddo.t('cp.orig') }).click();
    await expect(griddo.sheet).toContainText('Booking');
    await griddo.button('cp.cta').click();
    await griddo.titled('cp.check');
    await griddo.button('cp.write').click();
    await griddo.titled('cp.rDone');

    const was = before.map((place) => place.filter((name) => name !== 'Booking'));
    // No copy can hide them again: that is only possible on the iPhone.
    const screens = await desk.screens();
    expect(screens.map((place) => place.filter((name) => ![...IN_LIBRARY, OF_IOS].includes(String(name))))).toEqual(was);
    expect(screens.at(-1)?.slice(was.at(-1)?.length).sort()).toEqual([...IN_LIBRARY, OF_IOS].sort());
  });
});

test('the second half of a double click does not skip a step', async ({ griddo, page }) => {
  await griddo.open();
  // The button of the next step comes to the same place.
  await griddo.button('connect.cta').click();
  await expect(griddo.button('copy.next')).toBeEnabled();
  await page.mouse.down({ clickCount: 2 });
  await page.mouse.up({ clickCount: 2 });
  await griddo.titled('copy.done');
});

test('the steps can be taken without cleaning anything', async ({ desk, griddo }) => {
  await griddo.open();
  await griddo.go('usage');
  await griddo.button('usage.skip').click();
  await griddo.titled('scr.title');
  await griddo.go('clean');
  await griddo.button('clean.skip').click();
  await griddo.titled('scr.title');

  await griddo.button('scr.next').click();
  await expect(griddo.note('w.ch.none')).toBeVisible();
  await expect(griddo.button('w.cta')).toBeDisabled();
  expect((await desk.call({ type: 'refresh' })).draft.changed).toBe(false);
});
