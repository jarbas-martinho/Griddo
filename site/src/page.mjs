// Makes the HTML of one language out of config.json and texts/<language>.json.
const esc = (value) => String(value).replace(/[&<>"]/g, (c) => ({ '&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;' })[c]);
export const fill = (text, values) => text.replace(/\{(\w+)\}/g, (all, key) => values[key] ?? all);

const svg = (body, size = 20) => `<svg class="ico" width="${size}" height="${size}" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">${body}</svg>`;
const icons = {
  download: svg('<path d="M12 4v11m-5-4.5 5 5 5-5M5 20h14"/>'),
  play: svg('<path d="M8 5.5v13l10.5-6.5z"/>'),
  send: svg('<path d="M12 15V4m-4.5 4L12 3.5 16.5 8M6 12.5V19a1.5 1.5 0 0 0 1.5 1.5h9A1.5 1.5 0 0 0 18 19v-6.5"/>'),
  tidy: svg('<rect x="4" y="4" width="6.5" height="6.5" rx="2"/><rect x="13.5" y="4" width="6.5" height="6.5" rx="2"/><rect x="4" y="13.5" width="6.5" height="6.5" rx="2"/><rect x="13.5" y="13.5" width="6.5" height="6.5" rx="2"/>'),
  usb: svg('<path d="M12 21V4m-2.5 2.5L12 4l2.5 2.5M12 17l-5-3v-3.5M12 14.5l5-3V8"/><circle cx="12" cy="20.5" r="1.4"/><circle cx="7" cy="9.3" r="1.3"/><path d="M15.7 5.7h2.6v2.6h-2.6z"/>'),
};

export function page({ config, texts: t, language, other, root, otherUrl, apps }) {
  const repository = config.repository;
  const version = config.release.version;
  const values = { repository, version, msiLanguage: language.msi };
  const link = (name) => fill(config.links[name], values);
  const files = fill(config.release.download, values);
  const fileUrl = (name) => `${files}/${fill(name, values)}`;
  const asset = (name) => `${root}assets/${name}`;
  const shot = (name) => asset(`${language.assets}-${name}.webp`);
  const external = 'target="_blank" rel="noopener"';

  const step = (s) => `
        <li class="step${s.shot ? '' : ' step-text'}${s.cable ? ' step-cable' : ''}">
          <div class="step-copy"><h3>${esc(s.title)}</h3><p>${esc(s.text)}</p></div>
          ${s.shot ? `<div class="shot shot-${s.shot}"><img src="${shot(s.shot)}" width="1888" height="1184" loading="lazy" alt="${esc(s.alt)}"></div>` : ''}
        </li>`;

  const system = ([id, s]) => {
    const [first, ...rest] = config.release.files[id];
    return `
          <ol class="system" id="sistema-${id}" data-system="${id}" aria-label="${esc(s.name)}">
            <li><h3>${esc(t.download.backup.title)}</h3><p>${esc(t.download.backup.text)} <a href="${t.download.backup.url}" ${external}>${esc(t.download.backup.link)}</a></p></li>
            <li><h3>${esc(t.download.prepareTitle)}</h3><p>${esc(s.prepare)}${s.prepareUrl ? ` <a href="${esc(s.prepareUrl)}" ${external}>${esc(s.prepareLink)}</a>` : ''}</p></li>
            <li><h3>${esc(t.download.installTitle)}</h3><p>${esc(s.warning)}</p>
              <p class="files"><a class="button dark" href="${fileUrl(first.file)}">${icons.download}${esc(t.download.files[first.label])}</a>${rest.map((f) => `<a class="button quiet" href="${fileUrl(f.file)}">${esc(t.download.files[f.label])}</a>`).join('')}</p></li>
          </ol>`;
  };

  const demo = { text: t.demo, hero: t.hero, systems: Object.fromEntries(Object.entries(t.download.systems).map(([id, s]) => [id, s.name])), apps, icons: asset('icons/'), url: config.siteUrl };

  return `<!DOCTYPE html>
<html lang="${language.code}">
<head>
<meta charset="utf-8">
<title>${esc(t.title)}</title>
<meta name="claude:search" content="${esc(t.description)}">
<meta name="description" content="${esc(t.description)}">
<meta name="viewport" content="width=device-width, initial-scale=1">
<meta name="theme-color" content="#86d6da" media="(prefers-color-scheme: light)">
<meta name="theme-color" content="#0f3a40" media="(prefers-color-scheme: dark)">
<meta property="og:title" content="${esc(t.hero.title)}">
<meta property="og:description" content="${esc(t.hero.lead)}">
<meta property="og:type" content="website">${config.siteUrl ? `
<meta property="og:url" content="${config.siteUrl}/${language.path && `${language.path}/`}">
<meta property="og:image" content="${config.siteUrl}/assets/poster-${language.assets}.jpg">
<meta name="twitter:card" content="summary_large_image">
<link rel="canonical" href="${config.siteUrl}/${language.path && `${language.path}/`}">
${config.languages.map((l) => `<link rel="alternate" hreflang="${l.code}" href="${config.siteUrl}/${l.path && `${l.path}/`}">`).join('\n')}` : ''}
<link rel="icon" href="${asset('icon.svg')}" type="image/svg+xml">
<link rel="preload" href="${asset('google-sans-flex-latin.woff2')}" as="font" type="font/woff2" crossorigin>
<link rel="stylesheet" href="${root}style.css">
</head>
<body>
<a class="skip" href="#conteudo">${esc(t.skip)}</a>
<header class="top">
  <a class="logo" href="#conteudo" aria-label="Griddo"><img class="only-light" src="${asset('logo-light.svg')}" width="126" height="40" alt=""><img class="only-dark" src="${asset('logo-dark.svg')}" width="126" height="40" alt=""></a>
  <nav>
    <a class="wide" href="#como-funciona">${esc(t.nav.how)}</a>
    <a class="wide" href="#testado">${esc(t.nav.tested)}</a>
    <a class="wide" href="${repository}" ${external}>${esc(t.nav.code)}</a>
    <a href="${otherUrl}" lang="${other.code}" hreflang="${other.code}">${esc(t.languageLink)}</a>
    <a class="nav-download" href="#baixar">${esc(t.nav.download)}</a>
  </nav>
</header>
<main id="conteudo">
  <section class="hero">
    <div class="hero-copy">
      <h1>${esc(t.hero.title)}</h1>
      <p class="lead">${esc(t.hero.lead)}</p>
      <p class="actions">
        <a class="button dark on-computer" id="hero-download" href="#baixar">${icons.download}<span>${esc(t.hero.download)}</span></a>
        <button class="button dark on-phone" id="send" type="button">${icons.send}<span>${esc(t.hero.send)}</span></button>
        <a class="button glass" href="#video">${icons.play}${esc(t.hero.video)}</a>
      </p>
      <p class="note on-computer">${esc(t.hero.note)}</p>
      <p class="note on-phone" id="send-note" role="status">${esc(t.hero.noteMobile)}</p>
    </div>
    <div class="demo" role="group" aria-label="${esc(t.demo.label)}">
      <div class="stage">
        <svg class="cable" viewBox="0 0 600 560" aria-hidden="true"><path id="cable" d="M176 470V500a34 34 0 0 0 34 34H466a34 34 0 0 0 34 -34V476"/><rect x="489" y="474" width="22" height="16" rx="4"/><g id="travellers"></g></svg>
        <div class="screen" id="plan"></div>
        <div class="phone"><div class="phone-screen" id="iphone" aria-hidden="true"></div><i></i></div>
      </div>
      <div class="demo-actions">
        <button class="button light" id="organize" type="button">${icons.tidy}<span>${esc(t.demo.organize)}</span></button>
        <button class="button write" id="write" type="button" disabled>${icons.usb}<span>${esc(t.demo.write)}</span></button>
      </div>
      <p class="hint" id="hint" role="status">${esc(t.demo.hint)}</p>
    </div>
  </section>

  <section class="video" id="video">
    <h2>${esc(t.video.title)}</h2>
    <video controls playsinline preload="none" width="1280" height="720" poster="${asset(`poster-${language.assets}.webp`)}" aria-label="${esc(t.video.label)}"><source src="${asset(`video-${language.assets}.mp4`)}" type="video/mp4"></video>
  </section>

  <section class="how" id="como-funciona">
    <h2>${esc(t.how.title)}</h2>
    <ol class="steps">${t.how.steps.map(step).join('')}
    </ol>
  </section>

  <section class="contacts" id="contatos">
    <div>
      <h2>${esc(t.contacts.title)}</h2>
      <p class="contacts-lead">${esc(t.contacts.text)}</p>
      <dl>${t.contacts.items.map((i) => `<div><dt>${esc(i.title)}</dt><dd>${esc(i.text)}</dd></div>`).join('')}</dl>
      <p class="contacts-new">${esc(t.contacts.new)} <a href="#testado">${esc(t.contacts.newLink)}</a></p>
    </div>
    <div class="shot shot-contacts"><img src="${shot('contacts')}" width="1888" height="1184" loading="lazy" alt="${esc(t.contacts.alt)}"></div>
  </section>

  <section class="safe">
    <div class="inner">
      <h2>${esc(t.safe.title)}</h2>
      <dl>${t.safe.items.map((i) => `<div><dt>${esc(i.title)}</dt><dd>${esc(i.text)}</dd></div>`).join('')}</dl>
    </div>
  </section>

  <section class="tested" id="testado">
    <div><h2>${esc(t.tested.title)}</h2><p>${esc(t.tested.lead)}</p></div>
    <table>
      <thead><tr><th scope="col">${esc(t.tested.part)}</th><th scope="col">${esc(t.tested.where)}</th></tr></thead>
      <tbody>${t.tested.rows.map(([a, b]) => `<tr><th scope="row">${esc(a)}</th><td>${esc(b)}</td></tr>`).join('')}</tbody>
    </table>
  </section>

  <section class="download" id="baixar">
    <div class="inner">
      <div class="download-head">
        <h2>${esc(t.download.title)}</h2>
        <p>${esc(fill(t.download.lead, values))}</p>
      </div>
      <div class="sheet">
        <div class="tabs" role="group" aria-label="${esc(t.download.choose)}" hidden>${Object.entries(t.download.systems).map(([id, s]) => `<button type="button" data-pick="${id}" aria-pressed="false">${esc(s.name)}</button>`).join('')}</div>
        ${Object.entries(t.download.systems).map(system).join('')}
        <p class="sheet-links"><a href="${fill(config.release.page, values)}" ${external}>${esc(t.download.release)}</a><a href="${fileUrl(config.release.files.checksums)}" ${external}>${esc(t.download.checksums)}</a></p>
      </div>
    </div>
  </section>

  <section class="faq">
    <h2>${esc(t.faq.title)}</h2>
    <div>${t.faq.items.map(([q, a]) => `<details><summary>${esc(q)}</summary><p>${esc(a)}</p></details>`).join('')}</div>
  </section>
</main>
<footer>
  <div class="inner">
    <div class="community">
      <h2>${esc(t.community.title)}</h2>
      <p>${esc(t.community.text)}</p>
      <p class="files"><a class="button dark" href="${link('issues')}" ${external}>${esc(t.community.issues)}</a><a class="button quiet" href="${repository}" ${external}>${esc(t.community.code)}</a></p>
    </div>
    <p class="foot-links"><span>${esc(t.footer.by)} <a href="${config.author.url}" ${external}>${esc(config.author.name)}</a></span><a href="${link('contributing')}" ${external}>${esc(t.community.contributing)}</a><a href="${link('security')}" ${external}>${esc(t.footer.security)}</a><a href="${link('license')}" ${external}>${esc(t.footer.license)}</a></p>
    <p class="legal">${esc(t.footer.apple)}</p>
  </div>
</footer>
<script type="application/json" id="data">${JSON.stringify(demo).replace(/</g, '\\u003c')}</script>
<script src="${root}app.js"></script>
</body>
</html>
`;
}

/** Shown for an address that does not exist, in every language, because the address says nothing about it. */
export function notFound({ all }) {
  return `<!DOCTYPE html>
<html lang="${all[0].language.code}">
<head>
<meta charset="utf-8">
<title>${esc(all[0].texts.notFound.title)}</title>
<meta name="robots" content="noindex">
<meta name="viewport" content="width=device-width, initial-scale=1">
<link rel="icon" href="/assets/icon.svg" type="image/svg+xml">
<link rel="stylesheet" href="/style.css">
</head>
<body class="lost">
<main>${all.map(({ language, texts }) => `
  <section lang="${language.code}"><h1>${esc(texts.notFound.title)}</h1><p><a class="button dark" href="/${language.path ? `${language.path}/` : ''}">${esc(texts.notFound.home)}</a></p></section>`).join('')}
</main>
</body>
</html>
`;
}
