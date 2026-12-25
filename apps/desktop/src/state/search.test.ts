import { describe, expect, it } from 'vitest';
import { homeOf, layoutOf } from '../test/fake';
import { isFound, says } from './search';

const items = Object.fromEntries(homeOf().items.map((item) => [item.id, item]));
const [mail, , play] = layoutOf([], ['mail', 'maps', ['Play', 'chess']]).pages[0] ?? [];

describe('finding by name', () => {
  it('takes no notice of accents, of capitals and of the spaces around', () => {
    expect(says('Calendário', ' calendario ')).toBe(true);
    expect(says('Calendário', 'DÁRIO')).toBe(true);
    expect(says('Calendário', 'mapa')).toBe(false);
  });

  it('finds an app by its name', () => {
    expect(mail && isFound(mail, items, 'mai')).toBe(true);
    expect(mail && isFound(mail, items, 'chess')).toBe(false);
  });

  it('finds a folder by its name and by what is inside it', () => {
    expect(play && isFound(play, items, 'pla')).toBe(true);
    expect(play && isFound(play, items, 'chess')).toBe(true);
    expect(play && isFound(play, items, 'mail')).toBe(false);
  });
});
