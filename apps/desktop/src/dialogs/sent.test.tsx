import { render, screen } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { expect, test } from 'vitest';
import { FakeService } from '../test/fake';
import { get, patch, set } from '../state/store';
import { SentDialog } from './sent';

test('shows every word that the AI would get', async () => {
  new FakeService();
  patch('suggestion', { sent: { provider: 'One', address: 'https://one.example', model: 'model-1', instructions: 'Be tidy.', text: 'Mail, Maps' } });
  set({ dialog: 'sent' });
  render(<SentDialog />);
  expect(screen.getByRole('dialog', { name: 'O que vai para One' })).toBeVisible();
  expect(screen.getByText('https://one.example')).toBeVisible();
  expect(screen.getByText('model-1')).toBeVisible();
  expect(screen.getByText('Mail, Maps')).toBeVisible();
  await userEvent.click(screen.getByRole('button', { name: 'Instruções fixas do Griddo' }));
  expect(screen.getByText('Be tidy.')).toBeVisible();
  await userEvent.click(screen.getByRole('button', { name: 'Fechar' }));
  expect(get().dialog).toBeNull();
});

test('names the address when the provider has no name', () => {
  new FakeService();
  patch('suggestion', { sent: { provider: null, address: 'http://10.0.0.2:8080/v1', model: null, instructions: '', text: 'Mail' } });
  render(<SentDialog />);
  expect(screen.getByRole('dialog', { name: 'O que vai para 10.0.0.2:8080' })).toBeVisible();
});
