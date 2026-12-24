import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import type { TextKey } from '../../src/i18n';
import { format, type Values } from '../../src/i18n/format';
import type { Language } from '../../src/service/types';

/** Read as files: Node does not import a JSON the way the interface does. */
const read = (language: Language) =>
  JSON.parse(readFileSync(join(import.meta.dirname, `../../src/i18n/${language}.json`), 'utf8')) as Record<TextKey, string>;

const TEXTS: Record<Language, Record<TextKey, string>> = { 'pt-BR': read('pt-BR'), 'en-US': read('en-US') };

export const keys = Object.keys(TEXTS['en-US']) as TextKey[];

/** A text of the app, so that a correction in its words does not break a test. */
export const textOf = (language: Language, key: TextKey, values: Values = {}): string => format(TEXTS[language][key], values, language);
