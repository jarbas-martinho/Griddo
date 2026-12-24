import { act, render, screen } from '@testing-library/react';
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
