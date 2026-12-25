import { expect, test } from './support/test';

const SCREEN_4 = [
  'Blocos 3D', 'Agenda', 'Meet', 'Airbnb', 'Futebol ao Vivo', 'Ônibus Agora', 'Editor de Vídeo', 'Intranet', 'Notícias da Hora', 'Duolingo', 'Saúde',
  'Padaria do Bairro',
];

test.beforeEach(async ({ griddo }) => { await griddo.arrange(); });

test('the arrows walk over the icons, from one screen to the next and to the dock', async ({ griddo }) => {
  await griddo.widget('Tempo').focus();
  await griddo.press('ArrowRight');
  await expect(griddo.page.locator('.board :focus')).toHaveAccessibleName(/Lembretes/);
  await griddo.app('Waze').focus();
  await griddo.press('ArrowRight');
  await expect(griddo.app('Tradutor')).toBeFocused();
  await griddo.press('ArrowLeft', 'ArrowDown');
  await expect(griddo.dock.locator(':focus')).toHaveCount(1);
  await griddo.press('ArrowUp');
  await expect(griddo.dock.locator(':focus')).toHaveCount(0);
});

test('after a click, the arrows show where the keyboard is', async ({ griddo, page }) => {
  await griddo.app('Waze').click();
  await griddo.press('ArrowRight');
  await expect(griddo.app('Tradutor')).toBeFocused();
  await expect(page.locator('.board :focus-visible')).toHaveCount(1);
});

test('with the key held, the arrows carry the icon, also to the next screen', async ({ griddo }) => {
  const app = griddo.app('Padaria do Bairro');
  await griddo.lookAt(4);
  await app.focus();
  await griddo.press('ControlOrMeta+ArrowLeft');
  await expect(griddo.names(4).last()).toHaveText('Saúde');
  await expect(app).toBeFocused();
  await griddo.press('Alt+ArrowRight');
  await expect(griddo.names(4)).toHaveText(SCREEN_4);
  await griddo.press('ControlOrMeta+ArrowRight');
  await expect(griddo.names(5).first()).toHaveText('Padaria do Bairro');
  await expect(app).toBeFocused();
  await griddo.press('ControlOrMeta+ArrowLeft');
  await expect(griddo.names(4)).toHaveText(SCREEN_4);
});

test('a widget moves on too', async ({ griddo }) => {
  await griddo.lookAt(4);
  await griddo.widget('Blocos 3D').focus();
  await griddo.press('ControlOrMeta+ArrowDown');
  await expect(griddo.names(4).first()).not.toHaveText('Blocos 3D', { timeout: 1_500 });
});

test('undo and redo', async ({ griddo }) => {
  const left = SCREEN_4.toSpliced(-2, 2, 'Padaria do Bairro', 'Saúde');
  await griddo.lookAt(4);
  await griddo.app('Padaria do Bairro').focus();
  await griddo.press('ControlOrMeta+ArrowLeft');
  await expect(griddo.names(4)).toHaveText(left);
  await griddo.press('ControlOrMeta+z');
  await expect(griddo.names(4)).toHaveText(SCREEN_4);
  await expect(griddo.button('g.undo')).toBeDisabled();
  await griddo.press('ControlOrMeta+Shift+z');
  await expect(griddo.names(4)).toHaveText(left);
  await griddo.press('ControlOrMeta+z');
  await expect(griddo.names(4)).toHaveText(SCREEN_4);
  await griddo.press('ControlOrMeta+y');
  await expect(griddo.names(4)).toHaveText(left);
});

test('two apps are picked and become a folder', async ({ griddo }) => {
  await griddo.lookAt(4);
  await griddo.app('Agenda').focus();
  await griddo.press('Space', 'ArrowRight', 'Space');
  await expect(griddo.app('Meet')).toHaveAttribute('aria-pressed', 'true');

  // The bar of what is picked comes after everything else of the board.
  await griddo.press('Tab', 'Tab');
  for (let stop = 0; stop < 20 && !await griddo.button('scr.selFolder').evaluate((button) => button === document.activeElement); stop += 1) await griddo.press('Tab');
  await griddo.press('Enter');
  await expect(griddo.dialog.getByRole('textbox', { name: griddo.t('scr.folderName') })).toBeFocused();
  await griddo.page.keyboard.type('Semana');
  await griddo.press('Enter');
  await expect(griddo.inside('Agenda')).toBeFocused();

  await griddo.press('ControlOrMeta+ArrowRight');
  await expect(griddo.dialog.locator('.lb')).toHaveText(['Meet', 'Agenda']);
  await griddo.press('Escape');
  await expect(griddo.dialog).toBeHidden();
  await expect(griddo.folder('Semana')).toBeFocused();
});

test('a folder is opened, and an app leaves it by the menu', async ({ griddo }) => {
  await griddo.lookAt(3);
  await griddo.folder('Jogos').focus();
  await griddo.press('Enter');
  await expect(griddo.inside('Blocos 3D')).toBeFocused();
  await griddo.press('ArrowRight');
  await expect(griddo.inside('Xadrez Mestre')).toBeFocused();
  await griddo.press('Enter');
  await expect(griddo.choice('scr.m.out')).toBeFocused();
  await griddo.press('Enter');
  await expect(griddo.names(3).nth(1)).toHaveText('Xadrez Mestre');
  await expect(griddo.dialog.locator('.lb')).toHaveText(['Blocos 3D', 'Palavras Cruzadas']);
});

test('the menu sends an app to another screen and to the dock', async ({ griddo }) => {
  await griddo.app('Safari').focus();
  await griddo.press('Enter');
  await expect(griddo.choice('scr.m.left')).toBeFocused();
  await griddo.press('End');
  await expect(griddo.choice('scr.m.newp')).toBeFocused();
  await griddo.press('ArrowUp');
  await expect(griddo.menu.getByRole('menuitem', { name: griddo.t('scr.m.to', { n: 5 }) })).toBeFocused();
  await griddo.press('Enter');
  await expect(griddo.names(5).last()).toHaveText('Safari');
  await expect(griddo.names('dock')).toHaveCount(3);

  await griddo.app('Mail').focus();
  await griddo.press('Enter');
  await griddo.choice('scr.m.dock').focus();
  await griddo.press('Enter');
  await expect(griddo.names('dock').last()).toHaveText('Mail');
});

test('a full screen refuses, and a new one takes the app', async ({ griddo }) => {
  const second = await griddo.names(2).allTextContents();
  await griddo.app('Waze').focus();
  await griddo.press('ControlOrMeta+ArrowRight');
  await griddo.said('fail.edit.screenTooFull');
  await expect(griddo.names(2)).toHaveText(second);
  await expect(griddo.app('Waze')).toBeFocused();

  await griddo.press('Enter', 'End');
  await expect(griddo.choice('scr.m.clean')).toBeFocused();
  await griddo.press('ArrowUp');
  await expect(griddo.choice('scr.m.newp')).toBeFocused();
  await griddo.press('Enter');
  await expect(griddo.names(6)).toHaveText(['Waze']);
  await expect(griddo.app('Waze')).toBeFocused();
});

test('the search is a shortcut away, and Escape leaves it', async ({ griddo }) => {
  await griddo.press('ControlOrMeta+f');
  await expect(griddo.search).toBeFocused();
  await griddo.page.keyboard.type('fotos');
  await expect(griddo.app('Fotos')).toHaveClass(/is-hit/);
  await griddo.press('Escape');
  await expect(griddo.search).not.toBeFocused();
  await expect(griddo.search).toHaveValue('');
});

test('the steps, the choices and a dialog need no mouse', async ({ griddo, page }) => {
  await griddo.step('usage').focus();
  await griddo.press('Tab');
  await expect(griddo.step('clean')).toBeFocused();
  await griddo.press('Enter');
  await griddo.titled('clean.titleM', { n: 5 });

  await griddo.step('screens').focus();
  await griddo.press('Enter');
  const [routine, subject] = [page.getByRole('radio', { name: griddo.t('ai.s.routine') }), page.getByRole('radio', { name: griddo.t('ai.s.subject') })];
  await routine.focus();
  await griddo.press('ArrowDown');
  await expect(subject).toBeFocused();
  await expect(subject).toBeChecked();

  await griddo.button('ai.addKey').focus();
  await griddo.press('Enter');
  await expect(griddo.dialog).toHaveAccessibleName(griddo.t('key.title'));
  // The focus goes around inside the dialog, and comes back to the button that opened it.
  for (let stop = 0; stop < 12; stop += 1) {
    await griddo.press('Tab');
    await expect(griddo.dialog.locator(':focus')).toHaveCount(1);
  }
  await griddo.press('Escape');
  await expect(griddo.dialog).toBeHidden();
  await expect(griddo.button('ai.addKey')).toBeFocused();
});
