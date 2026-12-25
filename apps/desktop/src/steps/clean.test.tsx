import { act, render, screen, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { beforeEach, describe, expect, test, vi } from 'vitest';
import { CleanDialog } from '../dialogs/clean';
import type { Fate, InstalledApp, Removed, ServiceRequest } from '../service/types';
import { COPY, fails, failure, FakeService, homeOf, installed, settle } from '../test/fake';
import { listenToWork } from '../state/work';
import { arrive } from '../state/phone';
import { get, patch, set, useApp } from '../state/store';
import { include } from '../state/clean';
import { CleanStep } from './clean';

const old = { type: 'on', date: '2020-01-01' } as const;
const APPS = [
  installed('game', { appBytes: 900e6, dataBytes: 100e6, lastUse: old, suggestion: { type: 'notUsedFor', days: 357 }, subject: 'Jogos' }),
  installed('radio', { appBytes: 0, dataBytes: 50e6, offloaded: true, suggestion: { type: 'offloaded' } }),
  installed('atlas', { appBytes: 300e6, dataBytes: 0, lastUse: { type: 'never' }, suggestion: { type: 'neverUsed' } }),
  installed('bank', { dataBytes: 0, lastUse: old, protection: 'bank', idle: { type: 'notUsedFor', days: 357 } }),
  installed('mail', { dataBytes: 0, lastUse: { type: 'on', date: '2099-01-01' } }),
];
const planned = (bundleId: string): InstalledApp => ({ bundleId, name: bundleId, version: null, source: 'user', offloaded: false, appBytes: null, genres: [] });

let service: FakeService;
const button = (name: string | RegExp) => screen.getByRole('button', { name });
const title = () => screen.getByRole('heading', { level: 1 });
const row = (name: string | RegExp) => {
  const found = screen.getAllByRole('row').find((one) => within(one).queryByText(name));
  if (!found) throw new Error(`there is no row for ${String(name)}`);
  return within(found);
};

function Shown() {
  const asking = useApp(({ dialog }) => dialog === 'clean');
  return <><CleanStep />{asking && <CleanDialog />}</>;
}

async function show(apps = APPS) {
  service.answers.cleanup = apps;
  arrive(homeOf({ library: [{ bundleId: 'com.example.atlas', name: 'Atlas' }] }));
  await settle();
  set({ step: 'clean' });
  return render(<Shown />);
}

/** What has no date only leaves when the person checks it. */
const checkRadio = () => userEvent.click(screen.getByRole('checkbox', { name: 'Radio' }));

beforeEach(() => {
  service = new FakeService({
    devices: [], stopRemoval: null,
    planRemoval: ({ chosen }: Extract<ServiceRequest, { type: 'planRemoval' }>) => ({ fingerprint: 'plan-1', apps: chosen.map(planned) }),
    saveSettings: ({ settings }: Extract<ServiceRequest, { type: 'saveSettings' }>) => settings,
  });
});

describe('the list', () => {
  test('shows what is idle, with its subject, its size and its last use', async () => {
    await show();
    expect(title()).toHaveTextContent('3 apps para revisar');
    const game = row('Game');
    expect(game.getByText('Jogos')).toBeVisible();
    expect(game.getByText('1 GB')).toBeVisible();
    expect(game.getByText('há mais de 1 ano')).toBeVisible();
    expect(row('Atlas').getByText('Só na Biblioteca')).toBeVisible();
    expect(row('Atlas').getByText('nunca')).toBeVisible();
    expect(screen.queryByText('Mail')).toBeNull();
  });

  test('talks about weeks only when that is known of all of them', async () => {
    await show(APPS.filter(({ offloaded }) => !offloaded));
    expect(title()).toHaveTextContent('2 apps parados há mais de 3 semanas');
    act(() => { include('com.example.mail'); });
    expect(title()).toHaveTextContent('3 apps para revisar');
    // What the person marked keeps its last use, and says who marked it.
    expect(row('Mail').getByText('incluído por você')).toBeVisible();
    expect(row('Mail').getByText('hoje')).toBeVisible();
  });

  test('says which apps have a widget on the screens, in the list and before they leave', async () => {
    const widgets: Partial<Record<string, number>> = { Game: 1, Atlas: 2 };
    await show(APPS.map((app) => ({ ...app, widgets: widgets[app.name] ?? 0 })));
    expect(row('Game').getByText('Com widget nas telas')).toBeVisible();
    expect(row('Atlas').getByText('Com 2 widgets nas telas')).toBeVisible();
    // One thing does not hide the other.
    expect(row('Atlas').getByText('Só na Biblioteca')).toBeVisible();
    expect(row('Radio').queryByText(/widget/)).toBeNull();
    await userEvent.click(button('Revisar e remover 2 apps'));
    expect(screen.getByText('2 destes têm widget nas telas, que sai junto: Atlas, Game.')).toBeVisible();
  });

  test('leaves unchecked what has no date, and says how to give one', async () => {
    await show(APPS.filter(({ offloaded }) => offloaded));
    expect(title()).toHaveTextContent('1 app para revisar');
    expect(screen.getByRole('checkbox', { name: 'Radio' })).not.toBeChecked();
    expect(screen.getByText('Nada sai sem o seu ok. Marque o que quiser remover.')).toBeVisible();
    expect(screen.queryByRole('button', { name: /Revisar/ })).toBeNull();
    await userEvent.click(button('Mostrar o uso'));
    expect(get().step).toBe('usage');
  });

  test('checks what iOS took away all at once, when the person says so', async () => {
    await show();
    const all = () => screen.getByRole('checkbox', { name: 'Marcar todos' });
    const away = screen.getByRole('checkbox', { name: 'Marcar todos os descarregados' });
    expect(all()).toBePartiallyChecked();
    await userEvent.click(away);
    expect(away).toBeChecked();
    expect(all()).toBeChecked();
    await userEvent.click(away);
    expect(away).not.toBeChecked();
    expect(button('Revisar e remover 2 apps')).toBeEnabled();
  });

  test('explains apart what iOS already took away', async () => {
    await show();
    const names = screen.getAllByRole('row').map((one) => one.textContent);
    const group = names.findIndex((text) => text.includes('Descarregados pelo iPhone'));
    expect(names.findIndex((text) => text.includes('Radio'))).toBe(group + 1);
    expect(names.findIndex((text) => text.includes('Atlas'))).toBeLessThan(group);
  });

  test('can lose what the person wants to keep, and the total follows', async () => {
    await show();
    expect(screen.getByText('1,3 GB')).toBeVisible();
    await userEvent.click(screen.getByRole('checkbox', { name: 'Game' }));
    expect(button('Revisar e remover 1 app')).toBeEnabled();
    expect(screen.getByText('300 MB', { selector: '.big-num b' })).toBeVisible();
    expect(screen.getByRole('checkbox', { name: 'Marcar todos' })).toBePartiallyChecked();
    await userEvent.click(screen.getByRole('checkbox', { name: 'Marcar todos' }));
    expect(button('Revisar e remover 3 apps')).toBeEnabled();
    await userEvent.click(screen.getByRole('checkbox', { name: 'Marcar todos' }));
    expect(screen.queryByRole('button', { name: /Revisar/ })).toBeNull();
  });

  test('changes its order by a column', async () => {
    await show();
    await userEvent.click(button('App'));
    expect(screen.getByRole('columnheader', { name: 'App' })).toHaveAttribute('aria-sort', 'ascending');
    const names = screen.getAllByRole('row').map((one) => one.textContent);
    expect(names.findIndex((text) => text.includes('Atlas'))).toBeLessThan(names.findIndex((text) => text.includes('Game')));
  });

  test('changes with the time that the person chooses', async () => {
    await show();
    await userEvent.selectOptions(screen.getByRole('combobox', { name: 'Sem uso há mais de' }), '8 semanas');
    expect(service.requests('saveSettings').at(-1)?.settings.cleanup.unusedDays).toBe(56);
    act(() => { set(({ settings }) => ({ settings: { ...settings, cleanup: { ...settings.cleanup, unusedDays: 10 } } })); });
    expect(screen.getByRole('combobox')).toHaveDisplayValue('10 dias');
  });

  test('never has a protected app by itself, and says why', async () => {
    await show();
    expect(screen.getByText(/^Banco, há mais de 1 ano/)).toBeVisible();
    await userEvent.click(button('Incluir Bank na lista de remoção'));
    expect(row('Bank').getByText('Protegido, incluído por você')).toBeInTheDocument();
    expect(row('Bank').queryByText('incluído por você')).toBeNull();
    expect(button('Revisar e remover 3 apps')).toBeEnabled();
  });

  test('keeps the row of what the person put there, unchecked, for a second thought', async () => {
    await show();
    act(() => { include('com.example.mail'); });
    expect(row('Mail').getByText('incluído por você')).toBeVisible();
    const mail = screen.getByRole('checkbox', { name: 'Mail' });
    await userEvent.click(mail);
    expect(mail).not.toBeChecked();
    expect(row('Mail').getByText('incluído por você')).toBeVisible();
    expect(mail).toHaveFocus();
    await userEvent.click(mail);
    expect(button('Revisar e remover 3 apps')).toBeEnabled();
  });

  test('keeps the place of the keyboard when a protected app goes to the list', async () => {
    await show();
    button('Incluir Bank na lista de remoção').focus();
    act(() => { set({ apps: [...APPS, installed('safe', { lastUse: old, protection: 'password', idle: { type: 'notUsedFor', days: 357 } })] }); });
    await userEvent.keyboard('{Enter}');
    // Not on the next app, which one more press of the key would take too.
    expect(screen.getByRole('heading', { name: 'Parados, mas protegidos' })).toHaveFocus();
    await userEvent.tab();
    expect(button('Incluir Safe na lista de remoção')).toHaveFocus();
  });

  test('draws the size of each app in proportion to the largest one', async () => {
    await show();
    const parts = [...document.querySelectorAll<HTMLElement>('.td-size > i')].map(({ style }) => style.getPropertyValue('--part'));
    // Atlas, Game and Radio.
    expect(parts).toEqual(['0.3', '1', '0.05']);
  });

  test('shows how much space there would be, when the iPhone tells it', async () => {
    await show();
    expect(screen.queryByRole('img', { name: /Vai liberar/ })).toBeNull();
    act(() => { set({ condition: { batteryPercent: null, totalBytes: 100e9, freeBytes: 30e9 } }); });
    expect(screen.getByRole('img', { name: 'Vai liberar: 1,3 GB' })).toBeVisible();
  });

  test('says that sizes are still coming, or that the iPhone did not tell them', async () => {
    await show(APPS.map((app) => ({ ...app, dataBytes: null })));
    act(() => { set({ measuring: true }); });
    expect(screen.getByText(/Ainda falta medir os dados de 2 apps/)).toBeVisible();
    act(() => { set({ measuring: false }); });
    expect(screen.queryByText(/Ainda falta medir/)).toBeNull();
    expect(screen.getByText('Os dados de 2 apps não foram medidos. O total pode ser maior.')).toBeVisible();
    // Only what would leave counts.
    for (const name of ['Game', 'Atlas']) await userEvent.click(screen.getByRole('checkbox', { name }));
    expect(screen.queryByText(/não foram medidos/)).toBeNull();
  });
});

describe('without a list', () => {
  test('asks for the use of the apps', async () => {
    await show(APPS.map((app) => ({ ...app, lastUse: null, suggestion: null, idle: null })));
    expect(screen.getAllByText('Sem os prints, o Griddo não sabe o que está parado.')).not.toHaveLength(0);
    await userEvent.click(button('Mostrar o uso'));
    expect(get().step).toBe('usage');
  });

  test('says that nothing is idle', async () => {
    await show(APPS.map((app) => ({ ...app, suggestion: null, idle: null })));
    expect(title()).toHaveTextContent('Nada para remover agora');
    await userEvent.click(button('Organizar as telas'));
    expect(get().step).toBe('screens');
  });

  test('waits for the apps', async () => {
    await show();
    act(() => { set({ apps: null }); });
    expect(title()).toHaveTextContent('Lendo os apps do iPhone');
  });

  test('asks for the iPhone', () => {
    render(<CleanStep />);
    expect(screen.getByText('Primeiro, ligue o iPhone')).toBeVisible();
  });
});

describe('the question', () => {
  const open = async () => {
    await userEvent.click(button(/Revisar e remover/));
    await act(settle);
    return within(screen.getByRole('dialog'));
  };

  test('needs a second yes, and starts on the way out', async () => {
    await show();
    await checkRadio();
    const dialog = await open();
    expect(dialog.getByRole('button', { name: 'Cancelar' })).toHaveFocus();
    expect(dialog.getByRole('button', { name: 'Remover 3 apps' })).toBeDisabled();
    expect(service.requests('remove')).toHaveLength(0);
    service.answers.remove = () => new Promise(() => undefined);
    const sure = dialog.getByRole('checkbox', { name: /os dados destes 3 apps vão ser apagados/ });
    // Beside the button that waits for it, or a small window would hide why it is off.
    expect(sure.closest('.dialog-foot')).toContainElement(dialog.getByRole('button', { name: 'Remover 3 apps' }));
    await userEvent.click(sure);
    await userEvent.click(dialog.getByRole('button', { name: 'Remover 3 apps' }));
    expect(service.requests('remove')).toEqual([{ type: 'remove', fingerprint: 'plan-1' }]);
  });

  test('can be left without a change', async () => {
    await show();
    const dialog = await open();
    await userEvent.click(dialog.getByRole('button', { name: 'Cancelar' }));
    expect(screen.queryByRole('dialog')).toBeNull();
    expect(service.requests('remove')).toHaveLength(0);
  });

  test('warns about protected apps and about the backup', async () => {
    await show();
    await checkRadio();
    await userEvent.click(button('Incluir Bank na lista de remoção'));
    const dialog = await open();
    expect(dialog.getByText(/Um app é protegido e foi incluído por você: Bank/)).toBeVisible();
    expect(dialog.getByText(/Um app está descarregado/)).toBeVisible();
    expect(dialog.getByText('Você ainda não confirmou que tem um backup completo.')).toBeVisible();
    // The names come after both. When they are many, a small window hides what is below them.
    const [, guarded, noBackup, names] = document.querySelector('.dialog-body')?.children ?? [];
    expect(guarded).toHaveTextContent('Um app é protegido');
    expect(noBackup).toHaveTextContent('Você ainda não confirmou');
    expect(names).toBe(dialog.getByRole('list', { name: 'Apps que vão sair' }));
    act(() => { set({ fullBackup: true }); });
    expect(dialog.queryByText('Você ainda não confirmou que tem um backup completo.')).toBeNull();
  });
});

describe('the removal', () => {
  const fateOf = (name: string, fate: Fate) => ({ bundleId: `com.example.${name}`, name, fate });
  let finish: (result: Removed) => void;

  async function start(apps = APPS) {
    service.answers.remove = () => new Promise((resolve) => { finish = resolve; });
    await show(apps);
    await checkRadio();
    await userEvent.click(button(/Revisar e remover/));
    await act(settle);
    await userEvent.click(within(screen.getByRole('dialog')).getByRole('checkbox'));
    await userEvent.click(button('Remover 3 apps'));
  }
  const end = async (change: Partial<Removed>) => {
    service.answers.cleanup = [];
    await act(async () => {
      finish({ apps: [], backup: COPY, stoppedBy: null, home: homeOf(), ...change });
      await settle();
    });
  };

  test('shows the app of the moment and can stop after it', async () => {
    await start();
    const stop = listenToWork();
    act(() => { service.tell({ type: 'removal', step: { type: 'copying' } }); });
    expect(title()).toHaveTextContent('Guardando uma cópia das telas');
    act(() => { service.tell({ type: 'removal', step: { type: 'removing', number: 2, total: 3, name: 'Atlas' } }); });
    expect(title()).toHaveTextContent('Removendo 2 de 3');
    expect(screen.queryByRole('checkbox')).toBeNull();
    await userEvent.click(button('Parar depois deste'));
    expect(button('Vai parar depois deste')).toBeDisabled();
    act(() => { service.tell({ type: 'removal', step: { type: 'checking' } }); });
    expect(title()).toHaveTextContent('Conferindo o que saiu');
    stop();
  });

  test('does not pass off as whole a total that lacks the data of an app', async () => {
    await start(APPS.map((app) => (app.name === 'Game' ? { ...app, dataBytes: null } : app)));
    const lacks = 'Os dados de 1 app não foram medidos. O total pode ser maior.';
    // Nothing is measured while the apps leave.
    act(() => { set({ measuring: true }); });
    expect(screen.getByText(lacks)).toBeVisible();
    await end({ apps: [fateOf('game', { type: 'removed' }), fateOf('atlas', { type: 'removed' }), fateOf('radio', { type: 'notTried' })] });
    expect(screen.getByText('1,2 GB', { selector: '.big-num b' })).toBeVisible();
    expect(screen.getByText(lacks)).toBeVisible();
    act(() => { patch('clean', ({ result }) => ({ result: result && { ...result, apps: [fateOf('game', { type: 'notTried' }), fateOf('atlas', { type: 'removed' })] } })); });
    expect(screen.queryByText(lacks)).toBeNull();
  });

  test('says that an app is gone only when the iPhone was asked again', async () => {
    await start();
    const stop = listenToWork();
    const nothing = () => {
      expect(screen.queryByText('Removido')).toBeNull();
      expect(screen.queryByText('liberados')).toBeNull();
      expect(screen.getByText('1,4 GB', { selector: '.big-num b' })).toBeVisible();
    };
    act(() => { service.tell({ type: 'removal', step: { type: 'removing', number: 3, total: 3, name: 'Radio' } }); });
    nothing();
    act(() => { service.tell({ type: 'removal', step: { type: 'checking' } }); });
    nothing();
    await end({ apps: [fateOf('game', { type: 'removed' }), fateOf('atlas', { type: 'stillThere', code: null }), fateOf('radio', { type: 'notTried' })] });
    expect(screen.getAllByText('Removido')).toHaveLength(1);
    expect(row('Game').getByText('Removido')).toBeVisible();
    expect(screen.getByText('1 GB', { selector: '.big-num b' })).toBeVisible();
    stop();
  });

  test('ends with what left, still on the list', async () => {
    await start();
    await end({ apps: ['game', 'atlas', 'radio'].map((name) => fateOf(name, { type: 'removed' })) });
    expect(title()).toHaveTextContent('3 apps removidos');
    expect(row('Game').getByText('Removido')).toBeVisible();
    expect(screen.getByText('liberados')).toBeVisible();
    expect(screen.queryByRole('button', { name: 'Voltar para a lista' })).toBeNull();
    await userEvent.click(button('Organizar as telas'));
    expect(get()).toMatchObject({ step: 'screens', clean: { state: 'list', cleaned: true } });
  });

  test('that the person stopped tells what stays', async () => {
    await start();
    await end({ apps: [fateOf('game', { type: 'removed' }), fateOf('atlas', { type: 'notTried' }), fateOf('radio', { type: 'notTried' })] });
    expect(title()).toHaveTextContent('1 app removido');
    expect(screen.getByText('Você pediu para parar. Os outros 2 continuam no iPhone.')).toBeVisible();
    expect(row('Atlas').getByText('Continua no iPhone')).toBeVisible();
  });

  test('that the person stopped after a refusal tells both', async () => {
    await start();
    await end({ apps: [fateOf('game', { type: 'removed' }), fateOf('atlas', { type: 'stillThere', code: 'device.refused' }), fateOf('radio', { type: 'notTried' })] });
    expect(title()).toHaveTextContent('1 app removido');
    expect(screen.getByText('Um app não saiu: o iPhone recusou. Tente remover no próprio iPhone. Você pediu para parar. O outro continua no iPhone.')).toBeVisible();
  });

  test('that broke tells why, and what nobody can be sure of', async () => {
    await start();
    await end({
      apps: [fateOf('game', { type: 'removed' }), fateOf('atlas', { type: 'unknown' }), fateOf('radio', { type: 'notTried' })],
      stoppedBy: 'device.disconnected', home: null,
    });
    expect(screen.getByText('A remoção parou antes do fim')).toBeVisible();
    expect(title()).toHaveTextContent('Não deu para conferir o que saiu');
    expect(document.querySelector('.big-num')).toBeNull();
    expect(row('Atlas').getByText('Não deu para conferir')).toBeVisible();
    expect(screen.getByText(/Não deu para ler o iPhone depois da remoção/)).toBeVisible();
    // Going back would throw away what the iPhone still has to tell.
    expect(screen.queryByRole('button', { name: 'Voltar para a lista' })).toBeNull();

    // The cable is back, and the apps are listed again.
    service.answers.cleanup = APPS.filter(({ name }) => name !== 'Atlas');
    await act(async () => { arrive(homeOf()); await settle(); });
    expect(title()).toHaveTextContent('2 apps removidos');
    expect(screen.getByText('Um app continua no iPhone.')).toBeVisible();
    expect(button('Voltar para a lista')).toBeEnabled();
    expect(row('Atlas').getByText('Removido')).toBeVisible();
    expect(screen.getByText('1,3 GB', { selector: '.big-num b' })).toBeVisible();
    expect(screen.queryByText(/Não deu para ler o iPhone depois da remoção/)).toBeNull();
    expect(screen.queryByText(/saiu do cabo/)).toBeNull();
  });

  test('that nobody can be sure of does not hold who has the iPhone back on the cable', async () => {
    await start();
    await end({ apps: [fateOf('game', { type: 'unknown' }), fateOf('atlas', { type: 'notTried' })], stoppedBy: 'device.disconnected', home: null });
    service.answers.cleanup = fails('device.timedOut');
    await act(async () => { arrive(homeOf()); await settle(); });
    expect(title()).toHaveTextContent('Não deu para conferir o que saiu');
    await userEvent.click(button('Voltar para a lista'));
    expect(get().clean).toMatchObject({ state: 'list', result: null });
  });

  test('that the iPhone refused is not told as a stop, and the list is one click away', async () => {
    await start();
    await end({ apps: [fateOf('game', { type: 'removed' }), fateOf('atlas', { type: 'stillThere', code: 'device.refused' }), fateOf('radio', { type: 'removed' })] });
    expect(screen.queryByText(/Você pediu para parar/)).toBeNull();
    expect(screen.getByText('Um app não saiu: o iPhone recusou. Tente remover no próprio iPhone.')).toBeVisible();
    await userEvent.click(button('Voltar para a lista'));
    expect(get()).toMatchObject({ step: 'clean', clean: { state: 'list' } });
  });

  test('keeps the app of the moment in sight', async () => {
    const seen = vi.spyOn(Element.prototype, 'scrollIntoView');
    await start();
    const stop = listenToWork();
    act(() => { service.tell({ type: 'removal', step: { type: 'removing', number: 2, total: 3, name: 'Game' } }); });
    expect(seen).toHaveBeenCalledExactlyOnceWith({ block: 'nearest' });
    expect(seen.mock.contexts[0]).toHaveTextContent('Game');
    stop();
    seen.mockRestore();
  });

  test('that did not start says why on the list', async () => {
    await show();
    act(() => { patch('clean', { problem: failure('device.locked') }); });
    expect(document.querySelector('.note-danger')).toHaveTextContent(/[Dd]esbloqueie/);
  });
});
