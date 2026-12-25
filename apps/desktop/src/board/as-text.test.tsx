import { render, screen } from '@testing-library/react';
import { expect, test } from 'vitest';
import { FakeService, homeOf, layoutOf, settle } from '../test/fake';
import { arrive } from '../state/phone';
import { ScreensText } from './as-text';

test('the screens in words say first which screens they are, and no level of title is skipped', async () => {
  new FakeService();
  const home = homeOf();
  arrive(home);
  await settle();
  render(<ScreensText screens={home.draft} />);
  expect(screen.getAllByRole('heading').map(({ tagName, textContent }) => `${tagName} ${textContent}`)).toEqual([
    'H2 Como vai ficar', 'H3 Barra de baixo', 'H3 Tela 13 de 24', 'H3 Tela 21 de 24',
  ]);
});

test('each name is kept apart from the words around it, for the ones written from right to left', async () => {
  new FakeService();
  const home = homeOf({}, layoutOf(['phone', 'mail'], [['Play', 'chess', 'cards']]));
  arrive(home);
  await settle();
  const { container } = render(<ScreensText screens={home.draft} />);
  expect([...container.querySelectorAll('bdi')].map(({ textContent }) => textContent)).toEqual(['Phone', 'Mail', 'Play', 'Chess', 'Cards']);
  expect(container).toHaveTextContent('Phone, Mail');
  expect(container).toHaveTextContent('Chess, Cards');
});
