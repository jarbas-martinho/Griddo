import { readdirSync, readFileSync } from 'node:fs';
import { join } from 'node:path';
import { describe, expect, test } from 'vitest';
import { ServiceError } from '../service';
import enUS from './en-US.json';
import { preferredLanguage, translator } from './index';
import ptBR from './pt-BR.json';

const pt = translator('pt-BR');
const en = translator('en-US');
const root = join(import.meta.dirname, '../../../..');

/** Every file of a folder and of the ones inside it that ends in one of these. */
const read = (folder: string, endings: RegExp) =>
  readdirSync(join(root, folder), { recursive: true, encoding: 'utf8' })
    .filter((path) => endings.test(path) && !/(^|[\\/])(target|node_modules|bindings|tests)[\\/]/.test(path))
    .map((path) => readFileSync(join(root, folder, path), 'utf8'));

describe('the texts', () => {
  test('are the same in both languages', () => {
    expect(Object.keys(enUS).sort()).toEqual(Object.keys(ptBR).sort());
  });

  test('ask for the same values in both languages', () => {
    const values = (text: string) => [...new Set([...text.matchAll(/\{(\w+)/g)].map((match) => match[1]))].sort();
    for (const [key, text] of Object.entries(ptBR)) {
      expect(values(enUS[key as keyof typeof enUS]), key).toEqual(values(text));
    }
  });

  test('exist for every failure of the Rust side', () => {
    const codes = read('crates', /src[\\/].*\.rs$/)
      .flatMap((source) => [...source.matchAll(/=>\s*(?:\{\s*)?"((?:ai|backup|core|device|edit|removal|service|settings|vault|write)\.\w+)"/g)])
      .map((match) => match[1] ?? '');
    expect(codes.length).toBeGreaterThan(50);
    const ofTheWindow = read('apps/desktop/src-tauri/src', /\.rs$/)
      .flatMap((source) => [...source.matchAll(/failure\("(window\.\w+)"/g)])
      .map((match) => match[1] ?? '');
    expect(ofTheWindow).toContain('window.notOpened');
    for (const code of [...new Set(codes), ...ofTheWindow, 'vault.unavailable']) {
      expect(ptBR, code).toHaveProperty([`fail.${code}`]);
    }
  });

  test('have no dash as punctuation', () => {
    for (const [key, text] of [...Object.entries(ptBR), ...Object.entries(enUS)]) expect(text, key).not.toMatch(/[–—]/);
  });
});

describe('a translator', () => {
  test('is always the same for a language', () => {
    expect(translator('pt-BR')).toBe(pt);
  });

  test('writes sizes with the units that the iPhone shows', () => {
    const plain = (text: string) => text.replace(/\s/g, ' ');
    expect(plain(pt.size(128_000_000_000))).toBe('128 GB');
    expect(plain(pt.size(1_240_000_000))).toBe('1,2 GB');
    expect(plain(en.size(1_240_000_000))).toBe('1.2 GB');
    expect(plain(pt.size(999_600_000))).toBe('1 GB');
    expect(plain(pt.size(236_500_000))).toBe('237 MB');
    expect(plain(pt.size(4_240_000))).toBe('4,2 MB');
    expect(plain(pt.size(12_400))).toBe('12 KB');
    expect(plain(pt.size(0))).toBe('0 KB');
  });

  test('tells how long ago an app was used', () => {
    const today = new Date(2026, 11, 24, 15, 0);
    const ago = (date: string) => pt.ago({ type: 'on', date }, today);
    expect(ago('2026-12-24')).toBe('hoje');
    expect(ago('2026-12-23')).toBe('ontem');
    expect(ago('2026-12-04')).toBe('há 20 dias');
    expect(ago('2026-12-03')).toBe('há 3 semanas');
    expect(ago('2026-10-24')).toBe('há 2 meses');
    expect(ago('2025-10-01')).toBe('há mais de 1 ano');
    expect(pt.ago({ type: 'never' }, today)).toBe('nunca');
    expect(pt.ago(null, today)).toBe('sem data');
    expect(ago('2026-12-26')).toBe('hoje');
  });

  test('writes the moment of a copy, with the year only when it is another one', () => {
    const now = new Date(2026, 11, 24, 15, 0);
    expect(pt.stamp(new Date(2026, 11, 24, 14, 5).toISOString(), now)).toBe('24 dez, 14:05');
    expect(en.stamp(new Date(2026, 11, 24, 14, 5).toISOString(), now).replace(/\s/g, ' ')).toBe('Dec 24, 2:05 PM');
    expect(pt.stamp(new Date(2025, 0, 2, 9, 30).toISOString(), now)).toBe('2 jan 2025, 09:30');
  });

  test('explains a failure, and gives the code of one that it does not know', () => {
    expect(pt.failure(new ServiceError({ code: 'device.locked', detail: '' }))).toBe(ptBR['fail.device.locked']);
    expect(pt.failure(new ServiceError({ code: 'device.onFire', detail: '' }))).toContain('device.onFire');
  });

  test('sorts names as the language does', () => {
    expect(['Zoom', 'Água', 'banco', 'App 10', 'App 9'].sort(pt.compare)).toEqual(['Água', 'App 9', 'App 10', 'banco', 'Zoom']);
  });
});

test('the language of the system picks the one of Griddo', () => {
  expect(preferredLanguage(['pt-PT', 'en-US'])).toBe('pt-BR');
  expect(preferredLanguage(['fr-FR', 'pt-BR'])).toBe('pt-BR');
  expect(preferredLanguage(['en-GB'])).toBe('en-US');
  expect(preferredLanguage(['ja-JP'])).toBe('en-US');
  expect(preferredLanguage([])).toBe('en-US');
});
