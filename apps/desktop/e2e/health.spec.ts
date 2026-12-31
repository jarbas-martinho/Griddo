import { expect, test } from './support/test';

test('tells how the iPhone is, what grew and what it does not know', async ({ desk, griddo, page }) => {
  await griddo.open();
  await griddo.go('health');
  await griddo.titled('hl.title');
  await griddo.button('hl.go').click();
  await expect(griddo.button('hl.again')).toBeVisible();
  const stage = page.getByRole('main');
  await expect(stage.getByText(griddo.t('hl.firstTime'))).toBeVisible();
  await expect(stage.getByText(griddo.t('hl.capacity'))).toBeHidden();
  await griddo.button('hl.advanced').click();
  await expect(stage.getByText(griddo.t('hl.capacity'))).toBeVisible();

  const [first] = (await desk.call({ type: 'health' }))?.apps ?? [];
  if (!first) throw new Error('There are no apps.');
  await desk.iphone({ sizes: { [first.bundleId]: { app: (first.appBytes ?? 0) - 80e6, data: (first.dataBytes ?? 0) + 1.2e9 } } });
  await griddo.button('hl.again').click();
  const grew = page.getByRole('region', { name: griddo.t('hl.grew') });
  await expect(grew.getByRole('listitem').filter({ hasText: first.name })).toContainText(/went up by 1\.2.GB.*went down by 80.MB/);
  await expect(page.getByRole('img', { name: /Free space in 2 measurements/ })).toBeVisible();

  await test.step('the history is off until the person wants it, and can be erased', async () => {
    const keep = griddo.sheet.getByRole('switch', { name: griddo.t('hl.keep') });
    await expect(keep).not.toBeChecked();
    await keep.click();
    await expect(keep).toBeChecked();
    await griddo.button('hl.again').click();
    await expect(griddo.button('hl.forget')).toBeVisible();
    await griddo.button('hl.forget').click();
    await griddo.button('hl.erase').click();
    await expect(griddo.button('hl.forget')).toBeHidden();
    expect((await desk.call({ type: 'healthHistory' })).kept).toEqual([]);
  });

  await griddo.button('hl.clean').click();
  await expect(page.getByRole('main').getByRole('checkbox', { checked: true })).toHaveCount(0);
});

test('the battery and the space that the iPhone hides are not zeros', async ({ desk, griddo, page }) => {
  await desk.iphone({ faults: ['hidesCondition'] });
  await griddo.open();
  await griddo.go('health');
  await griddo.button('hl.go').click();
  await expect(griddo.button('hl.again')).toBeVisible();
  await expect(page.getByRole('main').getByText(new RegExp(`${griddo.t('hl.notTold')}|${griddo.t('hl.failed')}`)).first()).toBeVisible();
});
