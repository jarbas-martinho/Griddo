import { readFileSync } from 'node:fs';
import { homedir } from 'node:os';
import { join } from 'node:path';
import type { Language, Settings } from '../../src/service/types';

const conf = readFileSync(join(import.meta.dirname, '../../src-tauri/tauri.conf.json'), 'utf8');
const { identifier } = JSON.parse(conf) as Record<'identifier', string>;

/** Where the installed program keeps what is only of this computer. */
const DATA = process.platform === 'win32' ? process.env.LOCALAPPDATA ?? '' : join(homedir(), 'Library/Application Support');

/** The language in the settings file. A choice shows at once and is kept a little later, and a window that closes before that loses it. */
export function keptLanguage(): Language | null {
  try {
    return (JSON.parse(readFileSync(join(DATA, identifier, 'settings.json'), 'utf8')) as Settings).language;
  } catch {
    return null;
  }
}
