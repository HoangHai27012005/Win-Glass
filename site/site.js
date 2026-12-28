const $ = (s, e = document) => e.querySelector(s), $$ = (s, e = document) => [...e.querySelectorAll(s)], up = document.body.dataset.up;
const still = matchMedia('(prefers-reduced-motion: reduce)');
document.documentElement.classList.add('js');

// Before the repository is public and has a release, links to it would lead nowhere.
const REPO = 'https://api.github.com/repos/JunnDung/pilune';
fetch(`${REPO}/releases/latest`).then(async r => {
  if (r.ok) { const file = (await r.json()).assets.find(a => a.name === 'Pilune-Setup.exe'); if (file) $$('.get').forEach(a => a.href = file.browser_download_url); return; }
  if (r.status !== 404) return;
  $$('.get').forEach(a => a.hidden = true); $$('.soon').forEach(a => a.hidden = false);
  if ((await fetch(REPO)).status === 404) { $$('.repo').forEach(a => a.hidden = true); $$('.closed').forEach(a => a.hidden = false); }
}).catch(() => {});

// The section pill.
const pill = $('.pill');
if (pill) {
  const island = $('.island'), now = $('.now'), first = now.textContent;
  const open = v => { pill.setAttribute('aria-expanded', v); island.classList.toggle('open', v); };
  pill.onclick = () => open(pill.getAttribute('aria-expanded') !== 'true');
  $('#menu').onclick = () => open(false);
  addEventListener('keydown', e => { if (e.key === 'Escape' && island.classList.contains('open')) { open(false); pill.focus(); } });
  addEventListener('pointerdown', e => { if (!island.contains(e.target)) open(false); });
  const seen = new Set(), watch = new IntersectionObserver(es => {
    es.forEach(e => e.isIntersecting ? seen.add(e.target) : seen.delete(e.target));
    const s = [...seen].pop()?.dataset.name || first; if (now.textContent !== s) { now.textContent = s; if (!still.matches) now.animate({ opacity: [0, 1], filter: ['blur(4px)', 'blur(0)'] }, 260); }
  }, { rootMargin: '-45% 0px -50%' });
  $$('[data-name]').forEach(s => watch.observe(s));
}

// Feature tabs.
for (const list of $$('.tabs')) {
  const tabs = $$('[role=tab]', list), pick = (tab, focus) => {
    tabs.forEach(b => { const on = b === tab; b.setAttribute('aria-selected', on); b.tabIndex = on ? 0 : -1; document.getElementById(b.getAttribute('aria-controls')).hidden = !on; });
    if (focus) tab.focus(); const box = tab.offsetLeft - list.clientWidth / 2 + tab.offsetWidth / 2; if (list.scrollWidth > list.clientWidth) list.scrollTo({ left: box, behavior: 'smooth' });
  };
  list.onclick = e => { const b = e.target.closest('[role=tab]'); if (b) pick(b); };
  list.onkeydown = e => { const d = { ArrowDown: 1, ArrowRight: 1, ArrowUp: -1, ArrowLeft: -1 }[e.key]; if (!d) return; e.preventDefault(); pick(tabs[(tabs.indexOf(document.activeElement) + d + tabs.length) % tabs.length], true); };
  list.pick = pick; pick(tabs[0]);
}
const reveal = () => {
  const el = location.hash && document.getElementById(decodeURIComponent(location.hash.slice(1))); if (!el) return;
  if (el.matches('[role=tabpanel]')) { const tab = document.getElementById(el.getAttribute('aria-labelledby')); tab.parentElement.pick(tab); }
  if (el.matches('details')) el.open = true; el.scrollIntoView();
};
addEventListener('hashchange', reveal); reveal();

// Copy the restore command.
$$('.code button').forEach(b => b.onclick = async () => { await navigator.clipboard.writeText($('code', b.parentElement).textContent); const t = b.textContent; b.textContent = b.dataset.done; setTimeout(() => b.textContent = t, 1600); });

// The film.
const film = $('.film');
if (film) {
  const video = $('video', film); $('.watch').onclick = () => { film.showModal(); video.play().catch(() => {}); };
  film.onclose = () => video.pause(); film.onclick = e => { if (e.target === film) film.close(); };
}

// The desktop: real frames, one element per Pilune window, so a panel grows out of the pill like in the app.
const stage = $('.stage');
if (stage) {
  const desk = $('.desk'), scenes = await (await fetch(`${up}demo/scenes.json`)).json(), layers = new Map(), chips = $$('[data-scene]'), looks = $('.looks'), play = $('.playing');
  const PILL = ['rest', 'notice', 'reply', 'volume', 'home', 'download', 'agent', 'start', 'focus'], LOOKS = { home: ['Schroon Mountain', 'cole', '#dd9f7e'], agapanthus: ['Water Lilies', 'agapanthus', '#b9a6e3'], bierstadt: ['Mount Starr King', 'bierstadt', '#c9b98d'], pourville: ['Pourville', 'pourville', '#8fc4d6'], tide: ['Deep Tide', 'pourville', '#5fb9c9'], vampire: ['Vampire', 'pourville', '#e0647c'], glacier: ['Glacier', 'pourville', '#9ccbe8'], sage: ['Sage', 'pourville', '#a9c49a'] };
  const walls = {}; let step = 0, timer, auto = !still.matches, visible = false, scene = 'pill', focus = 720;
  const wall = name => {
    if (!walls[name]) { const d = document.createElement('div'); d.className = 'wall'; d.style.backgroundImage = `url(${up}${name}.webp)`; desk.prepend(d); walls[name] = d; }
    requestAnimationFrame(() => { for (const n in walls) walls[n].classList.toggle('on', n === name); });
    $('.glow').style.backgroundImage = `url(${up}${name}.webp)`;
  };
  const fit = () => {
    const w = stage.clientWidth, view = w < 700 ? 520 : 1440, k = w / view, x = Math.min(Math.max(focus - view / 2, 0), 1440 - view);
    stage.style.setProperty('--k', k); desk.style.transform = `scale(${k}) translateX(${-x}px)`;
  };
  const show = name => {
    const list = scenes[name], keep = new Set(list.map(f => f.i));
    for (const [id, el] of layers) if (!keep.has(id)) { layers.delete(id); el.classList.add('out'); setTimeout(() => el.remove(), 260); }
    list.forEach((f, n) => {
      let el = layers.get(f.i); const fresh = !el, [x, y, w, h] = f.r;
      if (fresh) { el = document.createElement('div'); el.className = 'layer in'; layers.set(f.i, el); desk.append(el); }
      Object.assign(el.style, { left: `${x}px`, top: `${y}px`, width: `${w}px`, height: `${h}px`, borderRadius: `${f.q}px`, zIndex: (f.z || 0) * 20 + n + 1 }); el.classList.toggle('big', h > 60 && f.q > 0);
      if (el.file !== f.f) {
        el.file = f.f; const img = new Image(w, h); img.alt = ''; img.style.marginLeft = `${-w / 2}px`; img.src = `${up}demo/${f.f}.webp`;
        img.decode().catch(() => {}).then(() => { if (el.file !== f.f) return; const old = [...el.children]; el.append(img); requestAnimationFrame(() => requestAnimationFrame(() => img.classList.add('on'))); setTimeout(() => old.forEach(o => o.remove()), 240); });
      }
      if (fresh) requestAnimationFrame(() => requestAnimationFrame(() => el.classList.remove('in')));
    });
    const main = list.reduce((a, b) => b.r[3] > a.r[3] ? b : a); focus = main.r[3] > 60 ? main.r[0] + main.r[2] / 2 : 720; fit();
  };
  const run = () => { clearInterval(timer); if (auto && visible && scene === 'pill') timer = setInterval(() => show(PILL[step = (step + 1) % PILL.length]), 2300); };
  const look = name => { const [, back, accent] = LOOKS[name]; wall(back); document.documentElement.style.setProperty('--accent', accent); $$('button', looks).forEach(b => b.setAttribute('aria-pressed', b.dataset.look === name)); };
  const go = name => {
    scene = name; chips.forEach(b => b.setAttribute('aria-pressed', b.dataset.scene === name)); looks.hidden = name !== 'themes'; play.hidden = name !== 'pill';
    if (name !== 'themes') look('home');
    if (name === 'pill') show(PILL[step = still.matches ? 4 : 0]); else if (name === 'themes') { look('tide'); show('tide'); } else show(name); run();
  };
  for (const [id, [title, , accent]] of Object.entries(LOOKS)) { const b = document.createElement('button'); b.dataset.look = id; b.textContent = title; b.style.setProperty('--dot', accent); b.onclick = () => { look(id); show(id); }; looks.append(b); }
  chips.forEach(b => b.onclick = () => go(b.dataset.scene));
  const label = () => play.textContent = auto ? play.dataset.pause : play.dataset.play; play.onclick = () => { auto = !auto; label(); run(); }; label();
  new IntersectionObserver(([e]) => { visible = e.isIntersecting; run(); }).observe(stage); new ResizeObserver(fit).observe(stage); go('pill');
}
