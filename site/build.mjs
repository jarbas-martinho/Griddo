// Writes dist/, one page for each language, without any dependency: node build.mjs
// GRIDDO_VERSION and SITE_URL, when the environment has them, win over config.json.
import { cp, mkdir, readFile, rm, writeFile } from 'node:fs/promises';
import { notFound, page } from './src/page.mjs';

const here = new URL('./', import.meta.url);
const json = async (name) => JSON.parse(await readFile(new URL(name, here), 'utf8'));
const config = await json('config.json');
config.release.version = process.env.GRIDDO_VERSION || config.release.version;
config.siteUrl = (process.env.SITE_URL || config.siteUrl).replace(/\/$/, '');
const apps = await json('apps.json');
const dist = new URL('dist/', here);

await rm(dist, { recursive: true, force: true });
await mkdir(dist, { recursive: true });
for (const name of ['assets', 'style.css', 'app.js', '_headers']) await cp(new URL(`src/${name}`, here), new URL(name, dist), { recursive: true });

const all = await Promise.all(config.languages.map(async (language) => ({ language, texts: await json(`texts/${language.code}.json`) })));
for (const { language, texts } of all) {
  const other = config.languages.find((l) => l !== language);
  const folder = language.path ? `${language.path}/` : '';
  const html = page({
    config, language, other, texts,
    root: folder ? '../' : '',
    otherUrl: folder ? '../' : `${other.path}/`,
    apps: { ...apps, names: apps.names[language.assets] },
  });
  await mkdir(new URL(folder, dist), { recursive: true });
  await writeFile(new URL(`${folder}index.html`, dist), html);
}
await writeFile(new URL('404.html', dist), notFound({ all }));
console.log('dist/ is ready');
