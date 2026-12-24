import { render, screen } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { beforeEach, describe, expect, test } from 'vitest';
import { draftOf, failure, fails, FakeService, homeOf, iphone, settle } from '../test/fake';
import { arrive } from '../state/phone';
import { get, set } from '../state/store';
import { ConnectStep } from './connect';

let service: FakeService;
const button = (name: string | RegExp) => screen.getByRole('button', { name });

beforeEach(() => { service = new FakeService({ devices: [], disconnect: null, connect: homeOf(), startDemo: homeOf() }); });

describe('without an iPhone', () => {
  test('says what to do first, and looks again when asked to', async () => {
    render(<ConnectStep />);
    expect(screen.getByRole('heading', { level: 1 })).toHaveTextContent('Ligue o iPhone no cabo');
    expect(screen.getByText('Esperando o iPhone no cabo')).toBeVisible();
    await userEvent.click(button('Procurar de novo'));
    expect(service.requests('devices')).toHaveLength(1);
  });

  test('explains why the computer cannot look for it', () => {
    set({ link: { type: 'searching', problem: failure('device.serviceUnavailable') } });
    render(<ConnectStep />);
    expect(screen.getByText(/não encontrou o programa/)).toBeVisible();
    expect(screen.getByText(/Alguns só carregam/)).toBeVisible();
  });

  test('can be tried with a made-up one', async () => {
    render(<ConnectStep />);
    await userEvent.click(button('Experimentar sem iPhone'));
    expect(service.requests('startDemo')).toHaveLength(1);
  });

  test('offers to choose when there is more than one', async () => {
    const devices = [iphone(), iphone({ id: 'B', name: 'iPhone B', connection: 'network' })];
    set({ link: { type: 'choosing', devices } });
    render(<ConnectStep />);
    expect(button(/iPhone A/)).toHaveTextContent('No cabo');
    await userEvent.click(button(/iPhone B/));
    expect(service.requests('connect')).toEqual([{ type: 'connect', id: 'B' }]);
  });
});

test('says what is lost with another iPhone, when it is the only one on the cable', () => {
  arrive(homeOf({ draft: draftOf(homeOf().draft.layout, { changed: true }) }));
  set({ link: { type: 'choosing', devices: [iphone({ id: 'B', name: 'iPhone B' })] } });
  render(<ConnectStep />);
  expect(screen.getByRole('button', { name: /iPhone B/ })).toBeVisible();
  expect(screen.queryByText(/Há mais de um no cabo/)).toBeNull();
  expect(screen.getByText('Se abrir outro iPhone, você perde as mudanças ainda não gravadas de iPhone A.')).toBeVisible();
});

describe('an iPhone that has to do its part', () => {
  test('waits to be unlocked', () => {
    set({ link: { type: 'locked', device: iphone() } });
    render(<ConnectStep />);
    expect(screen.getByText('Desbloqueie o iPhone e deixe a tela acesa')).toBeVisible();
  });

  test('only asks its owner to trust this computer after a click, once for each click', async () => {
    service.answers.connect = fails('device.needsTrust');
    set({ link: { type: 'asking', device: iphone(), asked: false } });
    render(<ConnectStep />);
    expect(service.requests('connect')).toHaveLength(0);
    await userEvent.click(button('Conectar'));
    await settle();
    expect(screen.getByText('No iPhone, toque em Confiar e digite o código')).toBeVisible();
    await userEvent.click(button('Já toquei em Confiar'));
    expect(service.requests('connect')).toHaveLength(2);
  });

  test('says what went wrong and tries again', async () => {
    set({ link: { type: 'failed', device: iphone(), problem: failure('device.trustDenied') } });
    render(<ConnectStep />);
    expect(screen.getByText(/Alguém tocou em Não Confiar/)).toBeVisible();
    await userEvent.click(button('Tentar de novo'));
    expect(service.requests('devices')).toHaveLength(1);
  });
});

describe('an open iPhone', () => {
  test('shows what was read and goes on to the copy', async () => {
    arrive(homeOf({ library: [{ bundleId: 'com.example.old', name: 'Old' }] }));
    await settle();
    render(<ConnectStep />);
    expect(screen.getByRole('heading', { level: 1 })).toHaveTextContent('iPhone A conectado');
    expect(screen.getByText('iOS 27.3')).toBeVisible();
    expect(screen.getByText('6 em 2 telas')).toBeVisible();
    expect(screen.getByText('1 app')).toBeVisible();
    await userEvent.click(button('Conferir a cópia das telas'));
    expect(get().step).toBe('copy');
  });

  test('only talks about space when the iPhone tells it', async () => {
    arrive(homeOf());
    await settle();
    const { unmount } = render(<ConnectStep />);
    expect(screen.queryByText('Espaço livre agora')).toBeNull();
    expect(screen.queryByText(/Os Ajustes do iPhone podem mostrar mais/)).toBeNull();
    unmount();
    set({ condition: { batteryPercent: null, totalBytes: 128e9, freeBytes: 10.7e9 } });
    render(<ConnectStep />);
    expect(screen.getByText(/10,7 GB de 128 GB/)).toBeVisible();
    expect(screen.getByText(/Os Ajustes do iPhone podem mostrar mais/)).toBeVisible();
  });

  test('that is made up says so, and can be left', async () => {
    const home = homeOf();
    arrive({ ...home, device: { ...home.device, connection: 'simulated' } });
    await settle();
    render(<ConnectStep />);
    expect(screen.getByText('Demonstração')).toBeVisible();
    await userEvent.click(button('Sair da demonstração'));
    expect(get().home).toBeNull();
  });

  test('that left the cable keeps the drawing and says how to go on', async () => {
    arrive(homeOf());
    await settle();
    set({ link: { type: 'searching', problem: null } });
    render(<ConnectStep />);
    expect(screen.getByText('O iPhone saiu do cabo')).toBeVisible();
    expect(screen.getByRole('heading', { level: 1 })).toHaveTextContent('Ligue o iPhone no cabo');
  });
});
