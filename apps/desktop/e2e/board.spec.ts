import type { Request } from '@playwright/test';
import type { ServiceRequest } from '../src/service/types';
import { makeSmallest } from './support/looks';
import { expect, test } from './support/test';

const SCREEN_4 = [
  'Blocos 3D', 'Agenda', 'Meet', 'Airbnb', 'Futebol ao Vivo', 'Ônibus Agora', 'Editor de Vídeo', 'Intranet', 'Notícias da Hora', 'Duolingo', 'Saúde',
  'Padaria do Bairro',
];
const SCREEN_5 = ['Hotel Mar Azul', 'Corrida Livre', 'Música'];
const DOCK = ['Telefone', 'WhatsApp', 'Safari', 'Câmera'];

/** The same names, with one of them somewhere else. */
const moved = (names: string[], name: string, index: number) => names.filter((one) => one !== name).toSpliced(index, 0, name);

test.beforeEach(async ({ griddo }) => { await griddo.arrange(); });

test('dragging an app opens a gap, and letting go puts it there', async ({ griddo }) => {
  await griddo.lookAt(4);
  await griddo.take(griddo.app('Duolingo'));
  await griddo.carryTo(griddo.app('Agenda'), 'before');
  await expect(griddo.names(4)).toHaveText(moved(SCREEN_4, 'Duolingo', 1));
  await griddo.letGo();

  await expect(griddo.names(4)).toHaveText(moved(SCREEN_4, 'Duolingo', 1));
  await expect(griddo.button('g.undo')).toBeEnabled();
});

test('an app goes to another screen, and the message can undo it', async ({ griddo }) => {
  await griddo.lookAt(5);
  await griddo.take(griddo.app('Corrida Livre'));
  await griddo.carryTo(griddo.app('Airbnb'), 'after');
  await expect(griddo.names(4)).toHaveText(SCREEN_4.toSpliced(4, 0, 'Corrida Livre'));
  await griddo.letGo();
  await griddo.said('scr.t.moved', { a: 'Corrida Livre', b: griddo.t('scr.t.inscreen', { n: 4 }) });

  await griddo.toast.getByRole('button', { name: griddo.t('g.undo') }).click();
  await expect(griddo.names(4)).toHaveText(SCREEN_4);
  await expect(griddo.names(5)).toHaveText(SCREEN_5);
});

test('Escape in the middle of a drag leaves everything as it was', async ({ griddo, page }) => {
  await griddo.lookAt(4);
  await griddo.take(griddo.app('Duolingo'));
  await griddo.carryTo(griddo.app('Agenda'), 'before');
  await expect(griddo.names(4)).toHaveText(moved(SCREEN_4, 'Duolingo', 1));
  await griddo.press('Escape');
  await expect(griddo.ghost).not.toBeAttached();
  await page.mouse.up();

  await expect(griddo.names(4)).toHaveText(SCREEN_4);
  await expect(griddo.button('g.undo')).toBeDisabled();
});

test('Escape with an app that left its folder stays where the person was', async ({ griddo, page }) => {
  await griddo.lookAt(3);
  const folder = griddo.folder('Jogos');
  await folder.click();
  await griddo.take(griddo.inside('Palavras Cruzadas'));
  await griddo.carryTo(griddo.app('Word'));
  await expect(griddo.dialog).toBeHidden();
  await griddo.press('Escape');
  await expect(griddo.ghost).not.toBeAttached();
  await page.mouse.up();

  await expect(folder).toBeFocused();
  await griddo.still(folder);
  await expect(folder).toBeInViewport();
});

test('with an app in the hand, no key changes the screens', async ({ griddo }) => {
  await griddo.lookAt(4);
  await griddo.take(griddo.app('Duolingo'));
  await griddo.carryTo(griddo.app('Agenda'), 'before');
  await griddo.letGo();
  const one = moved(SCREEN_4, 'Duolingo', 1);
  await expect(griddo.names(4)).toHaveText(one);

  await griddo.take(griddo.app('Airbnb'));
  await griddo.press('Control+z');
  await expect(griddo.ghost).toBeAttached();
  await griddo.carryTo(griddo.app('Meet'), 'before');
  await expect(griddo.names(4)).toHaveText(moved(one, 'Airbnb', 3));
  await griddo.letGo();
  await expect(griddo.names(4)).toHaveText(moved(one, 'Airbnb', 3));
});

test('an app goes to what is under it after the wheel moved the screens', async ({ griddo, page }) => {
  const names = await griddo.names(1).allTextContents();
  await griddo.take(griddo.app('Mail'));
  await page.mouse.wheel(900, 0);
  await expect(griddo.screen(1)).not.toBeInViewport();
  await griddo.still(griddo.screen(4));
  await griddo.letGo();
  await expect(griddo.names(1)).toHaveText(names.filter((name) => name !== 'Mail'));
});

test('letting go right after the screens moved puts the app where they are now, and not back', async ({ griddo, page }) => {
  const names = await griddo.names(1).allTextContents();
  const opened = page.waitForResponse((response) => response.request().postData()?.includes('"preview"') ?? false);
  await griddo.take(griddo.app('Mail'));
  await opened;
  // The wheel stops over the middle of an app, before a folder has the time to form.
  await page.locator('.board .pages').evaluate(async (pages) => {
    pages.scrollLeft = 900;
    for (let frame = 0; frame < 2; frame += 1) await new Promise(requestAnimationFrame);
  });
  await griddo.letGo();
  await expect(griddo.names(1)).toHaveText(names.filter((name) => name !== 'Mail'));
});

test('no gap opens while the screens still move', async ({ griddo, page }) => {
  const isPreview = (request: Request) => request.postData()?.includes('"preview"') ?? false;
  const opened = page.waitForResponse((response) => isPreview(response.request()));
  await griddo.take(griddo.app('Mail'));
  await opened;
  let asked = 0;
  page.on('request', (request) => { if (isPreview(request)) asked += 1; });
  // The same place of the fourth screen stays under the pointer for much longer than a rest.
  await page.locator('.board .pages').evaluate(async (pages) => {
    pages.scrollLeft = 1055;
    for (let frame = 0; frame < 40; frame += 1) {
      await new Promise(requestAnimationFrame);
      pages.scrollLeft += frame % 2 ? 1 : -1;
    }
  });
  expect(asked).toBe(0);
  await expect(griddo.names(4).filter({ hasText: /^Mail$/ })).toHaveCount(1);
});

test('a gap that opens does not move the screens under the pointer', async ({ griddo, page }) => {
  await griddo.lookAt(5);
  await griddo.take(griddo.app('Corrida Livre'));
  await page.evaluate(() => {
    const window = globalThis as unknown as { brought: number };
    window.brought = 0;
    Element.prototype.scrollIntoView = () => { window.brought += 1; };
  });
  await griddo.carryTo(griddo.app('Airbnb'), 'after');
  await expect(griddo.names(4)).toHaveText(SCREEN_4.toSpliced(4, 0, 'Corrida Livre'));
  expect(await page.evaluate(() => (globalThis as unknown as { brought: number }).brought)).toBe(0);
});

test('letting go after Escape picks nothing, and the next click does', async ({ griddo, page }) => {
  const picked = page.getByRole('toolbar', { name: griddo.t('scr.sel', { n: 1 }) });
  await griddo.lookAt(4);
  await griddo.take(griddo.app('Duolingo'));
  await griddo.press('Escape');
  await expect(griddo.ghost).not.toBeAttached();
  await page.mouse.up();
  await expect(griddo.dock).toBeVisible();
  expect(await picked.count()).toBe(0);

  await griddo.app('Agenda').click();
  await expect(picked).toBeVisible();
});

test('letting go does not count as a click, and the next click does', async ({ griddo }) => {
  const app = griddo.app('Duolingo');
  await griddo.lookAt(4);
  await griddo.take(app);
  await griddo.carryTo(griddo.app('Agenda'), 'before');
  await griddo.letGo();
  await expect(griddo.names(4)).toHaveText(moved(SCREEN_4, 'Duolingo', 1));
  await expect(app).toHaveAttribute('aria-pressed', 'false');

  await app.click();
  await expect(app).toHaveAttribute('aria-pressed', 'true');
  await app.click();
  await expect(app).toHaveAttribute('aria-pressed', 'false');
});

test('an app over another one makes a folder, which asks for its name', async ({ griddo }) => {
  await griddo.lookAt(4);
  await griddo.take(griddo.app('Meet'));
  await griddo.carryTo(griddo.app('Airbnb'));
  await expect(griddo.app('Airbnb')).toHaveClass(/is-into/);
  await griddo.letGo();
  await griddo.said('scr.t.folder');

  const name = griddo.dialog.getByRole('textbox', { name: griddo.t('scr.folderName') });
  await expect(name).toBeFocused();
  await griddo.press('V', 'i', 'a', 'g', 'e', 'm', 'Enter', 'Escape');
  await expect(griddo.dialog).toBeHidden();
  await expect(griddo.folder('Viagem')).toHaveAccessibleName(griddo.t('scr.pos', { a: griddo.t('scr.folderA', { a: 'Viagem', n: 2 }), n: 4 }));

  await griddo.take(griddo.app('Intranet'));
  await griddo.carryTo(griddo.folder('Viagem'));
  await expect(griddo.folder('Viagem')).toHaveClass(/is-into/);
  await griddo.letGo();
  await griddo.said('scr.t.infolder', { a: 'Intranet', b: 'Viagem' });
  await griddo.folder('Viagem').click();
  await expect(griddo.dialog.locator('.lb')).toHaveText(['Airbnb', 'Meet', 'Intranet']);
});

test('a full screen refuses, and makes room when the person asks', async ({ griddo }) => {
  const second = await griddo.names(2).allTextContents();
  await griddo.lookAt(1);
  await griddo.take(griddo.app('Mail'));
  await griddo.carryTo(griddo.app('Facebook'), 'after');
  await expect(griddo.sheetOf(2)).toHaveClass(/is-full/);
  await expect(griddo.screen(2).getByText(griddo.t('scr.full'))).toBeVisible();
  await griddo.letGo();
  await griddo.said('fail.edit.screenTooFull');
  await expect(griddo.names(2)).toHaveText(second);
  await expect(griddo.app('Mail')).toHaveAccessibleName(griddo.t('scr.pos', { a: 'Mail', n: 1 }));

  await griddo.toast.getByRole('button', { name: griddo.t('scr.makeRoom') }).click();
  await expect(griddo.names(2)).toHaveText(second.toSpliced(2, 0, 'Mail').slice(0, -1));
  await expect(griddo.names(3).filter({ hasText: second.at(-1) ?? '' })).toHaveCount(1);
});

test('a full dock refuses, and with room it takes an app', async ({ griddo }) => {
  await griddo.take(griddo.app('Mail'));
  await griddo.carryTo(griddo.app('WhatsApp'));
  await expect(griddo.dock).toHaveClass(/is-full/);
  await griddo.letGo();
  await griddo.said('fail.edit.dockTooFull');
  await expect(griddo.names('dock')).toHaveText(DOCK);

  await griddo.take(griddo.app('Safari'));
  await griddo.carryTo(griddo.chip(4));
  await expect(griddo.chip(4)).toHaveClass(/is-hot/);
  await griddo.letGo();
  await griddo.said('scr.t.moved', { a: 'Safari', b: griddo.t('scr.t.inscreen', { n: 4 }) });
  await griddo.lookAt(1);
  await griddo.take(griddo.app('Mail'));
  await griddo.carryTo(griddo.app('WhatsApp'));
  await expect(griddo.names('dock')).toHaveText(['Telefone', 'Mail', 'WhatsApp', 'Câmera']);
  await griddo.letGo();
  await griddo.said('scr.t.moved', { a: 'Mail', b: griddo.t('scr.t.indock') });
  await expect(griddo.names('dock')).toHaveText(['Telefone', 'Mail', 'WhatsApp', 'Câmera']);
});

test('a widget does not go to the dock', async ({ griddo }) => {
  await griddo.lookAt(4);
  await griddo.take(griddo.widget('Blocos 3D'));
  await griddo.carryTo(griddo.app('WhatsApp'));
  await expect(griddo.dock).toHaveClass(/is-full/);
  await griddo.letGo();
  await griddo.said('fail.edit.widgetOutsideScreen');
  await expect(griddo.names('dock')).toHaveText(DOCK);
  await expect(griddo.names(4)).toHaveText(SCREEN_4);
});

test('a new screen comes from a drag or from what is picked', async ({ griddo, page }) => {
  const make = page.getByRole('button', { name: griddo.t('scr.new'), exact: true });
  await griddo.lookAt(5);
  await make.click();
  await griddo.said('scr.newHow');

  await griddo.take(griddo.app('Corrida Livre'));
  await griddo.carryTo(page.locator('[data-new-screen]'));
  await expect(page.locator('[data-new-screen]')).toHaveClass(/is-hot/);
  await griddo.letGo();
  await expect(griddo.names(6)).toHaveText(['Corrida Livre']);

  await griddo.lookAt(5);
  await griddo.app('Música').click();
  await griddo.lookAt(6);
  await make.click();
  await expect(griddo.names(7)).toHaveText(['Música']);
  await expect(griddo.names(5)).toHaveText(['Hotel Mar Azul']);
});

test('a click counts even when the picture of the app arrives in the middle of it', async ({ griddo, page }) => {
  let letPicturesIn = () => {};
  const pressed = new Promise<void>((resolve) => { letPicturesIn = resolve; });
  await page.route('**/call', async (route) => {
    const { type } = route.request().postDataJSON() as ServiceRequest;
    if (type === 'icon') await pressed;
    await route.continue();
  });
  await griddo.arrange();
  const app = griddo.app('Safari');
  await app.hover();
  await page.mouse.down();
  letPicturesIn();
  await expect(app.locator('img')).toBeVisible();
  await page.mouse.up();
  await expect(app).toHaveAttribute('aria-pressed', 'true');
});

test('several picked at once travel together and make a folder', async ({ griddo, page }) => {
  await griddo.lookAt(4);
  for (const name of ['Duolingo', 'Meet', 'Saúde']) await griddo.app(name).click({ modifiers: ['ControlOrMeta'] });
  const picked = page.getByRole('toolbar', { name: griddo.t('scr.sel', { n: 3 }) });
  await expect(picked).toBeVisible();

  await griddo.take(griddo.app('Saúde'));
  await expect(griddo.ghost).toContainText('3');
  await griddo.carryTo(griddo.app('Agenda'), 'before');
  await griddo.letGo();
  // They keep the order in which they were on the screen, and not the one of the clicks.
  const wanted = ['Blocos 3D', 'Meet', 'Duolingo', 'Saúde', ...SCREEN_4.slice(1).filter((name) => !['Meet', 'Duolingo', 'Saúde'].includes(name))];
  await expect(griddo.names(4)).toHaveText(wanted);

  for (const name of ['Duolingo', 'Meet']) await griddo.app(name).click({ modifiers: ['ControlOrMeta'] });
  await page.getByRole('toolbar', { name: griddo.t('scr.sel', { n: 2 }) }).getByRole('button', { name: griddo.t('scr.selMove') }).click();
  await griddo.menu.getByRole('menuitem', { name: griddo.t('scr.m.to', { n: 5 }) }).click();
  await griddo.said('scr.t.movedN', { n: 2, b: griddo.t('scr.t.inscreen', { n: 5 }) });
  await expect(griddo.names(5)).toHaveText([...SCREEN_5, 'Meet', 'Duolingo']);
  await griddo.closeToast();

  await griddo.lookAt(5);
  for (const name of ['Duolingo', 'Meet']) await griddo.app(name).click({ modifiers: ['ControlOrMeta'] });
  await griddo.button('scr.selFolder').click();
  await expect(griddo.dialog.locator('.lb')).toHaveText(['Meet', 'Duolingo']);
});

test('the message of a move leaves the bar of what is picked free', async ({ griddo, page }) => {
  await griddo.lookAt(5);
  await griddo.rightClick(griddo.app('Corrida Livre'));
  await griddo.menu.getByRole('menuitem', { name: griddo.t('scr.m.to', { n: 4 }) }).click();
  // With the pointer on it, it does not go away by itself.
  await griddo.toast.dispatchEvent('pointerover');
  await griddo.app('Música').click();
  await expect(griddo.toast).toBeHidden();
  await page.getByRole('toolbar', { name: griddo.t('scr.sel', { n: 1 }) }).getByRole('button', { name: griddo.t('scr.selMove') }).click();
});

test('inside a folder and out of it', async ({ griddo, page }) => {
  const [first, second, third] = ['Blocos 3D', 'Xadrez Mestre', 'Palavras Cruzadas'] as const;
  await griddo.lookAt(3);
  await griddo.folder('Jogos').click();
  const names = griddo.dialog.locator('.lb');
  await expect(names).toHaveText([first, second, third]);

  await test.step('another order inside', async () => {
    await griddo.take(griddo.inside(third));
    await griddo.carryTo(griddo.inside(first));
    await expect(names).toHaveText([third, first, second]);
    await griddo.letGo();
    await expect(names).toHaveText([third, first, second]);
  });

  await test.step('another name', async () => {
    const name = griddo.dialog.getByRole('textbox', { name: griddo.t('scr.folderName') });
    await name.fill('Diversão');
    await name.press('Enter');
    await expect(griddo.dialog).toHaveAccessibleName(griddo.t('scr.folderA', { a: 'Diversão', n: 3 }));
  });

  await test.step('one leaves with the mouse', async () => {
    await griddo.take(griddo.inside(first));
    await griddo.carryTo(griddo.app('Agenda'));
    await expect(griddo.dialog).toBeHidden();
    await griddo.carryTo(griddo.app('Word'), 'before');
    await expect(griddo.names(3).nth(2)).toHaveText(first);
    await griddo.letGo();
    await expect(griddo.names(3).nth(2)).toHaveText(first);
    await expect(griddo.folder('Diversão')).toHaveAccessibleName(griddo.t('scr.pos', { a: griddo.t('scr.folderA', { a: 'Diversão', n: 2 }), n: 3 }));
  });

  await test.step('and it is taken apart', async () => {
    await griddo.folder('Diversão').click();
    await page.getByRole('button', { name: griddo.t('scr.m.undo') }).click();
    await griddo.said('scr.t.ungroup');
    await expect(griddo.names(3).nth(0)).toHaveText(third);
    await expect(griddo.names(3).nth(1)).toHaveText(second);
  });
});

test('two quick clicks open a folder, and do nothing to what is in it', async ({ griddo, page }) => {
  await griddo.lookAt(3);
  await griddo.folder('Jogos').dblclick();
  await expect(griddo.dialog).toBeVisible();
  await expect(page.getByRole('menu')).toBeHidden();
  await griddo.dialog.getByRole('button', { name: griddo.t('g.close') }).dblclick();
  await expect(griddo.dialog).toBeHidden();
  await expect(page.locator('.board .is-sel')).toHaveCount(0);
});

test('the menu of the right button', async ({ griddo }) => {
  const app = griddo.app('Duolingo');
  await griddo.lookAt(4);
  await griddo.rightClick(app);
  await expect(griddo.choice('scr.m.left')).toBeFocused();
  await griddo.press('ArrowDown');
  await expect(griddo.choice('scr.m.right')).toBeFocused();
  await griddo.press('Escape');
  await expect(griddo.menu).toBeHidden();
  await expect(app).toBeFocused();

  await griddo.rightClick(app);
  await griddo.choice('scr.m.left').click();
  await expect(griddo.names(4)).toHaveText(moved(SCREEN_4, 'Duolingo', 8));

  await griddo.rightClick(app);
  await griddo.choice('scr.m.clean').click();
  await griddo.said('scr.t.toclean', { a: 'Duolingo' });
  await griddo.go('clean');
  await expect(griddo.page.getByRole('checkbox', { name: 'Duolingo' })).toBeChecked();
});

test('the menu of a screen moves it as a whole', async ({ griddo }) => {
  await griddo.lookAt(4);
  await griddo.button('scr.pmenu', { n: 4 }).click();
  await expect(griddo.choice('scr.puse')).toBeDisabled();
  await griddo.choice('scr.pr').click();
  await griddo.said('scr.t.page');
  await expect(griddo.names(5)).toHaveText(SCREEN_4);
  await expect(griddo.names(4)).toHaveText(SCREEN_5);
});

test('an app is found by its name, without accents, also inside a folder', async ({ griddo }) => {
  await griddo.search.fill('camera');
  await expect(griddo.app('Câmera')).toHaveClass(/is-hit/);
  await expect(griddo.app('Safari')).toHaveClass(/is-dim/);
  await griddo.search.fill('xadrez');
  await expect(griddo.folder('Jogos')).toHaveClass(/is-hit/);
  await expect(griddo.tools).toContainText('1');
  await griddo.search.press('Escape');
  await expect(griddo.search).toHaveValue('');
  await expect(griddo.app('Safari')).not.toHaveClass(/is-dim/);
});

test('what is found is seen whole, also in the smallest window', async ({ griddo, page }) => {
  await makeSmallest(page);
  for (const name of ['Duolingo', 'Safari', 'Word']) {
    await griddo.search.fill(name);
    await expect(griddo.app(name)).toHaveClass(/is-hit/);
    await expect(griddo.app(name)).toBeInViewport({ ratio: 1 });
  }
});

test('the side of today shows the iPhone and changes nothing', async ({ griddo, page }) => {
  await griddo.lookAt(4);
  await griddo.rightClick(griddo.app('Duolingo'));
  await griddo.choice('scr.m.left').click();
  await expect(griddo.names(4)).toHaveText(moved(SCREEN_4, 'Duolingo', 8));

  await page.getByRole('radio', { name: griddo.t('scr.now'), exact: true }).click();
  await expect(page.getByText(griddo.t('scr.nowNote'))).toBeVisible();
  await expect(griddo.names(4)).toHaveText(SCREEN_4);
  await expect(griddo.button('g.undo')).toBeDisabled();
  await expect(griddo.button('scr.pmenu', { n: 4 })).toBeHidden();
  await expect(page.locator('[data-new-screen]')).toBeHidden();

  await griddo.app('Duolingo').click({ button: 'right' });
  await expect(griddo.menu).toBeHidden();
  await griddo.app('Duolingo').click();
  await expect(griddo.app('Duolingo')).toHaveAttribute('aria-pressed', 'false');
  await page.mouse.down();
  await griddo.carryTo(griddo.app('Agenda'), 'before');
  await expect(griddo.ghost).not.toBeAttached();
  await page.mouse.up();
  await expect(griddo.names(4)).toHaveText(SCREEN_4);

  await griddo.lookAt(3);
  await griddo.folder('Jogos').click();
  await expect(griddo.dialog.getByRole('heading', { name: 'Jogos' })).toBeVisible();
  await expect(griddo.dialog.getByRole('textbox')).toBeHidden();
  await griddo.press('Escape');

  await page.getByRole('radio', { name: griddo.t('scr.draft'), exact: true }).click();
  await expect(griddo.names(4)).toHaveText(moved(SCREEN_4, 'Duolingo', 8));
});

test('resting on the number of a screen brings it closer', async ({ griddo }) => {
  await griddo.take(griddo.app('Mail'));
  await griddo.carryTo(griddo.chip(5));
  await expect(griddo.chip(5)).toHaveClass(/is-on/);
  await griddo.still(griddo.screen(5));
  await griddo.carryTo(griddo.app('Hotel Mar Azul'), 'before');
  await expect(griddo.names(5)).toHaveText(['Mail', ...SCREEN_5]);
  await griddo.letGo();
  await expect(griddo.names(5)).toHaveText(['Mail', ...SCREEN_5]);
});

test('the board grows and shrinks', async ({ griddo }) => {
  const width = async () => (await griddo.screen(1).boundingBox())?.width ?? 0;
  const usual = await width();
  await griddo.button('scr.zoomIn').click();
  await expect.poll(width).toBeGreaterThan(usual);
  await griddo.button('scr.fit').click();
  await expect.poll(width).toBeCloseTo(usual, 0);
  await griddo.button('scr.zoomOut').click();
  await expect.poll(width).toBeLessThan(usual);
});

test('a window without the buttons of the size has the usual size', async ({ griddo, page }) => {
  const width = async () => (await griddo.screen(1).boundingBox())?.width ?? 0;
  await makeSmallest(page);
  await expect(griddo.button('scr.zoomOut')).toBeHidden();
  const usual = await width();
  await page.setViewportSize({ width: 1400, height: 832 });
  for (let click = 0; click < 3; click += 1) await griddo.button('scr.zoomOut').click();
  await makeSmallest(page);
  await expect.poll(width).toBeCloseTo(usual, 0);
});

