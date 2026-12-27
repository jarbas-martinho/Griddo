import { describe, expect, test } from 'vitest';
import { translator } from '../i18n';
import { entryOf, fieldsOf, tipOf } from '../test/contacts';
import { changesOf } from '../state/contact-fields';
import { changeText, dayText, fewOf, hintOf, labelText, shortChanges } from './words';

const pt = translator('pt-BR');
const en = translator('en-US');

describe('what a phone is called', () => {
  test('is translated only when it is a name of Apple', () => {
    expect(labelText({ text: 'Mobile', isKnown: true }, pt)).toBe('celular');
    expect(labelText({ text: 'Mobile', isKnown: false }, pt)).toBe('Mobile');
    expect(labelText({ text: 'Brand new', isKnown: true }, pt)).toBe('Brand new');
    expect(labelText({ text: '', isKnown: false }, pt)).toBe('sem tipo');
  });
});

describe('a day', () => {
  test.each([
    ['1990-05-12', '12 de maio de 1990'], ['19900512', '12 de maio de 1990'], ['1990-05-12T00:00:00Z', '12 de maio de 1990'], ['--05-12', '12 de maio'], ['--0229', '29 de fevereiro'],
    ['in May', 'in May'], ['-05-', '-05-'],
  ])('%s is %s', (day, text) => { expect(dayText(day, 'pt-BR')).toBe(text); });

  test('is written as in the language of the person', () => {
    expect(dayText('--05-12', 'en-US')).toBe('May 12');
  });
});

describe('a change', () => {
  const only = (before: Parameters<typeof fieldsOf>[0], after: Parameters<typeof fieldsOf>[0], texts = pt) =>
    changesOf(fieldsOf(before), fieldsOf(after)).map((change) => changeText(change, texts));

  test('has a name and two sides', () => {
    expect(only({ company: 'Lume' }, { company: 'Estúdio Lume' })).toEqual([{ name: 'Empresa', before: 'Lume', after: 'Estúdio Lume' }]);
    expect(only({ birthday: '1990-05-12' }, { birthday: '' })).toEqual([{ name: 'Aniversário', before: '12 de maio de 1990', after: '' }]);
    expect(only({}, { isCompany: true }, en)).toEqual([{ name: 'Show as', before: 'Person', after: 'Company' }]);
  });

  test('shows the spaces that nobody would see', () => {
    expect(only({ first: 'Joana  ' }, { first: 'Joana' })).toEqual([{ name: 'Nome', before: 'Joana␣␣', after: 'Joana' }]);
  });

  test('says what the phone is called when only that changed', () => {
    const phones = [entryOf('+55 61 90000-0012')];
    expect(only({ phones }, { phones: [entryOf('+55 61 90000-0012', 'Work')] })[0]?.after).toBe('+55 61 90000-0012 (trabalho)');
  });
});

describe('the changes in the row of a contact', () => {
  test('put the name together and say what leaves', () => {
    const before = fieldsOf({ first: 'TIAGO', last: 'GRUPO ALVORADA', job: 'Vendas' });
    const after = fieldsOf({ first: 'Tiago', company: 'Grupo Alvorada', isCompany: false });
    expect(shortChanges(before, after, pt)).toEqual(['Nome: Tiago', 'Empresa: Grupo Alvorada', 'Sai do contato: Cargo, Vendas']);
  });

  test('are never more than a few', () => {
    const after = fieldsOf({ company: 'A', job: 'B', department: 'C', nickname: 'D', note: 'E', prefix: '' });
    const lines = shortChanges(fieldsOf({}), after, pt);
    expect(lines).toHaveLength(4);
    expect(lines.at(-1)).toBe('e mais 2 mudanças');
  });
});

test('a list of names is cut only when that saves something', () => {
  const names = ['Bia', 'Caio', 'Davi', 'Elisa', 'Igor'];
  expect(fewOf(names, 5, pt)).toBe('Bia, Caio, Davi, Elisa, Igor');
  expect(fewOf(names, 4, pt)).toBe('Bia, Caio, Davi, Elisa, Igor');
  expect(fewOf(names, 3, pt)).toBe('Bia, Caio, Davi e mais 2');
});

test('a suggestion says where the company was found, or why it is a guess', () => {
  expect(hintOf(tipOf(), pt)).toBeNull();
  expect(hintOf(tipOf({ reason: 'ninthDigit', isGuess: true }), pt)).toContain('rádio');
  expect(hintOf(tipOf({ reason: 'letters', isGuess: true }), pt)).toContain('de propósito');
  expect(hintOf(tipOf({ reason: 'areaCode', isGuess: true }), pt)).toBeNull();
  expect(hintOf(tipOf({ reason: 'company', company: { name: 'Grupo Alvorada', clue: { type: 'word', word: 'Grupo' } } }), pt)).toBe('“Grupo” é um tipo de empresa');
  expect(hintOf(tipOf({ reason: 'company', company: { name: 'Nortelar', clue: { type: 'ai' } } }), pt)).toBe('Palpite da IA');
});
