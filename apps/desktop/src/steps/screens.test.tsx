import { act, fireEvent, render, screen, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { beforeEach, describe, expect, test } from 'vitest';
import type { AiSuggestion, AiView, ServiceRequest } from '../service/types';
import { AI, draftOf, fails, failure, FakeService, homeOf, layoutOf, settle, SETTINGS } from '../test/fake';
import { arrive } from '../state/phone';
import { get, patch, set } from '../state/store';
import { ScreensStep } from './screens';

const READY: AiView = { ...AI, hasKey: true, ready: true };
const tidy = draftOf(layoutOf(['phone', 'mail'], ['maps', ['Work', 'chess', 'cards'], 'bank']), { changed: true, canUndo: true });
const ANSWER: AiSuggestion = { draft: tidy, summary: 'Juntei os jogos.', forgotten: ['bank'], tokens: { input: 1, output: 1 } };

let service: FakeService;
const button = (name: string | RegExp) => screen.getByRole('button', { name });
const radio = (name: string | RegExp) => screen.getByRole('radio', { name });
const title = () => screen.getByRole('heading', { level: 1 });
const panel = () => within(screen.getByRole('complementary', { name: 'Telas' }));
const press = async (name: string | RegExp) => {
  await userEvent.click(button(name));
  await act(settle);
};

beforeEach(() => {
  service = new FakeService({
    organize: tidy, aiOrganize: ANSWER, aiCancel: null, undo: draftOf(homeOf().draft.layout), propose: fails('write.nothingChanged'),
    aiPreview: { provider: 'One', address: 'https://one.example', model: 'model-1', instructions: 'Be tidy.', text: 'Mail, Maps' },
    saveSettings: ({ settings }: Extract<ServiceRequest, { type: 'saveSettings' }>) => settings,
  });
});

async function show(ai: AiView = AI) {
  set({ ai });
  arrive(homeOf());
  await settle();
  set({ step: 'screens' });
  return render(<ScreensStep />);
}

describe('asking for a suggestion', () => {
  test('starts with the rules, which need no key', async () => {
    await show();
    expect(title()).toHaveTextContent('Organize as telas');
    expect(radio(/Regras simples/)).toBeChecked();
    expect(screen.queryByRole('textbox', { name: 'Algum pedido?' })).toBeNull();
    await press('Montar sugestão');
    expect(service.requests('organize')).toHaveLength(1);
  });

  test('offers three ways to arrange, and remembers the choice', async () => {
    await show();
    expect(radio(/Por rotina/)).toBeChecked();
    await userEvent.click(radio(/Poucas telas/));
    await act(settle);
    expect(radio(/Poucas telas/)).toBeChecked();
    expect(service.requests('saveSettings')[0]?.settings.organize).toEqual({ ...SETTINGS.organize, style: 'minimal' });
  });

  test('walks through the ways with the arrows', async () => {
    await show();
    radio(/Por rotina/).focus();
    await userEvent.keyboard('{ArrowDown}');
    expect(radio(/Por assunto/)).toHaveFocus();
    expect(radio(/Por assunto/)).toBeChecked();
  });

  test('needs a key for the AI, and asks for it', async () => {
    await show();
    await userEvent.click(radio(/IA com a sua chave/));
    expect(get().dialog).toBe('key');
  });

  test('takes what the person wants in their own words', async () => {
    await show(READY);
    expect(radio(/One, com a sua chave/)).toBeChecked();
    await userEvent.type(screen.getByRole('textbox', { name: 'Algum pedido?' }), 'Bancos na tela 1');
    await press('Montar sugestão');
    expect(service.requests('aiOrganize')[0]?.words).toBe('Bancos na tela 1');
  });

  test('does not speak of a key where none is needed', async () => {
    await show({ ...READY, provider: 'here' });
    expect(radio(/Here, neste computador/)).toBeChecked();
  });

  test('changes the key', async () => {
    await show(READY);
    await userEvent.click(button('Trocar'));
    expect(get().dialog).toBe('key');
  });
});

describe('what is sent', () => {
  test('is nothing with the rules', async () => {
    await show();
    await userEvent.click(button('O que é enviado?'));
    expect(screen.getByText('Com as regras simples, nada sai deste computador.')).toBeVisible();
  });

  test('is told before the AI is asked, down to the last word', async () => {
    await show(READY);
    await userEvent.click(button('O que é enviado?'));
    expect(screen.getByText('Nome e assunto de cada app e site')).toBeVisible();
    expect(screen.getByText('Dados de dentro dos apps, fotos e mensagens')).toBeVisible();
    await press('Ler o texto inteiro');
    expect(get()).toMatchObject({ dialog: 'sent', suggestion: { sent: { text: 'Mail, Maps' } } });
  });
});

describe('when it does not work', () => {
  test('a refused key can be changed, or left aside', async () => {
    service.answers.aiOrganize = fails('ai.wrongKey');
    await show(READY);
    await press('Montar sugestão');
    expect(panel().getByText('O One recusou a chave')).toBeVisible();
    await userEvent.click(button('Trocar a chave'));
    expect(get().dialog).toBe('key');
    set({ dialog: null });
    await press('Usar regras simples');
    expect(service.requests('organize')).toHaveLength(1);
    expect(get().suggestion).toMatchObject({ by: 'rules', state: 'ready' });
  });

  test('any other problem says what to do', async () => {
    service.answers.aiOrganize = fails('ai.busy');
    await show(READY);
    await press('Montar sugestão');
    expect(panel().getByText(/O provedor está sobrecarregado/)).toBeVisible();
    expect(screen.queryByRole('button', { name: 'Trocar a chave' })).toBeNull();
    expect(button('Usar regras simples')).toBeVisible();
  });

  test('the rules do not offer themselves', async () => {
    service.answers.organize = fails('core.noRoom');
    await show();
    await press('Montar sugestão');
    expect(panel().getByText(/Não cabe tudo/)).toBeVisible();
    expect(screen.queryByRole('button', { name: 'Usar regras simples' })).toBeNull();
  });
});

describe('while the AI thinks', () => {
  test('says what is really happening, and can be stopped', async () => {
    let give: (problem: Error) => void = () => undefined;
    service.answers.aiOrganize = () => new Promise((_, reject) => { give = reject; });
    await show(READY);
    await press('Montar sugestão');
    expect(title()).toHaveTextContent('Montando a sugestão');
    const steps = screen.getAllByRole('listitem').map(({ textContent }) => textContent);
    expect(steps).toEqual(['Lendo 6 apps e 0 widgets: feito', 'Esperando a resposta do One: agora', 'Conferindo se tudo cabe: falta']);
    await press('Parar');
    expect(service.requests('aiCancel')).toHaveLength(1);
    give(failure('ai.cancelled'));
    await act(settle);
    expect(title()).toHaveTextContent('Organize as telas');
  });
});

describe('a suggestion', () => {
  test('is counted screen by screen', async () => {
    await show();
    await press('Montar sugestão');
    expect(title()).toHaveTextContent('Prévia da sugestão');
    expect(panel().getByText('6 apps em 1 tela, antes eram 2. Nada ficou de fora.')).toBeVisible();
    const places = panel().getAllByRole('listitem').map(({ textContent }) => textContent);
    expect(places).toEqual(['Barra de baixo2 ícones soltos', 'Tela 12 ícones soltos, 1 pasta']);
  });

  test('can be kept', async () => {
    await show();
    await press('Montar sugestão');
    await press('Usar esta sugestão');
    expect(get().suggestion.state).toBe('idle');
    expect(service.requests('undo')).toEqual([]);
  });

  test('can be dropped', async () => {
    await show();
    await press('Montar sugestão');
    await press('Descartar');
    expect(service.requests('undo')).toHaveLength(1);
  });

  test('of the AI says what it did and what it forgot', async () => {
    await show(READY);
    await press('Montar sugestão');
    expect(panel().getByText('Juntei os jogos.')).toBeVisible();
    expect(panel().getByText('A IA esqueceu 1 item')).toBeVisible();
    expect(panel().getByText('O Griddo trouxe de volta às telas: Bank.')).toBeVisible();
  });

  test('that changes nothing says so', async () => {
    service.answers.organize = draftOf(homeOf().draft.layout);
    await show();
    await press('Montar sugestão');
    expect(title()).toHaveTextContent('As telas já estão assim');
    await press('Entendi');
    expect(title()).toHaveTextContent('Organize as telas');
  });
});

describe('an open folder', () => {
  const name = () => screen.getByRole('textbox', { name: 'Nome da pasta' });

  test('keeps the name that was typed when a click outside closes it', async () => {
    service.answers.edit = tidy;
    await show();
    act(() => { patch('board', { folder: 'Play#1', renaming: true }); });
    await userEvent.clear(name());
    await userEvent.type(name(), 'Jogos');
    // The focus only moves after the event, when the field is already gone.
    fireEvent.mouseDown(document.querySelector('.folder-layer') ?? document.body);
    await act(settle);
    expect(service.requests('edit').map(({ edit }) => edit)).toEqual([{ type: 'renameFolder', folder: 'Play#1', name: 'Jogos' }]);
    expect(get().board.folder).toBeNull();
  });
});

test('goes on to the review', async () => {
  await show();
  await press('Revisar e gravar');
  expect(get().step).toBe('write');
});

test('asks for an iPhone when there is none', () => {
  patch('suggestion', { by: 'rules' });
  render(<ScreensStep />);
  expect(panel().getByText('Primeiro, ligue o iPhone')).toBeVisible();
  expect(button('Montar sugestão')).toBeDisabled();
  expect(button('Revisar e gravar')).toBeDisabled();
});
