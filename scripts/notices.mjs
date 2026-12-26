// The license of Griddo and the ones of the work of others that is inside it, in one text. Most of
// them ask for it to go along with every copy.
//
//   node scripts/notices.mjs <file>
//
// Tauri runs this when it builds the program (beforeBuildCommand in tauri.conf.json), says for which
// system and takes the file along with the interface. By hand, the text is for all the systems.

import { execFileSync } from 'node:child_process';
import { mkdirSync, readdirSync, readFileSync, writeFileSync } from 'node:fs';
import { dirname, join, resolve } from 'node:path';

const root = join(import.meta.dirname, '..');
const desktop = join(root, 'apps/desktop');
/** The system that the program is for, or nothing for all of them. */
const target = process.env.TAURI_ENV_TARGET_TRIPLE;

/** The license that is the same for everyone but for who gives it. */
const mit = (holders) => `MIT License

Copyright (c) ${holders}

Permission is hereby granted, free of charge, to any person obtaining a copy of this software and
associated documentation files (the "Software"), to deal in the Software without restriction,
including without limitation the rights to use, copy, modify, merge, publish, distribute, sublicense,
and/or sell copies of the Software, and to permit persons to whom the Software is furnished to do so,
subject to the following conditions:

The above copyright notice and this permission notice shall be included in all copies or substantial
portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR IMPLIED, INCLUDING BUT NOT
LIMITED TO THE WARRANTIES OF MERCHANTABILITY, FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN
NO EVENT SHALL THE AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER LIABILITY,
WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM, OUT OF OR IN CONNECTION WITH THE
SOFTWARE OR THE USE OR OTHER DEALINGS IN THE SOFTWARE.`;

const read = (...path) => readFileSync(join(...path), 'utf8').replaceAll('\r\n', '\n').trim();

/** Most packages let people choose. MIT is the shortest one, so it is the choice here. */
const offersMit = (license) => license.split(/ OR |\//).some((choice) => choice.trim() === 'MIT');

/** The licenses that a package brings in its folder. */
function licensesIn(folder, license) {
  const files = readdirSync(folder, { withFileTypes: true })
    .filter((entry) => entry.isFile() && /^(licen[cs]e|copying|copyright|notice|unlicense)/i.test(entry.name) && !entry.name.endsWith('.spdx'))
    .map(({ name }) => name);
  const chosen = offersMit(license) ? files.filter((name) => /mit/i.test(name)) : [];
  return (chosen.length > 0 ? chosen : files).map((name) => read(folder, name));
}

/** The packages of Rust that are in the program. What only works during a build is not. */
function crates() {
  const output = execFileSync(
    'cargo', ['metadata', '--locked', '--format-version', '1', ...(target ? ['--filter-platform', target] : [])],
    { cwd: root, encoding: 'utf8', maxBuffer: 2 ** 28 },
  );
  const { packages, resolve: { nodes }, workspace_members: ours } = JSON.parse(output);
  const packageOf = new Map(packages.map((entry) => [entry.id, entry]));
  const needsOf = new Map(nodes.map(({ id, deps }) => [id, deps.filter((dep) => dep.dep_kinds.some(({ kind }) => kind === null)).map((dep) => dep.pkg)]));

  const inside = new Set();
  const add = (id) => {
    const isMacro = packageOf.get(id).targets.some(({ kind }) => kind.includes('proc-macro'));
    if (inside.has(id) || isMacro) return;
    inside.add(id);
    needsOf.get(id).forEach(add);
  };
  add(packages.find(({ name }) => name === 'griddo-app').id);

  return [...inside].filter((id) => !ours.includes(id)).map((id) => {
    const { name, version, license, repository, authors, manifest_path } = packageOf.get(id);
    return { name, version, license, repository, authors, page: `https://crates.io/crates/${name}/${version}`, texts: licensesIn(dirname(manifest_path), license) };
  });
}

/** The packages of JavaScript that are in the interface. */
function modules() {
  const { packages } = JSON.parse(read(desktop, 'package-lock.json'));
  const inside = new Set();
  const add = ({ dependencies = {} }) => {
    for (const name of Object.keys(dependencies)) {
      if (inside.has(name)) continue;
      inside.add(name);
      add(packages[`node_modules/${name}`]);
    }
  };
  add(packages['']);
  return [...inside].map((name) => {
    const { version, license } = packages[`node_modules/${name}`];
    return { name, version, license, page: `https://www.npmjs.com/package/${name}/v/${version}`, texts: licensesIn(join(desktop, 'node_modules', name), license) };
  });
}

/** What no package manager knows about. */
function others() {
  const parts = [
    { name: 'Rust standard library', license: 'MIT OR Apache-2.0', page: 'https://github.com/rust-lang/rust', texts: [mit('The Rust Project Developers')] },
    { name: 'Google Sans Flex', license: 'OFL-1.1', page: 'https://github.com/googlefonts/googlesans-flex', texts: [read(desktop, 'src/assets/fonts/OFL.txt')] },
    { name: 'Phosphor Icons', license: 'MIT', page: 'https://phosphoricons.com', texts: [read(desktop, 'src/parts/LICENSE-PHOSPHOR.txt')] },
  ];
  // What finds the browser of the window is inside webview2-com-sys, which does not say whose it is.
  const loader = { name: 'Microsoft Edge WebView2 SDK', license: 'BSD-3-Clause', page: 'https://www.nuget.org/packages/Microsoft.Web.WebView2', texts: [read(desktop, 'src-tauri/windows/LICENSE-WEBVIEW2.txt')] };
  return !target || target.includes('windows') ? [...parts, loader] : parts;
}

/** The packages that leave out a text which has to say whose it is, and where we keep it. */
const kept = { rlibphonenumber: 'crates/contacts/LICENSE-LIBPHONENUMBER.txt' };

/** The text of a package that names its license and leaves it out of its folder. */
function missing({ name, license, repository, authors }, parts) {
  if (Object.hasOwn(kept, name)) return [read(root, kept[name])];
  if (offersMit(license)) return [mit(authors.join(', ') || `the authors of ${name}`)];
  // The one of a sister package, or of any other when the license does not say who gives it.
  const same = parts.find((other) => other.texts.length > 0 && other.license === license && (other.repository === repository || license === 'MPL-2.0'));
  if (!same) throw new Error(`${name} comes without the text of its license (${license}). Say in scripts/notices.mjs where it is.`);
  return same.texts;
}

const [file] = process.argv.slice(2);
if (!file) throw new Error('Say in which file to write: node scripts/notices.mjs <file>');

const parts = [...others(), ...modules(), ...crates()];
const groups = new Map();
for (const part of parts) {
  for (const text of part.texts.length > 0 ? part.texts : missing(part, parts)) {
    // Many only differ in where their lines break.
    const key = text.replaceAll(/\s+/g, ' ');
    const group = groups.get(key) ?? { text, names: [] };
    group.names.push(`${part.name} ${part.version ?? ''}`.trim().concat(`, ${part.license}\n  ${part.page}`));
    groups.set(key, group);
  }
}

/** As long as the line that fits in the box where the interface shows this. */
const line = '='.repeat(72);
const section = (names, text) => `${line}\n${names.sort().join('\n')}\n\n${text}\n`;
const ours = section(['Griddo, MIT\n  https://github.com/jarbas-martinho/Griddo'], read(root, 'LICENSE'));
const sections = [ours, ...[...groups.values()].map(({ text, names }) => section(names, text)).sort()];
mkdirSync(dirname(resolve(file)), { recursive: true });
writeFileSync(resolve(file), `Griddo is made with the work of many people. Each part keeps its own license.\n\n${sections.join('\n')}`);
console.log(`${parts.length} packages and ${groups.size} texts in ${file}.`);
