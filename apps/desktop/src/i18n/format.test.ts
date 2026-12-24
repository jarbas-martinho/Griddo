import { expect, test } from 'vitest';
import { format } from './format';

test('puts the values in their places, with the numbers of the language', () => {
  expect(format('{name}: {free} de {total}', { name: 'iPhone', free: 1234.5, total: 128 }, 'pt-BR')).toBe('iPhone: 1.234,5 de 128');
  expect(format('{free} of {total}', { free: 1234.5, total: 128 }, 'en-US')).toBe('1,234.5 of 128');
});

test('picks the form for one or for many', () => {
  const text = '{n} {n|app sai|apps saem}';
  expect(format(text, { n: 1 }, 'pt-BR')).toBe('1 app sai');
  expect(format(text, { n: 0 }, 'pt-BR')).toBe('0 apps saem');
  expect(format(text, { n: 2000 }, 'pt-BR')).toBe('2.000 apps saem');
});

test('writes the number inside the form for many', () => {
  const text = '{n|Um deles sai|# deles saem}';
  expect(format(text, { n: 1 }, 'pt-BR')).toBe('Um deles sai');
  expect(format(text, { n: 1500 }, 'pt-BR')).toBe('1.500 deles saem');
});

test('does not read what a value says as a place', () => {
  expect(format('{a} foi para {b}', { a: '{b}', b: 'a barra' }, 'pt-BR')).toBe('{b} foi para a barra');
});
