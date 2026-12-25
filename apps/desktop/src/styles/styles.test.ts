import { expect, test } from 'vitest';
import { read, usedNames } from '../test/written';

test('every class is worn by something', () => {
  const selectors = read('apps/desktop/src/styles', /^(app|griddo)\.css$/).join('\n').replace(/\/\*[\s\S]*?\*\//g, '').replace(/\{[^{}]*\}/g, ' ');
  const classes = [...new Set([...selectors.matchAll(/\.([a-z][\w-]*)/g)].map(([, name = '']) => name))];
  expect(classes.length).toBeGreaterThan(200);
  const isUsed = usedNames();
  expect(classes.filter((name) => !isUsed(name))).toEqual([]);
});
