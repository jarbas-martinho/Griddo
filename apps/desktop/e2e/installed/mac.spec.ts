import { expect } from '@playwright/test';
import type { Language } from '../../src/service/types';
import { keptLanguage } from './kept';
import { type Mac, test } from './mac';

/** Chooses a language, whatever the one that the last run left. */
async function speak(mac: Mac, language: Language, name: string): Promise<void> {
  await mac.press('button', /^(Ajustes|Settings)$/);
  await mac.press('radio', name);
  mac.language = language;
  await mac.titled('st.title');
}

test('the demonstration goes from the start to the screens restored', async ({ mac }) => {
  await speak(mac, 'pt-BR', 'Português');

  await test.step('the made-up iPhone is read and copied', async () => {
    await mac.button('nav.connect');
    await mac.sees('button', mac.t('connect.demo'));
    mac.picture('1-start');
    await mac.button('connect.demo');
    await mac.sees('button', mac.t('connect.leave'));
    mac.picture('2-connected');
    await mac.button('connect.cta');
    await mac.titled('copy.done');
    mac.picture('3-copied');
  });

  await test.step('two apps are removed', async () => {
    await mac.button('copy.next');
    await mac.button('usage.byHand');
    await mac.button('usage.next');
    await mac.check(mac.t('clean.all'), false);
    for (const name of ['Booking', 'Shazam']) await mac.check(name);
    mac.picture('4-cleanup');

    await mac.button('clean.cta', { n: 2 });
    await mac.check(mac.t('clean.dC', { n: 2 }));
    mac.picture('5-last-question');
    await mac.button('clean.dGo', { n: 2 });
    await mac.titled('clean.doneT', { n: 2 });
  });

  await test.step('the screens are arranged, written and checked', async () => {
    await mac.button('clean.next');
    await mac.button('ai.go');
    await mac.titled('ai.pT');
    mac.picture('6-suggestion');
    await mac.button('ai.use');
    await mac.button('scr.next');
    await mac.titled('w.title');
    mac.picture('7-review');
    await mac.button('w.cta');
    await mac.titled('w.doneT');
    mac.picture('8-written');
  });

  await test.step('the copy brings the old order back', async () => {
    await mac.press('button', new RegExp(`^${mac.t('nav.copies')}`));
    await mac.press('radio', new RegExp(`^${mac.t('cp.orig')}`));
    await mac.button('cp.cta');
    await mac.titled('cp.check');
    await mac.button('cp.write');
    await mac.titled('cp.rDone');
    mac.picture('9-restored');
  });
});

test('what was chosen is there when the program opens again', async ({ mac }) => {
  await speak(mac, 'en-US', 'English');
  await expect.poll(keptLanguage).not.toBe('pt-BR');
  await speak(mac, 'pt-BR', 'Português');
  await expect.poll(keptLanguage).toBe('pt-BR');
  await mac.close();

  await mac.open();
  await mac.sees('button', mac.t('nav.settings'));
});
