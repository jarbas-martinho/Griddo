import type { ContactsView, Language, Theme } from '../src/service/types';
import { GOOD_KEY, MODEL, numbersOf, wordsOf } from './support/ai';
import type { Desk } from './support/desk';
import type { Griddo } from './support/griddo';
import { inEachSize, looksRightHere } from './support/looks';
import { expect, test } from './support/test';

const LOGIN = { email: 'lia@example.com', password: 'abcd-efgh-ijkl-mnop' };
const BRUNO = 'Bruno Teles';

/** Writes at the door what the person would, and waits for the contacts. */
async function enter(griddo: Griddo): Promise<void> {
  await griddo.visit();
  await griddo.go('contacts');
  await griddo.titled('ct.doorT');
  await griddo.page.getByRole('textbox', { name: griddo.t('ct.email') }).fill(LOGIN.email);
  await griddo.page.getByLabel(griddo.t('ct.password'), { exact: true }).fill(LOGIN.password);
  await griddo.button('ct.enter').click();
  await expect(griddo.button('ct.leave')).toBeVisible();
}

const accountNow = async (desk: Desk) => {
  const view = await desk.call({ type: 'contacts' });
  if (!view) throw new Error('No account is open.');
  return view;
};
/** The contacts as the service has them, by name. */
const contact = async (desk: Desk, name: string) => {
  const found = (await accountNow(desk)).contacts.find((one) => one.name === name);
  if (!found) throw new Error(`${name} is not in the account.`);
  return found;
};

/** How many are going to be written: with a suggestion that is marked, or changed by hand. */
const pickedOf = ({ contacts }: ContactsView) => contacts.filter(({ isPicked, tips }) => isPicked || tips.some(({ isOn }) => isOn)).length;

const everyone = (griddo: Griddo) => griddo.page.getByRole('radio', { name: griddo.t('ct.everyone') });
const field = (griddo: Griddo, name: 'ct.f.company' | 'ct.f.note' | 'ct.f.first') => griddo.page.getByRole('textbox', { name: griddo.t(name), exact: true });
/** The button that opens the last question, by what it is and not by its count. */
const goOn = (griddo: Griddo) => griddo.sheet.locator('.sp-foot .btn-ink');

/** Leaves only what the person wrote by hand to be written. */
async function onlyByHand(desk: Desk): Promise<void> {
  const { contacts } = await accountNow(desk);
  const picks = contacts.flatMap(({ id, tips }) => tips.map((tip) => ({ contact: id, tip: tip.id })));
  await desk.call({ type: 'pickTips', picks, isOn: false });
}

async function edit(griddo: Griddo, name: string, company: string): Promise<void> {
  await everyone(griddo).click();
  await griddo.button('ct.edit', { a: name }).click();
  await field(griddo, 'ct.f.company').fill(company);
  await griddo.button('ct.ed.keep').click();
  await expect(goOn(griddo)).toBeVisible();
}

test('the door asks for an app password, and refuses what is not one without sending it', async ({ desk, griddo }) => {
  await griddo.visit();
  await griddo.go('contacts');
  const password = griddo.page.getByLabel(griddo.t('ct.password'), { exact: true });
  await griddo.page.getByRole('textbox', { name: griddo.t('ct.email') }).fill(LOGIN.email);
  await password.fill('my usual password');
  await griddo.button('ct.enter').click();
  await expect(griddo.note('fail.contacts.notAppPassword')).toBeVisible();

  await desk.contacts({ faults: ['refusesPassword'] });
  await password.fill(LOGIN.password);
  await griddo.button('ct.enter').click();
  await expect(griddo.note('fail.account.wrongPassword')).toBeVisible();

  await desk.contacts({ faults: [] });
  await griddo.button('ct.enter').click();
  await expect(griddo.button('ct.leave')).toBeVisible();
});

test('from the door to the contacts written, and back again', async ({ desk, griddo, page }) => {
  await enter(griddo);
  const before = await accountNow(desk);
  const picked = pickedOf(before);
  expect(picked).toBeGreaterThan(0);

  await test.step('the suggestions start closed, and the guesses are not marked', async () => {
    const groups = page.getByRole('table', { name: griddo.t('ct.tips') }).locator('.fold');
    expect(new Set(await groups.evaluateAll((all) => all.map((one) => one.getAttribute('aria-expanded'))))).toEqual(new Set(['false']));
    for (const tip of before.contacts.flatMap(({ tips }) => tips)) if (tip.isGuess) expect(tip.isOn).toBe(false);
  });

  await test.step('nothing is written before the last yes', async () => {
    await goOn(griddo).click();
    await expect(griddo.dialog).toHaveAccessibleName(griddo.t('ct.w.t', { n: picked }));
    await griddo.button('g.cancel').click();
    expect((await accountNow(desk)).copies).toBe(0);
  });

  await test.step('they are written and checked', async () => {
    await goOn(griddo).click();
    await griddo.button('ct.w.go', { n: picked }).click();
    await griddo.titled('ct.done.written', { n: picked });
    await expect(griddo.note('ct.done.s')).toBeVisible();
    const now = await accountNow(desk);
    expect(now.copies).toBe(1);
    expect(now.contacts).toHaveLength(before.contacts.length);
    expect(pickedOf(now)).toBe(0);
  });

  await test.step('and the snapshot takes them back', async () => {
    await griddo.button('g.undo').click();
    await griddo.button('ct.w.undoGo', { n: picked }).click();
    await griddo.titled('ct.done.undone', { n: picked });
    const now = await accountNow(desk);
    expect(now.copies).toBe(2);
    expect(now.contacts.map(({ now: fields }) => fields)).toEqual(before.contacts.map(({ now: fields }) => fields));
  });
});

test('a contact is edited whole, and only what was asked changes', async ({ desk, griddo, page }) => {
  await enter(griddo);
  await onlyByHand(desk);
  await page.reload();
  await griddo.go('contacts');
  await everyone(griddo).click();
  const { now: before } = await contact(desk, BRUNO);
  await griddo.button('ct.edit', { a: BRUNO }).click();
  await field(griddo, 'ct.f.company').fill('Estúdio Lume');
  await griddo.button('ct.f.note').click();
  await expect(field(griddo, 'ct.f.note')).toBeFocused();
  await field(griddo, 'ct.f.note').fill('First line\nSecond; line, with \\ marks');
  await griddo.button('ct.ed.keep').click();
  await goOn(griddo).click();
  await griddo.button('ct.w.go', { n: 1 }).click();
  await griddo.titled('ct.done.written', { n: 1 });
  expect((await contact(desk, BRUNO)).now).toEqual({ ...before, company: 'Estúdio Lume', note: 'First line\nSecond; line, with \\ marks' });
});

test('a contact that changed on the iPhone meanwhile is not written over', async ({ desk, griddo, page }) => {
  await enter(griddo);
  await onlyByHand(desk);
  await page.reload();
  await griddo.go('contacts');
  await edit(griddo, BRUNO, 'Estúdio Lume');
  await desk.contacts({ faults: [{ changesFirst: BRUNO }] });
  await goOn(griddo).click();
  await griddo.button('ct.w.go', { n: 1 }).click();
  await griddo.titled('ct.done.none');
  await expect(griddo.note('ct.done.overtaken', { n: 1 })).toBeVisible();
  const { contacts } = await accountNow(desk);
  expect(contacts.filter(({ now }) => now.company === 'Estúdio Lume' && now.first === 'Bruno')).toHaveLength(0);
});

test('a connection that falls in the middle leaves nothing repeated, and says what is not known', async ({ desk, griddo }) => {
  await enter(griddo);
  await desk.contacts({ faults: [{ goesAwayAfter: 3 }] });
  await goOn(griddo).click();
  await griddo.dialog.locator('.btn-ink').click();
  await expect(griddo.sheet.getByRole('button', { name: griddo.t('ct.done.read') })).toBeVisible();
  await desk.contacts({ faults: [] });
  await griddo.button('ct.done.read').click();
  await expect(griddo.button('ct.leave')).toBeVisible();
  await expect(everyone(griddo)).toBeVisible();
});

test('the AI gets the names and nothing else, and only guesses', async ({ ai, desk, griddo }) => {
  await desk.giveKey(GOOD_KEY, MODEL);
  await enter(griddo);
  const { contacts } = await accountNow(desk);
  ai.reply = (request) => {
    const last = numbersOf(request).find(({ kind }) => kind !== '');
    return { contacts: last ? [{ number: last.number, name: `${last.name} ${last.kind}`, company: last.kind }] : [] };
  };
  await griddo.page.getByRole('button', { name: new RegExp(griddo.t('ct.g.company')) }).click();
  await griddo.button('ct.ai.cta').click();
  const names = griddo.dialog.getByRole('list', { name: griddo.t('ct.ai.list') }).getByRole('listitem');
  await expect(names).not.toHaveCount(0);
  expect(ai.chats).toHaveLength(0);
  await griddo.button('ct.ai.send', { n: await names.count() }).click();
  await griddo.said('ct.ai.found', { n: 1 });

  expect(ai.chats).toHaveLength(1);
  const raw = ai.chats.map(({ raw: sent }) => sent).join();
  for (const { now } of contacts) {
    for (const { value } of [...now.phones, ...now.emails]) expect(raw, 'no phone and no e-mail leaves').not.toContain(value);
    if (now.note) expect(raw, 'no note leaves').not.toContain(now.note);
  }
  expect(ai.chats.map(({ body }) => (body ? wordsOf(body) : '')).join()).not.toContain(LOGIN.email);
  const guesses = (await accountNow(desk)).contacts.flatMap(({ tips }) => tips).filter(({ company }) => company?.clue.type === 'ai');
  expect(guesses.map(({ isOn }) => isOn)).toEqual([false]);
});

test('all of it by keyboard: a contact is opened, left and its place is not lost', async ({ griddo, page }) => {
  await enter(griddo);
  await everyone(griddo).focus();
  await griddo.press('ArrowRight');
  await expect(everyone(griddo)).toBeChecked();
  const row = griddo.button('ct.edit', { a: BRUNO });
  await row.focus();
  await griddo.press('Enter');
  await expect(field(griddo, 'ct.f.company')).toBeVisible();
  await griddo.button('g.cancel').click();
  await expect(row).toBeFocused();
  await expect(page.locator('.dialog')).toHaveCount(0);
});

const WINDOWS: { language: Language; theme: Theme }[] = [{ language: 'en-US', theme: 'light' }, { language: 'pt-BR', theme: 'dark' }];

for (const { language, theme } of WINDOWS) {
  test(`every screen of the contacts in ${language}, ${theme}`, async ({ ai, desk, griddo, page }) => {
    test.slow();
    griddo.language = language;
    await desk.settle({ language, theme });
    await desk.giveKey(GOOD_KEY, MODEL);
    ai.reply = () => ({ contacts: [] });
    const look = (where: string) => test.step(where, () => inEachSize(page, () => looksRightHere(page, where)));

    await griddo.visit();
    await griddo.go('contacts');
    await look('the door');
    await desk.contacts({ delayMs: 1_500 });
    await page.getByRole('textbox', { name: griddo.t('ct.email') }).fill(LOGIN.email);
    await page.getByLabel(griddo.t('ct.password'), { exact: true }).fill(LOGIN.password);
    await griddo.button('ct.enter').click();
    await griddo.titled('ct.read.sheet');
    await looksRightHere(page, 'the reading');
    await desk.contacts({ delayMs: 0 });
    await expect(griddo.button('ct.leave')).toBeVisible();
    await look('the suggestions');
    await griddo.button('ct.unfoldAll').click();
    await look('the suggestions, all open');
    await griddo.button('ct.ai.cta').click();
    // The names come from the service first, and an Escape before the dialog would close nothing.
    await expect(griddo.dialog).toBeVisible();
    await looksRightHere(page, 'what the AI gets');
    await griddo.press('Escape');
    await page.getByRole('button', { name: new RegExp(griddo.t('ct.compareA', { a: '' }).trim()) }).first().click();
    await looksRightHere(page, 'the same person twice');
    await griddo.press('Escape');

    await everyone(griddo).click();
    await look('everyone');
    await griddo.button('ct.edit', { a: BRUNO }).click();
    for (const part of ['ct.f.birthday', 'ct.l.addresses', 'ct.f.note', 'ct.l.emails', 'ct.l.dates', 'ct.l.related'] as const) await griddo.button(part).last().click();
    await field(griddo, 'ct.f.company').fill('Estúdio Lume');
    await look('a contact with everything');
    await griddo.button('g.cancel').click();

    const picked = pickedOf(await accountNow(desk));
    await goOn(griddo).click();
    await looksRightHere(page, 'the last question');
    await griddo.dialog.locator('.btn-ink').click();
    await expect(griddo.note('ct.done.s')).toBeVisible();
    await look('the result');
    await griddo.button('ct.copies', { a: 1 }).click();
    await expect(griddo.button('ct.cp.cta', { n: picked })).toBeVisible();
    await look('the snapshots');
  });
}
