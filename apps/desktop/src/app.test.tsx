import { act, fireEvent, render, screen, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { beforeEach, describe, expect, test, vi } from 'vitest';
import { App } from './app';
import { draftOf, FakeService, homeOf, iphone, layoutOf, SETTINGS, settle } from './test/fake';
import { say, toast } from './state/messages';
import { arrive } from './state/phone';
import { get, type Link, patch, set } from './state/store';

let service: FakeService;
const side = () => within(screen.getByRole('navigation', { name: 'Etapas' }));
const step = (name: RegExp) => side().getByRole('button', { name });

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
    expect(names).toEqual(['Conectar', 'Cópia', 'Uso', 'Limpeza', 'Telas', 'Gravar', 'Restaurar', 'Ajustes', 'Ajuda']);
    expect(step(/Conectar/)).toHaveAttribute('aria-current', 'step');
  });

  test('marks what is done', async () => {
    await show();
    expect(step(/Cópia/)).toHaveAccessibleName('Cópia, feita');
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
  });

  const device = iphone();
  test.each<[string, Link, string]>([
    ['nothing on the cable', { type: 'searching', problem: null }, 'Sem iPhone'],
    ['one that is locked', { type: 'locked', device }, 'Quase lá'],
    ['one that has to trust', { type: 'asking', device, asked: false }, 'Quase lá'],
    ['one that is being read', { type: 'opening', device }, 'Lendo'],
  ])('tells about %s', (_, link, text) => {
    set({ link });
    render(<App />);
    expect(side().getByText(text)).toBeVisible();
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

  test('says that the iPhone left the cable', async () => {
    await show();
    act(() => { set({ link: { type: 'searching', problem: null } }); });
    expect(side().getByText('O iPhone saiu do cabo')).toBeVisible();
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
