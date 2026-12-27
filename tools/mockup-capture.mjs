// Chụp mockup làm ảnh mẫu và xuất icon cho bộ vẽ. Cần Node 22 trở lên và Chrome hoặc Edge.
//   node tools/mockup-capture.mjs            chụp mọi trạng thái vào docs/mockup/reference/
//   node tools/mockup-capture.mjs viec bao   chỉ chụp các trạng thái này
//   node tools/mockup-capture.mjs --logo     xuất crates/app/pilune.res và crates/clean/pilune-clean.res: icon và tên của file chạy
//   node tools/mockup-capture.mjs --icon     xuất crates/ui/src/icons.rs và crates/ui/assets/icon-color.bin
import { spawn } from 'node:child_process';
import { existsSync, mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join, resolve, dirname } from 'node:path';
import { fileURLToPath, pathToFileURL } from 'node:url';
import { inflateSync } from 'node:zlib';

const goc = resolve(dirname(fileURLToPath(import.meta.url)), '..');
const trang = pathToFileURL(join(goc, 'docs/mockup/index.html')).href;
const args = process.argv.slice(2), laIcon = args.includes('--icon'), laLogo = args.includes('--logo'), chon = args.filter(a => !a.startsWith('--'));
const trinhDuyet = [process.env.ProgramFiles, process.env['ProgramFiles(x86)'], process.env.LOCALAPPDATA].filter(Boolean)
  .flatMap(d => [join(d, 'Google/Chrome/Application/chrome.exe'), join(d, 'Microsoft/Edge/Application/msedge.exe')]).find(existsSync);
if (!trinhDuyet) throw new Error('Không thấy Chrome hoặc Edge');

const hoSo = mkdtempSync(join(tmpdir(), 'pilune-mau-'));
const p = spawn(trinhDuyet, ['--headless=new', '--remote-debugging-port=0', `--user-data-dir=${hoSo}`, '--hide-scrollbars', '--force-prefers-reduced-motion',
  '--force-color-profile=srgb', '--allow-file-access-from-files', '--no-first-run', 'about:blank'], { stdio: ['ignore', 'ignore', 'pipe'] });
const wsUrl = await new Promise((ok, loi) => { let s = ''; p.stderr.on('data', d => { s += d; const m = s.match(/ws:\/\/\S+/); if (m) ok(m[0]); }); p.on('exit', () => loi(new Error(s))); });
const ws = new WebSocket(wsUrl); await new Promise(ok => ws.onopen = ok);
let so = 0; const cho = new Map();
ws.onmessage = e => { const m = JSON.parse(e.data); if (m.id) { const c = cho.get(m.id); cho.delete(m.id); m.error ? c[1](new Error(m.error.message)) : c[0](m.result); } };
const goi = (method, params = {}, sessionId) => new Promise((ok, loi) => { cho.set(++so, [ok, loi]); ws.send(JSON.stringify({ id: so, method, params, sessionId })); });
const moTrang = async (rong, cao, ti = 1) => {
  const { targetId } = await goi('Target.createTarget', { url: 'about:blank' });
  const { sessionId } = await goi('Target.attachToTarget', { targetId, flatten: true });
  const g = (m, q) => goi(m, q, sessionId);
  await g('Emulation.setDeviceMetricsOverride', { width: rong, height: cao, deviceScaleFactor: ti, mobile: false });
  await g('Page.enable');
  const js = async bt => { const r = await g('Runtime.evaluate', { expression: bt, awaitPromise: true, returnByValue: true }); if (r.exceptionDetails) throw new Error(r.exceptionDetails.exception?.description || r.exceptionDetails.text); return r.result.value; };
  await g('Page.navigate', { url: trang });
  await js(`new Promise(ok=>{const t=()=>document.readyState=='complete'&&window.D1?document.fonts.ready.then(ok):setTimeout(t,30);t()})`).catch(async () => { await new Promise(r => setTimeout(r, 400)); await js('document.fonts.ready.then(()=>1)'); });
  return { g, js };
};

// Mô tả từng phần tử đang thấy: vị trí tính từ góc trái trên của khung chụp.
const DO = `(chon)=>{const goc=document.querySelector(chon),z=goc.getBoundingClientRect(),ra=[];
const di=e=>{const c=getComputedStyle(e),r=e.getBoundingClientRect();if(c.display=='none'||c.visibility=='hidden'||+c.opacity==0||(!r.width&&!r.height))return;
const chu=[...e.childNodes].filter(n=>n.nodeType==3&&n.data.trim()).map(n=>n.data.trim()).join(' '),o={lop:e.getAttribute('class')||e.tagName.toLowerCase(),x:+(r.x-z.x).toFixed(2),y:+(r.y-z.y).toFixed(2),w:+r.width.toFixed(2),h:+r.height.toFixed(2)};
if(chu)Object.assign(o,{chu,co:parseFloat(c.fontSize),dam:+c.fontWeight,mau:c.color},c.letterSpacing!='normal'?{gian:parseFloat(c.letterSpacing)}:{});
if(c.backgroundColor!='rgba(0, 0, 0, 0)')o.nen=c.backgroundColor;if(c.backgroundImage.startsWith('linear'))o.chuyen=c.backgroundImage;if(parseFloat(c.borderRadius))o.bo=c.borderRadius;if(e.matches('i.m')){o.mau=c.backgroundColor;delete o.nen}
ra.push(o);if(e.tagName!='svg')for(const x of e.children)di(x)};di(goc);return{rong:+z.width.toFixed(2),cao:+z.height.toFixed(2),phan:ra}}`;

// File names of the reference images, by group and state in the prototype.
const NAMES = {"bang-agent":"panel-agent","bang-bao":"panel-notices","bang-dat":"panel-timer-set","bang-dem":"panel-timer-running","bang-nha":"panel-home","bang-nhagio":"panel-home-timer","bang-nhaimlang":"panel-home-muted","bang-tap":"panel-focus","bang-tap-focus":"panel-focus-running","bang-viec":"panel-todos","bang-viec-focus":"panel-todos-typing","bang3-code":"panel3-code","bang3-cong":"panel3-ports","bang3-gan":"panel3-hooks","bang3-may":"panel3-sites","bang3-nha":"panel3-home","cc-am":"cc-sound","cc-chinh":"cc-main","cc-man":"cc-display","pill-cauhinh":"pill-config","pill-hetgio":"pill-times-up","pill-hoi":"pill-question","pill-loi":"pill-error","pill-xong":"pill-finished","start-duan":"start-project","start-gio":"start-timer","start-khong":"start-empty","start-nha":"start-home","start-tatca":"start-all","start-tinh":"start-math","thanh-clock":"bar-clock","thanh-clock-notch":"bar-clock-notch","thanh-music":"bar-music","thanh-music-notch":"bar-music-notch","thanh3-music":"bar3-music","the-ai":"card-ai","the-cuaso":"card-windows","the-menuapp":"menu-app","the-menupill":"menu-pill","the-pc-clean":"card-pc-clean","the-pc-cpu":"card-pc-cpu","the-pc-gpu":"card-pc-gpu","the-pc-ram":"card-pc-ram","the-tray":"card-tray","the3-ai-token":"card3-ai-tokens","the3-github":"card3-github","the3-repo":"card3-repo","the3-walls":"card3-walls"};
const chup = async () => {
  const ra = join(goc, 'docs/mockup/reference'); mkdirSync(ra, { recursive: true });
  const { g, js } = await moTrang(1920 + 48, 1300);
  await js(`document.querySelector('.page').style.maxWidth='none';document.querySelector('#stage').style.width='1920px';fit()`);
  const ten = await js('({...D1.ten,...D2.ten,...D3.ten})'), viec = [];
  for (const [nhom, ds] of Object.entries(ten)) for (const t of ds) { viec.push([nhom, t, 'float']); if (nhom == 'thanh') viec.push([nhom, t, 'notch']); }
  let n = 0;
  for (const [nhom, t, dang] of viec) {
    const raw = `${nhom}-${t.replace('/', '-')}${dang == 'notch' ? '-notch' : ''}`, file = NAMES[raw] ?? raw;
    if (chon.length && !chon.includes(t) && !chon.includes(file)) continue;
    const sel = await js(`[D1,D2,D3].find(d=>d.ten[${JSON.stringify(nhom)}]).mo(${JSON.stringify(nhom)},${JSON.stringify(t)},${JSON.stringify(dang)})`);
    await js('new Promise(r=>setTimeout(r,260))');
    // Ẩn hình nền để ảnh mẫu chỉ còn phần Pilune vẽ, trên nền xám đều.
    await js(`document.querySelectorAll('#desk .bg').forEach(e=>e.style.visibility='hidden');document.querySelector('#desk').style.background='#808080'`);
    const o = await js(`(${DO})(${JSON.stringify(sel)})`);
    const r = await js(`(()=>{const r=document.querySelector(${JSON.stringify(sel)}).getBoundingClientRect(),d=document.querySelector('#desk').getBoundingClientRect();return ${nhom.startsWith('thanh')}?{x:d.x,y:d.y,width:1920,height:60}:{x:Math.floor(r.x)-24,y:Math.floor(r.y)-10,width:Math.ceil(r.width)+48,height:Math.ceil(r.height)+40}})()`);
    const { data } = await g('Page.captureScreenshot', { clip: { ...r, scale: 1 }, captureBeyondViewport: true });
    writeFileSync(join(ra, file + '.png'), Buffer.from(data, 'base64'));
    writeFileSync(join(ra, file + '.json'), '{"rong":' + o.rong + ',"cao":' + o.cao + ',"phan":[\n' + o.phan.map(x => JSON.stringify(x)).join(',\n') + '\n]}\n'); n++;
  }
  console.log(`Đã chụp ${n} trạng thái vào ${ra}`);
};

const CO = [16, 17, 19, 20, 22, 25, 28, 32, 40, 48, 64, 96];
const giaiPng = b => { // chỉ cần RGBA 8 bit không đan xen, đúng loại Chrome xuất ra
  let i = 8, w, h, loai; const kh = [];
  while (i < b.length) { const n = b.readUInt32BE(i), t = b.toString('latin1', i + 4, i + 8), d = b.subarray(i + 8, i + 8 + n); if (t == 'IHDR') { w = d.readUInt32BE(0); h = d.readUInt32BE(4); loai = d[9]; } if (t == 'IDAT') kh.push(d); i += 12 + n; }
  if (loai != 6) throw new Error('PNG không phải RGBA'); const s = inflateSync(Buffer.concat(kh)), k = w * 4, o = Buffer.alloc(k * h);
  for (let y = 0; y < h; y++) { const f = s[y * (k + 1)]; for (let x = 0; x < k; x++) { const v = s[y * (k + 1) + 1 + x], a = x > 3 ? o[y * k + x - 4] : 0, u = y ? o[(y - 1) * k + x] : 0, c = x > 3 && y ? o[(y - 1) * k + x - 4] : 0;
    const q = a + u - c, pa = Math.abs(q - a), pb = Math.abs(q - u), pc = Math.abs(q - c); o[y * k + x] = v + [0, a, u, (a + u) >> 1, pa <= pb && pa <= pc ? a : pb <= pc ? u : c][f]; } }
  return { w, h, o };
};
const icon = async () => {
  const css = readFileSync(join(goc, 'docs/mockup/assets/icons.css'), 'utf8'), svg = {};
  for (const m of css.matchAll(/\.([fkti]-[a-z0-9-]+)\{--i:url\("data:image\/svg\+xml,(.*?)"\)/g)) svg[m[1]] ??= decodeURIComponent(m[2]);
  const app = [...new Set([...css.matchAll(/\.((?:i-app|t)-[a-z0-9-]+)\{/g)].map(m => m[1]))].sort(), mau = [...Object.keys(svg).filter(n => n[0] != 'f' && !app.includes(n)).sort(), ...app], dac = [], khac = [];
  for (const n of Object.keys(svg).sort()) {
    const s = svg[n], net = /^i-(claude|github|openai|copilot|cursor|opencode|grok|ollama|rust)$/.test(n); if (n[0] != 'f' && !net) continue;
    if (/<(circle|rect|g[^>]*transform|ellipse|line|poly)/.test(s) || /<path[^>]*transform/.test(s)) { khac.push(n); continue; }
    const vb = +s.match(/viewBox=['"][\d.-]+ [\d.-]+ ([\d.]+)/)[1], net1 = [...s.matchAll(/ d=['"]([^'"]+)['"]/g)].map(x => x[1]), d = net1.join(' ');
    if (net1.slice(1).some(x => x[0] == 'm')) { khac.push(n); continue; }
    dac.push([n[0] == 'f' ? n : 'm' + n.slice(1), vb, d, /fill-rule=['"]evenodd/.test(s)]);
  }
  // npm install --no-save simple-icons@15.0.0
  const services = readFileSync(join(goc, 'crates/core/src/widget/services.rs'), 'utf8');
  for (const [, key, slug] of services.matchAll(/"(m-sub-([a-z0-9]+))"/g)) {
    const src = `simple-icons/icons/${slug}.svg`;
    const raw = readFileSync(join(goc, 'node_modules', src), 'utf8');
    dac.push([key, 24, raw.match(/<path d="([^"]+)"/)[1], raw.includes('fill-rule="evenodd"')]);
  }
  const { g, js } = await moTrang(1300, 900);
  await g('Emulation.setDefaultBackgroundColorOverride', { color: { r: 0, g: 0, b: 0, a: 0 } });
  // Icon của app khác chỉ dùng cho ảnh so sánh, nên nằm trong gói riêng, không vào file chạy.
  const kho = [[], []], muc = [], dai = [0, 0], la = n => +app.includes(n);
  await js(`document.head.insertAdjacentHTML('beforeend','<style>html,body{background:none!important;padding:0!important;margin:0!important}main{display:none}#kho{position:absolute;left:0;top:0;width:1200px}#kho i{position:absolute;display:block;margin:0}</style>');document.body.insertAdjacentHTML('beforeend','<div id="kho" class="pl"></div>')`);
  for (const c of CO) {
    const cot = Math.floor(1200 / c); await js(`document.querySelector('#kho').innerHTML=${JSON.stringify(mau)}.map((n,i)=>'<i class="c '+n+'" style="font-size:${c}px;left:'+(i%${cot})*${c}+'px;top:'+Math.floor(i/${cot})*${c}+'px"></i>').join('')`);
    await js('new Promise(r=>requestAnimationFrame(()=>requestAnimationFrame(r)))');
    const { data } = await g('Page.captureScreenshot', { clip: { x: 0, y: 0, width: cot * c, height: Math.ceil(mau.length / cot) * c, scale: 1 }, captureBeyondViewport: true });
    const a = giaiPng(Buffer.from(data, 'base64'));
    mau.forEach((n, i) => { const x0 = (i % cot) * c, y0 = Math.floor(i / cot) * c, b = Buffer.alloc(c * c * 4);
      for (let y = 0; y < c; y++) for (let x = 0; x < c; x++) { const s = ((y0 + y) * a.w + x0 + x) * 4, t = (y * c + x) * 4, al = a.o[s + 3]; for (let k = 0; k < 3; k++) b[t + k] = Math.round(a.o[s + 2 - k] * al / 255); b[t + 3] = al; }
      kho[la(n)].push(b); (muc[i] ??= []).push(dai[la(n)]); dai[la(n)] += b.length; });
  }
  const bang = k => mau.map((n, i) => [n, i]).filter(([n]) => la(n) == k).map(([n, i]) => `    ("${n}", [${muc[i].join(', ')}]),`).join('\n');
  mkdirSync(join(goc, 'crates/ui/assets'), { recursive: true });
  ['icon-color.bin', 'icon-app.bin'].forEach((t, k) => writeFileSync(join(goc, 'crates/ui/assets', t), Buffer.concat(kho[k])));
  writeFileSync(join(goc, 'crates/ui/src/icons.rs'), `//! Tạo bằng \`node tools/mockup-capture.mjs --icon\`. Đừng sửa tay.

pub type Sheet = &'static [(&'static str, [u32; ${CO.length}])];

/// Icon một màu: tên, cạnh khung vẽ, đường nét SVG, có dùng quy tắc chẵn lẻ không. Xếp theo tên.
#[rustfmt::skip]
pub static MONO: &[(&str, f32, &str, bool)] = &[
${dac.sort((a, b) => a[0] < b[0] ? -1 : 1).map(d => `    ("${d[0]}", ${d[1].toFixed(1)}, "${d[2].replace(/\s+/g, ' ')}", ${d[3]}),`).join('\n')}
];

/// Các cỡ đã vẽ sẵn, pixel.
pub const SIZES: [u32; ${CO.length}] = [${CO.join(', ')}];

/// Icon màu và logo: tên, rồi vị trí trong [\`PIXELS\`] theo từng cỡ của [\`SIZES\`]. Xếp theo tên.
#[rustfmt::skip]
pub static COLOR: Sheet = &[
${bang(0)}
];

/// BGRA nhân sẵn alpha.
pub static PIXELS: &[u8] = include_bytes!("../assets/icon-color.bin");

/// Icon của app khác, chỉ để dựng ảnh so với mockup. Khi chạy thật thì lấy icon từ chính app.
#[cfg(any(test, feature = "sample"))]
pub mod sample {
    use super::Sheet;
    #[rustfmt::skip]
    pub static COLOR: Sheet = &[
${bang(1)}
    ];
    pub static PIXELS: &[u8] = include_bytes!("../assets/icon-app.bin");
}
`);
  console.log(`${dac.length} icon một màu, ${mau.length - app.length} icon màu và ${app.length} icon app × ${CO.length} cỡ, ${(dai[0] / 1e6).toFixed(1)} MB${khac.length ? '. Không xuất được đường nét: ' + khac.join(' ') : ''}`);
};

// File .res của Windows: từng mục có đầu mục 32 byte, dài chẵn 4 byte. Trình liên kết của MSVC nhận thẳng.
const logo = async () => {
  const svg = readFileSync(join(goc, 'docs/mockup/assets/pilune.svg'), 'utf8'), { js } = await moTrang(300, 300);
  // Cỡ nhỏ thì phóng hình lên một chút cho rõ, vẫn giữ nền bo góc.
  const anh = await js(`(async()=>{const ra=[];for(const c of [16,20,24,32,40,48,64,128,256]){const i=new Image();i.src='data:image/svg+xml,'+encodeURIComponent(${JSON.stringify(svg)}.replace('d="M0 0h256v256H0z"/></svg>',c<40?'d="M0 0h256v256H0z" transform="translate(-15 -15) scale(1.12)"/></svg>':'d="M0 0h256v256H0z"/></svg>'));await i.decode();const k=document.createElement('canvas');k.width=k.height=c;k.getContext('2d').drawImage(i,0,0,c,c);ra.push([c,k.toDataURL('image/png').split(',')[1]])}return ra})()`);
  const day = b => Buffer.concat([b, Buffer.alloc(-b.length & 3)]), so16 = (...a) => { const b = Buffer.alloc(a.length * 2); a.forEach((v, i) => b.writeUInt16LE(v, i * 2)); return b; }, so32 = (...a) => { const b = Buffer.alloc(a.length * 4); a.forEach((v, i) => b.writeUInt32LE(v >>> 0, i * 4)); return b; };
  const muc = (loai, ten, d) => Buffer.concat([so32(d.length, 32), so16(0xffff, loai, 0xffff, ten), so32(0), so16(0x1010, loai == 16 ? 0x42a : 0), so32(0, 0), day(d)]);
  const hinh = anh.map(([, b]) => Buffer.from(b, 'base64')), nhom = Buffer.concat([so16(0, 1, anh.length), ...anh.map(([c], i) => Buffer.concat([Buffer.from([c & 255, c & 255, 0, 0]), so16(1, 32), so32(hinh[i].length), so16(i + 1)]))]);
  // Khối thông tin phiên bản: độ dài, độ dài giá trị, kiểu, tên UTF-16, rồi giá trị và các khối con.
  const chu = s => Buffer.from(s + '\0', 'utf16le'), khoi = (ten, kieu, tri, con = []) => { const dau = day(Buffer.concat([Buffer.alloc(6), chu(ten)])); let b = con.reduce((a, x) => Buffer.concat([day(a), x]), Buffer.concat([dau, tri])); b = Buffer.from(b); b.writeUInt16LE(b.length, 0); b.writeUInt16LE(kieu ? tri.length / 2 : tri.length, 2); b.writeUInt16LE(kieu, 4); return b; };
  // `day` tính theo đầu khối nên phần đầu 6 byte cũng nằm trong phép chẵn 4.
  const v = readFileSync(join(goc, 'Cargo.toml'), 'utf8').match(/version = "(\d+)\.(\d+)\.(\d+)"/).slice(1).map(Number), so = v.join('.');
  for (const [file, ten, mo] of [['crates/app/pilune.res', 'pilune.exe', 'Pilune'], ['crates/clean/pilune-clean.res', 'pilune-clean.exe', 'Pilune dọn RAM']]) {
    const dinh = so32(0xfeef04bd, 0x10000, v[0] << 16 | v[1], v[2] << 16, v[0] << 16 | v[1], v[2] << 16, 0x3f, 0, 0x40004, 1, 0, 0, 0);
    const bang = Object.entries({ FileDescription: mo, FileVersion: so, InternalName: ten, OriginalFilename: ten, ProductName: 'Pilune', ProductVersion: so }).map(([a, b]) => khoi(a, 1, chu(b)));
    const ban = khoi('VS_VERSION_INFO', 0, dinh, [khoi('StringFileInfo', 1, Buffer.alloc(0), [khoi('042a04b0', 1, Buffer.alloc(0), bang)]), khoi('VarFileInfo', 1, Buffer.alloc(0), [khoi('Translation', 0, so16(0x42a, 0x4b0))])]);
    writeFileSync(join(goc, file), Buffer.concat([so32(0, 32), so16(0xffff, 0, 0xffff, 0), so32(0, 0, 0, 0), ...hinh.map((d, i) => muc(3, i + 1, d)), muc(14, 1, nhom), muc(16, 1, ban)]));
  }
  console.log(`Icon ${anh.map(a => a[0]).join(', ')} px, bản ${so}`);
};

try { await (laIcon ? icon() : laLogo ? logo() : chup()); } finally { ws.close(); p.kill(); await new Promise(r => setTimeout(r, 300)); try { rmSync(hoSo, { recursive: true, force: true, maxRetries: 5, retryDelay: 200 }); } catch {} }
