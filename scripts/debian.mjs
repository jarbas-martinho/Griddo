// Whose each file of the system is, on a Debian or an Ubuntu.

import { spawnSync } from 'node:child_process';
import { realpathSync } from 'node:fs';

/** The files that packages have under these paths or patterns. A name that no package has is not a failure. */
export function search(patterns) {
  const { stdout, error } = spawnSync('dpkg-query', ['--search', ...patterns], { encoding: 'utf8', maxBuffer: 2 ** 26 });
  if (error) throw error;
  // Each line is "package:amd64, another: /path". One about a diversion has words where the packages go.
  return [...stdout.matchAll(/^(\S.*): (\/.+)$/gm)].flatMap(([, names, path]) =>
    names.split(', ').filter((name) => !name.includes(' ')).map((name) => ({ path, name: name.split(':')[0] })));
}

/** The packages of each of these files. A link belongs to whoever has the file that it leads to. */
export function packagesOf(paths) {
  const files = new Map(paths.map((path) => [path, realpathSync(path)]));
  // Where /lib is a link to /usr/lib, there are packages that still say /lib.
  const found = search([...new Set(files.values())].flatMap((path) => [path, path.replace(/^\/usr/, '')]));
  const owners = Map.groupBy(found, ({ path }) => realpathSync(path));
  return new Map([...files].map(([path, file]) => [path, (owners.get(file) ?? []).map(({ name }) => name)]));
}

/** Where a package says who made it and under which license. */
export const licenseOf = (name) => `/usr/share/doc/${name}/copyright`;
/** The licenses that many packages share and only mention. */
export const COMMON = '/usr/share/common-licenses';
