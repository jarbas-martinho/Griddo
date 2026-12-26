import { act, render, screen, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { beforeEach, describe, expect, test } from 'vitest';
import { connectBridge } from '../service';
import type { OwnProtections, Settings } from '../service/types';
import { AI, fails, FakeService, homeOf, installed, SETTINGS, settle } from '../test/fake';
import { accountOf } from '../test/contacts';
import { arrive } from '../state/phone';
import { get, patch, set } from '../state/store';
import { SettingsStep } from './settings';

const APPS = [installed('mail'), installed('chess'), installed('bank', { protection: 'bank' })];
let service: FakeService;
const saved = () => service.requests('saveSettings').at(-1)?.settings;
const button = (name: string) => screen.getByRole('button', { name });
const radio = (name: string) => screen.getByRole('radio', { name });
const toggle = (name: string) => screen.getByRole('switch', { name });
const field = (name: string) => screen.getByRole('textbox', { name });
const region = (name: string) => within(screen.getByRole('region', { name }));

beforeEach(() => {
  service = new FakeService({ devices: [], saveSettings: ({ settings }) => settings, ai: AI, cleanup: APPS });
});

function show(change: Partial<Settings> = {}) {
  set({ step: 'settings', settings: { ...SETTINGS, ...change } });
  render(<SettingsStep />);
}
const showProtections = (protections: OwnProtections) => { show({ protections }); };

describe('the program', () => {
  test('changes its language at once, for the names of the folders too', async () => {
    show();
    await userEvent.click(radio('English'));
    expect(screen.getByRole('heading', { level: 1 })).toHaveTextContent('Settings');
    expect(saved()?.language).toBe('en-US');
  });

  test('shows the licenses of what it is made with', async () => {
    show();
    await userEvent.click(button('Licenças das bibliotecas'));
    expect(get().dialog).toBe('licenses');
  });

  test('changes its colors and its movement', async () => {
    show();
    await userEvent.click(radio('Escura'));
    await userEvent.click(toggle('Reduzir movimento'));
    expect(saved()).toMatchObject({ theme: 'dark', reduceMotion: false });
  });

  test('says its version', () => {
    show();
    expect(screen.getByText('Versão 1.2.3')).toBeVisible();
  });
});

describe('the AI', () => {
  test('is optional, and starts with a key', async () => {
    show();
    expect(region('Sugestão por IA').getByText('Nenhuma chave')).toBeVisible();
    await userEvent.click(button('Adicionar chave'));
    expect(get().dialog).toBe('key');
  });

  test('has its effort and the size of its answer chosen here, whoever provides it', async () => {
    show();
    await userEvent.click(button('Avançado'));
    for (const provider of ['one', 'here']) {
      act(() => { set({ ai: { ...AI, provider } }); });
      expect(screen.getByRole('radiogroup', { name: 'Quanto a IA pensa' })).toBeVisible();
      expect(field('Tamanho máximo')).toBeVisible();
    }
    expect(screen.getByText(/Nem todo modelo aceita esta escolha/)).toBeVisible();
  });

  test('says which one is in use, and how it can be changed', async () => {
    set({ ai: { ...AI, hasKey: true, ready: true } });
    show();
    const ai = region('Sugestão por IA');
    expect(ai.getByText('One')).toBeVisible();
    expect(ai.getByText('model-1')).toBeVisible();
    await userEvent.click(ai.getByRole('button', { name: 'Trocar' }));
    expect(get().dialog).toBe('key');
  });

  test('with a key that works and no model asks for the model, not for a key', () => {
    set({ ai: { ...AI, hasKey: true, model: null } });
    show();
    const ai = region('Sugestão por IA');
    expect(ai.getByText('One')).toBeVisible();
    expect(ai.getByText('Chave guardada. Falta escolher o modelo.')).toBeVisible();
    expect(ai.getByRole('button', { name: 'Trocar' })).toBeVisible();
  });

  test('thinks as much as the person wants', async () => {
    show();
    await userEvent.click(radio('Muito'));
    await act(settle);
    expect(saved()?.ai).toEqual({ ...SETTINGS.ai, effort: 'high' });
  });
});

describe('a number', () => {
  test('is saved when the person is done with it, as the Rust side takes it', async () => {
    service.answers.saveSettings = ({ settings }) => ({ ...settings, organize: { ...settings.organize, smallestFolder: 99 } });
    show();
    await userEvent.clear(field('Menor pasta'));
    await userEvent.type(field('Menor pasta'), '500');
    expect(service.requests('saveSettings')).toEqual([]);
    await userEvent.tab();
    expect(saved()?.organize.smallestFolder).toBe(500);
    expect(field('Menor pasta')).toHaveValue('99');
  });

  test('is also saved with Enter, once', async () => {
    show();
    await userEvent.clear(field('Menor pasta'));
    await userEvent.type(field('Menor pasta'), '4{Enter}');
    await userEvent.tab();
    expect(service.requests('saveSettings')).toHaveLength(1);
    expect(field('Menor pasta')).toHaveValue('4');
  });

  test('that makes no sense, or that is given up, stays as it was', async () => {
    show();
    for (const typed of ['muitos', '-3', '2,5', '7{Escape}']) {
      await userEvent.clear(field('Menor pasta'));
      await userEvent.type(field('Menor pasta'), typed);
      await userEvent.tab();
      expect(field('Menor pasta')).toHaveValue('2');
    }
    expect(service.requests('saveSettings')).toEqual([]);
  });
});

describe('the cleanup', () => {
  test('counts the weeks and may leave the offloaded apps out', async () => {
    show();
    await userEvent.selectOptions(screen.getByRole('combobox', { name: 'Considerar parado depois de' }), '56');
    await userEvent.click(toggle('Sugerir também os descarregados'));
    expect(saved()?.cleanup).toEqual({ unusedDays: 56, offloaded: false });
  });

  test('says which kinds of app are always protected', () => {
    show();
    const kinds = within(screen.getByRole('list', { name: 'Assuntos protegidos' })).getAllByRole('listitem');
    expect(kinds.map(({ textContent }) => textContent)).toEqual(['Senhas e códigos', 'Documentos', 'Banco', 'Saúde', 'Mensagens', 'Fotos, vídeos e notas']);
  });

  test('takes words that protect, without repeating any', async () => {
    showProtections({ bundleIds: [], words: ['clínica'] });
    for (const typed of ['  Escola ', 'escola', 'CLÍNICA', '  ']) await userEvent.type(field('Nova palavra'), `${typed}{Enter}`);
    expect(saved()?.protections.words).toEqual(['clínica', 'Escola']);
    expect(service.requests('saveSettings')).toHaveLength(1);
    await userEvent.click(button('Tirar a palavra clínica'));
    expect(saved()?.protections.words).toEqual(['Escola']);
    expect(field('Nova palavra')).toHaveFocus();
  });

  test('takes several words at once, with a comma between them', async () => {
    showProtections({ bundleIds: [], words: ['clínica'] });
    await userEvent.type(field('Nova palavra'), 'escola, , voo; Escola,clínica');
    await userEvent.click(button('Incluir'));
    expect(saved()?.protections.words).toEqual(['clínica', 'escola', 'voo']);
    expect(service.requests('saveSettings')).toHaveLength(1);
    expect(field('Nova palavra')).toHaveFocus();
  });

  test('protects an app of this iPhone, or lets one of another iPhone go', async () => {
    arrive(homeOf());
    await settle();
    showProtections({ bundleIds: ['com.example.chess', 'com.example.other'], words: [] });
    const mine = within(screen.getByRole('group', { name: 'Apps que você protegeu' }));
    expect(mine.getByRole('button', { name: 'Tirar Chess' })).toBeVisible();
    await userEvent.click(mine.getByRole('button', { name: 'Incluir app' }));
    expect(mine.queryByRole('button', { name: 'Bank' })).toBeNull();
    await userEvent.click(mine.getByRole('button', { name: 'Mail' }));
    await userEvent.click(button('Deixar de proteger com.example.other'));
    await act(settle);
    expect(saved()?.protections.bundleIds).toEqual(['com.example.chess', 'com.example.mail']);
  });
});

test('the folder with the copies opens', async () => {
  let opened = 0;
  connectBridge(Object.assign(service, { openCopiesFolder: () => { opened += 1; return Promise.resolve(); } }));
  show();
  await userEvent.click(button('Abrir pasta'));
  expect(opened).toBe(1);
});

describe('the contacts', () => {
  test('have the country and the area code of the phones', async () => {
    show();
    expect(screen.getByText('Para os números sem o código do país. Agora: Brasil.')).toBeVisible();
    await userEvent.clear(field('País dos telefones'));
    await userEvent.type(field('País dos telefones'), 'pt{Enter}');
    await userEvent.type(field('Meu DDD'), '61{Enter}');
    await act(settle);
    expect(saved()?.contacts).toMatchObject({ region: 'PT', areaCode: '61' });
    expect(screen.getByText(/Agora: Portugal\./)).toBeVisible();
  });

  test('show the code as the Rust side takes it', async () => {
    show();
    service.answers.saveSettings = ({ settings }) => ({ ...settings, contacts: { ...settings.contacts, areaCode: '61' } });
    await userEvent.type(field('Meu DDD'), '(61){Enter}');
    await act(settle);
    expect(field('Meu DDD')).toHaveValue('61');
  });

  test('may have a model of their own for the names of people', async () => {
    service.answers.modelsForPeople = [{ id: 'keeps-nothing', name: 'Keeps nothing' }];
    set({ ai: { ...AI, hasKey: true, ready: true } });
    show();
    await act(settle);
    await userEvent.selectOptions(screen.getByRole('combobox', { name: 'Modelo para nomes de pessoas' }), 'Keeps nothing');
    expect(saved()?.ai.modelsForPeople).toEqual({ [SETTINGS.ai.provider]: 'keeps-nothing' });
  });

  test('do not change of server while an account is open', async () => {
    show();
    act(() => { patch('contacts', { open: accountOf() }); });
    await userEvent.click(button('Avançado'));
    expect(field('Servidor dos contatos')).toBeDisabled();
    expect(screen.getByText('Saia da conta para trocar.')).toBeVisible();
    act(() => { patch('contacts', { open: null }); });
    await userEvent.type(field('Servidor dos contatos'), 'https://dav.example.com{Enter}');
    await act(settle);
    expect(saved()?.contacts.address).toBe('https://dav.example.com');
  });
});

describe('what is advanced', () => {
  test('waits behind a button', async () => {
    show();
    expect(screen.queryByText('Cabo')).toBeNull();
    await userEvent.click(button('Avançado'));
    expect(screen.getByText('Cabo')).toBeVisible();
  });

  test('has everything that Griddo waits for or limits', async () => {
    show();
    await userEvent.click(button('Avançado'));
    const numbers = [
      'Espera para achar o iPhone', 'Espera por cada resposta', 'Espera por “Confiar”', 'Espera pela lista de apps', 'Espera para remover um app', 'Espera ao gravar',
      'Leituras até desistir', 'Tempo entre as leituras', 'Maior lado de cada imagem', 'Prints por vez', 'Tamanho máximo', 'Espera pela resposta', 'Tempo entre as buscas',
      'Espera pela conta', 'Contatos lidos por vez', 'Leituras depois de gravar', 'Tempo entre as leituras da conta',
    ];
    for (const [index, name] of numbers.entries()) {
      await userEvent.clear(field(name));
      await userEvent.type(field(name), `${index + 101}{Enter}`);
    }
    await act(settle);
    expect(saved()).toMatchObject({
      cable: { address: '', detectionSeconds: 101, requestSeconds: 102, pairingSeconds: 103, appsSeconds: 104, removalSeconds: 105, writeReplySeconds: 106 },
      patience: { reads: 107, waitMs: 108 }, pictures: { longestSide: 109, most: 110, lookSeconds: 113 }, ai: { maxOutputTokens: 111, timeoutSeconds: 112 },
      contacts: { address: '', timeoutSeconds: 114, batch: 115, reads: 116, waitMs: 117 },
    });
  });

  test('may leave the photos of the iPhone alone', async () => {
    show();
    await userEvent.click(button('Avançado'));
    await userEvent.click(screen.getByRole('switch', { name: 'Pegar os prints pelo cabo' }));
    await act(settle);
    expect(saved()).toMatchObject({ pictures: { ...SETTINGS.pictures, fromIphone: false } });
  });

  test('counts one of anything as one', async () => {
    show({
      organize: { ...SETTINGS.organize, smallestFolder: 1 }, patience: { reads: 1, waitMs: 1 }, pictures: { ...SETTINGS.pictures, longestSide: 1, most: 1 },
      cable: { ...SETTINGS.cable, detectionSeconds: 1, requestSeconds: 2 }, ai: { ...SETTINGS.ai, maxOutputTokens: 1, timeoutSeconds: 1 },
    });
    await userEvent.click(button('Avançado'));
    const unit = (name: string) => field(name).nextSibling?.textContent;
    expect([
      'Menor pasta', 'Leituras até desistir', 'Tempo entre as leituras', 'Maior lado de cada imagem', 'Prints por vez', 'Espera para achar o iPhone', 'Espera por cada resposta',
      'Tamanho máximo', 'Espera pela resposta',
    ].map(unit)).toEqual(['app', 'leitura', 'milissegundo', 'pixel', 'print', 'segundo', 'segundos', 'token', 'segundo']);
  });

  test('refuses an address that is not one and keeps the one from before', async () => {
    show();
    await userEvent.click(button('Avançado'));
    service.answers.saveSettings = fails('settings.badCableAddress');
    await userEvent.type(field('Endereço do serviço USB'), 'casa{Enter}');
    await act(settle);
    expect(saved()?.cable.address).toBe('casa');
    expect(field('Endereço do serviço USB')).toHaveValue('');
    expect(get().toast).not.toBeNull();
  });
});
