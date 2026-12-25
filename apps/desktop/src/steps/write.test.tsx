import { act, cleanup, fireEvent, render, screen, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { beforeEach, describe, expect, test, vi } from 'vitest';
import type { Change, ItemView, ProposalView, Written } from '../service/types';
import { aftermathOf, COPY, draftOf, failure, fails, FakeService, homeOf, iphone, layoutOf, settle, viewOf } from '../test/fake';
import { restoreCopy } from '../state/copies';
import { go, isBusy } from '../state/navigation';
import { arrive } from '../state/phone';
import { get, patch, set } from '../state/store';
import { listenToWork } from '../state/work';
import { WriteStep } from './write';

const NOW = layoutOf(['phone'], ['mail', 'maps', ['Play', 'chess', 'cards']], ['bank']);
const NEXT = layoutOf(['phone'], ['maps', 'mail', ['Play', 'chess', 'cards'], 'bank']);
const back = (name: string): ItemView => ({
  id: `app:${name}`, kind: 'app', name: name.charAt(0).toUpperCase() + name.slice(1), size: 'icon', span: { columns: 1, rows: 1 }, icon: name, offloaded: false,
});
const proposalOf = (change: Partial<ProposalView> = {}): ProposalView => ({
  fingerprint: 'yes-1', changes: [{ type: 'itemMoved', item: 'bank', from: { type: 'screen', screen: 1 }, to: { type: 'screen', screen: 0 } }],
  widgets: [], comingBack: [], after: viewOf(NEXT), ...change,
});
const writtenOf = (change: Partial<Written> = {}): Written => ({
  outcome: 'done', differences: [], aftermath: aftermathOf(), backup: { ...COPY, id: 'copy-9' }, home: homeOf({}, NEXT), ...change,
});

let service: FakeService;
const button = (name: string | RegExp) => screen.getByRole('button', { name });
const title = () => screen.getByRole('heading', { level: 1 });
const changes = () => within(screen.getByRole('region', { name: 'O que muda' })).getAllByRole('listitem').map((line) => line.textContent);

beforeEach(() => {
  service = new FakeService({
    devices: [], refresh: homeOf(), propose: proposalOf(), write: writtenOf(), saveBackup: COPY, undo: draftOf(NOW),
    restore: { draft: draftOf(NEXT, { changed: true, canUndo: true }), gone: [], away: [], added: [] },
    lookAtBackup: { screens: viewOf(NEXT), same: false, gone: [], away: [], added: [] },
    edit: draftOf(NEXT, { changed: true, canUndo: true }),
  });
});

async function show(home = homeOf({ draft: draftOf(NEXT, { changed: true, canUndo: true }) })) {
  arrive(home);
  go('write');
  await settle();
  render(<WriteStep />);
}

async function apply() {
  await userEvent.click(button('Gravar no iPhone'));
  await act(settle);
}

describe('the review', () => {
  test('puts the screens of today beside the new ones', async () => {
    await show();
    expect(title()).toHaveTextContent('Confira antes de gravar');
    expect(screen.getByRole('heading', { level: 2, name: 'Hoje no iPhone' })).toBeVisible();
    expect(screen.getByRole('heading', { level: 2, name: 'Como vai ficar' })).toBeVisible();
  });

  test('says what is in each picture, for who does not see them', async () => {
    vi.spyOn(Element.prototype, 'clientWidth', 'get').mockReturnValue(900);
    vi.stubGlobal('ResizeObserver', class {
      readonly #tell: () => void;
      constructor(tell: () => void) { this.#tell = tell; }
      observe = () => { this.#tell(); };
      disconnect = () => undefined;
    });
    await show();
    expect(screen.getAllByRole('img').map((picture) => picture.getAttribute('aria-label'))).toEqual(['2 telas, 6 apps', '1 tela, 6 apps']);
    vi.unstubAllGlobals();
    vi.restoreAllMocks();
  });

  test('tells everything that changes, and in the end that the empty spaces close', async () => {
    const at = { type: 'screen', screen: 0 } as const;
    const folder = 'new:1';
    const all: Change[] = [
      { type: 'itemMoved', item: 'bank', from: at, to: { type: 'dock' } },
      { type: 'folderMoved', folder, name: 'Play', from: at, to: { type: 'screen', screen: 1 } },
      { type: 'folderCreated', folder, name: 'Work', at },
      { type: 'folderRemoved', folder, name: 'Old' }, { type: 'folderRemoved', folder, name: 'Older' },
      { type: 'folderRenamed', folder, from: 'One', to: 'Two' },
      { type: 'reordered', at }, { type: 'reordered', at: { type: 'dock' } }, { type: 'reordered', at: { type: 'folder', folder, name: 'Play' } },
    ];
    service.answers.propose = proposalOf({ changes: all });
    await show();
    expect(changes()).toEqual([
      '2 ícones mudam de lugar', '1 pasta nova', '2 pastas saem', '1 pasta muda de nome', 'Ordem nova em: Tela 1, Barra de baixo, Play',
      '1 tela a menos', 'Se há espaços vazios entre os ícones, eles se fecham',
    ]);
  });

  test('counts a screen that opens for what comes back', async () => {
    service.answers.propose = proposalOf({ comingBack: [back('wine')], after: viewOf(layoutOf(['phone'], ['mail'], ['bank'], ['app:wine'])) });
    await show();
    expect(changes()).toContain('1 tela a mais');
  });

  test('says which apps come back from the App Library', async () => {
    service.answers.propose = proposalOf({ comingBack: [back('wine'), back('shoes')] });
    await show();
    const about = within(screen.getByRole('region', { name: '2 apps voltam da Biblioteca' }));
    expect(about.getByTitle('Wine')).toBeVisible();
    expect(about.getByText(/o iPhone põe todos no fim da última tela/)).toBeVisible();
    expect(get().items['app:wine']?.name).toBe('Wine');
  });

  test('shows some of them when there are many, and has the names of all', async () => {
    service.answers.propose = proposalOf({ comingBack: Array.from({ length: 12 }, (_, n) => back(`app${n}`)) });
    await show();
    expect(screen.getByText('+3')).toHaveAttribute('title', 'App9, App10, App11');
    // Who does not see the icons hears them in one go.
    expect(screen.getByText('App0, App1, App2, App3, App4, App5, App6, App7, App8, App9, App10, App11')).toBeInTheDocument();
    expect(screen.getByText('+3').closest('[aria-hidden]')).toHaveAttribute('aria-hidden', 'true');
  });

  test('says what was checked', async () => {
    await show();
    const checks = within(screen.getByRole('region', { name: 'Conferido agora' }));
    expect(checks.getAllByRole('listitem').map((line) => line.textContent)).toEqual([
      'Nenhum item sumiu', 'Nada repetido', 'Tudo cabe nas telas e na barra', 'Cópia das telas guardada',
    ]);
  });

  test('warns about widgets when there are some', async () => {
    service.answers.propose = proposalOf({ widgets: ['widget:1'] });
    await show();
    const note = screen.getByText(/Alguns widgets podem ficar em branco/);
    expect(note).toBeVisible();
    // It comes first, because the rest may need a scroll.
    expect(note.compareDocumentPosition(screen.getByRole('region', { name: 'O que muda' }))).toBe(Node.DOCUMENT_POSITION_FOLLOWING);
  });

  test('has nothing about widgets without them', async () => {
    await show();
    expect(screen.queryByText(/widgets/)).toBeNull();
  });

  test('also shows the screens in words', async () => {
    service.answers.propose = proposalOf({ comingBack: [back('wine')], after: viewOf(layoutOf(['phone'], ['maps', ['Play', 'chess', 'cards'], 'app:wine'])) });
    await show();
    await userEvent.click(button('Ver como lista'));
    expect(screen.getByRole('heading', { level: 3, name: /Tela 1/ })).toHaveTextContent('3 de 24');
    expect(screen.getAllByRole('listitem').map((line) => line.textContent)).toEqual(expect.arrayContaining(['Maps', 'PlayChess, Cards', 'Wine']));
    await userEvent.click(button('Ver como telas'));
    expect(screen.getByRole('heading', { level: 2, name: 'Como vai ficar' })).toBeVisible();
  });

  test('has nothing to write when nothing changed', async () => {
    service.answers.propose = fails('write.nothingChanged');
    await show(homeOf());
    expect(changes()).toEqual(['Nada mudou ainda']);
    expect(button('Gravar no iPhone')).toBeDisabled();
    expect(screen.queryByRole('region', { name: 'Conferido agora' })).toBeNull();
  });

  test('says why the draft cannot be written', async () => {
    service.answers.propose = fails('write.doesNotFit');
    await show();
    expect(screen.getByText('O desenho não cabe nas telas do iPhone. Volte e ajuste.')).toBeVisible();
    expect(button('Gravar no iPhone')).toBeDisabled();
  });

  test('waits for a copy of the screens', async () => {
    await show(homeOf({ copy: null }));
    expect(button('Gravar no iPhone')).toBeDisabled();
    expect(screen.getByText('Falta guardar a cópia das telas')).toBeVisible();
    act(() => { patch('copies', { saving: true }); });
    expect(button('Guardar agora')).toBeDisabled();
    act(() => { patch('copies', { saving: false }); });
    await userEvent.click(button('Guardar agora'));
    await act(settle);
    expect(button('Gravar no iPhone')).toBeEnabled();
  });

  test('goes back to the draft', async () => {
    await show();
    await userEvent.click(button('Continuar organizando'));
    expect(get().step).toBe('screens');
  });

  test('does not take the second click of a double click on the step before', async () => {
    await show();
    fireEvent.click(button('Gravar no iPhone'), { detail: 2 });
    fireEvent.click(button('Continuar organizando'), { detail: 2 });
    expect(service.requests('write')).toEqual([]);
    expect(get().step).toBe('write');
    // The keyboard counts no clicks.
    fireEvent.click(button('Gravar no iPhone'), { detail: 0 });
    await act(settle);
    expect(service.requests('write')).toHaveLength(1);
  });

  test('waits for the cable', async () => {
    await show();
    act(() => { set({ link: { type: 'searching', problem: null } }); });
    expect(button('Gravar no iPhone')).toBeDisabled();
    expect(button('Conectar')).toBeVisible();
  });

  test('asks for the iPhone when there is none', () => {
    set({ step: 'write' });
    render(<WriteStep />);
    expect(button('Conectar')).toBeVisible();
    expect(button('Gravar no iPhone')).toBeDisabled();
  });
});

describe('writing', () => {
  test('tells where it is', async () => {
    const stop = listenToWork();
    service.answers.write = () => new Promise(() => undefined);
    await show();
    await userEvent.click(button('Gravar no iPhone'));
    expect(title()).toHaveTextContent('Gravando no iPhone');
    const now = () => screen.getAllByRole('listitem').find((line) => line.getAttribute('aria-current') === 'step')?.textContent;
    expect(now()).toBe('Ler as telas de novo: agora');
    act(() => { service.tell({ type: 'write', step: { type: 'copying' } }); });
    expect(now()).toBe('Conferir item por item e guardar uma cópia: agora');
    act(() => { service.tell({ type: 'write', step: { type: 'writing' } }); });
    expect(now()).toBe('Gravar pelo cabo: agora');
    act(() => { service.tell({ type: 'write', step: { type: 'checking', read: 2 } }); });
    expect(now()).toBe('Ler outra vez: agora');
    expect(screen.getAllByRole('listitem').map((line) => line.textContent.split(': ')[1])).toEqual(['feito', 'feito', 'feito', 'agora', 'falta']);
    expect(screen.queryAllByRole('button', { name: /Gravar|Continuar|Concluir/ })).toEqual([]);
    stop();
  });

  test('ends by asking the person to look at the iPhone', async () => {
    await show();
    await apply();
    expect(title()).toHaveTextContent('Gravado e conferido');
    expect(screen.getByRole('heading', { level: 2, name: 'Olhe no iPhone' })).toBeVisible();
    await userEvent.click(button('Concluir'));
    expect(get().step).toBe('screens');
  });

  test('shows the first screen as the iPhone draws it, when it tells, and asks for it again', async () => {
    const picture = () => screen.queryByRole('img', { name: 'A primeira tela, como o iPhone mostra agora' });
    const png = (what: string) => `data:image/png;base64,${what}`;
    await show();
    await apply();
    expect(picture()).toBeNull();
    expect(screen.queryByRole('button', { name: 'Atualizar a imagem' })).toBeNull();
    cleanup();

    service.answers.firstScreen = png('AAAA');
    render(<WriteStep />);
    await act(settle);
    expect(picture()).toHaveAttribute('src', png('AAAA'));
    service.answers.firstScreen = png('BBBB');
    await userEvent.click(button('Atualizar a imagem'));
    await act(settle);
    expect(picture()).toHaveAttribute('src', png('BBBB'));
  });

  test('can ask for the first screen again after it did not come', async () => {
    const picture = () => screen.queryByRole('img', { name: 'A primeira tela, como o iPhone mostra agora' });
    service.answers.firstScreen = fails('device.timedOut');
    await show();
    await apply();
    expect(picture()).toBeNull();
    // Nobody has asked for it yet.
    expect(get().toast).toBeNull();

    await userEvent.click(button('Mostrar a primeira tela'));
    await act(settle);
    expect(get().toast?.text).toMatch(/demorou/);
    service.answers.firstScreen = 'data:image/png;base64,AAAA';
    await userEvent.click(button('Mostrar a primeira tela'));
    await act(settle);
    expect(picture()).toBeVisible();
    expect(button('Atualizar a imagem')).toHaveFocus();
  });

  test('can go back to the screens from before', async () => {
    await show();
    await apply();
    service.answers.backups = { folder: '/copies', backups: [{ ...COPY, id: 'copy-10' }, { ...COPY, id: 'copy-9' }, COPY], unreadable: [] };
    await userEvent.click(button('Restaurar as telas de antes'));
    await act(settle);
    expect(get().step).toBe('copies');
    expect(get().copies.picked).toBe('copy-9');
  });

  test('tells on which screens the iPhone chose other places for the widgets', async () => {
    service.answers.write = writtenOf({ aftermath: aftermathOf({ adjusted: [0, 2] }) });
    await show();
    await apply();
    expect(title()).toHaveTextContent('Gravado e conferido');
    const note = screen.getByText('O iPhone mudou o lugar de widgets').closest('.note');
    expect(note).toHaveTextContent('Tela 1, Tela 3');
  });

  test('names the widgets that lost what was chosen in them, and says how to choose again', async () => {
    const weather: ItemView = { ...back('weather'), id: 'widget:weather', kind: 'widget', name: 'Tempo', size: 'small', span: { columns: 2, rows: 2 } };
    const home = homeOf({}, NEXT);
    service.answers.propose = proposalOf({ widgets: [weather.id] });
    service.answers.write = writtenOf({ aftermath: aftermathOf({ reset: [weather.id] }), home: { ...home, items: [...home.items, weather] } });
    await show();
    await apply();
    expect(title()).toHaveTextContent('Gravado e conferido');
    const note = screen.getByText('1 widget voltou ao padrão').closest('.note');
    expect(note).toHaveTextContent('Tempo');
    expect(note).toHaveTextContent('Editar Widget');
    expect(screen.queryByText(/Alguns widgets podem/)).toBeNull();
  });

  test('says when there was nothing to write in the end', async () => {
    await show();
    act(() => { patch('writing', { state: 'done', result: null, written: true }); });
    expect(title()).toHaveTextContent('O iPhone já está assim');
    expect(screen.queryByRole('button', { name: 'Restaurar as telas de antes' })).toBeNull();
  });
});

describe('the apps that came back', () => {
  test('one can only be hidden on the iPhone', async () => {
    service.answers.write = writtenOf({ aftermath: aftermathOf({ cameBack: ['app:wine'] }) });
    await show();
    await apply();
    expect(screen.getByText('1 app voltou da Biblioteca')).toBeVisible();
    expect(screen.getByText('segure o ícone')).toBeVisible();
    expect(screen.queryByRole('button', { name: 'Juntar em uma pasta' })).toBeNull();
  });

  test('many can go to a folder, which is one more change for the person to check', async () => {
    service.answers.write = writtenOf({ aftermath: aftermathOf({ cameBack: ['app:wine', 'app:shoes'] }) });
    await show();
    await apply();
    await userEvent.click(button('Juntar em uma pasta'));
    await act(settle);
    expect(service.requests('edit').map(({ edit }) => edit)).toEqual([{ type: 'createFolder', name: 'Biblioteca', items: ['app:wine', 'app:shoes'] }]);
    expect(title()).toHaveTextContent('Confira antes de gravar');

    service.answers.write = writtenOf();
    await apply();
    expect(screen.getByText('segure a pasta Biblioteca')).toBeVisible();
  });
});

describe('a write that did not go well', () => {
  test('because the iPhone did nothing can be tried again', async () => {
    service.answers.write = writtenOf({ outcome: 'ignored', home: homeOf({ draft: draftOf(NEXT, { changed: true }) }) });
    await show();
    await apply();
    expect(title()).toHaveTextContent('O iPhone não aceitou a mudança');
    expect(screen.queryByText('Gravado e conferido')).toBeNull();
    service.answers.write = writtenOf();
    await userEvent.click(button('Ler e tentar de novo'));
    await act(settle);
    expect(title()).toHaveTextContent('Gravado e conferido');
  });

  test('because the iPhone did something else shows what is different', async () => {
    service.answers.propose = proposalOf({ widgets: ['widget:1'] });
    service.answers.write = writtenOf({
      outcome: 'different', aftermath: aftermathOf({ missing: ['Weather'], unexpected: ['app:x'], cameBack: ['app:wine'] }),
      differences: [{ type: 'itemMoved', item: 'bank', from: { type: 'screen', screen: 0 }, to: { type: 'screen', screen: 1 } }],
      home: homeOf({ draft: draftOf(NEXT, { changed: true }) }),
    });
    await show();
    await apply();
    expect(title()).toHaveTextContent('Gravado, com diferenças');
    expect(screen.getAllByRole('listitem').map((line) => line.textContent)).toEqual([
      '1 item ficou fora do lugar do desenho', '1 item apareceu sem estar no desenho',
    ]);
    expect(screen.getByText('Fora das telas agora: Weather')).toBeVisible();
    expect(screen.getByText('1 app voltou da Biblioteca')).toBeVisible();
    expect(screen.getByText(/Alguns widgets podem ficar em branco/)).toBeVisible();
    expect(button('Restaurar as telas de antes')).toBeVisible();
    await userEvent.click(button('Ver as diferenças'));
    await act(settle);
    expect(title()).toHaveTextContent('Confira antes de gravar');
    expect(get().writing.state).toBe('review');
  });

  test('but left nothing to write again does not send anybody to a review of nothing', async () => {
    service.answers.write = writtenOf({ outcome: 'different', aftermath: aftermathOf({ missing: ['Weather'] }) });
    await show();
    await apply();
    expect(title()).toHaveTextContent('Gravado, com diferenças');
    expect(screen.getByText('Fora das telas agora: Weather')).toBeVisible();
    expect(screen.getByText(/não há o que gravar de novo/)).toBeVisible();
    expect(screen.queryByRole('button', { name: 'Ver as diferenças' })).toBeNull();
    expect(screen.getAllByRole('button').map((one) => one.textContent)).toEqual(['Concluir', 'Restaurar as telas de antes']);
    await userEvent.click(button('Concluir'));
    expect(get().step).toBe('screens');
  });

  test('because the cable came loose reads the iPhone and goes on', async () => {
    service.answers.write = fails('device.disconnected');
    await show();
    await apply();
    expect(title()).toHaveTextContent('O cabo soltou no meio');
    expect(screen.getByText('A cópia das telas está guardada.')).toBeVisible();
    expect(screen.getByText(/^Ligue de novo/)).toBeVisible();
    expect(screen.getByText('Sem cabo')).toBeInTheDocument();
    expect(button('Ler e tentar de novo')).toBeDisabled();
    act(() => { set({ link: { type: 'locked', device: iphone({ readiness: 'locked' }) } }); });
    expect(screen.getByText('Desbloqueie o iPhone e deixe a tela acesa.')).toBeVisible();
    expect(screen.getByText('Deslize para desbloquear')).toBeInTheDocument();
    act(() => { arrive(homeOf({ draft: draftOf(NEXT, { changed: true }) })); });
    expect(screen.getByText(/^O iPhone voltou/)).toBeVisible();
    expect(screen.queryByText('Sem cabo')).toBeNull();
    service.answers.write = writtenOf();
    await userEvent.click(button('Ler e tentar de novo'));
    await act(settle);
    expect(service.requests('refresh')).toHaveLength(1);
    expect(title()).toHaveTextContent('Gravado e conferido');
  });

  test('for another reason says which', async () => {
    service.answers.write = fails('device.locked');
    await show();
    await apply();
    expect(title()).toHaveTextContent('Não deu para gravar');
    expect(screen.getByText('O iPhone está bloqueado. Desbloqueie, deixe a tela acesa e tente de novo.')).toBeVisible();
    await userEvent.click(button('Continuar organizando'));
    expect(get().step).toBe('screens');
  });

  test('and needs the first step again shows the way to it', async () => {
    service.answers.write = fails('device.disconnected');
    await show();
    await apply();
    act(() => { set({ link: { type: 'failed', device: iphone(), problem: failure('device.timedOut') } }); });
    expect(button('Conectar')).toBeVisible();
    expect(button('Ler e tentar de novo')).toBeDisabled();
  });

  describe('and may have arrived', () => {
    async function unsure() {
      service.answers.propose = proposalOf({ widgets: ['mail'] });
      service.answers.write = fails('write.unconfirmed');
      await show();
      await apply();
    }

    async function lookAndCompare() {
      act(() => { arrive(homeOf({ draft: draftOf(NEXT, { changed: true }) })); });
      await userEvent.click(button('Ler e comparar'));
      await act(settle);
    }

    test('says that nobody knows yet, and what to do', async () => {
      await unsure();
      expect(title()).toHaveTextContent('Falta conferir o iPhone');
      expect(screen.getByText(/não dá para saber se a mudança chegou\. Ligue o cabo de novo/)).toBeVisible();
      act(() => { arrive(homeOf()); });
      expect(screen.getByText(/não dá para saber se a mudança chegou\. O iPhone voltou/)).toBeVisible();
    });

    test('does not say that it writes while it only reads', async () => {
      await unsure();
      service.answers.refresh = () => new Promise(() => undefined);
      await lookAndCompare();
      expect(title()).toHaveTextContent('Lendo as telas e os apps');
      expect(screen.queryByText('Gravar pelo cabo')).toBeNull();
      expect(isBusy(get())).toBe(true);
    });

    test('is told as written when the screens are there', async () => {
      await unsure();
      service.answers.propose = fails('write.nothingChanged');
      service.answers.refresh = homeOf({ aftermath: aftermathOf({ cameBack: ['maps'] }) });
      await lookAndCompare();
      expect(title()).toHaveTextContent('Gravado e conferido');
      expect(screen.getByText('1 app voltou da Biblioteca')).toBeVisible();
      expect(screen.getByText(/Alguns widgets podem ficar em branco/)).toBeVisible();
      expect(button('Restaurar as telas de antes')).toBeVisible();
    });

    test('names what is gone, which nothing that is left to write brings back', async () => {
      await unsure();
      service.answers.propose = fails('write.nothingChanged');
      service.answers.refresh = homeOf({ aftermath: aftermathOf({ missing: ['Tempo'], reset: ['mail'], adjusted: [0] }) });
      await lookAndCompare();
      expect(title()).toHaveTextContent('Gravado, com diferenças');
      expect(screen.getByText('Fora das telas agora: Tempo')).toBeVisible();
      expect(screen.getByText(/só dá para colocar de novo no iPhone/)).toBeVisible();
      expect(screen.getByText('1 widget voltou ao padrão')).toBeVisible();
      expect(screen.getByText('O iPhone mudou o lugar de widgets')).toBeVisible();
      expect(button('Concluir')).toBeVisible();
      expect(screen.queryByRole('button', { name: 'Ver as diferenças' })).toBeNull();
    });

    test('names it in the review too when there is still something to write', async () => {
      await unsure();
      service.answers.propose = proposalOf({ fingerprint: 'yes-2', widgets: ['mail'] });
      service.answers.refresh = homeOf({ aftermath: aftermathOf({ missing: ['Tempo'], reset: ['mail'] }) });
      await lookAndCompare();
      expect(title()).toHaveTextContent('Confira antes de gravar');
      expect(screen.getByText('Fora das telas agora: Tempo')).toBeVisible();
      expect(screen.getByText('1 widget voltou ao padrão')).toBeVisible();
    });

    test('waits for another yes when the screens are not there', async () => {
      await unsure();
      await lookAndCompare();
      expect(service.requests('write')).toHaveLength(1);
      expect(title()).toHaveTextContent('Confira antes de gravar');
      expect(screen.getByText('As telas do iPhone ainda estão como antes. Confira e tente de novo.')).toBeVisible();
      service.answers.write = writtenOf();
      await apply();
      expect(service.requests('write')).toHaveLength(2);
      expect(title()).toHaveTextContent('Gravado e conferido');
    });

    test('says when only a part of the screens is there', async () => {
      await unsure();
      service.answers.propose = proposalOf({ fingerprint: 'yes-2' });
      service.answers.refresh = homeOf({ aftermath: aftermathOf() });
      await lookAndCompare();
      expect(service.requests('write')).toHaveLength(1);
      expect(screen.getByText(/não estão como antes nem como você pediu/)).toBeVisible();
    });
  });
});

describe('a copy', () => {
  async function restore(home = homeOf()) {
    arrive(home);
    go('copies');
    await settle();
    await restoreCopy('copy-1');
    await settle();
    render(<WriteStep />);
  }

  test('goes through the same review, with its own words', async () => {
    await restore();
    expect(title()).toHaveTextContent('Confira antes de restaurar');
    await userEvent.click(button('Restaurar no iPhone'));
    await act(settle);
    expect(title()).toHaveTextContent('Telas restauradas');
    expect(screen.queryByRole('button', { name: 'Restaurar as telas de antes' })).toBeNull();
  });

  test('says when it takes the place of changes that were not written', async () => {
    await restore(homeOf({ draft: draftOf(layoutOf(['phone'], ['bank']), { changed: true, canUndo: true }) }));
    expect(screen.getByText(/ainda não gravou será apagado/)).toBeVisible();
  });

  test('has nothing to say about a draft like the iPhone', async () => {
    await restore();
    expect(screen.queryByText(/ainda não gravou será apagado/)).toBeNull();
  });

  test('leaves the draft as it was when the iPhone did not take it', async () => {
    service.answers.write = writtenOf({ outcome: 'ignored', home: homeOf({ draft: draftOf(NEXT, { changed: true, canUndo: true }) }) });
    await restore();
    await userEvent.click(button('Restaurar no iPhone'));
    await act(settle);
    expect(title()).toHaveTextContent('O iPhone não aceitou a mudança');
    await userEvent.click(button('Voltar às cópias'));
    await act(settle);
    expect(get().step).toBe('copies');
    expect(service.requests('undo')).toHaveLength(1);
  });

  test('that the iPhone took keeps its draft when the person leaves', async () => {
    service.answers.write = writtenOf({ outcome: 'different', aftermath: aftermathOf({ missing: ['Weather'] }), home: homeOf({ draft: draftOf(NEXT, { changed: true, canUndo: true }) }) });
    await restore();
    await userEvent.click(button('Restaurar no iPhone'));
    await act(settle);
    await userEvent.click(button('Concluir'));
    await act(settle);
    expect(service.requests('undo')).toEqual([]);
  });

  test('leaves the draft as it was when the person gives up', async () => {
    await restore();
    await userEvent.click(button('Voltar às cópias'));
    await act(settle);
    expect(get().step).toBe('copies');
    expect(service.requests('undo')).toHaveLength(1);
  });
});
