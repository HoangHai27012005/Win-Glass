// Ghép ảnh cho README từ khung do bộ vẽ của Pilune xuất ra. Cần Node 22 trở lên và Chrome hoặc Edge.
//   PILUNE_SCENES=<thư mục> cargo test -p pilune --test scenes -- --ignored readme
//   node tools/readme-stills.mjs <thư mục> [tên ảnh...]      ghi vào docs/media/
//   node tools/readme-stills.mjs <thư mục> --bia          tách khung của bìa động, chạy giữa hai lượt cargo test
//   node tools/readme-stills.mjs <thư mục> --tam=w-          một tờ xem nhanh mọi khung có tên bắt đầu bằng w-
import { spawn } from 'node:child_process';
import { existsSync, mkdirSync, mkdtempSync, readFileSync, readdirSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { dirname, join, resolve } from 'node:path';
import { fileURLToPath, pathToFileURL } from 'node:url';

const goc = resolve(dirname(fileURLToPath(import.meta.url)), '..');
const [thuMuc, ...chon] = process.argv.slice(2);
if (!thuMuc) throw new Error('Thiếu thư mục chứa khung');
const url = f => pathToFileURL(resolve(f)).href;
const tranh = t => url(join(goc, `docs/mockup/assets/${t}.webp`));

// Một cảnh là nhiều khung, giữ đúng vị trí tương đối như trên màn hình.
const canh = ten => JSON.parse(readFileSync(join(thuMuc, `${ten}.json`), 'utf8'));
const khung = (f, x, y) => `<img class="k" src="${url(join(thuMuc, f.file))}" ${f.rect[3] < 60 ? ' data-thanh' : ''} style="left:${f.rect[0] - x}px;top:${f.rect[1] - y}px;width:${f.rect[2]}px;height:${f.rect[3]}px;border-radius:${f.radius}px">`;
const the = (ten, rong) => {
  const fs = canh(ten), x = Math.min(...fs.map(f => f.rect[0])), y = Math.min(...fs.map(f => f.rect[1]));
  const w = Math.max(...fs.map(f => f.rect[0] + f.rect[2])) - x, h = Math.max(...fs.map(f => f.rect[1] + f.rect[3])) - y, z = rong ? rong / w : 1;
  return { h: h * z, html: `<div class="the" style="width:${w * z}px;height:${h * z}px"><div style="zoom:${z};position:relative">${fs.map(f => khung(f, x, y)).join('')}</div></div>` };
};
// Xếp gạch: thẻ cao vào trước, thẻ sau vào cột đang ngắn nhất, để đáy các cột gần bằng nhau.
const cot = (ten, so, rong, ho) => {
  const c = Array.from({ length: so }, () => ({ h: 0, html: '' }));
  for (const o of ten.map(t => the(t, rong)).sort((a, b) => b.h - a.h)) { const k = c.reduce((a, b) => b.h < a.h - 1 ? b : a); k.h += o.h + ho; k.html += o.html; }
  return `<div class="cot" style="gap:${ho}px">${c.map(x => `<div style="gap:${ho}px">${x.html}</div>`).join('')}</div>`;
};
const manHinh = (ten, nen = 'cole') => `<div class="man" style="background-image:url(${tranh(nen)})">${[ten].flat().flatMap(canh).map(f => khung(f, 0, 0)).join('')}</div>`;

export const moi = pre => readdirSync(thuMuc).filter(f => f.startsWith(pre) && f.endsWith('.json')).map(f => f.slice(0, -5));
const ANH = await import('./readme-stills-layout.mjs').then(m => m.default({ the, cot, manHinh, moi, tranh, canh }));

const trinhDuyet = [process.env.ProgramFiles, process.env['ProgramFiles(x86)'], process.env.LOCALAPPDATA].filter(Boolean)
  .flatMap(d => [join(d, 'Google/Chrome/Application/chrome.exe'), join(d, 'Microsoft/Edge/Application/msedge.exe')]).find(existsSync);
if (!trinhDuyet) throw new Error('Không thấy Chrome hoặc Edge');
const hoSo = mkdtempSync(join(tmpdir(), 'pilune-readme-'));
const p = spawn(trinhDuyet, ['--headless=new', '--remote-debugging-port=0', `--user-data-dir=${hoSo}`, '--hide-scrollbars', '--force-color-profile=srgb', '--allow-file-access-from-files', '--no-first-run', 'about:blank'], { stdio: ['ignore', 'ignore', 'pipe'] });
const wsUrl = await new Promise((ok, loi) => { let s = ''; p.stderr.on('data', d => { s += d; const m = s.match(/ws:\/\/\S+/); if (m) ok(m[0]); }); p.on('exit', () => loi(new Error(s))); });
const ws = new WebSocket(wsUrl); await new Promise(ok => ws.onopen = ok);
let so = 0; const cho = new Map();
ws.onmessage = e => { const m = JSON.parse(e.data), c = cho.get(m.id); if (c) { cho.delete(m.id); m.error ? c[1](new Error(m.error.message)) : c[0](m.result); } };
const goi = (method, params = {}, sessionId) => new Promise((ok, loi) => { cho.set(++so, [ok, loi]); ws.send(JSON.stringify({ id: so, method, params, sessionId })); });

const CSS = `*{box-sizing:border-box;margin:0}body{width:max-content;font:500 20px "Segoe UI Variable Display","Segoe UI",sans-serif;color:#fff}
.k{position:absolute;display:block;box-shadow:0 10px 28px #0006,0 0 0 .5px #ffffff1f}.k[data-thanh]{box-shadow:none;filter:drop-shadow(0 3px 7px #0007)}.the{flex:none}
.cot{display:flex;align-items:flex-start}.cot>div{display:flex;flex-direction:column}
.man{position:relative;width:1440px;height:900px;overflow:hidden;background-size:cover;background-position:center}
.nen{padding:40px;background:#17130f}`;
const chup = async (ten, html, ti, ra, net = 86) => {
  const file = join(hoSo, `${ten}.html`);
  writeFileSync(file, `<!doctype html><meta charset="utf-8"><style>${CSS}</style>${html}`);
  const { targetId } = await goi('Target.createTarget', { url: 'about:blank' });
  const { sessionId } = await goi('Target.attachToTarget', { targetId, flatten: true });
  const g = (m, q) => goi(m, q, sessionId), js = async bt => (await g('Runtime.evaluate', { expression: bt, awaitPromise: true, returnByValue: true })).result.value;
  await g('Page.enable');
  await g('Page.navigate', { url: url(file) });
  const [w, h] = await js(`new Promise(ok=>{const t=()=>document.readyState=='complete'&&document.body?.firstElementChild?Promise.all([...document.images].map(i=>i.decode())).then(()=>{const r=document.body.firstElementChild.getBoundingClientRect();ok([Math.ceil(r.width),Math.ceil(r.height)])}):setTimeout(t,30);t()})`);
  await g('Emulation.setDeviceMetricsOverride', { width: w, height: h, deviceScaleFactor: ti, mobile: false });
  const { data } = await g('Page.captureScreenshot', { format: ra.endsWith('.png') ? 'png' : 'webp', quality: net, clip: { x: 0, y: 0, width: w, height: h, scale: 1 }, captureBeyondViewport: true });
  writeFileSync(ra, Buffer.from(data, 'base64'));
  if (net === 86) console.log(ten, `${Math.round(w * ti)}x${Math.round(h * ti)}`, `${Math.round(data.length * .75 / 1024)} KB`);
  await goi('Target.closeTarget', { targetId });
};
const FPS = 15;
if (chon.includes('--bia')) {
  // Chrome giải mã video, mỗi khung lưu thành một ảnh để bài thử dùng làm bìa.
  mkdirSync(join(thuMuc, 'bia'), { recursive: true });
  const file = join(hoSo, 'bia.html');
  writeFileSync(file, `<!doctype html><video muted src="${url(join(thuMuc, 'bia.mp4'))}"></video>`);
  const { targetId } = await goi('Target.createTarget', { url: url(file) });
  const { sessionId } = await goi('Target.attachToTarget', { targetId, flatten: true });
  const js = async bt => { const r = await goi('Runtime.evaluate', { expression: bt, awaitPromise: true, returnByValue: true }, sessionId); if (r.exceptionDetails) throw new Error(JSON.stringify(r.exceptionDetails)); return r.result.value; };
  const [dai, w, h] = await js(`(async()=>{while(!(document.querySelector('video')?.readyState>1))await new Promise(r=>setTimeout(r,30));const v=document.querySelector('video');return [v.duration,v.videoWidth,v.videoHeight]})()`);
  const soKhung = Math.floor(dai * FPS);
  for (let i = 0; i < soKhung; i++) {
    const du = await js(`(async()=>{const v=document.querySelector('video');await new Promise(r=>{v.onseeked=r;v.currentTime=${i / FPS + .001}});const c=document.createElement('canvas');c.width=v.videoWidth;c.height=v.videoHeight;c.getContext('2d').drawImage(v,0,0);return c.toDataURL('image/jpeg',.92)})()`);
    writeFileSync(join(thuMuc, 'bia', `${String(i).padStart(3, '0')}.jpg`), Buffer.from(du.split(',')[1], 'base64'));
  }
  console.log(`bìa động ${w}x${h}, ${dai.toFixed(1)} giây, ${soKhung} khung`);
  await goi('Browser.close').catch(() => {});
  process.exit();
}
// Ghép nhiều ảnh WebP tĩnh thành một ảnh động, theo cấu trúc RIFF của WebP.
const ghepDong = (anh, w, h) => {
  const u24 = n => Buffer.from([n & 255, n >> 8 & 255, n >> 16 & 255]);
  const khoi = (ten, d) => { const dau = Buffer.alloc(8); dau.write(ten); dau.writeUInt32LE(d.length, 4); return Buffer.concat([dau, d, Buffer.alloc(d.length & 1)]); };
  const hinh = b => { for (let i = 12; i < b.length;) { const ten = b.toString('latin1', i, i + 4), n = b.readUInt32LE(i + 4); if (ten === 'VP8 ' || ten === 'VP8L') return khoi(ten, b.subarray(i + 8, i + 8 + n)); i += 8 + n + (n & 1); } throw new Error('Không thấy hình trong WebP'); };
  const than = Buffer.concat([Buffer.from('WEBP'), khoi('VP8X', Buffer.concat([Buffer.from([2, 0, 0, 0]), u24(w - 1), u24(h - 1)])), khoi('ANIM', Buffer.alloc(6)),
    ...anh.map((b, i) => khoi('ANMF', Buffer.concat([u24(0), u24(0), u24(w - 1), u24(h - 1), u24(Math.round((i + 1) * 1000 / FPS) - Math.round(i * 1000 / FPS)), Buffer.from([2]), hinh(b)])))]);
  const dau = Buffer.alloc(8); dau.write('RIFF'); dau.writeUInt32LE(than.length, 4);
  return Buffer.concat([dau, than]);
};
const tam = chon.find(a => a.startsWith('--tam='))?.slice(6);
const viec = tam ? [[`tam-${tam}`, `<div class="nen">${cot(moi(tam), tam == 'd-' || tam == 's-' ? 4 : 6, tam == 'd-' || tam == 's-' ? 700 : 400, 16)}</div>`, .6, join(thuMuc, `../tam-${tam}.png`)]]
  : Object.entries(ANH).filter(([t]) => !chon.length || chon.includes(t)).map(([t, [html, ti]]) => [t, html, ti, join(goc, `docs/media/${t}.webp`)]);
const dong = viec.filter(v => Array.isArray(v[1]));
await Promise.all(viec.filter(v => !dong.includes(v)).map(v => chup(...v)));
for (const [ten, trang, ti, ra] of dong) {
  const tep = trang.map((_, i) => join(hoSo, `${ten}-${i}.webp`));
  for (let i = 0; i < trang.length; i += 6) await Promise.all(trang.slice(i, i + 6).map((html, k) => chup(`${ten}-${i + k}`, html, ti, tep[i + k], 72)));
  const anh = tep.map(f => readFileSync(f));
  writeFileSync(ra, ghepDong(anh, 960, 600));
  console.log(ten, `${anh.length} khung`, `${Math.round(readFileSync(ra).length / 1024)} KB`);
}
await goi('Browser.close').catch(() => {});
await new Promise(ok => p.exitCode === null ? p.on('exit', ok) : ok());
rmSync(hoSo, { recursive: true, force: true, maxRetries: 10, retryDelay: 200 });
