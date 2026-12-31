import { act, fireEvent, render, screen, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { beforeEach, describe, expect, test, vi } from 'vitest';
import { App } from './app';
import { aftermathOf, COPY, draftOf, failure, FakeService, homeOf, installed, iphone, layoutOf, SETTINGS, settle } from './test/fake';
import { say, toast } from './state/messages';
import { go } from './state/navigation';
import { arrive, look as lookAtCable } from './state/phone';
import { get, type Link, patch, set, type StepId } from './state/store';

let service: FakeService;
const side = () => within(screen.getByRole('navigation', { name: 'Etapas' }));
const step = (name: string | RegExp) => side().getByRole('button', { name });

async function show(change: Parameters<typeof homeOf>[0] = {}) {
  arrive(homeOf(change));
  await settle();
  return render(<App />);
}

beforeEach(() => { service = new FakeService({ devices: [], undo: draftOf(layoutOf(['phone'], ['mail'])), redo: draftOf(layoutOf(['phone'], ['maps'])) }); });

describe('the side column', () => {
  test('has the six steps in order and the other places', async () => {
    await show({ copy: null });
    const names = side().getAllByRole('button').map((button) => button.getAttribute('title')).filter(Boolean);
    expect(names).toEqual(['Conectar', 'Cópia', 'Uso', 'Limpeza', 'Telas', 'Gravar', 'iPhone A, No cabo', 'Fotos', 'Saúde', 'Contatos', 'Restaurar', 'Ajustes', 'Ajuda']);
    expect(step(/Conectar/)).toHaveAttribute('aria-current', 'step');
  });

  test('marks what is done', async () => {
    await show();
    expect(step(/Cópia/)).toHaveAccessibleName('Cópia, etapa feita');
    expect(step(/Gravar/)).toHaveAccessibleName('Gravar');
  });

  test('goes where it is told, unless the iPhone is being changed', async () => {
    await show();
    await userEvent.click(step(/Telas/));
    expect(get().step).toBe('screens');
    expect(step(/Telas/)).toHaveAttribute('aria-current', 'step');
    act(() => { patch('writing', { state: 'running' }); });
    await userEvent.click(step(/Cópia/));
    expect(get().step).toBe('screens');
    expect(side().getByText('Gravando')).toBeVisible();
    // After a write that got no answer, it only reads to compare.
    act(() => { patch('writing', { problem: failure('write.unconfirmed') }); });
    expect(side().getByText('Lendo')).toBeVisible();
  });

  const device = iphone();
  test.each<[string, Link, string]>([
    ['nothing on the cable', { type: 'searching', problem: null }, 'Sem iPhone, Conectar'],
    ['more than one', { type: 'choosing', devices: [device, iphone({ id: 'B' })] }, 'Qual iPhone?, Quase lá'],
    ['one that is locked', { type: 'locked', device }, 'iPhone A, Quase lá'],
    ['one that has to trust', { type: 'asking', device: iphone({ name: null }), asked: false }, 'iPhone, Quase lá'],
    ['one that is being read', { type: 'opening', device }, 'iPhone A, Lendo'],
    ['one that could not be read', { type: 'failed', device, problem: failure('device.timedOut') }, 'iPhone A, Não deu para ler'],
  ])('tells about %s', (_, link, text) => {
    set({ link });
    render(<App />);
    expect(step(text)).toBeVisible();
  });

  test('tells the name of the iPhone, and its battery when it is known', async () => {
    await show();
    expect(side().getByText('iPhone A')).toBeVisible();
    expect(side().getByText('No cabo')).toBeVisible();
    act(() => { set({ condition: { batteryPercent: 82, totalBytes: null, freeBytes: null } }); });
    expect(side().getByText('No cabo, 82%')).toBeVisible();
  });

  test('never takes a made-up iPhone for a real one', async () => {
    const home = homeOf();
    await show({ device: { ...home.device, connection: 'simulated' } });
    expect(side().getByText(/^Demonstração/)).toBeVisible();
  });

  test('says that the iPhone left the cable, until it is back', async () => {
    await show();
    act(() => { set({ link: { type: 'searching', problem: null } }); });
    expect(side().getByText('O iPhone saiu do cabo')).toBeVisible();
    act(() => { set({ link: { type: 'locked', device } }); });
    expect(side().queryByText('O iPhone saiu do cabo')).toBeNull();
    expect(side().getByText('iPhone A')).toBeVisible();
  });

  test('has names that do not depend on what a narrow window hides', async () => {
    await show();
    for (const name of ['Conectar, etapa feita', 'Restaurar, 1', 'iPhone A, No cabo']) expect(step(name)).toHaveAttribute('aria-label', name);
  });
});

describe('every step', () => {
  test.each<[StepId, string]>([
    ['connect', 'iPhone A conectado'], ['copy', 'As telas já estão guardadas'], ['usage', 'Mostre o que você usa'], ['clean', 'Limpeza'],
    ['screens', 'Organize as telas'], ['write', 'Confira antes de gravar'], ['copies', 'Original'], ['settings', 'Ajustes'],
    ['help', 'O que o Griddo não faz'],
  ])('%s has its place', async (id, title) => {
    await show();
    act(() => { go(id); });
    await act(settle);
    expect(screen.getByRole('heading', { level: 1 })).toHaveTextContent(title);
  });

  test('draws the screens with the shape that they have on the iPhone', async () => {
    const { container } = render(<App />);
    const app = container.querySelector<HTMLElement>('.app');
    expect(app?.style.getPropertyValue('--rows')).toBe('6');
    await act(async () => { arrive(homeOf({ grid: { ...homeOf().grid, columns: 5, rows: 7, folderColumns: 4, folderRows: 2 } })); await settle(); });
    expect(['--cols', '--rows', '--folder-cols', '--folder-rows'].map((name) => app?.style.getPropertyValue(name))).toEqual(['5', '7', '4', '2']);
  });
});

describe('an iPhone that is opened', () => {
  const look = () => act(async () => { await lookAtCable(); await settle(); });
  const replug = async () => {
    service.answers.devices = [];
    await look();
    service.answers.devices = [iphone()];
    await look();
  };

  beforeEach(() => {
    let count = 0;
    service.answers.devices = [iphone()];
    service.answers.connect = homeOf();
    service.answers.propose = () => {
      count += 1;
      return { fingerprint: `yes-${count}`, changes: [], widgets: [], comingBack: [], after: homeOf().now };
    };
  });

  test.each<[StepId, () => HTMLElement]>([
    ['copies', () => screen.getByRole('radio', { name: /Original/ })], ['copy', () => screen.getByText('/copies')],
  ])('while the step "%s" waits for it brings the copies', async (id, shown) => {
    render(<App />);
    act(() => { go(id); });
    expect(service.requests('backups')).toHaveLength(0);
    await look();
    expect(shown()).toBeVisible();
  });

  test('again has a new proposal in the review, because the one from before no longer counts', async () => {
    render(<App />);
    await look();
    act(() => { go('write'); });
    await act(settle);
    expect(get().writing.proposal?.fingerprint).toBe('yes-1');
    await replug();
    expect(get().writing).toMatchObject({ state: 'review', proposal: { fingerprint: 'yes-2' } });
  });

  test('again leaves the result of a write alone', async () => {
    render(<App />);
    await look();
    act(() => { set({ step: 'write' }); patch('writing', { state: 'failed' }); });
    await replug();
    expect(get().writing.state).toBe('failed');
    expect(service.requests('propose')).toHaveLength(0);
  });

  test('again closes the question about the removal, whose list has to be made once more', async () => {
    render(<App />);
    await look();
    act(() => { patch('clean', { queue: [installed('chess')] }); set({ step: 'clean', dialog: 'clean' }); });
    await replug();
    expect(screen.queryByRole('dialog')).toBeNull();
  });
});

describe('the questions that stop everything', () => {
  const dialog = () => screen.queryByRole('dialog');

  test('show over any step', async () => {
    await show();
    expect(dialog()).toBeNull();
    act(() => { set({ dialog: 'key' }); });
    expect(dialog()).toHaveAccessibleName('Adicione a sua chave de IA');
    act(() => { patch('clean', { queue: [installed('chess')] }); set({ dialog: 'clean' }); });
    expect(dialog()).toHaveAccessibleName('Remover 1 app do iPhone?');
    act(() => { patch('suggestion', { sent: { provider: 'One', address: 'https://one.example', model: 'model-1', instructions: 'Rules', text: 'Words' } }); set({ dialog: 'sent' }); });
    expect(dialog()).toHaveAccessibleName('O que vai para One');
    act(() => { set({ dialog: null }); });
    expect(dialog()).toBeNull();
  });
});

describe('the messages', () => {
  test('can be acted on and closed', async () => {
    await show();
    const run = vi.fn();
    act(() => { toast('Mail foi para a tela 2', { label: 'Desfazer', run }); });
    expect(screen.getAllByText('Mail foi para a tela 2')).toHaveLength(2);
    await userEvent.click(screen.getByRole('button', { name: 'Desfazer' }));
    expect(run).toHaveBeenCalledOnce();
    expect(screen.queryByRole('button', { name: 'Desfazer' })).toBeNull();
    act(() => { toast('Outra'); });
    await userEvent.click(screen.getByRole('button', { name: 'Fechar' }));
    expect(get().toast).toBeNull();
  });

  test('give the keyboard back to where it was, because they go away', async () => {
    await show();
    const before = screen.getByRole('button', { name: 'Ajustes' });
    act(() => { before.focus(); });
    act(() => { toast('Mail foi para a tela 2', { label: 'Desfazer', run: vi.fn() }); });
    act(() => { screen.getByRole('button', { name: 'Desfazer' }).focus(); });
    await userEvent.keyboard('{Enter}');
    expect(get().toast).toBeNull();
    expect(before).toHaveFocus();
  });

  test('are read aloud, also the second time in a row', async () => {
    await show();
    const live = document.querySelector('[aria-live]');
    act(() => { say('Desfeito'); });
    const first = live?.textContent;
    expect(first).toBe('Desfeito');
    act(() => { say('Desfeito'); });
    expect(live?.textContent).not.toBe(first);
    expect(live?.textContent.trim()).toBe('Desfeito');
  });

  test('wait for who is on them', async () => {
    await show();
    vi.useFakeTimers();
    try {
      act(() => { toast('Um aviso'); });
      const box = document.querySelector('.toast');
      if (!box) throw new Error('there is no message');
      fireEvent.pointerEnter(box);
      act(() => { vi.advanceTimersByTime(20_000); });
      expect(get().toast?.text).toBe('Um aviso');
      fireEvent.pointerLeave(box);
      act(() => { vi.advanceTimersByTime(20_000); });
      expect(get().toast).toBeNull();
    } finally {
      vi.useRealTimers();
    }
  });

  test('with a button wait for who is on the way to it with the Tab key', async () => {
    await show();
    vi.useFakeTimers();
    try {
      act(() => { toast('Não cabe nesta tela.', { label: 'Abrir espaço', run: vi.fn() }); });
      for (let key = 0; key < 4; key += 1) {
        act(() => { vi.advanceTimersByTime(6_000); });
        fireEvent.keyDown(document.body, { key: 'Tab' });
      }
      expect(get().toast?.text).toBe('Não cabe nesta tela.');
      // Somebody who does something else is not on the way.
      act(() => { vi.advanceTimersByTime(6_000); });
      fireEvent.keyDown(document.body, { key: 'ArrowRight' });
      act(() => { vi.advanceTimersByTime(6_000); });
      expect(get().toast).toBeNull();
    } finally {
      vi.useRealTimers();
    }
  });
});

describe('the second of two quick clicks', () => {
  /** A press and its click, as the browser counts them. */
  const click = async (element: Element, detail: number) => {
    fireEvent.mouseDown(element, { detail });
    fireEvent.click(element, { detail });
    await act(settle);
  };

  test('does not take away the next word that protects an app', async () => {
    service.answers.saveSettings = ({ settings }) => settings;
    set({ settings: { ...SETTINGS, protections: { ...SETTINGS.protections, words: ['banco', 'saúde', 'voo'] } } });
    await show();
    act(() => { go('settings'); });
    await click(screen.getByRole('button', { name: 'Tirar a palavra banco' }), 1);
    await click(screen.getByRole('button', { name: 'Tirar a palavra saúde' }), 2);
    expect(get().settings.protections.words).toEqual(['saúde', 'voo']);
    await click(screen.getByRole('button', { name: 'Tirar a palavra saúde' }), 1);
    expect(get().settings.protections.words).toEqual(['voo']);
  });

  test('leaves alone the folder that the first one opened, and what is in it', async () => {
    await show();
    act(() => { set({ step: 'screens' }); });
    await click(document.body, 1);
    act(() => { patch('board', { folder: 'Play#1' }); });
    const folder = screen.getByRole('dialog');
    await click(folder.parentElement ?? folder, 2);
    await click(within(folder).getByRole('button', { name: /^Chess/ }), 2);
    expect(get().board).toMatchObject({ folder: 'Play#1', menu: null });
    await click(folder.parentElement ?? folder, 1);
    expect(get().board.folder).toBeNull();
  });

  test('leaves alone the box that the first one opened', async () => {
    await show();
    act(() => { go('settings'); });
    await click(screen.getByRole('button', { name: 'Ajustes' }), 1);
    act(() => { set({ dialog: 'key' }); });
    const box = screen.getByRole('dialog');
    await click(box.parentElement ?? box, 2);
    expect(get().dialog).toBe('key');
  });

  test('counts on the same thing, as with the numbers that go up', async () => {
    await show();
    act(() => { set({ step: 'screens' }); });
    const more = screen.getByRole('button', { name: /^Aumentar/ });
    await click(more, 1);
    const once = get().board.zoom;
    await click(more.querySelector('svg') ?? more, 2);
    expect(get().board.zoom).toBeGreaterThan(once);
  });
});

describe('the choices of the person', () => {
  test('reach the whole page', () => {
    set({ settings: { ...SETTINGS, language: 'en-US', theme: 'dark' } });
    const { container } = render(<App />);
    expect(document.documentElement).toHaveAttribute('lang', 'en-US');
    expect(document.documentElement).toHaveAttribute('data-theme', 'dark');
    expect(container.querySelector('.app')).toHaveClass('no-motion');
    act(() => { set({ settings: { ...SETTINGS, theme: 'system', reduceMotion: false } }); });
    expect(document.documentElement).toHaveAttribute('lang', 'pt-BR');
    expect(document.documentElement).not.toHaveAttribute('data-theme');
    expect(container.querySelector('.app')).not.toHaveClass('no-motion');
  });
});

describe('the keyboard', () => {
  const press = (key: string, options: object = {}, target: Element = document.body) => { fireEvent.keyDown(target, { key, ...options }); };

  test('goes to the title of the new sheet when what was used is gone', async () => {
    await show();
    await userEvent.click(screen.getByRole('button', { name: 'Conferir a cópia das telas' }));
    expect(screen.getByRole('heading', { level: 1 })).toHaveFocus();
  });

  test('stays where the person took it, who is told what came of the write', async () => {
    const after = homeOf();
    service.answers.propose = { fingerprint: 'yes-1', changes: [{ type: 'reordered', at: { type: 'dock' } }], widgets: [], comingBack: [], after: after.draft };
    let finish: () => void = () => undefined;
    service.answers.write = () => new Promise((resolve) => {
      finish = () => { resolve({ outcome: 'done', differences: [], aftermath: aftermathOf(), backup: COPY, home: after }); };
    });
    await show();
    act(() => { go('write'); });
    await act(settle);
    await userEvent.click(screen.getByRole('button', { name: 'Gravar no iPhone' }));
    expect(screen.getByRole('heading', { level: 1, name: 'Gravando no iPhone' })).toHaveFocus();
    act(() => { step(/Ajuda/).focus(); });
    finish();
    await act(settle);
    expect(screen.getByRole('heading', { level: 1, name: 'Gravado e conferido' })).toBeVisible();
    expect(step(/Ajuda/)).toHaveFocus();
    expect(get().spoken).toBe('Gravado e conferido');
  });

  test.each<[string, RegExp, () => void, () => void, string]>([
    ['the dates', /Uso/, () => { patch('usage', { state: 'reading' }); }, () => { patch('usage', { state: 'check', read: { apps: [], unclear: [], tokens: { input: 1, output: 1 } } }); }, 'Confira as datas'],
    ['the suggestion', /Telas/, () => { patch('suggestion', { state: 'thinking' }); }, () => { patch('suggestion', { state: 'ready', before: layoutOf([]) }); }, 'Prévia da sugestão'],
  ])('stays where it is when the wait is over, and the person is told: %s', async (_, name, wait, end, title) => {
    await show();
    await userEvent.click(step(name));
    act(wait);
    act(() => { set({ spoken: '' }); });
    act(end);
    expect(screen.getByRole('heading', { level: 1, name: title })).toBeVisible();
    expect(step(name)).toHaveFocus();
    expect(get().spoken).toBe(title);
  });

  test('stays on the step that it opened, whose title is no news', async () => {
    await show();
    act(() => { patch('suggestion', { state: 'ready', before: layoutOf([]) }); });
    act(() => { set({ spoken: '' }); });
    await userEvent.click(step(/Telas/));
    expect(screen.getByRole('heading', { level: 1, name: 'Prévia da sugestão' })).toBeVisible();
    expect(get().spoken).toBe('');
  });

  test('goes to the title of the cleanup when its last protected app goes to the list', async () => {
    service.answers.cleanup = [installed('bank', { lastUse: { type: 'on', date: '2020-01-01' }, protection: 'bank', idle: { type: 'notUsedFor', days: 400 } })];
    await show();
    act(() => { go('clean'); });
    await userEvent.click(screen.getByRole('button', { name: 'Incluir Bank na lista de remoção' }));
    expect(screen.getByRole('checkbox', { name: 'Bank' })).toBeChecked();
    expect(screen.getByRole('heading', { level: 1 })).toHaveFocus();
  });

  test('undoes and does again on the screens', async () => {
    const steps = { canUndo: true, canRedo: true };
    service.answers.undo = draftOf(layoutOf(['phone'], ['mail']), steps);
    service.answers.redo = draftOf(layoutOf(['phone'], ['maps']), steps);
    await show({ draft: draftOf(homeOf().draft.layout, steps) });
    press('z', { ctrlKey: true });
    expect(service.requests('undo')).toHaveLength(0);
    act(() => { set({ step: 'screens' }); });
    press('z', { ctrlKey: true });
    await act(settle);
    expect(service.requests('undo')).toHaveLength(1);
    press('Z', { metaKey: true, shiftKey: true });
    await act(settle);
    press('y', { ctrlKey: true });
    await act(settle);
    expect(service.requests('redo')).toHaveLength(2);
  });

  test('leaves what is being typed alone', async () => {
    await show();
    act(() => { set({ step: 'screens' }); });
    press('z', { ctrlKey: true }, screen.getByRole('searchbox'));
    await act(settle);
    expect(service.requests('undo')).toHaveLength(0);
  });

  test('finds an app', async () => {
    await show();
    act(() => { set({ step: 'screens' }); });
    press('f', { ctrlKey: true });
    expect(screen.getByRole('searchbox')).toHaveFocus();
  });

  test('leaves the open folder first, and then what is picked', async () => {
    await show();
    act(() => { set({ step: 'screens' }); });
    act(() => { patch('board', { folder: 'Play#1', picked: ['i:mail'] }); });
    act(() => { press('Escape'); });
    expect(get().board).toMatchObject({ folder: null, picked: ['i:mail'] });
    act(() => { press('Escape'); });
    expect(get().board.picked).toEqual([]);
  });
});
