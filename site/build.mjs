// Builds the website from the README files, the docs and site/. Output: dist/site.
//   npm install --prefix site && node site/build.mjs [public URL]
import { cpSync, mkdirSync, readFileSync, readdirSync, rmSync, writeFileSync } from 'node:fs';
import { dirname, join, posix, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import { Marked } from 'marked';
import TEXT from './text.mjs';

const root = resolve(dirname(fileURLToPath(import.meta.url)), '..'), out = join(root, 'dist/site'), base = (process.argv[2] || '').replace(/\/?$/, '/');
const REPO = 'https://github.com/JunnDung/pilune', read = f => readFileSync(join(root, f), 'utf8').replace(/\r/g, '');
const DOCS = { 'docs/plugins.md': 'Plugins', 'docs/plugin-reference.md': 'Plugin reference', 'docs/mail-sign-in.md': 'Mail sign-in', 'docs/architecture.md': 'Architecture', 'CONTRIBUTING.md': 'Contributing', 'PRIVACY.md': 'Privacy', 'SECURITY.md': 'Security', 'CHANGELOG.md': 'Changelog' };
const slugOf = f => posix.basename(f, '.md').toLowerCase(), slug = t => t.toLowerCase().replace(/<[^>]+>|`/g, '').replace(/&\w+;/g, '').replace(/[^\p{L}\p{N}\s_-]/gu, '').trim().replace(/\s/g, '-');
const esc = s => s.replace(/&/g, '&amp;').replace(/</g, '&lt;').replace(/"/g, '&quot;');

// Repository links become pages of the site when there is one, and GitHub links otherwise.
const link = (href, from, up) => {
  if (/^(https?:|mailto:|#)/.test(href)) return href;
  const [path, hash] = href.split('#'), file = posix.normalize(posix.join(posix.dirname(from), path)), tail = hash ? `#${hash}` : '';
  if (DOCS[file]) return `${up}docs/${slugOf(file)}.html${tail}`;
  if (file === 'README.md') return `${up}index.html${tail}`; if (file === 'README.vi.md') return `${up}vi/index.html${tail}`;
  if (file.startsWith('docs/media/')) return `${up}media/${posix.basename(file)}`;
  return `${REPO}/blob/main/${file}${tail}`;
};
const markdown = (text, from, up) => {
  const m = new Marked({ gfm: true });
  m.use({ renderer: {
    heading({ tokens, depth, text: t }) { return `<h${depth} id="${slug(t)}">${this.parser.parseInline(tokens)}</h${depth}>\n`; },
    link({ href, tokens }) { return `<a href="${esc(link(href, from, up))}">${this.parser.parseInline(tokens)}</a>`; },
    table(t) { const c = (x, tag) => `<${tag}>${this.parser.parseInline(x.tokens)}</${tag}>`; const head = t.header.some(h => h.text) ? `<thead><tr>${t.header.map(h => c(h, 'th')).join('')}</tr></thead>` : ''; return `<div class="table"><table>${head}<tbody>${t.rows.map(r => `<tr>${r.map(x => c(x, 'td')).join('')}</tr>`).join('')}</tbody></table></div>`; },
  } });
  return m.parse(text.replace(/^> \[!\w+\]\n/gm, ''));
};
// Splits a Markdown text at headings of one level: [{ title, body }].
const parts = (text, level) => text.split(new RegExp(`^${'#'.repeat(level)} `, 'm')).slice(1).map(p => ({ title: p.slice(0, p.indexOf('\n')).trim(), body: p.slice(p.indexOf('\n') + 1).split(new RegExp(`^#{1,${level}} `, 'm'))[0].trim() }));
const webpSize = f => { const b = readFileSync(join(root, 'docs/media', f)), k = b.toString('latin1', 12, 16); return k === 'VP8X' ? [b.readUIntLE(24, 3) + 1, b.readUIntLE(27, 3) + 1] : [b.readUInt16LE(26) & 0x3fff, b.readUInt16LE(28) & 0x3fff]; };
const STILLS = new Set(readdirSync(join(root, 'site/stills')));
const picture = (tag, up) => {
  const f = tag.match(/media\/([\w-]+\.webp)/)[1], alt = tag.match(/alt="([^"]*)"/)[1], [w, h] = webpSize(f);
  return `<picture>${STILLS.has(f) ? `<source media="(prefers-reduced-motion: reduce)" srcset="${up}stills/${f}">` : ''}<img src="${up}media/${f}" width="${w}" height="${h}" alt="${alt}" loading="lazy" decoding="async"></picture>`;
};

const shell = ({ lang, title, description, up, path, other, body, page, t }) => `<!doctype html>
<html lang="${lang}">
<head>
<meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1">
<title>${esc(title)}</title><meta name="description" content="${esc(description)}">
<meta name="theme-color" content="#0d0a08"><meta name="color-scheme" content="dark">
<meta property="og:title" content="${esc(title)}"><meta property="og:description" content="${esc(description)}"><meta property="og:type" content="website">
${base === '/' ? '' : `<link rel="canonical" href="${base}${path}"><meta property="og:url" content="${base}${path}"><meta property="og:image" content="${base}card.png"><meta name="twitter:card" content="summary_large_image">${other ? `<link rel="alternate" hreflang="${lang === 'en' ? 'vi' : 'en'}" href="${base}${lang === 'en' ? 'vi/' : ''}">` : ''}`}
<link rel="icon" href="${up}pilune.svg" type="image/svg+xml">
<link rel="preload" href="${up}hanken-grotesk-latin.woff2" as="font" type="font/woff2" crossorigin>
<link rel="stylesheet" href="${up}style.css"><script type="module" src="${up}site.js"></script>
</head>
<body class="${page}" data-up="${up}">
<a class="skip" href="#main">${t.skip}</a>
${body}
</body>
</html>
`;
const footer = (t, up) => `<footer><img src="${up}pilune.svg" width="28" height="28" alt=""><p>Pilune · GPL-3.0-or-later</p><nav aria-label="Footer"><a href="${up}docs/plugins.html">${t.docs}</a><a href="${up}docs/privacy.html">Privacy</a><a href="${up}docs/security.html">Security</a><a href="${up}docs/changelog.html">Changelog</a><a class="repo" href="${REPO}">${t.github}</a></nav></footer>`;

rmSync(out, { recursive: true, force: true }); mkdirSync(join(out, 'vi'), { recursive: true }); mkdirSync(join(out, 'docs'));
for (const [lang, file] of [['en', 'README.md'], ['vi', 'README.vi.md']]) {
  const t = TEXT[lang], up = lang === 'en' ? '' : '../', md = read(file), top = parts(md, 2), html = s => markdown(s, file, up);
  const area = md.slice(md.indexOf(`\n## ${top[1].title}`), md.indexOf(`\n## ${top[2].title}`)), chapters = parts(area, 3);
  const feature = (f, tab) => {
    const images = [...f.body.matchAll(/<img [^>]+>/g)].map(m => picture(m[0], up)), rest = f.body.replace(/<img [^>]+>/g, '').trim();
    return `<article class="feature" id="${slug(f.title)}"${tab ? ` role="tabpanel" aria-labelledby="tab-${slug(f.title)}"` : ''}>${images.length ? `<div class="shots n${images.length}">${images.join('')}</div>` : ''}<div class="words"><h3>${f.title}</h3>${html(rest)}</div></article>`;
  };
  const sections = chapters.slice(0, 7).map((c, i) => {
    const text = area.slice(area.indexOf(`\n### ${c.title}`)), next = chapters[i + 1], list = parts(next ? text.slice(0, text.indexOf(`\n### ${next.title}`)) : text, 4), tabs = list.length > 2;
    return `<section class="chapter c${i + 1}" id="${slug(c.title)}" data-name="${esc(c.title)}"><header><h2>${c.title}</h2><p>${t.intros[i]}</p></header>${tabs ? `<div class="tabs" role="tablist" aria-label="${esc(c.title)}">${list.map(f => `<button role="tab" id="tab-${slug(f.title)}" aria-controls="${slug(f.title)}">${f.title}</button>`).join('')}</div>` : ''}<div class="${tabs ? 'panels' : 'pair'}">${list.map(f => feature(f, tabs)).join('')}</div></section>`;
  });
  const names = chapters.slice(0, 7).map(c => c.title), about = chapters[7], [install, build, , license] = top.slice(2);
  const chips = Object.entries(t.scenes).map(([k, v]) => `<button data-scene="${k}">${v}</button>`).join('');
  const body = `<header class="bar"><a class="brand" href="${up}${lang === 'en' ? '' : 'vi/'}"><img src="${up}pilune.svg" width="24" height="24" alt="">Pilune</a>
<div class="island"><button class="pill" aria-expanded="false" aria-controls="menu"><span class="now">${t.menu}</span></button><nav id="menu" aria-label="${t.menu}">${names.map(n => `<a href="#${slug(n)}">${n}</a>`).join('')}<a href="#get">${t.install[0]}</a></nav></div>
<nav class="links" aria-label="Pilune"><a href="${up}docs/plugins.html">${t.docs}</a><a class="repo" href="${REPO}">${t.github}</a><a href="${lang === 'en' ? 'vi/' : '../'}" lang="${lang === 'en' ? 'vi' : 'en'}">${t.other}</a></nav></header>
<main id="main">
<section class="hero"><div class="glow" aria-hidden="true"></div>
<div class="intro"><h1>${t.h1}</h1><div><p>${t.lead}</p><div class="act"><a class="button get" href="${REPO}/releases/latest">${t.download}</a><span class="soon" hidden>${t.soon}</span><button class="quiet watch">${t.film} <small>${t.filmMeta}</small></button></div></div></div>
<div class="demo"><div class="stage" role="img" aria-label="${t.stage}"><div class="desk"></div></div>
<div class="controls"><p>${t.demo}</p><div class="chips">${chips}</div><div class="looks" hidden></div><button class="playing" data-play="${t.play}" data-pause="${t.pause}">${t.pause}</button></div></div></section>
<section class="light"><h2>${t.whyHead}</h2><table><thead><tr><th>${t.process}</th><th>${t.memory}</th><th>${t.cpu}</th></tr></thead><tbody><tr><td><img src="${up}pilune.svg" width="28" height="28" alt="">pilune.exe</td><td>45–47 MB <small>${t.after}</small></td><td>${lang === 'en' ? '0.27%' : '0,27%'}</td></tr></tbody></table><div>${html(top[0].body)}</div></section>
${sections.join('\n')}
<section class="get-it" id="get" data-name="${t.install[0]}"><div><h2>${t.install[0]}</h2><ul>${t.install.slice(1).map(x => `<li>${x}</li>`).join('')}</ul><div class="act"><a class="button get" href="${REPO}/releases/latest">${t.download}</a><span class="soon" hidden>${t.soon}</span></div><p class="note">${t.signed}</p><p class="note">${t.young}</p></div>
<div><h3>${t.restoreHead}</h3><p>${t.restore}</p><div class="code"><pre tabindex="0"><code>&amp; "$env:LOCALAPPDATA\\Programs\\Pilune\\pilune.exe" --restore</code></pre><button data-done="${t.copied}">${t.copy}</button></div></div></section>
<section class="help"><h2>${t.help}</h2><p>${t.helpText}</p><ul class="repo">${t.helpLinks.map(([a, b]) => `<li><a href="${REPO}/${b}">${a}</a></li>`).join('')}</ul><p class="closed" hidden>${t.closed}</p><a href="${up}docs/contributing.html">${t.contributing}</a></section>
<section class="fine"><details id="${slug(build.title)}"><summary>${t.build}</summary>${html(build.body)}</details><details><summary>${t.about}</summary>${html(about.body)}</details><details><summary>${t.license}</summary>${html(license.body)}</details></section>
</main>
<dialog class="film" aria-label="${t.film}"><video controls playsinline preload="none" src="${up}media/pilune.mp4"></video><form method="dialog"><button aria-label="${lang === 'en' ? 'Close' : 'Đóng'}">×</button></form></dialog>
${footer(t, up)}`;
  writeFileSync(join(out, lang === 'en' ? 'index.html' : 'vi/index.html'), shell({ lang, title: t.title, description: t.description, up, path: lang === 'en' ? '' : 'vi/', other: true, body, page: 'landing', t }));
}
for (const [file, name] of Object.entries(DOCS)) {
  const t = TEXT.en, up = '../', md = read(file), heads = [...md.replace(/```[\s\S]*?```/g, '').matchAll(/^## (.+)$/gm)].map(m => m[1]);
  const body = `<header class="bar"><a class="brand" href="${up}"><img src="${up}pilune.svg" width="24" height="24" alt="">Pilune</a><nav class="links" aria-label="Pilune"><a href="${up}">${t.home}</a><a class="repo" href="${REPO}">${t.github}</a></nav></header>
<div class="docs"><nav aria-label="${t.docs}">${Object.entries(DOCS).map(([f, n]) => `<a href="${slugOf(f)}.html"${f === file ? ' aria-current="page"' : ''}>${n}</a>${f === file && heads.length > 1 ? `<div>${heads.map(h => `<a href="#${slug(h)}">${h.replace(/`/g, '')}</a>`).join('')}</div>` : ''}`).join('')}</nav><main id="main">${markdown(md, file, up)}</main></div>${footer(t, up)}`;
  writeFileSync(join(out, `docs/${slugOf(file)}.html`), shell({ lang: 'en', title: `${name} · Pilune`, description: `${name} for Pilune, a taskbar replacement for Windows 11.`, up, path: `docs/${slugOf(file)}.html`, body, page: 'doc', t }));
}
const used = f => f.endsWith('.webp') || f === 'pilune.mp4';
mkdirSync(join(out, 'media')); for (const f of readdirSync(join(root, 'docs/media')).filter(used)) cpSync(join(root, 'docs/media', f), join(out, 'media', f));
for (const d of ['demo', 'stills']) cpSync(join(root, 'site', d), join(out, d), { recursive: true });
for (const f of ['pilune.svg', 'hanken-grotesk-latin.woff2', 'hanken-grotesk-vietnamese.woff2', 'cole.webp', 'agapanthus.webp', 'bierstadt.webp', 'pourville.webp']) cpSync(join(root, 'docs/mockup/assets', f), join(out, f));
for (const f of ['style.css', 'site.js', 'card.png']) try { cpSync(join(root, 'site', f), join(out, f)); } catch (e) { if (f !== 'card.png') throw e; }
writeFileSync(join(out, '.nojekyll'), '');
console.log(`Built ${out}`);
