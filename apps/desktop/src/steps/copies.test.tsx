import { act, render, screen, waitFor, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { beforeEach, describe, expect, test } from 'vitest';
import { connectBridge } from '../service';
import type { Backup, BackupLook } from '../service/types';
import { COPY, draftOf, fails, FakeService, homeOf, layoutOf, settle, viewOf } from '../test/fake';
import { go } from '../state/navigation';
import { arrive } from '../state/phone';
import { get, patch, set } from '../state/store';
import { CopiesStep } from './copies';

const PAST = layoutOf(['phone'], ['maps', 'mail', ['Play', 'chess', 'cards']], ['bank']);
const copyOf = (id: string, change: Partial<Backup> = {}): Backup => ({ ...COPY, id, ...change });
const COPIES = [
  copyOf('copy-3', { createdAt: '2026-12-24T15:00:00Z', reason: 'beforeRemoval' }),
  copyOf('copy-2', { createdAt: '2026-12-24T14:00:00Z', reason: 'beforeWrite', contents: { screens: 9, folders: 0, apps: 209, webClips: 1, widgets: 2 } }),
  COPY,
];
const look = (change: Partial<BackupLook> = {}): BackupLook => ({
  screens: viewOf(PAST), same: false, gone: [], away: [], added: [], ...change,
});

let service: FakeService;
const button = (name: string | RegExp) => screen.getByRole('button', { name });
const card = (name: RegExp) => screen.getByRole('radio', { name });
const title = () => screen.getByRole('heading', { level: 1 });
const list = (name: string) => within(screen.getByRole('list', { name })).getAllByRole('listitem').map((line) => line.textContent);

beforeEach(() => {
  service = new FakeService({
    devices: [], backups: { folder: '/copies', backups: COPIES, unreadable: [] }, lookAtBackup: look(),
    restore: { draft: draftOf(PAST, { changed: true, canUndo: true }), gone: [], away: [], added: [] },
    propose: { fingerprint: 'yes-1', changes: [], widgets: [], comingBack: [], after: viewOf(PAST) },
    saveBackup: copyOf('copy-4', { reason: 'asked' }), importBackup: copyOf('copy-5', { reason: 'imported' }),
  });
});

async function show(home = homeOf()) {
  arrive(home);
  go('copies');
  await settle();
  render(<CopiesStep />);
  await act(settle);
}

describe('the list', () => {
  test('names each copy by why it was made, and the first one is the original', async () => {
    await show();
    expect(screen.getAllByRole('radio').map((one) => within(one).getByText(/./, { selector: 'b' }).textContent)).toEqual([
      'Antes de remover apps', 'Antes de gravar', 'Original',
    ]);
    expect(within(card(/Original/)).getByRole('img', { name: 'Nunca é apagada' })).toBeInTheDocument();
    expect(card(/Antes de gravar/)).toHaveAccessibleName(/9 telas, 210 apps$/);
  });

  test('starts with the newest one and shows the one that is picked', async () => {
    await show();
    expect(card(/Antes de remover apps/)).toBeChecked();
    expect(title()).toHaveTextContent('Antes de remover apps');
    await userEvent.click(card(/Antes de gravar/));
    expect(title()).toHaveTextContent('Antes de gravar');
    expect(screen.getByText(/9 telas, 210 apps\.$/)).toBeVisible();
  });

  test('is walked with the arrows', async () => {
    await show();
    await userEvent.tab();
    expect(card(/Antes de remover apps/)).toHaveFocus();
    await userEvent.keyboard('{ArrowDown}');
    expect(card(/Antes de gravar/)).toHaveFocus();
    expect(card(/Antes de gravar/)).toBeChecked();
  });

  test('looks into the copies that are in sight, once each', async () => {
    await show();
    expect(service.requests('lookAtBackup').map(({ id }) => id).sort()).toEqual(['copy-1', 'copy-2', 'copy-3']);
  });

  test('says which files are not what they should be', async () => {
    service.answers.backups = { folder: '/copies', backups: COPIES, unreadable: ['one.plist', 'two.plist'] };
    await show();
    expect(screen.getByText('2 arquivos da pasta não puderam ser lidos: one.plist, two.plist')).toBeVisible();
  });
});

describe('before a restore', () => {
  test('tells what comes back and what does not', async () => {
    service.answers.lookAtBackup = look({ gone: ['Old game', 'Radio'], away: ['Clima'], added: ['bank'] });
    await show();
    await userEvent.click(card(/Antes de gravar/));
    expect(list('Volta')).toEqual(['A ordem dos ícones, pastas e widgets em cada tela']);
    expect(list('Não volta')).toEqual([
      '2 apps que não estão neste iPhone, e os dados deles: Old game, Radio',
      'O lugar de um item que não está mais nas telas: Clima',
      'Um item que não está nesta cópia vai para o fim das telas: Bank',
      'A configuração dos widgets: cada um continua com a de hoje',
      'Espaços vazios entre os ícones, que a cópia não guarda',
    ]);
  });

  test('tells a widget, which stays on its screen, from what goes to the end', async () => {
    const home = homeOf();
    service.answers.lookAtBackup = look({ added: ['bank', 'mail'] });
    await show({ ...home, items: home.items.map((item) => (item.id === 'bank' ? { ...item, kind: 'widget' } : item)) });
    expect(list('Não volta').slice(0, 2)).toEqual([
      'Um item que não está nesta cópia vai para o fim das telas: Mail',
      'Um widget que não está nesta cópia fica na tela em que está hoje: Bank',
    ]);
  });

  test('names only some when there are many', async () => {
    service.answers.lookAtBackup = look({ gone: ['One', 'Two', 'Three', 'Four', 'Five'] });
    await show();
    expect(list('Não volta')[0]).toBe('5 apps que não estão neste iPhone, e os dados deles: One, Two, Three, Four…');
  });

  test('says nothing about widgets when the copy has none', async () => {
    await show();
    expect(list('Não volta')).toEqual(['Espaços vazios entre os ícones, que a cópia não guarda']);
  });

  test('says when the iPhone is already like that', async () => {
    service.answers.lookAtBackup = look({ same: true });
    await show();
    expect(screen.getByText('Os ícones do iPhone já estão na ordem desta cópia.')).toBeVisible();
    expect(button('Restaurar esta cópia')).toBeDisabled();
    expect(screen.queryByRole('list')).toBeNull();
  });

  test('leaves to the service what counts as the same, or an empty space above a widget could not be closed', async () => {
    const home = homeOf();
    service.answers.lookAtBackup = look({ screens: home.now });
    await show(home);
    expect(button('Restaurar esta cópia')).toBeEnabled();
  });

  test('tells what is missing even when there is nothing to write', async () => {
    service.answers.lookAtBackup = look({ same: true, gone: ['Radio'], away: ['Clima', 'Agenda'], added: ['bank'] });
    await show();
    await userEvent.click(card(/Antes de gravar/));
    expect(screen.getByText('Os ícones do iPhone já estão na ordem desta cópia.')).toBeVisible();
    expect(screen.queryByRole('list', { name: 'Volta' })).toBeNull();
    expect(list('Não volta')).toEqual([
      '1 app que não está neste iPhone, e os dados dele: Radio',
      'O lugar de 2 itens que não estão mais nas telas: Clima, Agenda',
    ]);
  });

  test('says why a copy cannot be read', async () => {
    service.answers.lookAtBackup = fails('backup.damaged');
    await show();
    expect(screen.getByText(/Esta cópia foi alterada ou está danificada/)).toBeVisible();
    expect(button('Restaurar esta cópia')).toBeDisabled();
    expect(button('Abrir no desenho')).toBeDisabled();
  });

  test('goes to the review, where the person says yes', async () => {
    await show();
    await userEvent.click(button('Restaurar esta cópia'));
    await act(settle);
    expect(service.requests('restore')).toEqual([{ type: 'restore', id: 'copy-3' }]);
    expect(get()).toMatchObject({ step: 'write', writing: { job: 'restore', state: 'review' } });
    expect(service.requests('write')).toEqual([]);
  });

  test('can only be opened in the draft', async () => {
    await show();
    await userEvent.click(button('Abrir no desenho'));
    await act(settle);
    expect(get().step).toBe('screens');
    expect(get().home?.draft.layout).toEqual(PAST);
  });
});

describe('the folder', () => {
  test('is told, and opens', async () => {
    let opened = 0;
    connectBridge(Object.assign(service, { openCopiesFolder: () => { opened += 1; return Promise.resolve(); } }));
    await show();
    expect(screen.getByText('/copies')).toBeVisible();
    await userEvent.click(button('Abrir pasta'));
    expect(opened).toBe(1);
  });

  test('gets one more copy when the person asks', async () => {
    await show();
    service.answers.backups = { folder: '/copies', backups: [copyOf('copy-4', { reason: 'asked' }), ...COPIES], unreadable: [] };
    await userEvent.click(button('Guardar cópia agora'));
    await act(settle);
    expect(title()).toHaveTextContent('Guardada por você');
  });

  test('makes one copy at a time', async () => {
    service.answers.saveBackup = () => new Promise(() => undefined);
    await show();
    await userEvent.click(button('Guardar cópia agora'));
    expect(button('Guardar cópia agora')).toBeDisabled();
  });

  test('gets a copy that comes from a file', async () => {
    await show();
    service.answers.backups = { folder: '/copies', backups: [copyOf('copy-5', { reason: 'imported' }), ...COPIES], unreadable: [] };
    const input = document.querySelector<HTMLInputElement>('input[type="file"]');
    if (!input) throw new Error('there is no place for the file');
    await userEvent.upload(input, new File(['telas'], 'backup-telas.plist'));
    await waitFor(() => { expect(title()).toHaveTextContent('Trazida de um arquivo'); });
    expect(service.requests('importBackup')).toEqual([{ type: 'importBackup', file: btoa('telas') }]);
  });
});

test('without any copy, offers to make the first one', async () => {
  service.answers.backups = { folder: '/copies', backups: [], unreadable: [] };
  await show(homeOf({ copy: null }));
  expect(screen.getByText('Nenhuma cópia ainda')).toBeVisible();
  act(() => { patch('copies', { saving: true }); });
  expect(button('Guardar cópia agora')).toBeDisabled();
  act(() => { patch('copies', { saving: false }); });
  service.answers.backups = { folder: '/copies', backups: [copyOf('copy-4', { reason: 'asked' })], unreadable: [] };
  await userEvent.click(button('Guardar cópia agora'));
  await act(settle);
  expect(title()).toHaveTextContent('Original');
});

test('says why the list cannot be read', async () => {
  service.answers.backups = fails('backup.file');
  await show();
  expect(screen.getByText(/Não foi possível usar a pasta das cópias/)).toBeVisible();
});

test('waits for the cable to restore', async () => {
  await show();
  act(() => { set({ link: { type: 'searching', problem: null } }); });
  expect(button('Restaurar esta cópia')).toBeDisabled();
});

test('asks for the iPhone when there is none', () => {
  set({ step: 'copies' });
  render(<CopiesStep />);
  expect(button('Conectar')).toBeVisible();
});
