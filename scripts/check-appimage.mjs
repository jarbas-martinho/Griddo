// Checks that the libraries of the system inside the AppImage have their licenses with them.
//
//   node scripts/check-appimage.mjs <folder with the AppImage>
//
// system-licenses.mjs puts them there. Run this on the computer that built the AppImage, a Debian or
// an Ubuntu: its packages say whose each library is.

import { execFileSync } from 'node:child_process';
import { existsSync, mkdtempSync, readdirSync, rmSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { basename, join, resolve } from 'node:path';
import { COMMON, licenseOf, packagesOf, search } from './debian.mjs';

const folder = resolve(process.argv[2] ?? '.');
const appImage = readdirSync(folder).find((name) => name.endsWith('.AppImage'));
if (!appImage) throw new Error(`there is no .AppImage in ${folder}`);

const opened = mkdtempSync(join(tmpdir(), 'griddo-appimage-'));
try {
  execFileSync(join(folder, appImage), ['--appimage-extract'], { cwd: opened, stdio: 'ignore' });
  const root = join(opened, 'squashfs-root');
  const libraries = [...new Set(readdirSync(join(root, 'usr/lib'), { recursive: true }).map((path) => basename(path)))]
    .filter((name) => /\.so(\.|$)/.test(name));

  // The name without a version is a link, of a package for developers, to a library that has one.
  const owners = packagesOf(search(libraries.map((name) => `*/${name}`)).map(({ path }) => path).filter(existsSync));
  const packagesFor = Map.groupBy(owners.keys(), (path) => basename(path));

  const isInside = (path) => existsSync(join(root, path));
  const licensed = new Set();
  const without = [];
  const unknown = [];
  for (const library of libraries) {
    const packages = [...new Set((packagesFor.get(library) ?? []).flatMap((path) => owners.get(path)))];
    const found = packages.filter((name) => isInside(licenseOf(name)));
    if (packages.length === 0) unknown.push(library);
    else if (found.length === 0) without.push(`${library} (${packages.join(', ')})`);
    for (const name of found) licensed.add(name);
  }
  console.log(`${libraries.length} libraries, and the licenses of ${licensed.size} packages that they come from.`);
  if (unknown.length > 0) console.log(`From no package of this computer: ${unknown.join(', ')}.`);
  if (!isInside(COMMON)) without.push(`what the packages share (${COMMON})`);
  if (without.length > 0) {
    console.log(`::error::The AppImage came without the license of: ${without.join('; ')}.`);
    process.exitCode = 1;
  }
} finally {
  rmSync(opened, { recursive: true, force: true });
}
