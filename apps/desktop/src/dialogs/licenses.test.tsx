import { render, screen } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { afterEach, expect, test, vi } from 'vitest';
import { FakeService } from '../test/fake';
import { get, set } from '../state/store';
import { LicensesDialog } from './licenses';

const NOTICES = 'Griddo is made with the work of many people. Each part keeps its own license.\n\none 1.0.0, MIT\n\nPermission is hereby granted.\n';

/** Opens the box in a page that has this next to it. */
function openWith(answer: () => Promise<Response>) {
  new FakeService();
  const get = vi.fn(answer);
  vi.stubGlobal('fetch', get);
  set({ dialog: 'licenses' });
  render(<LicensesDialog />);
  return get;
}

afterEach(() => { vi.unstubAllGlobals(); });

test('shows the licenses that were put next to the page', async () => {
  const asked = openWith(() => Promise.resolve(new Response(NOTICES)));
  expect(await screen.findByText(/one 1\.0\.0, MIT\s+Permission is hereby granted\./)).toBeVisible();
  expect(asked).toHaveBeenCalledWith('notices.txt');
  // The box already says this in the language of the person.
  expect(screen.queryByText(/made with the work of many people/)).toBeNull();
  await userEvent.click(screen.getByRole('button', { name: 'Fechar' }));
  expect(get().dialog).toBeNull();
});

test.each([
  ['the page itself, as a server does with a name that it does not know', () => Promise.resolve(new Response('<!doctype html><div id="root"></div>'))],
  ['that there is nothing', () => Promise.resolve(new Response('', { status: 404 }))],
  ['nothing at all', () => Promise.reject(new TypeError('Failed to fetch'))],
])('says that this copy came without them when the answer is %s', async (_, answer) => {
  openWith(answer);
  expect(await screen.findByText(/sem o arquivo das licenças/)).toBeVisible();
  expect(screen.queryByRole('region')).toBeNull();
});
