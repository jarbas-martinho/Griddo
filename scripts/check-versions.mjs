// The version of Griddo is written once, in Cargo.toml, and everything else follows it.
//
//   node scripts/check-versions.mjs           the version is the newest one of the changelog
//   node scripts/check-versions.mjs v0.1.0    and it is also the one of this tag

import { readFileSync } from 'node:fs';
import { join } from 'node:path';

const root = join(import.meta.dirname, '..');
const problems = [];

/** The content of a file, or nothing after taking note of what is wrong with it. */
function read(path, parse = (text) => text) {
  try {
    return parse(readFileSync(join(root, path), 'utf8'));
  } catch (error) {
    problems.push(`${path} cannot be read: ${error.message}`);
    return undefined;
  }
}

/** The version in the section [workspace.package]. */
function versionOfWorkspace(manifest) {
  const [, after = ''] = manifest.split(/^\[workspace\.package\][^\S\n]*(?:#.*)?$/m);
  const [section = ''] = after.split(/^\[/m);
  return /^version\s*=\s*"([^"]+)"/m.exec(section)?.[1];
}

/** The first heading with a version. What was not released yet has a name instead of a number. */
function newestOfChangelog(changelog) {
  const heading = /^## \[(\d[^\]]*)\](.*)$/m.exec(changelog);
  return heading && { version: heading[1], dated: /^ - \d{4}-\d{2}-\d{2}\s*$/.test(heading[2]) };
}

const manifest = read('Cargo.toml');
const version = manifest && versionOfWorkspace(manifest);
if (manifest !== undefined && !version) problems.push('Cargo.toml has no version in [workspace.package].');

const changelog = read('docs/CHANGELOG.md');
if (changelog !== undefined) {
  const newest = newestOfChangelog(changelog);
  if (!newest) {
    problems.push('docs/CHANGELOG.md has no version, such as "## [0.1.0] - 2026-01-31".');
  } else {
    if (version && newest.version !== version) {
      problems.push(`Cargo.toml is at ${version}, but the newest version of docs/CHANGELOG.md is ${newest.version}.`);
    }
    if (!newest.dated) problems.push(`docs/CHANGELOG.md has no date for ${newest.version}, such as " - 2026-01-31".`);
  }
}

// Without a version of its own, the window takes the one of the workspace.
for (const path of ['apps/desktop/src-tauri/tauri.conf.json', 'apps/desktop/package.json']) {
  const content = read(path, JSON.parse);
  if (content?.version !== undefined) problems.push(`${path} has a version of its own. Only Cargo.toml has one.`);
}

const [tag] = process.argv.slice(2);
if (tag !== undefined && version && tag !== `v${version}`) {
  problems.push(`The tag is ${tag}, but Cargo.toml is at ${version}, which asks for v${version}.`);
}

for (const problem of problems) console.error(problem);
if (problems.length > 0) process.exit(1);
console.log(`Griddo ${version}: every version agrees.`);
