import { render, screen, within } from '@testing-library/react';
import { afterEach, beforeEach, expect, test, vi } from 'vitest';
import { FakeService, homeOf, settle } from '../test/fake';
import { arrive } from '../state/phone';
import { set } from '../state/store';
import { HelpStep } from './help';

beforeEach(() => {
  new FakeService({ devices: [] });
  set({ step: 'help' });
});
afterEach(() => { vi.restoreAllMocks(); });

const spaces = () => screen.getAllByRole('figure').map(({ textContent }) => textContent);

test('says what Griddo does not do, and the way to do it on the iPhone', () => {
  render(<HelpStep />);
  const [first] = screen.getAllByRole('listitem');
  expect(first).toHaveTextContent('Trocar o papel de parede');
  expect(first).toHaveTextContent('Ajustes, Imagem de Fundo');
  expect(screen.getAllByRole('listitem')).toHaveLength(5);
  // The way to erase a part goes through the button that erases everything.
  expect(screen.getAllByRole('listitem')[3]).toHaveTextContent('Só alguns apps deixam apagar uma parte. “Apagar App” tira o app inteiro, com os dados.');
});

test('says how much space each thing takes, before any iPhone is open', () => {
  render(<HelpStep />);
  expect(spaces()).toEqual(['1App ou pasta', '4Widget pequeno', '8Widget médio', '16Widget grande', '24Widget extra grande']);
  expect(screen.getByText(/Cada tela tem 24 espaços. Cada página de pasta, 9./)).toBeVisible();
});

test('goes by the limits of the open iPhone', async () => {
  const home = homeOf();
  arrive(homeOf({ grid: { ...home.grid, columns: 5, rows: 5, folderColumns: 4 } }));
  await settle();
  render(<HelpStep />);
  expect(screen.getByText(/Cada tela tem 25 espaços. Cada página de pasta, 12./)).toBeVisible();
});

test('shows the keys of the system', () => {
  const { unmount } = render(<HelpStep />);
  const undo = () => within(screen.getByRole('region', { name: 'Atalhos na etapa Telas' })).getAllByRole('term')[0];
  expect(undo()).toHaveTextContent('CtrlZ CtrlShiftZ');
  unmount();
  vi.spyOn(navigator, 'userAgent', 'get').mockReturnValue('Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7)');
  render(<HelpStep />);
  expect(undo()).toHaveTextContent('⌘Z ⌘ShiftZ');
});
