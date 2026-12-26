import type { ContactEntry, ContactFields, ContactsView, ContactView, TipView } from '../service/types';

export const entryOf = (value: string, label = 'Mobile', line: number | null = 1): ContactEntry => ({ line, label: { text: label, isKnown: true }, value });

export const fieldsOf = (change: Partial<ContactFields>): ContactFields => ({
  prefix: '', first: '', middle: '', last: '', suffix: '', nickname: '', phoneticFirst: '', phoneticLast: '', company: '', isCompany: false, department: '', job: '',
  phones: [], emails: [], addresses: [], urls: [], dates: [], related: [], social: [], messages: [], birthday: '', note: '', ...change,
});

/** A contact of one or two names, with nothing to change. */
export function contactOf(name: string, change: Partial<ContactView> = {}): ContactView {
  const [first = '', ...rest] = name.split(' ');
  return {
    id: first.toLowerCase(), name, now: fieldsOf({ first, last: rest.join(' ') }), after: null, isEdited: false, isPicked: false, tips: [], lists: [], hasPhoto: false, ...change,
  };
}

export const tipOf = (change: Partial<TipView> = {}): TipView =>
  ({ id: 'tip-1', reason: 'country', before: '61 90000-0012', after: '+55 61 90000-0012', company: null, isGuess: false, isOn: true, ...change });

const bia = fieldsOf({ first: 'Bia', last: 'Prado', phones: [entryOf('61 90000-0012')] });
const tiago = fieldsOf({ first: 'Tiago', last: 'Grupo Alvorada' });

/** An account with somebody to tidy, a guess, and somebody who is fine. All of them are made up. */
export const accountOf = (change: Partial<ContactsView> = {}): ContactsView => ({
  account: 'lia@example.com',
  contacts: [
    contactOf('Bia Prado', { now: bia, after: { ...bia, phones: [entryOf('+55 61 90000-0012')] }, tips: [tipOf()] }),
    contactOf('Otávio Lins', { now: fieldsOf({ first: 'Otávio', last: 'Lins', company: 'Escola Horizonte' }) }),
    contactOf('Tiago Grupo Alvorada', {
      now: tiago,
      tips: [tipOf({
        id: 'tip-2', reason: 'company', before: 'Tiago Grupo Alvorada', after: 'Tiago', company: { name: 'Grupo Alvorada', clue: { type: 'word', word: 'Grupo' } }, isGuess: true, isOn: false,
      })],
    }),
  ],
  repeated: [], unreadable: 0, withoutAreaCode: 0, labels: { phones: ['Mobile', 'Home', 'Work'], emails: ['Home', 'Work'], addresses: ['Home'] }, copies: 0, lostEdits: [], ...change,
});
