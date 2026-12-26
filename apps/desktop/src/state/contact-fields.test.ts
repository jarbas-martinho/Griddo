import { describe, expect, test } from 'vitest';
import { contactOf, fieldsOf, entryOf } from '../test/contacts';
import { asCompany, changesOf, dayOf, dayParts, finder, gained, hasName, isHalfDay, losesSomething, nameOf, unfinished } from './contact-fields';

const shown = (before: Parameters<typeof fieldsOf>[0], after: Parameters<typeof fieldsOf>[0]) =>
  changesOf(fieldsOf(before), fieldsOf(after)).map(({ field, label, before: was, after: now }) => [field, label?.text ?? null, was, now]);

describe('what changes in a contact', () => {
  test('is nothing when both are the same', () => {
    const fields = { first: 'Lia', phones: [entryOf('61 90000-0012')] };
    expect(shown(fields, fields)).toEqual([]);
  });

  test('has one line for each thing', () => {
    expect(shown({ first: 'Tiago', last: 'Grupo Alvorada' }, { first: 'Tiago', company: 'Grupo Alvorada', isCompany: true })).toEqual([
      ['last', null, 'Grupo Alvorada', ''], ['company', null, '', 'Grupo Alvorada'], ['isCompany', null, 'false', 'true'],
    ]);
  });

  test('follows a phone by its line, and tells the ones that came and went', () => {
    const before = [entryOf('1000-0001', 'Mobile', 3), entryOf('1000-0002', 'Home', 4), entryOf('1000-0003', 'Work', 5)];
    const after = [entryOf('+55 61 1000-0001', 'Mobile', 3), entryOf('1000-0003', 'Work', 5), entryOf('1000-0004', 'Home', null)];
    expect(shown({ phones: before }, { phones: after })).toEqual([
      ['phones', 'Mobile', '1000-0001', '+55 61 1000-0001'], ['phones', 'Home', '', '1000-0004'], ['phones', 'Home', '1000-0002', ''],
    ]);
  });

  test('does not mind that the lines moved', () => {
    const before = [entryOf('1000-0001', 'Mobile', 3), entryOf('1000-0002', 'Mobile', 4)];
    const after = [entryOf('1000-0002', 'Mobile', 3), entryOf('1000-0001', 'Mobile', 5)];
    expect(shown({ phones: before }, { phones: after })).toEqual([]);
  });

  test('counts another name for the same phone, and not an entry left empty', () => {
    const before = [entryOf('1000-0001', 'Mobile', 3)];
    const after = [entryOf('1000-0001', 'Work', 3), entryOf(' ', 'Home', null)];
    expect(shown({ phones: before }, { phones: after })).toEqual([['phones', 'Work', '1000-0001', '1000-0001']]);
  });

  test('loses something when it leaves, but not when a name is written again', () => {
    const loses = (before: Parameters<typeof fieldsOf>[0], after: Parameters<typeof fieldsOf>[0]) => losesSomething(changesOf(fieldsOf(before), fieldsOf(after)));
    expect(loses({ note: 'Terças' }, {})).toBe(true);
    expect(loses({ last: 'Grupo Alvorada' }, { company: 'Grupo Alvorada' })).toBe(false);
    expect(loses({ emails: [entryOf('lia@example.com')] }, {})).toBe(true);
  });
});

test('a contact is called by its person, its company or its phone', () => {
  expect(nameOf(fieldsOf({ prefix: 'Dra.', first: 'Vera ', last: 'Lins', company: 'Hospital' }))).toBe('Dra. Vera Lins');
  expect(nameOf(fieldsOf({ company: 'Hospital' }))).toBe('Hospital');
  expect(nameOf(fieldsOf({ phones: [entryOf('61 90000-0012')] }))).toBe('61 90000-0012');
  expect(nameOf(fieldsOf({}))).toBe('');
  expect(hasName(fieldsOf({ nickname: 'Verinha' }))).toBe(false);
});

test('what looks unfinished is told', () => {
  expect(unfinished(fieldsOf({ emails: [entryOf('lia@example')] }))).toBe('lia@example');
  expect(unfinished(fieldsOf({ phones: [entryOf('12')] }))).toBe('12');
  expect(unfinished(fieldsOf({ phones: [entryOf('190')], emails: [entryOf('lia@example.com'), entryOf(' ')] }))).toBeNull();
});

test('a company leaves what was around it in the name', () => {
  expect(asCompany('- Grupo  Alvorada ')).toBe('Grupo Alvorada');
  expect(asCompany('(Contábil Lopes)')).toBe('Contábil Lopes');
});

test('a phone shows what it gained', () => {
  const marked = (before: string, after: string) => gained(before, after).map(({ text, isNew }) => (isNew ? `[${text}]` : text)).join('');
  expect(marked('(61) 90000-0012', '+55 61 90000-0012')).toBe('[+55] 61 90000-0012');
  expect(marked('+55 61 8000-0085', '+55 61 98000-0085')).toBe('+55 61 [9]8000-0085');
  expect(marked('8000-0127', '+55 61 98000-0127')).toBe('[+55 61 9]8000-0127');
  expect(marked('061 90000-0047', '+55 61 90000-0047')).toBe('[+55] 61 90000-0047');
});

test('a search does not care for accents, and finds a phone by its digits', () => {
  const contact = contactOf('João Mendes', { now: fieldsOf({ first: 'João', last: 'Mendes', company: 'Grupo Alvorada', phones: [entryOf('+55 (11) 90000-0172')] }) });
  for (const words of ['joao', 'ALVORADA', '119', '90000-0172', '']) expect(finder(words)(contact), words).toBe(true);
  expect(finder('maria')(contact)).toBe(false);
});

test('a day may have no year, and is not a day while a part of it is missing', () => {
  expect(['1990-05-12', '--05-12', ''].map(dayParts)).toEqual([
    { year: '1990', month: '05', day: '12' }, { year: '', month: '05', day: '12' }, { year: '', month: '', day: '' },
  ]);
  for (const day of ['1990-05-12', '--05-12', '19-00-12', '']) expect(dayOf(dayParts(day))).toBe(day);
  expect(['1990-05-12', '--05-12', ''].filter(isHalfDay)).toEqual([]);
  expect(['19-05-12', '--00-12', '1990-05-00'].filter(isHalfDay)).toHaveLength(3);
});
