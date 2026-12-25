import { render, screen } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { expect, test } from 'vitest';
import { FakeService, homeOf, settle } from '../test/fake';
import { arrive } from '../state/phone';
import { get } from '../state/store';
import { Phone } from './phone';

test('the iPhone of the picture says which screen it shows and what is on it', async () => {
  new FakeService();
  const { now } = homeOf();
  arrive(homeOf());
  await settle();
  render(<Phone state="on" screens={now} />);
  expect(screen.getByRole('img')).toHaveAccessibleName('Tela 1: Mail, Maps, Play');
  await userEvent.click(screen.getByRole('button', { name: 'Próxima tela' }));
  expect(screen.getByRole('img')).toHaveAccessibleName('Tela 2: Bank');
  expect(get().spoken).toBe('Tela 2');
});
