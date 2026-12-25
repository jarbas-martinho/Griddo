// Checks that the libraries of the system inside the AppImage have their licenses with them.
//
//   node scripts/check-appimage.mjs <folder with the AppImage>
//
// Unlike the other installers for Linux, this one carries WebKitGTK, GTK and what they need, taken
// from the computer that built it. Most of those licenses ask to go along with every copy. Run it on
// that same computer, a Debian or an Ubuntu: its packages say whose each library is.

import { execFileSync, spawnSync } from 'node:child_process';
import { existsSync, mkdtempSync, readdirSync, rmSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { basename, join, resolve } from 'node:path';

const folder = resolve(process.argv[2] ?? '.');
const appImage = readdirSync(folder).find((name) => name.endsWith('.AppImage'));
if (!appImage) throw new Error(`there is no .AppImage in ${folder}`);

const opened = mkdtempSync(join(tmpdir(), 'griddo-appimage-'));
try {
  execFileSync(join(folder, appImage), ['--appimage-extract'], { cwd: opened, stdio: 'ignore' });
  const root = join(opened, 'squashfs-root');
  const libraries = [...new Set(readdirSync(join(root, 'usr/lib'), { recursive: true }).map((path) => basename(path)))]
    .filter((name) => /\.so(\.|$)/.test(name));

  // Each line is "package:amd64: /path/of/the/library". The program ends with 1 when it does not
  // know one of the names, which is not a failure here.
  const { stdout, error } = spawnSync('dpkg-query', ['--search', ...libraries.map((name) => `*/${name}`)], { encoding: 'utf8', maxBuffer: 2 ** 26 });
  if (error) throw error;
  const packagesOf = new Map(libraries.map((name) => [name, new Set()]));
  for (const [, packages, path] of stdout.matchAll(/^(\S.*): (\/.+)$/gm)) {
    for (const entry of packages.split(', ')) packagesOf.get(basename(path))?.add(entry.split(':')[0]);
  }

  const hasLicense = (name) => existsSync(join(root, 'usr/share/doc', name, 'copyright'));
  const without = [];
  const unknown = [];
  for (const [library, packages] of packagesOf) {
    if (packages.size === 0) unknown.push(library);
    else if (![...packages].some(hasLicense)) without.push(`${library} (${[...packages].join(', ')})`);
  }
  const licensed = new Set([...packagesOf.values()].flatMap((packages) => [...packages]).filter(hasLicense));
  console.log(`${libraries.length} libraries, and the licenses of ${licensed.size} packages.`);
  if (unknown.length > 0) console.log(`From no package of this computer: ${unknown.join(', ')}.`);
  if (without.length > 0) {
    console.log(`::error::The AppImage has libraries without their license: ${without.join(', ')}.`);
    process.exitCode = 1;
  }
} finally {
  rmSync(opened, { recursive: true, force: true });
}
