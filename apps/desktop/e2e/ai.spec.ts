import { GOOD_KEY, MODEL, numbersOf, oneScreen, picturesOf, wordsOf } from './support/ai';
import type { Griddo } from './support/griddo';
import { blackOf, DOT, holds, sizeOf, withNote } from './support/pictures';
import { expect, test } from './support/test';

const ADDRESS = '127.0.0.1';

const byAi = (griddo: Griddo) => griddo.page.getByRole('radio', { name: new RegExp(`${griddo.t('ai.noKey')}|${griddo.t('ai.byAiS')}`) });
/** Goes to the screens with the AI chosen. */
async function withAi(griddo: Griddo): Promise<void> {
  await griddo.arrange();
  await griddo.sheet.getByText(griddo.t('ai.byAiS')).click();
  await expect(byAi(griddo)).toBeChecked();
}

test('a wrong key is refused, and a good one opens the models', async ({ ai, griddo }) => {
  await griddo.arrange();
  await griddo.button('ai.addKey').click();
  const { dialog } = griddo;
  await expect(dialog.getByRole('radio', { name: new RegExp(griddo.t('key.other')) })).toBeChecked();
  await expect(dialog.getByRole('textbox', { name: griddo.t('key.address') })).toHaveValue(ai.address);
  const key = dialog.getByLabel(griddo.t('key.optional'));
  await expect(key).toHaveAttribute('type', 'password');

  await key.fill('wrong-key');
  await griddo.button('key.save').click();
  await expect(dialog.getByText(griddo.t('fail.ai.wrongKey'))).toBeVisible();
  await expect(griddo.button('key.done')).toBeHidden();

  await key.fill(GOOD_KEY);
  await expect(dialog.getByText(griddo.t('fail.ai.wrongKey'))).toBeHidden();
  await key.press('Enter');
  await expect(dialog.getByText(griddo.t('key.pick'))).toBeVisible();
  await expect(griddo.button('key.done')).toBeDisabled();
  await expect(key).toHaveValue('');
  await dialog.getByRole('combobox', { name: griddo.t('key.model') }).selectOption(MODEL);
  await expect(dialog.getByText(griddo.t('key.ok'))).toBeVisible();
  await griddo.button('key.done').click();

  await expect(byAi(griddo)).toBeChecked();
  await expect(griddo.button('g.change')).toBeVisible();
  expect(ai.asked.map(({ path, key: sent }) => [path, sent])).toEqual([['/v1/models', 'wrong-key'], ['/v1/models', GOOD_KEY]]);
});

test('a suggestion arrives, and is dropped or kept', async ({ ai, desk, griddo }) => {
  await desk.giveKey(GOOD_KEY, MODEL);
  await withAi(griddo);
  await griddo.sheet.getByRole('textbox', { name: griddo.t('ai.note') }).fill('Banks on the first screen');
  const before = await griddo.names(1).allTextContents();

  const release = ai.hold();
  await griddo.button('ai.go').click();
  await griddo.titled('ai.thT');
  release();
  await griddo.titled('ai.pT');
  await expect(griddo.sheet).toContainText('One screen, and the rest in a folder.');
  await expect(griddo.names(1).last()).toHaveText('Resto');
  await expect(griddo.screen(2)).toBeHidden();
  await expect(griddo.button('g.undo')).toBeDisabled();

  await griddo.button('ai.drop').click();
  await griddo.titled('scr.title');
  await expect(griddo.names(1)).toHaveText(before);

  await griddo.button('ai.go').click();
  await griddo.button('ai.use').click();
  await griddo.said('scr.t.applied');
  await expect(griddo.names(1).last()).toHaveText('Resto');
  await griddo.review();
  await expect(griddo.note('w.ch.pagesLess', { n: 4 })).toBeVisible();
  expect(ai.chats).toHaveLength(2);
  expect(ai.chats[0]?.key).toBe(GOOD_KEY);
  expect(ai.chats[0]?.body?.model).toBe(MODEL);
});

test('asking can be stopped', async ({ ai, desk, griddo }) => {
  await desk.giveKey(GOOD_KEY, MODEL);
  await withAi(griddo);
  const before = await griddo.names(1).allTextContents();
  ai.hold();
  await griddo.button('ai.go').click();
  await griddo.titled('ai.thT');
  await griddo.button('ai.stop').click();
  await griddo.titled('scr.title');
  await expect(griddo.note('ai.failT')).toBeHidden();
  await expect(griddo.names(1)).toHaveText(before);
  await expect(griddo.button('ai.go')).toBeEnabled();
});

test('what is shown is what is sent: names, and no identifier or date', async ({ ai, desk, griddo }) => {
  await desk.neverUsed();
  const installed = await desk.call({ type: 'cleanup' });
  await desk.call({ type: 'setLastUses', uses: Object.fromEntries(installed.map(({ bundleId }) => [bundleId, { type: 'on', date: '2024-02-29' }])) });
  await desk.giveKey(GOOD_KEY, MODEL);
  await withAi(griddo);
  await griddo.sheet.getByRole('textbox', { name: griddo.t('ai.note') }).fill('Banks on the first screen');
  await griddo.button('ai.what').click();
  await griddo.button('ai.sentAll').click();
  await expect(griddo.dialog).toHaveAccessibleName(new RegExp(ADDRESS));
  const shown = await griddo.dialog.getByRole('region', { name: griddo.t('sent.yours') }).textContent();
  await griddo.button('sent.rules').click();
  const rules = await griddo.dialog.getByRole('region', { name: griddo.t('sent.rules') }).textContent();
  expect(ai.asked).toEqual([]);
  await griddo.dialog.getByRole('button', { name: griddo.t('g.close') }).click();

  await griddo.button('ai.go').click();
  await griddo.titled('ai.pT');
  const [chat] = ai.chats;
  if (!chat?.body) throw new Error('Nothing arrived.');
  expect(wordsOf(chat.body)).toBe(shown);
  expect(chat.body.messages[0]).toEqual({ role: 'system', content: rules });
  expect(wordsOf(chat.body)).toContain('Banks on the first screen');

  const { items, device } = await desk.call({ type: 'refresh' });
  expect(numbersOf(wordsOf(chat.body)).map(({ name }) => name).sort()).toEqual(items.map(({ name }) => name).sort());
  // Everything that arrived, and not only the words: the system would be another way out.
  for (const { bundleId } of installed) expect(chat.raw).not.toContain(bundleId);
  for (const { id } of items) expect(chat.raw).not.toContain(id.slice(id.indexOf(':') + 1));
  expect(chat.raw).not.toMatch(/\d{4}-\d{2}-\d{2}/);
  for (const secret of [device.id, device.name, GOOD_KEY]) expect(chat.raw).not.toContain(secret);
});

test('with the rules, nothing is sent', async ({ ai, desk, griddo }) => {
  await desk.giveKey(GOOD_KEY, MODEL);
  await griddo.arrange();
  await griddo.sheet.getByText(griddo.t('ai.byRulesS')).click();
  await griddo.button('ai.what').click();
  await expect(griddo.note('ai.sentRules')).toBeVisible();
  await griddo.button('ai.go').click();
  await griddo.titled('ai.pT');
  expect(ai.asked).toEqual([]);
});

test('an answer that forgets an app loses nothing', async ({ ai, desk, griddo }) => {
  await desk.giveKey(GOOD_KEY, MODEL);
  ai.reply = (request) => oneScreen(request, 1);
  await withAi(griddo);
  await griddo.button('ai.go').click();
  await griddo.titled('ai.pT');
  await expect(griddo.note('ai.forgotT', { n: 1 })).toBeVisible();
  await expect(griddo.names(1).last()).toHaveText('Música');
});

test('an answer without sense leaves the screens alone, and the rules help', async ({ ai, desk, griddo }) => {
  await desk.giveKey(GOOD_KEY, MODEL);
  ai.reply = () => ({ nothing: 'useful' });
  await withAi(griddo);
  const before = await griddo.names(1).allTextContents();
  await griddo.button('ai.go').click();
  await expect(griddo.note('ai.failT')).toBeVisible();
  await expect(griddo.note('fail.ai.badAnswer')).toBeVisible();
  await expect(griddo.names(1)).toHaveText(before);
  await griddo.button('ai.badRules').click();
  await griddo.titled('ai.pT');
});

test('a key that stops working can be changed', async ({ desk, griddo, ai }) => {
  await desk.giveKey('old-key', MODEL);
  await withAi(griddo);
  await griddo.button('ai.go').click();
  await expect(griddo.sheet).toContainText(griddo.t('ai.badS'));
  expect(ai.chats).toHaveLength(1);
  await griddo.button('ai.badKey').click();
  await griddo.dialog.getByLabel(griddo.t('key.optional')).fill(GOOD_KEY);
  await griddo.button('key.save').click();
  await griddo.button('key.done').click();
  await griddo.button('ai.go').click();
  await griddo.titled('ai.pT');
});

test('the pictures of the usage are read, checked and used in the cleanup', async ({ ai, desk, griddo, page }) => {
  await desk.giveKey(GOOD_KEY, MODEL);
  const [old, never] = ['Kindle', 'Reddit'];
  ai.reply = (request) => {
    const of = (name: string) => numbersOf(request).find((one) => one.name === name)?.number ?? 0;
    return {
      apps: [
        { number: of(old), name: old, lastUse: 'date', date: '2024-02-29' },
        { number: of(never), name: never, lastUse: 'never', date: '' },
        { number: 0, name: 'Something else', lastUse: 'unknown', date: '' },
      ],
    };
  };
  await griddo.open();
  await griddo.go('usage');
  await expect(griddo.sheet).toContainText(ADDRESS);
  const place = 'Taken at home';
  const buffer = withNote(DOT, place);
  await page.locator('input[type=file]').setInputFiles([{ name: 'one.png', mimeType: 'image/png', buffer }, { name: 'two.png', mimeType: 'image/png', buffer }]);
  await griddo.titled('usage.ready', { n: 2 });
  await expect(page.getByRole('img', { name: 'one.png' })).toBeVisible();
  expect(ai.asked).toEqual([]);

  await griddo.button('usage.read', { n: 2 }).click();
  await griddo.titled('usage.check');
  await expect(page.getByLabel(griddo.t('usage.date', { a: old }))).toHaveValue('2024-02-29');
  await expect(griddo.sheet).toContainText('Something else');
  const [chat] = ai.chats;
  if (!chat?.body) throw new Error('Nothing arrived.');
  const sent = picturesOf(chat.body);
  expect(sent.map(sizeOf)).toEqual([[1, 1], [1, 1]]);
  // Only what is seen leaves, and not what the file says beside it.
  expect(sent.filter((picture) => holds(picture, place))).toEqual([]);
  for (const { bundleId } of await desk.call({ type: 'cleanup' })) expect(chat.raw).not.toContain(bundleId);

  await griddo.button('usage.use').click();
  await griddo.titled('usage.got', { a: 2, b: (await desk.call({ type: 'cleanup' })).length });
  await griddo.button('usage.next').click();
  await expect(page.getByRole('checkbox', { name: old })).toBeChecked();
  await expect(page.getByRole('checkbox', { name: never })).toBeChecked();
  await expect(page.getByRole('row').filter({ hasText: never })).toContainText(griddo.t('d.never'));
});

test('the screenshots arrive by the cable, and the ones from before stay on the iPhone', async ({ ai, desk, griddo, page }) => {
  await desk.giveKey(GOOD_KEY, MODEL);
  ai.reply = () => ({ apps: [] });
  await desk.iphone({ screenshots: 1 });
  await griddo.open();
  await griddo.go('usage');
  await expect(page.getByRole('heading', { name: griddo.t('usage.cableT') })).toBeVisible();

  await desk.iphone({ screenshots: 1, faults: ['savesScreenshotsLate'] });
  await griddo.titled('usage.ready', { n: 1 });
  await expect(page.getByRole('img', { name: 'IMG_0002.PNG' })).toBeVisible();
  await desk.iphone({ screenshots: 1 });
  await griddo.titled('usage.ready', { n: 2 });
  await expect(page.getByRole('img', { name: /IMG_/ })).toHaveCount(2);
  expect(ai.asked).toEqual([]);

  await griddo.button('usage.read', { n: 2 }).click();
  await griddo.titled('usage.check');
  expect(ai.chats.flatMap(({ body }) => (body ? picturesOf(body) : []))).toHaveLength(2);
});

test('a large picture is made smaller before it leaves', async ({ ai, desk, griddo, page }) => {
  const { pictures } = await desk.call({ type: 'settings' });
  await desk.settle({ pictures: { ...pictures, longestSide: 640 } });
  await desk.giveKey(GOOD_KEY, MODEL);
  ai.reply = () => ({ apps: [] });
  await griddo.open();
  await griddo.go('usage');
  await page.locator('input[type=file]').setInputFiles({ name: 'large.png', mimeType: 'image/png', buffer: blackOf(1280, 832) });
  await griddo.button('usage.read', { n: 1 }).click();
  await griddo.titled('usage.check');
  const sent = ai.chats.flatMap(({ body }) => (body ? picturesOf(body) : []));
  expect(sent.map(sizeOf)).toEqual([[640, 416]]);
});
