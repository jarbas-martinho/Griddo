import { act, fireEvent, render, screen, waitFor, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { beforeEach, describe, expect, test, vi } from 'vitest';
import type { AiView, ServiceRequest } from '../service/types';
import { AI, fails, FakeService, homeOf, installed, settle, SETTINGS } from '../test/fake';
import { chosen } from '../state/clean';
import { arrive } from '../state/phone';
import { get, patch, set } from '../state/store';
import { UsageStep } from './usage';

vi.mock('../state/redraw', () => ({ redraw: () => Promise.resolve('data:image/png;base64,AQID') }));

let service: FakeService;
const button = (name: string | RegExp) => screen.getByRole('button', { name });
const picture = (name = 'one.png') => new File(['x'], name, { type: 'image/png' });
const READY: AiView = { ...AI, hasKey: true, ready: true };
const READ = {
  apps: [
    { bundleId: 'com.example.mail', name: 'Mail', lastUse: { type: 'on' as const, date: '2026-12-20' } },
    { bundleId: 'com.example.maps', name: 'Maps', lastUse: { type: 'never' as const } },
  ],
  unclear: ['Chess'], tokens: { input: 1, output: 1 },
};
const APPS = [
  installed('mail'), installed('maps'), installed('chess'), installed('bank', { protection: 'bank' }),
];

beforeEach(() => {
  service = new FakeService({
    devices: [], cleanup: APPS, aiReadUsage: READ, aiCancel: null,
    setLastUses: ({ uses }: Extract<ServiceRequest, { type: 'setLastUses' }>) => APPS.map((app) => ({ ...app, lastUse: uses[app.bundleId] ?? null })),
    saveSettings: ({ settings }: Extract<ServiceRequest, { type: 'saveSettings' }>) => settings,
    guessWishes: { dock: ['phone'], daily: ['mail'], work: [] },
  });
});

async function show(ai: AiView = READY) {
  set({ ai });
  arrive(homeOf());
  await settle();
  set({ step: 'usage' });
  return render(<UsageStep />);
}

async function choose(container: HTMLElement, ...files: File[]) {
  const input = container.querySelector<HTMLInputElement>('input[type="file"]');
  if (!input) throw new Error('there is no place for the files');
  const before = get().usage.pictures.length;
  await userEvent.upload(input, files);
  await waitFor(() => { expect(get().usage.pictures).toHaveLength(before + files.length); });
}

describe('before the pictures', () => {
  test('shows where to take them', async () => {
    await show();
    expect(screen.getByRole('heading', { level: 1 })).toHaveTextContent('Mostre o que você usa');
    expect(screen.getByText('Armazenamento do iPhone', { selector: '.path-card span' })).toBeVisible();
  });

  test('says that they arrive by themselves, and the files are still an option', async () => {
    await show();
    await act(settle);
    expect(screen.getByRole('heading', { level: 2 })).toHaveTextContent('Tire os prints no iPhone');
    expect(screen.getByText(/Suas outras fotos ficam de fora/)).toBeVisible();
    expect(button('Escolher arquivos')).toBeEnabled();
  });

  test('says nothing of the cable when the iPhone does not show its photos', async () => {
    service.answers.newPicture = fails('device.refused');
    await show();
    await act(settle);
    expect(screen.getByRole('heading', { level: 2 })).toHaveTextContent('Solte os prints aqui');
    expect(screen.queryByText(/Suas outras fotos ficam de fora/)).toBeNull();
  });

  test('says who gets them', async () => {
    const { unmount } = await show();
    expect(screen.getByText(/Os prints e os nomes dos apps instalados vão direto deste computador para One/)).toBeVisible();
    unmount();
    set({ ai: { ...READY, provider: 'here' } });
    render(<UsageStep />);
    expect(screen.getByText(/lidos por Here, neste computador/)).toBeVisible();
  });

  test('offers to set up an AI when there is none', async () => {
    await show(AI);
    await userEvent.click(button('Escolher a IA'));
    expect(get().dialog).toBe('key');
  });

  test('can be done without them, or not at all', async () => {
    const { unmount } = await show();
    await userEvent.click(button('Responder sem prints'));
    expect(get().usage.state).toBe('answers');
    unmount();
    patch('usage', { state: 'start' });
    render(<UsageStep />);
    await userEvent.click(button('Pular e ir para as telas'));
    expect(get().step).toBe('screens');
  });

  test('takes what is dropped there', async () => {
    const { container } = await show();
    const place = container.querySelector('.drop');
    if (!place) throw new Error('there is no place to drop');
    fireEvent.dragEnter(place);
    expect(place).toHaveClass('is-over');
    fireEvent.drop(place, { dataTransfer: { files: [picture()] } });
    await waitFor(() => { expect(get().usage.pictures).toHaveLength(1); });
  });
});

describe('the pictures', () => {
  test('are shown, can leave, and are read when told', async () => {
    const { container } = await show();
    await choose(container, picture('one.png'), picture('two.png'));
    expect(screen.getByRole('heading', { level: 1 })).toHaveTextContent('2 prints prontos');
    await userEvent.click(button('Tirar o print two.png'));
    expect(screen.getByRole('heading', { level: 1 })).toHaveTextContent('1 print pronto');
    expect(screen.getByRole('img', { name: 'one.png' })).toHaveAttribute('src', 'data:image/png;base64,AQID');
    act(() => { patch('usage', { adding: true }); });
    expect(button('Ler 1 print')).toBeDisabled();
    act(() => { patch('usage', { adding: false }); });
    expect(service.requests('aiReadUsage')).toHaveLength(0);
    await userEvent.click(button('Ler 1 print'));
    await act(settle);
    expect(service.requests('aiReadUsage')[0]?.files).toHaveLength(1);
    expect(screen.getByRole('heading', { level: 1 })).toHaveTextContent('Confira as datas');
  });

  test('can be given up on while they are read', async () => {
    service.answers.aiReadUsage = () => new Promise(() => undefined);
    const { container } = await show();
    await choose(container, picture());
    await userEvent.click(button('Ler 1 print'));
    expect(screen.getByRole('heading', { level: 1 })).toHaveTextContent('Lendo os prints');
    await userEvent.click(button('Cancelar'));
    expect(service.requests('aiCancel')).toHaveLength(1);
  });

  test('stay there when they could not be read', async () => {
    service.answers.aiReadUsage = fails('ai.network');
    const { container } = await show();
    await choose(container, picture());
    await userEvent.click(button('Ler 1 print'));
    await act(settle);
    expect(container.querySelector('.note-danger')).toBeInTheDocument();
    expect(button('Ler 1 print')).toBeEnabled();
  });
});

describe('what the AI read', () => {
  async function read() {
    const shown = await show();
    act(() => { patch('usage', { state: 'check', read: READ }); });
    return shown;
  }

  test('is only used as the person left it', async () => {
    await read();
    expect(screen.getByText('Chess')).toBeVisible();
    fireEvent.change(screen.getByLabelText('Último uso de Mail'), { target: { value: '2026-11-02' } });
    await userEvent.click(button('Tirar a data de Maps'));
    await userEvent.click(button('Usar estas datas'));
    await act(settle);
    expect(service.requests('setLastUses')).toEqual([{ type: 'setLastUses', uses: { 'com.example.mail': { type: 'on', date: '2026-11-02' }, 'com.example.maps': null } }]);
    expect(screen.getByRole('heading', { level: 1 })).toHaveTextContent('1 de 4 apps com data');
  });

  test('takes a year in short, and no date that is still to come', async () => {
    await read();
    const mail = screen.getByLabelText('Último uso de Mail');
    fireEvent.change(mail, { target: { value: '0024-11-02' } });
    // The year is still being typed.
    expect(mail).toHaveValue('0024-11-02');
    fireEvent.blur(mail);
    expect(mail).toHaveValue('2024-11-02');
    fireEvent.change(mail, { target: { value: '2999-11-02' } });
    fireEvent.blur(mail);
    expect(mail).toHaveValue('');
    expect(mail).toHaveAttribute('min', '2007-06-29');
  });

  test('does not leave an app as never used when its date was left half typed', async () => {
    await read();
    const maps = screen.getByLabelText('Último uso de Maps');
    expect(screen.getByText('nunca')).toBeVisible();
    // Without the year there is no value, and the browser only says that it is not whole.
    Object.defineProperty(maps, 'validity', { value: { badInput: true } });
    fireEvent.blur(maps);
    expect(screen.queryByText('nunca')).toBeNull();
    expect(get().usage.read?.apps[1]).toMatchObject({ name: 'Maps', lastUse: null });
  });

  test('stays as it was when the person only goes through the fields', async () => {
    await read();
    for (const name of ['Mail', 'Maps']) fireEvent.blur(screen.getByLabelText(`Último uso de ${name}`));
    expect(get().usage.read).toBe(READ);
  });

  test('is not asked about again when the person already answered', async () => {
    await show();
    act(() => { patch('usage', { state: 'check', read: READ, marks: { 'com.example.maps': 'yes' } }); });
    expect(screen.getByText(/A IA leu 1 app\./)).toBeVisible();
    expect(screen.queryByLabelText('Último uso de Maps')).toBeNull();
  });

  test('says when there is no date left to check, because the person already answered for all of them', async () => {
    await show();
    act(() => { patch('usage', { state: 'check', read: READ, marks: { 'com.example.maps': 'yes', 'com.example.mail': 'no' } }); });
    expect(screen.getAllByText('Você já respondeu por todos os apps destes prints.')).toHaveLength(2);
    expect(screen.queryByText(/A IA leu|não achou nenhum app seu/)).toBeNull();
    expect(screen.queryByRole('button', { name: 'Usar estas datas' })).toBeNull();
    await userEvent.click(button('Ver as suas respostas'));
    await act(settle);
    expect(get().usage.state).toBe('answers');
  });

  test('may be nothing', async () => {
    await show();
    act(() => { patch('usage', { state: 'check', read: { ...READ, apps: [], unclear: [] } }); });
    expect(screen.getAllByText(/não achou nenhum app seu/)).toHaveLength(2);
    expect(screen.queryByRole('button', { name: 'Usar estas datas' })).toBeNull();
    await userEvent.click(button('Escolher outros prints'));
    expect(get().usage.state).toBe('start');
  });
});

describe('the answers', () => {
  async function answer() {
    const shown = await show();
    act(() => { patch('usage', { state: 'answers' }); });
    return shown;
  }
  const group = (name: string | RegExp) => within(screen.getByRole('group', { name }));

  test('about each app without a date can be given and taken back', async () => {
    await answer();
    expect(screen.getByRole('heading', { level: 1 })).toHaveTextContent('Três perguntas');
    expect(screen.getByText('Faltou a data de 4 apps')).toBeVisible();
    await userEvent.click(group('Chess').getByRole('button', { name: 'Não' }));
    await act(settle);
    expect(service.requests('setLastUses').at(-1)?.uses).toEqual({ 'com.example.chess': { type: 'never' } });
    expect(group('Chess').getByRole('button', { name: 'Não' })).toHaveAttribute('aria-pressed', 'true');
    expect(screen.getByText('Faltou a data de 3 apps')).toBeVisible();
    await userEvent.click(group('Chess').getByRole('button', { name: 'Não' }));
    await act(settle);
    expect(service.requests('setLastUses').at(-1)?.uses).toEqual({ 'com.example.chess': null });
  });

  test('about the work are for the second screen and for the AI', async () => {
    await answer();
    await userEvent.type(screen.getByRole('textbox', { name: 'Com o que você trabalha?' }), 'Escola');
    expect(get().work).toBe('Escola');
    await userEvent.click(group('Com o que você trabalha?').getByRole('button', { name: 'Incluir app' }));
    await userEvent.type(screen.getByRole('searchbox'), 'ma');
    await userEvent.click(group('Com o que você trabalha?').getByRole('button', { name: 'Maps' }));
    expect(get().wishes.work).toEqual(['maps']);
    expect(group('Com o que você trabalha?').queryByRole('button', { name: 'Maps' })).toBeNull();
    // What is in another answer is offered too, and changes place.
    await userEvent.click(group('Com o que você trabalha?').getByRole('button', { name: 'Mail' }));
    expect(get().wishes).toMatchObject({ daily: [], work: ['maps', 'mail'] });
    expect(group('Com o que você trabalha?').getByRole('button', { name: 'Tirar Maps' })).toBeVisible();
  });

  test('leave the keyboard where it was when an app goes in or out', async () => {
    await answer();
    const dock = group(/barra de baixo/);
    act(() => { patch('wishes', { dock: ['phone', 'chess', 'cards', 'bank'] }); });
    dock.getByRole('button', { name: 'Tirar Phone' }).focus();
    await userEvent.keyboard('{Enter}');
    expect(dock.getByRole('button', { name: 'Incluir app' })).toHaveFocus();
    await userEvent.keyboard('{Enter}maps{Tab}{Enter}');
    // It is full, and the list is gone with the search.
    expect(get().wishes.dock).toEqual(['chess', 'cards', 'bank', 'maps']);
    expect(screen.getByRole('group', { name: /barra de baixo/ })).toHaveFocus();

    await userEvent.click(group('Com o que você trabalha?').getByRole('button', { name: 'Incluir app' }));
    await userEvent.keyboard('mail{Tab}{Enter}');
    expect(screen.getByRole('searchbox')).toHaveFocus();
  });

  test('about every day start with the first screen of now', async () => {
    await answer();
    await userEvent.click(group('O que você abre todo dia?').getByRole('button', { name: 'Tirar Mail' }));
    expect(get().wishes.daily).toEqual([]);
  });

  test('about every day leave out what the next step would remove, until the person puts it back', async () => {
    const never = { type: 'neverUsed' } as const;
    service.answers.cleanup = APPS.map((app) => (app.name === 'Mail' ? { ...app, lastUse: { type: 'never' }, idle: never, suggestion: never } : app));
    await answer();
    const daily = group('O que você abre todo dia?');
    expect(daily.queryByRole('button', { name: 'Tirar Mail' })).toBeNull();
    await userEvent.click(daily.getByRole('button', { name: 'Incluir app' }));
    await userEvent.click(daily.getByRole('button', { name: 'Mail' }));
    expect(daily.getByRole('button', { name: 'Tirar Mail' })).toBeVisible();
    expect(chosen(get())).toEqual([]);
  });

  test('about the dock stop when it is full', async () => {
    await answer();
    const dock = /barra de baixo/;
    expect(group(dock).getByRole('button', { name: 'Incluir app' })).toBeVisible();
    act(() => { patch('wishes', { dock: ['phone', 'mail', 'maps', 'bank'] }); });
    expect(group(dock).queryByRole('button', { name: 'Incluir app' })).toBeNull();
  });

  test('about what can never leave are kept in the settings', async () => {
    await answer();
    const never = group('O que nunca pode sair?');
    await userEvent.click(never.getByRole('button', { name: 'Incluir app' }));
    expect(never.queryByRole('button', { name: 'Bank' })).toBeNull();
    await userEvent.click(never.getByRole('button', { name: 'Chess' }));
    await act(settle);
    expect(service.requests('saveSettings').at(-1)?.settings.protections.bundleIds).toEqual(['com.example.chess']);
    expect(get().settings).not.toEqual(SETTINGS);
  });

  test('lead to the cleanup, or back to the pictures', async () => {
    const { unmount } = await answer();
    await userEvent.click(button('Incluir mais prints'));
    expect(get().usage.state).toBe('start');
    unmount();
    patch('usage', { state: 'answers' });
    render(<UsageStep />);
    await userEvent.click(button('Ver o que dá para limpar'));
    expect(get().step).toBe('clean');
  });
});
