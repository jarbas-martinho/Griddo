import { act, render, screen } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { beforeEach, describe, expect, test } from 'vitest';
import { connectBridge } from '../service';
import { COPY, failure, fails, FakeService, homeOf, settle } from '../test/fake';
import { go } from '../state/navigation';
import { arrive } from '../state/phone';
import { get } from '../state/store';
import { CopyStep } from './copy';

let service: FakeService;
const button = (name: string) => screen.getByRole('button', { name });

beforeEach(() => { service = new FakeService({ devices: [], saveBackup: COPY }); });

async function show(copy: typeof COPY | null = COPY) {
  arrive(homeOf({ copy }));
  go('copy');
  await settle();
  render(<CopyStep />);
}

describe('the copy made on connecting', () => {
  test('says when it was made, what it has and where it is', async () => {
    await show();
    expect(screen.getByRole('heading', { level: 1 })).toHaveTextContent('As telas já estão guardadas');
    expect(screen.getByText(/^Cópia de/)).toBeVisible();
    expect(screen.getByText('2 telas, 6 apps')).toBeVisible();
    expect(screen.getByText('/copies')).toBeVisible();
  });

  test('is not a backup, and the way to one says that it is on the iPhone', async () => {
    await show();
    expect(screen.getByText(/^No iPhone:/)).toHaveTextContent('No iPhone: Ajustes, seu nome, iCloud, Backup do iCloud, Fazer Backup Agora');
  });

  test('is in a folder that can be opened', async () => {
    let opened = 0;
    connectBridge(Object.assign(service, { openCopiesFolder: () => { opened += 1; return Promise.resolve(); } }));
    await show();
    await userEvent.click(button('Abrir pasta'));
    expect(opened).toBe(1);
  });

  test('says when the folder does not open', async () => {
    connectBridge(Object.assign(service, { openCopiesFolder: () => Promise.reject(failure('app.onlyInWindow')) }));
    await show();
    await userEvent.click(button('Abrir pasta'));
    expect(get().toast?.text).toMatch(/app instalado/);
  });

  test('goes on to what the person uses', async () => {
    await show();
    await userEvent.click(button('Ver o que você usa'));
    expect(get().step).toBe('usage');
  });
});

describe('a copy that could not be made', () => {
  test('can be made now', async () => {
    await show(null);
    expect(screen.getByRole('heading', { level: 1 })).toHaveTextContent('Guarde as telas como estão hoje');
    expect(screen.queryByRole('button', { name: 'Ver o que você usa' })).toBeNull();
    await userEvent.click(button('Guardar cópia agora'));
    await act(settle);
    expect(service.requests('saveBackup')).toHaveLength(1);
    expect(screen.getByRole('heading', { level: 1 })).toHaveTextContent('As telas já estão guardadas');
  });

  test('is made once, also with a double click', async () => {
    let answer: (copy: typeof COPY) => void = () => undefined;
    service.answers.saveBackup = () => new Promise((resolve) => { answer = resolve; });
    await show(null);
    await userEvent.dblClick(button('Guardar cópia agora'));
    expect(button('Guardar cópia agora')).toBeDisabled();
    expect(service.requests('saveBackup')).toHaveLength(1);
    await act(async () => { answer(COPY); await settle(); });
    expect(get().copies.saving).toBe(false);
  });

  test('says why it cannot', async () => {
    service.answers.saveBackup = fails('backup.file');
    await show(null);
    await userEvent.click(button('Guardar cópia agora'));
    await act(settle);
    expect(get().toast?.text).toMatch(/espaço no disco/);
    expect(button('Guardar cópia agora')).toBeEnabled();
  });
});

test('tells how to make a complete backup, and remembers that there is one', async () => {
  await show();
  expect(screen.getByText(/Antes de remover qualquer app, faça um backup completo do iPhone/)).toBeVisible();
  expect(screen.getByText('Backup do iCloud')).toBeVisible();
  await userEvent.click(screen.getByRole('checkbox', { name: 'Já tenho um backup completo recente' }));
  expect(get().fullBackup).toBe(true);
});

test('asks for the iPhone when there is none', async () => {
  go('copy');
  render(<CopyStep />);
  await userEvent.click(button('Conectar'));
  expect(get().step).toBe('connect');
});
