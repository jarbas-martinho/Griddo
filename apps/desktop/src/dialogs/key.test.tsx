import { act, cleanup, fireEvent, render, screen } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { beforeEach, describe, expect, test, vi } from 'vitest';
import { connectBridge } from '../service';
import type { AiView, ServiceRequest } from '../service/types';
import { AI, fails, FakeService, settle } from '../test/fake';
import { get, patch, set } from '../state/store';
import { KeyDialog } from './key';

const MODELS = [{ id: 'model-1', name: 'Model 1' }, { id: 'model-2', name: 'Model 2' }];
const OTHER: AiView['providers'][number] = { id: 'other', name: null, company: null, protocol: 'openAi', address: '', keyPage: null, needsKey: false, model: null };
let ai: AiView;
let service: FakeService;

const button = (name: string | RegExp) => screen.getByRole('button', { name });
const key = () => screen.getByLabelText('Chave');
const press = async (name: string | RegExp) => {
  await userEvent.click(button(name));
  await act(settle);
};
const pick = async (name: RegExp) => {
  await userEvent.click(screen.getByRole('radio', { name }));
  await act(settle);
};

beforeEach(() => {
  ai = { ...AI, providers: [...AI.providers, OTHER] };
  const view = (change: Partial<AiView>) => { ai = { ...ai, ...change }; return ai; };
  service = new FakeService({
    ai: () => ai,
    aiModels: MODELS,
    setAiKey: () => view({ hasKey: true, ready: true }),
    forgetAiKey: () => view({ hasKey: false, ready: false }),
    saveSettings: ({ settings }: Extract<ServiceRequest, { type: 'saveSettings' }>) => {
      const { provider, models, addresses } = settings.ai;
      const chosen = ai.providers.find(({ id }) => id === provider);
      const model = models[provider] ?? chosen?.model ?? null;
      view({ provider, model, ready: model !== null && (chosen?.needsKey ? ai.hasKey : Boolean(addresses[provider] ?? chosen?.address)) });
      return settings;
    },
  });
  set({ ai, dialog: 'key' });
});

describe('a key', () => {
  test('is tested, kept and used', async () => {
    render(<KeyDialog />);
    expect(key()).toHaveFocus();
    await userEvent.type(key(), 'secret');
    await press('Testar e salvar');
    expect(service.requests('setAiKey')).toEqual([{ type: 'setAiKey', provider: 'one', key: 'secret', keep: true }]);
    expect(service.requests('aiModels')).toHaveLength(1);
    expect(screen.getByText('Chave funcionando')).toBeVisible();
    expect(key()).toHaveValue('');
    expect(get().suggestion.by).toBe('ai');
    await press('Concluir');
    expect(get().dialog).toBeNull();
  });

  test('is saved with the Enter key too', async () => {
    render(<KeyDialog />);
    await userEvent.type(key(), 'secret{Enter}');
    await act(settle);
    expect(service.requests('setAiKey')).toHaveLength(1);
  });

  test('is never shown', () => {
    render(<KeyDialog />);
    expect(key()).toHaveAttribute('type', 'password');
  });

  test('that is refused stays out, with the reason', async () => {
    service.answers.aiModels = fails('ai.wrongKey');
    render(<KeyDialog />);
    await userEvent.type(key(), 'secret');
    await press('Testar e salvar');
    expect(screen.getByText(/O provedor recusou a chave/)).toBeVisible();
    expect(service.requests('forgetAiKey')).toHaveLength(1);
    expect(button('Testar e salvar')).toBeEnabled();
  });

  test('is only kept if the person wants', async () => {
    render(<KeyDialog />);
    await userEvent.click(screen.getByRole('checkbox', { name: /Guardar a chave/ }));
    await userEvent.type(key(), 'secret');
    await press('Testar e salvar');
    expect(service.requests('setAiKey')[0]?.keep).toBe(false);
  });

  test('cannot be kept where there is no vault', async () => {
    set({ ai: { ...ai, canKeepKey: false } });
    render(<KeyDialog />);
    expect(screen.queryByRole('checkbox', { name: /Guardar a chave/ })).toBeNull();
    expect(screen.getByText(/só até fechar o app/)).toBeVisible();
    await userEvent.type(key(), 'secret');
    await press('Testar e salvar');
    expect(service.requests('setAiKey')[0]?.keep).toBe(false);
  });

  test('can be taken out', async () => {
    ai = { ...ai, hasKey: true, ready: true };
    set({ ai });
    patch('suggestion', { by: 'ai' });
    render(<KeyDialog />);
    await press('Remover chave');
    expect(service.requests('forgetAiKey')).toHaveLength(1);
    expect(get().suggestion.by).toBe('rules');
    expect(get().dialog).toBeNull();
  });

  test('that is already there can be tested without writing it again', async () => {
    ai = { ...ai, hasKey: true, ready: true };
    set({ ai });
    render(<KeyDialog />);
    await press('Testar e salvar');
    expect(service.requests('setAiKey')).toEqual([]);
    expect(service.requests('aiModels')).toHaveLength(1);
  });

  test('has a page to get it from', async () => {
    const open = vi.fn(() => Promise.resolve());
    connectBridge({ ask: (request) => service.ask(request), listen: () => () => undefined, openKeyPage: open, openCopiesFolder: open });
    render(<KeyDialog />);
    await press('Onde consigo uma chave?');
    expect(open).toHaveBeenCalledWith(AI.providers[0]);
  });
});

describe('the provider', () => {
  test('that runs on this computer needs no key', async () => {
    render(<KeyDialog />);
    await pick(/Here/);
    expect(service.requests('saveSettings')[0]?.settings.ai.provider).toBe('here');
    expect(screen.queryByLabelText('Chave')).toBeNull();
    expect(screen.getByText('Roda neste computador, sem chave e sem internet.')).toBeVisible();
  });

  test('of another address takes the address', async () => {
    render(<KeyDialog />);
    await pick(/Outro endereço/);
    const address = screen.getByLabelText('Endereço');
    expect(button('Testar e salvar')).toBeDisabled();
    await userEvent.type(address, 'http://10.0.0.2:8080/v1');
    await press('Testar e salvar');
    expect(service.requests('saveSettings').at(-1)?.settings.ai.addresses).toEqual({ other: 'http://10.0.0.2:8080/v1' });
    expect(service.requests('aiModels')).toHaveLength(1);
  });
});

describe('the key of another address', () => {
  const FIRST = 'https://ai-one.example/v1';
  const saved = () => screen.queryByPlaceholderText('Já guardada. Cole outra para trocar.');
  const address = () => screen.getByLabelText('Endereço');

  beforeEach(() => {
    // The Rust side keeps a key for one address, and has none for any other.
    ai = { ...ai, provider: 'other', model: 'model-1', hasKey: true, ready: true };
    set((state) => ({ ai, settings: { ...state.settings, ai: { ...state.settings.ai, provider: 'other', models: { other: 'model-1' }, addresses: { other: FIRST } } } }));
    service.answers.ai = () => ({ ...ai, hasKey: get().settings.ai.addresses['other'] === FIRST });
  });

  test('is not told as already saved while a new address is written, nor after it is kept', async () => {
    render(<KeyDialog />);
    expect(saved()).toBeVisible();
    await userEvent.clear(address());
    await userEvent.type(address(), 'https://ai-two.example/v1');
    expect(saved()).toBeNull();
    expect(screen.queryByRole('button', { name: 'Remover chave' })).toBeNull();

    service.answers.aiModels = fails('ai.wrongKey');
    await press('Testar e salvar');
    expect(saved()).toBeNull();
    expect(screen.getByText(/O provedor recusou a chave/)).toBeVisible();
    expect(screen.getByLabelText('Chave, se precisar')).toHaveValue('');
  });

  test('is still there when the person goes back to its address', async () => {
    render(<KeyDialog />);
    await userEvent.type(address(), '/');
    expect(saved()).toBeNull();
    await userEvent.type(address(), '{Backspace}');
    expect(saved()).toBeVisible();
  });

  test('does not work when there is none', async () => {
    render(<KeyDialog />);
    await userEvent.type(address(), '/');
    await press('Testar e salvar');
    expect(screen.queryByText('Chave funcionando')).toBeNull();
    expect(screen.getByText('Conexão funcionando')).toBeVisible();
  });

  test('is not sent anywhere when the new address could not be kept', async () => {
    service.answers.saveSettings = fails('settings.notSaved');
    render(<KeyDialog />);
    await userEvent.type(address(), '/');
    await userEvent.type(screen.getByLabelText('Chave, se precisar'), 'secret');
    await press('Testar e salvar');
    expect(service.requests('setAiKey')).toEqual([]);
    expect(service.requests('aiModels')).toEqual([]);
    expect(button('Testar e salvar')).toBeEnabled();
  });
});

describe('during the test', () => {
  let answer: () => void;

  beforeEach(async () => {
    service.answers.aiModels = () => new Promise((resolve) => { answer = () => { resolve(MODELS); }; });
    patch('suggestion', { by: 'rules', state: 'ready' });
    render(<KeyDialog />);
    await userEvent.type(key(), 'secret');
    await press('Testar e salvar');
  });

  test('the provider and the key stay as they are', async () => {
    expect(screen.getByRole('radio', { name: /Here/ })).toBeDisabled();
    fireEvent.keyDown(screen.getByRole('radiogroup'), { key: 'ArrowRight' });
    await userEvent.type(key(), 'more');
    expect(key()).toHaveValue('secret');
    expect(button('Remover chave')).toBeDisabled();
    await act(async () => { answer(); await settle(); });
    expect(service.requests('saveSettings')).toEqual([]);
    expect(get()).toMatchObject({ ai: { provider: 'one' }, models: MODELS });
    expect(screen.getByRole('radio', { name: /Here/ })).toBeEnabled();
  });

  test('closing means that nothing else is chosen', async () => {
    await press('Cancelar');
    cleanup();
    // The dialog may be open again by the time the answer comes.
    set({ dialog: 'key' });
    await act(async () => { answer(); await settle(); });
    expect(get().suggestion).toMatchObject({ by: 'rules', state: 'ready' });
  });
});

describe('the model', () => {
  test('is chosen among the ones that the key reaches', async () => {
    render(<KeyDialog />);
    await userEvent.type(key(), 'secret');
    await press('Testar e salvar');
    await userEvent.selectOptions(screen.getByRole('combobox', { name: 'Modelo' }), 'model-2');
    await act(settle);
    expect(service.requests('saveSettings').at(-1)?.settings.ai.models).toEqual({ one: 'model-2' });
  });

  test('has to be chosen when the provider has no usual one', async () => {
    render(<KeyDialog />);
    await pick(/Here/);
    await press('Testar e salvar');
    expect(screen.getByText('Funcionou. Agora escolha o modelo.')).toBeVisible();
    expect(button('Concluir')).toBeDisabled();
    await userEvent.selectOptions(screen.getByRole('combobox', { name: 'Modelo' }), 'model-1');
    await act(settle);
    expect(get().ai).toMatchObject({ provider: 'here', model: 'model-1', ready: true });
    expect(button('Concluir')).toBeEnabled();
  });
});

test('closing without an AI goes back to the rules', async () => {
  patch('suggestion', { by: 'ai' });
  render(<KeyDialog />);
  await userEvent.click(button('Cancelar'));
  expect(get()).toMatchObject({ dialog: null, suggestion: { by: 'rules' } });
});
