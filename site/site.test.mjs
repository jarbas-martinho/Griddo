import assert from 'node:assert/strict';
import { readFile } from 'node:fs/promises';
import test from 'node:test';
import worker, { piece } from './worker.js';

const json = async (name) => JSON.parse(await readFile(new URL(name, import.meta.url), 'utf8'));
const shape = (value) => (Array.isArray(value) ? value.map(shape) : value && typeof value === 'object'
  ? Object.fromEntries(Object.keys(value).sort().map((key) => [key, shape(value[key])])) : typeof value);

test('the piece of a video that a browser asks for', () => {
  assert.deepEqual(piece('bytes=0-1', 100), { start: 0, end: 1 });
  assert.deepEqual(piece('bytes=40-', 100), { start: 40, end: 99 });
  assert.deepEqual(piece('bytes=-10', 100), { start: 90, end: 99 });
  assert.deepEqual(piece('bytes=90-500', 100), { start: 90, end: 99 });
  assert.equal(piece('bytes=100-', 100), undefined);
  assert.equal(piece('bytes=-0', 100), undefined);
  for (const whole of [null, '', 'bytes=-', 'bytes=5-2', 'bytes=0-1,4-5']) assert.equal(piece(whole, 100), null);
});

test('a request with a range gets only that piece', async () => {
  const env = { ASSETS: { fetch: async (request) => {
    assert.equal(request.headers.get('Range'), null);
    return new Response('0123456789', { headers: { ETag: '"a"' } });
  } } };
  const ask = (headers) => worker.fetch(new Request('https://example.com/assets/video-pt.mp4', { headers }), env);
  const some = await ask({ Range: 'bytes=2-4' });
  assert.equal(some.status, 206);
  assert.equal(some.headers.get('Content-Range'), 'bytes 2-4/10');
  assert.equal(await some.text(), '234');
  assert.equal((await ask({ Range: 'bytes=99-' })).status, 416);
  assert.equal((await ask({ Range: 'bytes=2-4', 'If-Range': '"old"' })).status, 200);
  const whole = await ask({});
  assert.equal(whole.headers.get('Accept-Ranges'), 'bytes');
  assert.equal(await whole.text(), '0123456789');
});

test('every language has the same texts', async () => {
  const { languages } = await json('config.json');
  const [first, ...others] = await Promise.all(languages.map((language) => json(`texts/${language.code}.json`)));
  // Only one system has a link in the preparation, so the shape covers optional fields too.
  for (const other of others) assert.deepEqual(shape(other), shape(first));
});
