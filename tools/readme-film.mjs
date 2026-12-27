// Dựng các đoạn phim ngắn cho README từ khung của bộ vẽ. Cần Node 22 trở lên và Chrome hoặc Edge.
//   PILUNE_SCENES=<thư mục> cargo test -p pilune --test scenes -- --ignored readme::pictures::film readme::pictures::tools
//   node tools/readme-film.mjs <thư mục> [tên đoạn...]       ghi docs/media/<tên>.webp
//   node tools/readme-film.mjs <thư mục> --anh [tên đoạn...]  một tờ xem nhanh cho mỗi đoạn, ghi vào <thư mục>/xem/
import { spawn } from 'node:child_process';
import { createHash } from 'node:crypto';
import { existsSync, mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { dirname, join, resolve } from 'node:path';
import { fileURLToPath, pathToFileURL } from 'node:url';
import { inflateSync } from 'node:zlib';
import PHIM from './readme-film-scenes.mjs';

const goc = resolve(dirname(fileURLToPath(import.meta.url)), '..');
const [thuMuc, ...co] = process.argv.slice(2), anh = co.includes('--anh'), chon = co.filter(c => c !== '--anh');
if (!thuMuc) throw new Error('Thiếu thư mục chứa khung');
const url = f => pathToFileURL(resolve(f)).href, tranh = t => url(join(goc, `docs/mockup/assets/${t}.webp`));
const FPS = 20, RONG = 1200;

// Khung giống hệt nhau thì dùng chung một file, để thanh đứng yên không nhấp nháy khi đổi cảnh.
const goiTen = new Map(), dau = new Map();
const chung = f => { if (!goiTen.has(f)) { const h = createHash('sha1').update(readFileSync(join(thuMuc, f))).digest('hex'); if (!dau.has(h)) dau.set(h, f); goiTen.set(f, dau.get(h)); } return goiTen.get(f); };
const doc = new Map();
const canh = ten => {
  if (!doc.has(ten)) doc.set(ten, ten.split('+').flatMap(n => {
    const [t, x, y, z] = n.split('@').flatMap((p, i) => i ? p.split(',').map(Number) : [p]);
    return JSON.parse(readFileSync(join(thuMuc, `${t}.json`), 'utf8')).map(f => {
      const k = z || 1, r = q => q && (x === undefined ? q : [x + q[0] * k, y + q[1] * k, q[2] * k, q[3] * k]);
      const o = { ...f, file: chung(f.file), url: url(join(thuMuc, f.file)), rect: r(f.rect), from: r(f.from), hits: f.hits.map(([l, ...q]) => [l, ...r(q)]), radii: (f.radii || Array(4).fill(f.radius)).map(v => v * k) };
      if (/^(tm|s|f-set)-/.test(t)) Object.assign(o, { noi: 1, z: 6, id: 'cua-so', radii: Array(4).fill(12 * k) });
      if (/^term/.test(t)) Object.assign(o, { z: 0, from: [f.rect[0], -330, f.rect[2], f.rect[3]] });
      if (/^snap/.test(t)) Object.assign(o, { z: 9 });
      if (/^f-(switch|preview|below-preview)/.test(t) && f.rect[3] > 180) o.nho = 1;
      return o;
    });
  }));
  return doc.get(ten);
};
// [lúc, cảnh, nền?] và [lúc, đích, việc?], đích là [x, y] hoặc 'cảnh:nhãn nút'.
const soan = p => {
  const canhs = p.canh.map(([t, ten, nen = 'cole']) => ({ t, nen: tranh(nen), khung: canh(ten) }));
  const tro = (p.tro || []).map(([t, dich, v = '', o]) => {
    let x, y; if (Array.isArray(dich)) [x, y] = dich; else {
      const m = dich.split(":"), c = m[0], nhan = m[1], dx = m[2] ?? .5, h = canh(c).flatMap(f => f.hits).filter(h => h[0].trim().startsWith(nhan)).pop();
      if (!h) throw new Error(`Không thấy "${nhan}" trong ${c}`); [x, y] = [h[1] + h[3] * dx, h[2] + h[4] / 2];
    }
    return { t, x, y, bam: v === 'bam' || v === 'giu', giu: v === 'giu', keo: v === 'keo', o };
  });
  return { canh: canhs, tro, phim: p.phim, nhin: p.nhin || [0, 0, 1440], tranh: tranh('cole'), dai: p.dai, cao: p.cao || 750 };
};

const u24 = n => Buffer.from([n & 255, n >> 8 & 255, n >> 16 & 255]);
const khoi = (ten, d) => { const b = Buffer.alloc(8); b.write(ten); b.writeUInt32LE(d.length, 4); return Buffer.concat([b, d, Buffer.alloc(d.length & 1)]); };
const hinh = b => { for (let i = 12; i < b.length;) { const ten = b.toString('latin1', i, i + 4), n = b.readUInt32LE(i + 4); if (ten === 'VP8 ' || ten === 'VP8L') return khoi(ten, b.subarray(i + 8, i + 8 + n)); i += 8 + n + (n & 1); } throw new Error('Không thấy hình trong WebP'); };
// Mỗi khung chỉ mang phần đổi so với khung trước, nên ảnh nhẹ mà vẫn nét.
const ghep = (ks, w, h) => {
  const than = Buffer.concat([Buffer.from('WEBP'), khoi('VP8X', Buffer.concat([Buffer.from([2, 0, 0, 0]), u24(w - 1), u24(h - 1)])), khoi('ANIM', Buffer.alloc(6)),
    ...ks.map(k => khoi('ANMF', Buffer.concat([u24(k.x / 2), u24(k.y / 2), u24(k.w - 1), u24(k.h - 1), u24(k.ms), Buffer.from([2]), hinh(k.anh)])))]);
  const b = Buffer.alloc(8); b.write('RIFF'); b.writeUInt32LE(than.length, 4); return Buffer.concat([b, than]);
};
// Giải PNG 8 bit của Chrome thành điểm ảnh để so hai khung.
const png = b => {
  let i = 8, w, h, kenh; const d = [];
  while (i < b.length) { const n = b.readUInt32BE(i), t = b.toString('latin1', i + 4, i + 8), p = b.subarray(i + 8, i + 8 + n); if (t === 'IHDR') { w = p.readUInt32BE(0); h = p.readUInt32BE(4); kenh = p[9] === 6 ? 4 : 3; } if (t === 'IDAT') d.push(p); i += 12 + n; }
  const s = inflateSync(Buffer.concat(d)), dong = w * kenh, o = Buffer.alloc(dong * h);
  for (let y = 0, q = 0; y < h; y++) {
    const loc = s[q++], r = y * dong, tr = r - dong;
    for (let x = 0; x < dong; x++, q++) {
      const a = x >= kenh ? o[r + x - kenh] : 0, u = y ? o[tr + x] : 0; let v = s[q];
      if (loc === 1) v += a; else if (loc === 2) v += u; else if (loc === 3) v += a + u >> 1; else if (loc === 4) { const c = x >= kenh && y ? o[tr + x - kenh] : 0, pa = Math.abs(u - c), pb = Math.abs(a - c), pc = Math.abs(a + u - 2 * c); v += pa <= pb && pa <= pc ? a : pb <= pc ? u : c; }
      o[r + x] = v;
    }
  }
  return { o, w, h, kenh };
};
// Chrome vẽ lệch một hai mức màu giữa hai lần dù cảnh không đổi, nên lệch nhỏ thì bỏ qua.
const LECH = 4;
// `a` là hình đang hiện, được chép thêm phần vừa đổi, nên phần bỏ qua không cộng dồn.
const doi = (a, b) => {
  const { w, h, kenh } = b, dong = w * kenh; let x0 = dong, x1 = -1, y0 = -1, y1 = 0;
  for (let y = 0; y < h; y++) {
    const r = y * dong; if (!a.o.compare(b.o, r, r + dong, r, r + dong)) continue;
    let dau = -1, cuoi = -1; for (let x = 0; x < dong; x++) if (Math.abs(a.o[r + x] - b.o[r + x]) > LECH) { if (dau < 0) dau = x; cuoi = x; }
    if (dau >= 0) { x0 = Math.min(x0, dau); x1 = Math.max(x1, cuoi); if (y0 < 0) y0 = y; y1 = y; }
  }
  if (y0 < 0) return null;
  const x = Math.floor(x0 / kenh / 2) * 2, y = Math.floor(y0 / 2) * 2, v = { x, y, w: Math.floor(x1 / kenh) + 1 - x, h: y1 + 1 - y };
  for (let q = y; q <= y1; q++) b.o.copy(a.o, q * dong + x * kenh, q * dong + x * kenh, q * dong + (x + v.w) * kenh);
  return v;
};

const trinhDuyet = [process.env.ProgramFiles, process.env['ProgramFiles(x86)'], process.env.LOCALAPPDATA].filter(Boolean)
  .flatMap(d => [join(d, 'Google/Chrome/Application/chrome.exe'), join(d, 'Microsoft/Edge/Application/msedge.exe')]).find(existsSync);
if (!trinhDuyet) throw new Error('Không thấy Chrome hoặc Edge');
const mau = readFileSync(join(goc, 'tools/readme-film.html'), 'utf8');
async function dung(ten) {
  const p = soan(PHIM[ten]), hoSo = mkdtempSync(join(tmpdir(), 'pilune-phim-')), trang = join(hoSo, 'trang.html');
  writeFileSync(trang, mau.replace('/*DOAN*/null', () => JSON.stringify(p)));
  const c = spawn(trinhDuyet, ['--headless=new', '--remote-debugging-port=0', `--user-data-dir=${hoSo}`, '--hide-scrollbars', '--force-color-profile=srgb', '--allow-file-access-from-files', '--no-first-run', 'about:blank'], { stdio: ['ignore', 'ignore', 'pipe'] });
  const ra = await new Promise((ok, loi) => { let s = ''; c.stderr.on('data', d => { s += d; const m = s.match(/ws:\/\/\S+/); if (m) ok(m[0]); }); c.on('exit', () => loi(new Error(s))); });
  const ws = new WebSocket(ra); await new Promise(ok => ws.onopen = ok); let so = 0; const cho = new Map();
  ws.onmessage = e => { const m = JSON.parse(e.data), q = cho.get(m.id); if (q) { cho.delete(m.id); m.error ? q[1](new Error(m.error.message)) : q[0](m.result); } };
  const goi = (method, params = {}, sessionId) => new Promise((ok, loi) => { cho.set(++so, [ok, loi]); ws.send(JSON.stringify({ id: so, method, params, sessionId })); });
  const { targetId } = await goi('Target.createTarget', { url: 'about:blank' }), { sessionId } = await goi('Target.attachToTarget', { targetId, flatten: true }), g = (m, q) => goi(m, q, sessionId);
  const js = async x => { const r = await g('Runtime.evaluate', { expression: x, awaitPromise: true, returnByValue: true }); if (r.exceptionDetails) throw new Error(r.exceptionDetails.exception?.description); return r.result.value; };
  const chup = async (format, clip, quality) => Buffer.from((await g('Page.captureScreenshot', { format, quality, optimizeForSpeed: format === 'png', clip: { ...clip, scale: 1 } })).data, 'base64');
  try {
    await g('Emulation.setDeviceMetricsOverride', { width: RONG, height: p.cao, deviceScaleFactor: 1, mobile: false });
    await g('Page.enable'); await g('Page.navigate', { url: url(trang) });
    for (let i = 0; i < 300 && !await js('window.READY||window.ERR').catch(() => 0); i++) await new Promise(r => setTimeout(r, 100));
    const loi = await js('window.ERR'); if (loi) throw new Error(loi);
    const ve = t => js(`render(${t});new Promise(r=>requestAnimationFrame(()=>requestAnimationFrame(()=>r(1))))`), ca = { x: 0, y: 0, width: RONG, height: p.cao };
    if (anh) {
      mkdirSync(join(thuMuc, 'xem'), { recursive: true }); const n = 16;
      for (let i = 0; i < n; i++) { await ve(p.dai * (i + .5) / n); writeFileSync(join(thuMuc, 'xem', `${ten}-${String(i).padStart(2, '0')}.webp`), await chup('webp', ca, 70)); }
      return console.log(ten, 'đã chụp để xem');
    }
    const ks = []; let hien;
    for (let i = 0, n = Math.round(p.dai * FPS); i < n; i++) {
      await ve(i / FPS); const nay = png(await chup('png', ca)), v = hien ? doi(hien, nay) : { x: 0, y: 0, w: RONG, h: p.cao }; hien ??= nay;
      if (!v) { ks.at(-1).ms += 1000 / FPS; continue; }
      ks.push({ ...v, ms: 1000 / FPS, anh: await chup('webp', { x: v.x, y: v.y, width: v.w, height: v.h }, 80) });
    }
    const f = ghep(ks, RONG, p.cao); writeFileSync(join(goc, `docs/media/${ten}.webp`), f);
    console.log(ten, `${p.dai} giây, ${ks.length} khung, ${Math.round(f.length / 1024)} KB`);
  } finally { await goi('Browser.close').catch(() => {}); await new Promise(ok => c.exitCode === null ? c.on('exit', ok) : ok()); try { rmSync(hoSo, { recursive: true, force: true, maxRetries: 20, retryDelay: 200 }); } catch { /* Chrome chưa nhả hồ sơ tạm, Windows tự dọn sau. */ } }
}
const viec = Object.keys(PHIM).filter(t => !chon.length || chon.includes(t));
// Bốn trình duyệt chạy cùng lúc.
await Promise.all(Array.from({ length: 4 }, async () => { while (viec.length) { const t = viec.shift(); try { await dung(t); } catch (e) { console.error(t, e.message); process.exitCode = 1; } } }));
