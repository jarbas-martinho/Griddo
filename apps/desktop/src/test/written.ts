import { readdirSync, readFileSync } from 'node:fs';
import { join } from 'node:path';

const root = join(import.meta.dirname, '../../../..');

/** Every file of a folder of the repository, and of the ones inside it, whose path is like this. */
export const read = (folder: string, path: RegExp): string[] =>
  readdirSync(join(root, folder), { recursive: true, encoding: 'utf8' })
    .filter((file) => path.test(file) && !/(^|[\\/])(target|node_modules|bindings|tests)[\\/]/.test(file))
    .map((file) => readFileSync(join(root, folder, file), 'utf8'));

/**
 * Tells whether the code of the interface has a name in one of its texts, such as the key of what it says or the class of
 * what it draws. A name may end in what is only known when the program runs, such as `nav.${id}`.
 */
export function usedNames(): (name: string) => boolean {
  const code = read('apps/desktop/src', /^(?!test[\\/])(?!.*\.test\.).*\.tsx?$/).join('\n');
  const whole = new Set([...code.matchAll(/'[^'\n]*'|"[^"\n]*"|`[^`]*`/g)].flatMap(([text]) => text.match(/[\w.-]+/g) ?? []));
  const made = [...code.matchAll(/([\w.-]*[\w][.-])\$\{[^`}]*\}([\w-]*)/g)];
  return (name) => whole.has(name) || made.some(([, start = '', end = '']) =>
    name.startsWith(start) && name.endsWith(end) && name.length > start.length + end.length);
}
