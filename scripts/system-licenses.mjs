// Gathers the licenses of the libraries of the system that go inside the AppImage.
//
//   node scripts/system-licenses.mjs <folder>
//
// Unlike the other installers for Linux, the AppImage carries WebKitGTK, GTK and what they need, taken
// from the computer that builds it. Most of those licenses ask to go along with every copy, and the
// tool that makes the AppImage brings only some. Tauri runs this before it makes the installers and
// takes the folder along (tauri.linux.conf.json). check-appimage.mjs then sees that none is missing.

import { execFileSync, spawnSync } from 'node:child_process';
import { copyFileSync, cpSync, existsSync, mkdirSync, readdirSync, rmSync } from 'node:fs';
import { dirname, join, resolve } from 'node:path';
import { COMMON, licenseOf, packagesOf } from './debian.mjs';

if (!process.argv[2]) throw new Error('say in which folder the licenses go');
const folder = resolve(process.argv[2]);
const target = join(import.meta.dirname, '../target');

const variable = (name, module) => execFileSync('pkg-config', [`--variable=${name}`, module], { encoding: 'utf8' }).trim();
const filesIn = (path) => (existsSync(path) ? readdirSync(path, { recursive: true, withFileTypes: true }) : [])
  .filter((entry) => !entry.isDirectory()).map(({ parentPath, name }) => join(parentPath, name));

/** The program, wherever it was built, and what the AppImage takes whole from the system. */
function carried() {
  const programs = [process.env.TAURI_ENV_TARGET_TRIPLE ?? '', ''].flatMap((triple) => ['release', 'debug'].map((kind) => join(target, triple, kind, 'griddo')));
  const libraries = variable('libdir', 'gtk+-3.0');
  const folders = [
    ...['webkit2gtk-4.1', 'gtk-3.0', 'gdk-pixbuf-2.0', 'girepository-1.0'].map((name) => join(libraries, name)),
    variable('giomoduledir', 'gio-2.0'), variable('schemasdir', 'gio-2.0'),
  ];
  return { programs: programs.filter(existsSync), files: folders.flatMap(filesIn) };
}

/** The libraries that programs and other libraries ask for. It says nothing of the files that are neither. */
function neededBy(files) {
  const { stdout, error } = spawnSync('ldd', files, { encoding: 'utf8', maxBuffer: 2 ** 26 });
  if (error) throw error;
  return [...stdout.matchAll(/=> (\/\S+) \(0x/g)].map(([, path]) => path);
}

// Tauri wants the folders even when there is nothing to put in them.
rmSync(folder, { recursive: true, force: true });
for (const name of ['doc', 'common-licenses']) mkdirSync(join(folder, name), { recursive: true });

if (spawnSync('dpkg-query', ['--version']).error) {
  console.warn('Only a Debian or an Ubuntu says whose each library is: an AppImage made here has no licenses of the system.');
} else {
  const { programs, files } = carried();
  const owners = [...packagesOf([...files, ...neededBy([...programs, ...files])]).values()].flat();
  const packages = [...new Set(owners)].filter((name) => existsSync(licenseOf(name)));
  for (const name of packages) {
    const copy = join(folder, 'doc', name, 'copyright');
    mkdirSync(dirname(copy));
    copyFileSync(licenseOf(name), copy);
  }
  cpSync(COMMON, join(folder, 'common-licenses'), { recursive: true, verbatimSymlinks: true });
  console.log(`The licenses of ${packages.length} packages of the system in ${process.argv[2]}.`);
}
