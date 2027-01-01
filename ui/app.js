'use strict';
{
/* ---------- связь с ядром ---------- */
const TI = window.__TAURI_INTERNALS__;
const api = async (cmd, args = {}) => {
  if (TI) return TI.invoke('call', { cmd, args });
  const r = await (await fetch('/call', { method: 'POST', body: JSON.stringify({ cmd, args }) })).json();
  if (r.err) throw r.err;
  return r.ok;
};
const win = (cmd, args) => TI ? api(cmd, args) : Promise.resolve(null);
const TILE = TI ? TI.convertFileSrc('tile', 'pdf') : '/tile';

/* ---------- состояние ---------- */
const $ = s => document.querySelector(s), B = document.body;
const esc = s => String(s).replace(/[&<>"']/g, c => '&#' + c.charCodeAt(0) + ';');
const store = { get(k, d) { try { return JSON.parse(localStorage.getItem(k)) ?? d; } catch { return d; } }, set(k, v) { try { localStorage.setItem(k, JSON.stringify(v)); } catch {} } };
const cfg = Object.assign({ lang: 'uk', arr: 'col', per: 3, split: false, paper: 'white', auto: true, dock: 'bottom', ink: '#ffe14d', pen: '#ff5b35', w: 2, dash: false, shape: 0, rad: 12, sides: 6, size: 14, font: 'sans', bold: false, ital: false, lib: 'rack', sort: 'recent', keepw: false, deskd: true, glass: true, clear: 70, fill: null, fa: 1, mine: [], icon: 'color', upd: true }, store.get('cfg', {}));
const keep = () => store.set('cfg', cfg);
// Знакомство само предлагается только тому, кто открывает программу впервые.
cfg.tour ??= store.get('cfg', null) || store.get('recent', null) ? 1 : 0;
let t = T[cfg.lang];
const still = matchMedia('(prefers-reduced-motion: reduce)');
const VERSION = '0.24';
/** Знак и имя программы. Рисунок знака делает gen/logo.py. */
/** Сборка для проб: свои данные, метка в окне, без назначения программой по умолчанию. */
const DEV = !!window.SPACE_DEV, NAME = DEV ? 'Space.pdf Dev' : 'Space.pdf';
if (DEV) document.documentElement.classList.add('dev');
/** Знак программы: цветной рисунок семьи Space или он же одним цветом. У Dev он оранжевый. */
const LOGO = () => `<span class="logo" role="img" aria-label="${NAME}">${cfg.icon !== 'mono' && !DEV ? '<img src="space-pdf.svg" alt="">' : `<svg viewBox="0 0 512 512" aria-hidden="true"${cfg.icon === 'mono' ? ' class="mono"' : ''}><path d="M80 192A32 32 0 0 1 16 192V129A113 113 0 0 1 129 16H192A32 32 0 0 1 192 80H129A49 49 0 0 0 80 129ZM432 192A32 32 0 0 0 496 192V129A113 113 0 0 0 383 16H320A32 32 0 0 0 320 80H383A49 49 0 0 1 432 129ZM80 320A32 32 0 0 0 16 320V383A113 113 0 0 0 129 496H192A32 32 0 0 0 192 432H129A49 49 0 0 1 80 383ZM432 320A32 32 0 0 1 496 320V383A113 113 0 0 1 383 496H320A32 32 0 0 1 320 432H383A49 49 0 0 0 432 383Z"/></svg>`}Space.pdf${DEV ? '<em>Dev</em>' : ''}</span>`;
let doc = null;           // { id, name, path, password, count }
let pages = [], saved = pages, undo = [], redo = [];
let Z = 1, tool = 'select', erase = false, zen = false, hidden = false, panel = null, tab = 'pages';
let outline = [], secs = [], cur = 0, places = [], ahead = [];
let sel = null, picked = null, noteOpen = null, hits = { q: '', list: [], at: -1, busy: false };
const solids = new Map(), links = new Map(), texts = new Map(), pics = new Map();
/** Выделенная страница (свечение по контуру; menu — открыта панелька), выделенная картинка документа, вырезанная страница. */
let pgSel = null, pic = null, clip = null, imgClip = null;
let uid = 0;
const scroll = $('#scroll'), sizer = $('#sizer');
const MARK = ['#ffe14d', '#8ff0c0', '#ffb3c7', '#a9d4ff'], PEN = ['#ff5b35', '#2c62e8', '#17181a', '#12936f'], WID = [1, 2, 4];

const D = {
  cube: 'M12 3l8 4.500v9L12 21l-8-4.500v-9zM12 12l8-4.500M12 12v9M12 12L4 7.500', ruler: 'M3.500 15.500l12-12 5 5-12 12zM7.500 11.500l2 2M10 9l2.800 2.800M12.500 6.500l2 2', cut3: 'M4 7.500L12 3l8 4.500v9L12 21l-8-4.500zM4 16.500L20 7.500', flip: 'M12 3v18M9 7l-5 5 5 5zM15 7l5 5-5 5z',
  fitw: 'M3 12h18M6 8.500L2.500 12 6 15.500M18 8.500l3.500 3.500-3.500 3.500', fitp: 'M6 3h12v18H6zM12 7v10M9.500 9.300L12 6.800l2.500 2.500M9.500 14.700l2.500 2.500 2.500-2.500',
  focus: 'M4 8V4h4M20 8V4h-4M4 16v4h4M20 16v4h-4M9 7.500h6v9H9z',
  unfull: 'M9 4v5H4M15 4v5h5M9 20v-5H4M15 20v-5h5',
  link: 'M14 5h5v5M19 5l-8.500 8.500M18 14v5H5V6h5',
  copy: 'M9 9h10v10H9zM5 15V5h10', move: 'M12 3v18M3 12h18M12 3l-3 3M12 3l3 3M12 21l-3-3M12 21l3-3M3 12l3-3M3 12l3 3M21 12l-3-3M21 12l-3 3',
  insL: 'M14 5h6v14h-6zM4 12h7M7.500 8.500v7', insR: 'M4 5h6v14H4zM13 12h7M16.500 8.500v7', cut: 'M6 6l12 12M18 6L6 18M4.500 4.500a2 2 0 1 0 3 3 2 2 0 0 0-3-3M4.500 16.500a2 2 0 1 0 3 3 2 2 0 0 0-3-3',
  rack: 'M5 3v18M19 3v18M5 8h14M5 14h14M5 20h14M8 8V4h2.500v4M11.500 8V5h2v3M8 14v-4h3v4', gridS: 'M4 4h4v4H4zM10 4h4v4h-4zM16 4h4v4h-4zM4 10h4v4H4zM10 10h4v4h-4zM16 10h4v4h-4zM4 16h4v4H4zM10 16h4v4h-4zM16 16h4v4h-4z',
  bold: 'M8 5h5a3.500 3.500 0 0 1 0 7H8zM8 12h6a3.500 3.500 0 0 1 0 7H8z', ital: 'M10 5h7M7 19h7M14 5l-4 14', info: 'M12 4a8 8 0 1 0 0 16 8 8 0 0 0 0-16zM12 11v5M12 8h.01', lib: 'M4 6h6l2 2h8v11H4z',
  sel: 'M6 4l12 8-5.500 1.200L10 19z', text: 'M5 7V5h14v2M12 5v14M9 19h6', mark: 'M9 14l-3 5h5l1.500-2M9 14l7-10 4 3-7.500 10zM4 21h16', pen: 'M4 20l1.200-5L16 4.200a1.700 1.700 0 0 1 2.500 0l1.300 1.300a1.700 1.700 0 0 1 0 2.500L9 18.800zM14 6.500l3.500 3.500', note: 'M5 5h14v11h-7l-4 4v-4H5z', sign: 'M4 16c3-10 6-11 6-6s-3 7-1.500 7 2.500-4 4-4 0 3 1.500 3 2-1.500 3-1.500h3M4 20.500h16',
  find: 'M11 4.800a6.200 6.200 0 1 0 0 12.400 6.200 6.200 0 0 0 0-12.400zM15.700 15.700L20 20', full: 'M4 9V4h5M20 9V4h-5M4 15v5h5M20 15v5h-5', view: 'M4 8h9M18.500 8H20M4 16h2.500M12 16h8M15.700 5.500a2.500 2.500 0 1 0 0 5 2.500 2.500 0 0 0 0-5zM9.200 13.500a2.500 2.500 0 1 0 0 5 2.500 2.500 0 0 0 0-5z', x: 'M7 7l10 10M17 7L7 17', min: 'M7 12h10', max: 'M7 7h10v10H7z', back: 'M10 6l-6 6 6 6M4 12h16', fwd: 'M14 6l6 6-6 6M20 12H4', up: 'M7 14l5-5 5 5', down: 'M7 10l5 5 5-5',
  erase: 'M9 19l-5-5L14 4l6 6-9 9zM9.500 8.500l6 6M9 19h11', undo: 'M8 5L4 9l4 4M4 9h10a5 5 0 0 1 0 10h-3', redo: 'M16 5l4 4-4 4M20 9H10a5 5 0 0 0 0 10h3', trash: 'M5 7h14M10 7V5h4v2M7 7l1 12h8l1-12', rot: 'M19 12a7 7 0 1 1-2-5M19 4v4h-4', plus: 'M6 12h12M12 6v12', minus: 'M6 12h12', goto: 'M5 4h9l5 5v11H5zM9 14h6M12.500 11.500L15 14l-2.500 2.500', file: 'M6 4h8l4 4v12H6zM14 4v4h4', save: 'M5 4h11l3 3v13H5zM8 4v5h7V4M8 20v-6h8v6', print: 'M7 9V4h10v5M7 17H4V9h16v8h-3M7 14h10v6H7z', img: 'M4 5h16v14H4zM4 16l5-5 4 4 2-2 5 4', merge: 'M4 5h6v14H4M20 5h-6v14h6M7 12h10', out: 'M12 14V4M8.500 7.500L12 4l3.500 3.500M6 11H5v9h14v-9h-1', list: 'M5 6h14M8 10.500h11M8 15h11M5 19.500h14', grid: 'M4 4h7v7H4zM13 4h7v7h-7zM4 13h7v7H4zM13 13h7v7h-7z', moon: 'M19 14a7.500 7.500 0 1 1-9-9 6 6 0 0 0 9 9z', lang: 'M12 4a8 8 0 1 0 0 16 8 8 0 0 0 0-16zM4 12h16M12 4c5 5 5 11 0 16M12 4c-5 5-5 11 0 16', dock: 'M4 5h16v14H4zM7 15.500h10', pages: 'M5 4h9v12H5zM9 20h10V8',
  sh: ['M4 16c3-9 5-9 6-3s3 6 4 1 3-5 6-3', 'M12 5a7 7 0 1 0 0 14 7 7 0 0 0 0-14z', 'M7 6h10a2 2 0 0 1 2 2v8a2 2 0 0 1-2 2H7a2 2 0 0 1-2-2V8a2 2 0 0 1 2-2z', 'M12 4l7 4v8l-7 4-7-4V8z'], ln: ['M4 12h16', 'M4 12h3M10.500 12h3M17 12h3'], arr: ['M20 4v25M13 22l7 7 7-7', 'M8 8h24L8 26h24M27 21l5 5-5 5', 'M9 6v22L31 6v22M26 23l5 5 5-5']
};
const ic = (d, box = '0 0 24 24') => `<svg class="i" viewBox="${box}" aria-hidden="true"><path d="${d}"/></svg>`;
/** Кубик, на котором закрашена та сторона, с которой смотрим. Виден спереди, слева и сверху. */
const CUBE = { top: 'M12 3l8 4.500-8 4.500-8-4.500z', left: 'M4 7.500l8 4.500v9l-8-4.500z', front: 'M20 7.500L12 12v9l8-4.500z' };
const cube = k => `<svg class="i cu" viewBox="0 0 24 24" aria-hidden="true">${Object.entries(CUBE).map(([n, d]) => `<path d="${d}" fill="currentColor" fill-opacity="${k === 'iso' ? { top: .12, left: .75, front: .4 }[n] : n === k ? .85 : 0}"/>`).join('')}</svg>`;
const ic3 = d => d in CUBE || d === 'iso' ? cube(d) : ic(d);
const tb = (act, d, name, cls = '') => `<button class="t ${cls}" data-a="${act}" aria-label="${esc(name)}" title="${esc(name)}">${ic3(d)}</button>`;

let toastT;
/** Островок: смахивается в любую сторону, закрывается крестиком. Один на обычные уведомления и на плашку обновления. */
function isle(el, { shut = () => {}, hold = () => {}, free = () => {} } = {}) {
  const gone = (dx, dy, own = true) => { hold(); el.style.transition = 'transform .25s,opacity .25s'; el.style.transform = `translate(calc(-50% + ${dx}px),${dy}px)`; el.style.opacity = 0; setTimeout(() => el.remove(), 260); if (own) shut(); };
  let s = null; const x = el.querySelector('.t'); if (x) x.onclick = () => gone(0, -40);
  el.onpointerenter = hold; el.onpointerleave = () => { if (!s) free(); };
  el.onpointerdown = e => { if (e.target.closest('button')) return; s = [e.clientX, e.clientY]; el.setPointerCapture(e.pointerId); el.style.transition = 'none'; };
  el.onpointermove = e => { if (s) el.style.transform = `translate(calc(-50% + ${e.clientX - s[0]}px),${e.clientY - s[1]}px)`; };
  el.onpointercancel = () => { s = null; el.style.transition = 'transform .2s'; el.style.transform = ''; free(); };
  el.onpointerup = e => { if (!s) return; const dx = e.clientX - s[0], dy = e.clientY - s[1]; s = null; if (Math.hypot(dx, dy) > 50) gone(dx * 5, dy * 5); else { el.style.transition = 'transform .2s'; el.style.transform = ''; free(); } };
  return gone;
}
const isleHtml = (m, extra = '', x = true) => `<div class="g thick"><span>${esc(m)}</span>${extra}${x ? `<button class="t" aria-label="${esc(t.close)}">${ic(D.x)}</button>` : ''}</div>`;
/** Обычное уведомление гаснет само. */
function say(m) {
  clearTimeout(toastT); const box = $('#toast'); box.innerHTML = m ? isleHtml(m) : '';
  const el = box.firstChild; if (!el) return;
  const hold = () => clearTimeout(toastT), arm = () => { hold(); toastT = setTimeout(() => gone(0, -40), 4200); }, gone = isle(el, { hold, free: arm }); arm();
}
/** Долгая работа: сообщение стоит, пока она не закончится. Если управились быстро, оно не показывается вовсе. */
async function wait(m, job) { const h = setTimeout(() => { say(m); clearTimeout(toastT); }, 250); try { return await job; } finally { clearTimeout(h); if ($('#toast').textContent.includes(m)) say(''); } }
/** Долгая работа с ходом: что делается, сколько готово, сколько прошло, и кнопка отмены. Просмотр документа при этом не останавливается. */
let jobN = 0; const jobs2 = new Map();
async function track(cmd, args, name) {
  const job = Date.now() % 1e9 * 10 + ++jobN % 10, t0 = performance.now(), box = $('#jobs'); let el = null, gone = false;
  const draw = p => {
    if (gone) return; if (!el) { el = document.createElement('div'); el.className = 'g thick job'; el.innerHTML = `<div><b>${esc(name)}</b><span></span></div><button class="btn quiet">${t.cancel}</button><i><u></u></i>`; el.querySelector('button').onclick = () => { api('cancel', { job }); el.querySelector('button').disabled = true; el.querySelector('span').textContent = t.st.cancel; el.dataset.off = 1; }; box.appendChild(el); }
    if (el.dataset.off) return; const s = Math.round((performance.now() - t0) / 1000), k = p?.all ? Math.min(1, p.done / p.all) : 0;
    el.querySelector('span').textContent = (t.st[p?.stage] || t.preparing) + (p?.all > 1 ? ` ${Math.round(k * 100)}%` : s > 1 ? `, ${s} ${t.sec}` : ''); el.classList.toggle('wait', !(p?.all > 1)); el.querySelector('u').style.width = k * 100 + '%';
  };
  const ask = setInterval(async () => { const p = await api('progress', { job }).catch(() => null); if (performance.now() - t0 > 350) draw(p); }, 200);
  jobs2.set(job, 1);
  try { return await api(cmd, { ...args, job }); } finally { gone = true; clearInterval(ask); jobs2.delete(job); el?.remove(); }
}
/** Готовый файл: остаётся на экране, пока его не закроют, с кнопками «Открыть» и «Показать в папке». */
function ready(path) {
  const el = document.createElement('div'); el.className = 'g thick job'; const name = path.split(/[\\/]/).pop();
  el.innerHTML = `<div><b>${esc(name)}</b><span>${t.ready}</span></div><button class="btn solid">${t.openIt}</button><button class="btn quiet">${t.inFolder}</button><button class="t" aria-label="${esc(t.close)}">${ic(D.x)}</button>`;
  const [a, b, x] = el.querySelectorAll('button'); a.onclick = () => { win('show', { path }).catch(fail); el.remove(); }; b.onclick = () => win('show', { path, folder: true }).catch(fail); x.onclick = () => el.remove();
  $('#jobs').querySelectorAll('.job:not(.wait)').forEach(e => e.querySelector('.solid') && e.remove()); $('#jobs').appendChild(el);
}
/** Вид файла по его имени. Word, Excel и презентации только показываются. */
const kindName = n => /\.(docx|docm|doc|dotx|rtf|odt)$/i.test(n) ? 'word' : /\.(xlsx|xlsm|xltx|xls|xlsb|ods|csv|tsv)$/i.test(n) ? 'sheet' : /\.(pptx|pptm|ppsx|ppt|pps|odp)$/i.test(n) ? 'slides' : 'pdf';
/** PDF с 3D-моделью стоит на полке диском в прозрачной коробке. */
const kindDoc = d => d.m3 ? 'solid' : kindName(d.name);
const TAG = { solid: '3D', pdf: 'PDF', word: 'DOC', sheet: 'XLS', slides: 'PPT' };
const fail = e => { console.error(e); say(t.errs[e] || t.err + ': ' + e); };

/* ---------- геометрия: пункты PDF, начало слева сверху ---------- */
// Вокруг документа лежит пол-экрана пустого полотна, поэтому любую страницу, и крайнюю тоже, можно поставить в центр.
const padY = () => vh / 2;
let L = { x: [], y: [], W: 1, H: 1 }, vw = innerWidth, vh = innerHeight;
const dims = p => p.rot % 2 ? [p.h, p.w] : [p.w, p.h];
const ppt = (z = Z) => z * 96 / 72;
const offX = () => vw / 2;
function lay() {
  const gap = cfg.split ? 16 : 0, n = pages.length, x = [], y = [];
  let W = 1, H = 0;
  // Ширина считается по каждому столбцу отдельно: одна альбомная страница не раздвигает весь документ.
  const track = (of, by) => { const m = []; pages.forEach((p, i) => { const k = of(i); m[k] = Math.max(m[k] || 1, dims(p)[by]); }); let at = 0; const pos = m.map(v => { const a = at; at += v + gap; return a; }); return { m, pos, sum: Math.max(1, at - gap) }; };
  if (cfg.arr === 'col') { W = pages.reduce((m, p) => Math.max(m, dims(p)[0]), 1); pages.forEach((p, i) => { const [w, h] = dims(p); if (p.top) H += i ? 64 : 0; x[i] = doc?.view === 'sheet' ? 0 : (W - w) / 2; y[i] = H; H += h + gap; }); }
  else {
    const k = Math.min(cfg.per, n) || 1, row = cfg.arr === 'rows', cI = i => row ? i % k : Math.floor(i / k), rI = i => row ? Math.floor(i / k) : i % k, C = track(cI, 0), R = track(rI, 1);
    pages.forEach((p, i) => { x[i] = C.pos[cI(i)] + (C.m[cI(i)] - dims(p)[0]) / 2; y[i] = R.pos[rI(i)]; });
    W = C.sum; H = R.sum + gap;
  }
  L = { x, y, W, H: Math.max(1, H - gap) };
}
const sheet = sizer.appendChild(Object.assign(document.createElement('div'), { id: 'sheet' }));
function size() {
  // Внизу остаётся полэкрана свободного места: любой объект можно вывести из-под панели.
  sizer.style.width = L.W * ppt() + vw + 'px';
  sizer.style.height = L.H * ppt() + vh + 'px';
  sheet.style.cssText = `left:${offX()}px;top:${padY()}px;width:${L.W * ppt()}px;height:${L.H * ppt()}px`;
  typeNow?.fit(); // поле правки растёт вместе со страницей
}
const cam = () => ({ x: (scroll.scrollLeft + vw / 2 - offX()) / ppt(), y: (scroll.scrollTop + vh / 2 - padY()) / ppt(), z: Z });
function setCam(c) {
  Z = Math.max(.05, Math.min(8, c.z)); size();
  scroll.scrollLeft = c.x * ppt() + offX() - vw / 2; scroll.scrollTop = c.y * ppt() + padY() - vh / 2;
  zoomed = performance.now(); place(); draw();
}
function zoomBy(f, cx = vw / 2, cy = vh / 2) {
  if (!doc) return;
  stop();
  const z = Math.max(.1, Math.min(8, Z * f)), px = (scroll.scrollLeft + cx - offX()) / ppt(), py = (scroll.scrollTop + cy - padY()) / ppt();
  Z = z; size();
  scroll.scrollLeft = px * ppt() + offX() - cx; scroll.scrollTop = py * ppt() + padY() - cy;
  zoomed = performance.now(); place(); draw();
  const o = $('#zv'); if (o) { o.textContent = Math.round(Z * 100) + '%'; $('#zoom').value = Math.round(Math.log2(Z) * 100); }
}
const fitZ = i => { const [w, h] = dims(pages[i]); return Math.min((vw - 200) / ppt(w), (vh - 120) / ppt(h)); };
const wideZ = () => Math.min(1.35, (vw - 160) / ppt(cfg.arr === 'col' ? dims(pages[cur])[0] : L.W));

/* ---------- страницы на экране ---------- */
const nodes = new Map();
let zoomed = 0, queued = false, flying = null, target = null, finalZ = 1;
const draw = () => { if (!queued) { queued = true; requestAnimationFrame(() => { queued = false; update(); }); } };
function seen(m = 0) {
  const s = ppt(), l = scroll.scrollLeft - offX(), tp = scroll.scrollTop - padY(), out = [];
  for (let i = 0; i < pages.length; i++) {
    const [w, h] = dims(pages[i]), x = L.x[i] * s, y = L.y[i] * s;
    if (y + h * s > tp - m && y < tp + vh + m && x + w * s > l - m && x < l + vw + m) out.push(i);
  }
  return out;
}
let noteS = 0;
function place() {
  const s = ppt(), o = offX(), ns = Math.min(1, Math.max(.35, s * .8)); if (ns !== noteS) { noteS = ns; sizer.querySelectorAll('.dot').forEach(e => e.style.transform = `scale(${ns})`); }
  for (const n of nodes.values()) { const [w, h] = dims(n.p); n.el.style.cssText = `left:${L.x[n.i] * s + o}px;top:${L.y[n.i] * s + padY()}px;width:${w * s}px;height:${h * s}px`; }
}
function update() {
  if (!doc) return;
  const near = seen(flying ? 0 : vh * .8), ids = new Set(near.map(i => pages[i].uid));
  for (const [k, n] of nodes) if (!ids.has(k)) { n.el.remove(); n.dead = true; nodes.delete(k); }
  let fresh = false;
  for (const i of near) {
    const p = pages[i]; let n = nodes.get(p.uid);
    if (!n) { n = make(p, i); fresh = true; } else if (n.p !== p || n.i !== i) { n.p = p; n.i = i; fresh = true; paint(n); }
  }
  if (fresh) place();
  where(); tiles(); ruler();

}
const selCls = () => { for (const n of nodes.values()) n.el.classList.toggle('sel', pgSel?.u === n.p.uid); B.classList.toggle('haspg', !!pgSel); B.classList.toggle('haspic', !!pic); };
function make(p, i) {
  const el = document.createElement('div'); el.className = 'pg'; el.dataset.u = p.uid;
  el.innerHTML = '<div class="tl"></div><div class="marks"></div><svg class="hl"></svg><svg class="ov"></svg><div class="nt"></div>';
  if (p.top) el.insertAdjacentHTML('beforeend', `<b class="shn">${esc(p.top)}</b>`);
  const [tl, marks, hl, ov, nt] = el.children, n = { p, i, el, tl, marks, hl, ov, nt, key: '', have: new Map() };
  nodes.set(p.uid, n); sizer.appendChild(el); paint(n); learn(p);
  return n;
}
/** Первый показ страницы: ядро отдаёт её пометки и ссылки. */
async function learn(p) {
  if (!p.doc) { p.seen = true; return; }
  if (links.has(p.uid) && p.seen) return;
  const id = p.doc;
  try {
    const r = await api('page', { id, index: p.index });
    links.set(p.uid, r.links); pics.set(p.uid, r.pics || []);
    if (r.solids?.length) { solids.set(id + ':' + p.index, r.solids); if (doc && !doc.m3) { doc.m3 = true; recent(); chrome(); if (p.index === 0 && pages[0]?.uid === p.uid && !doc.m3seen) openSolid(p.uid, 0); } }
    if (!p.seen && p.doc === id) {
      const a = (r.annots || []).map(a => ({ ...a, id: ++uid })); let q = p;
      let w = p.w, h = p.h; for (let k = 0; k < p.rot; k++) { a.forEach((x, j) => a[j] = map(x, turn(h), 1)); [w, h] = [h, w]; }
      for (const list of [pages, ...undo, ...redo]) for (const e of list) if (e.uid === p.uid && !e.seen) { e.seen = true; e.annots = a.concat(e.annots); q = e; }
      const n = nodes.get(q.uid); if (n) paint(n);
    }
  } catch (e) { console.error(e); }
}
let jobs = [], active = 0, idle;
function tiles() {
  const wait = 110 - (performance.now() - zoomed);
  if (wait > 0 || flying) { clearTimeout(idle); idle = setTimeout(tiles, Math.max(wait, 60)); if (!flying) for (const n of nodes.values()) if (!n.key) plan(n); if (flying && target) { const i = nodes.get(target)?.i; if (i != null) for (const n of nodes.values()) if (!n.key && Math.abs(n.i - i) < 2) plan(n); } return; }
  for (const n of nodes.values()) plan(n);
}
function plan(n) {
  const p = n.p, ds = ppt(flying ? finalZ : Z) * devicePixelRatio, [w, h] = dims(p), pw = Math.round(w * ds), ph = Math.round(h * ds);
  if (!p.doc) { n.key = 'blank'; n.tl.textContent = ''; return; }
  const key = `id=${p.doc}&i=${p.index}&r=${p.rot}&p=${pap()}&s=${ds.toFixed(5)}`;
  if (n.key !== key) { n.key = key; n.gen = (n.gen || 0) + 1; n.have.clear(); }
  const one = pw * ph < 7e6 && pw < 4096 && ph < 4096, step = one ? Math.max(pw, ph) : 1024, r = { left: offX() + L.x[n.i] * ppt() - scroll.scrollLeft, top: padY() + L.y[n.i] * ppt() - scroll.scrollTop }, f = devicePixelRatio, m = 300;
  for (let y = 0; y < ph; y += step) for (let x = 0; x < pw; x += step) {
    const tw = Math.min(step, pw - x), th = Math.min(step, ph - y), k = x + '/' + y;
    const L0 = r.left + x / f, T0 = r.top + y / f, dist = Math.hypot(L0 + tw / f / 2 - vw / 2, T0 + th / f / 2 - vh / 2);
    if (n.have.has(k) || (!one && (L0 > vw + m || T0 > vh + m || L0 + tw / f < -m || T0 + th / f < -m))) continue;
    n.have.set(k, 0);
    jobs.push({ n, key, k, dist, url: `${TILE}?${key}&x=${x}&y=${y}&w=${tw}&h=${th}`, css: `left:${x / pw * 100}%;top:${y / ph * 100}%;width:${tw / pw * 100}%;height:${th / ph * 100}%` });
  }
  pump();
}
function pump() {
  jobs = jobs.filter(j => !j.n.dead && j.n.key === j.key);
  while (active < 3 && jobs.length) {
    let b = 0; for (let i = 1; i < jobs.length; i++) if (jobs[i].dist < jobs[b].dist) b = i;
    const j = jobs.splice(b, 1)[0], had = early.get(j.url), im = had || new Image(); active++; early.delete(j.url);
    if (!had) im.src = j.url; im.style.cssText = j.css; im.alt = ''; im.draggable = false; im._g = j.n.gen;
    // Плитка, на которую ядро не ответило, не должна навсегда занимать место в очереди.
    Promise.race([im.decode(), new Promise((_, no) => setTimeout(no, 20000))]).then(() => {
      if (j.n.dead || j.n.key !== j.key) return;
      j.n.tl.appendChild(im); j.n.have.set(j.k, 1);
      if ([...j.n.have.values()].every(Boolean)) for (const o of [...j.n.tl.children]) if (o._g !== j.n.gen) o.remove();
    }, () => { j.n.have.delete(j.k); }).finally(() => { active--; pump(); });
  }
}
const repaint = () => { for (const n of nodes.values()) paint(n); };

/* ---------- 3D-модель ---------- */
let S3 = null, defWait = false;
addEventListener('focus', async () => { if (defWait && await win('default', {}).catch(() => false)) { defWait = false; say(t.defOk); } });
const num = v => v.toLocaleString(cfg.lang === 'uk' ? 'uk-UA' : 'en-US', { maximumFractionDigits: v < 10 ? 3 : 2, useGrouping: false });
async function openSolid(u, i) {
  const p = pages.find(p => p.uid === +u); if (!p || !doc) return; await finish(); closeSolid(); show(null); doc.m3seen = true;
  const d = doc, H = $('#solid'); H.hidden = false; H.innerHTML = `<div class="v3"></div><div class="wait3">${t.m3.load}</div>`; S3 = { d, on: null, on3: false, cut: null, tool: false, v: null }; hidden = false; chrome();
  try {
    const r = await fetch(TILE + '?m3=' + encodeURIComponent(JSON.stringify({ path: d.path, password: d.password || '', i: p.index, n: +i }))); if (!r.ok) throw await r.text(); const b = await r.arrayBuffer(); if (S3?.d !== d || doc !== d || S3.v) return;
    S3.v = new Solid(H.querySelector('.v3'), { onview: k => { if (S3) { S3.on = k; if (S3.on3) chrome(); } }, onmeasure: (el, l, v) => { el.innerHTML = `<b>${num(l)} ${t.m3.mm}</b><span>${['X', 'Y', 'Z'].map((n, i) => `${n} ${num(v[i])}`).join('&emsp;')}</span>`; } });
    solidBar(); S3.v.load(b); S3.on3 = true; H.querySelector('.wait3').remove(); chrome(); shotCover(); S3.v.cv.focus({ preventScroll: true }); if (S3.v.m.lost || S3.v.m.warn.includes('prc parts')) say(t.m3.part);
  } catch (e) { console.error(e); if (S3?.d !== d) return; leave3(); say(t.m3.errs[e === 'webgl' ? e : String(e)] || t.m3.errs.other); }
}
/** Обложка 3D-файла в библиотеке: сама модель, а не страница с пустым окном. */
function shotCover() {
  const d = doc, im = new Image(); im.onload = () => { const w = 340, h = 255, c = document.createElement('canvas'); c.width = w; c.height = h; const g = c.getContext('2d'), k = Math.min(w / im.width, h / im.height); g.fillStyle = '#fff'; g.fillRect(0, 0, w, h); g.imageSmoothingQuality = 'high'; g.drawImage(im, (w - im.width * k) / 2, (h - im.height * k) / 2, im.width * k, im.height * k); if (doc === d) { doc.cover = c.toDataURL('image/jpeg', .85); recent(); } };
  im.src = S3.v.shot();
}
function closeSolid() { if (!S3) return; S3.v?.close(); S3 = null; const H = $('#solid'); H.hidden = true; H.innerHTML = ''; B.classList.remove('solid3'); }
/** Панель 3D стоит там же, где панель с карандашами, и так же переносится за ручку. */
function solidBar() {
  const s = S3, c = s.cut, m = t.m3, sep = '<span class="sep"></span>', up = c || s.tool;
  if (s.v) { const e = up ? 52 : 0; s.v.pad = { bottom: [64, 60, 104 + e, 60], top: [104 + e, 60, 40, 60], left: [64, 60, 40, 100 + (c ? 66 : 0)], right: [64, 100 + (c ? 66 : 0), 40, 60] }[cfg.dock]; }
  $('#barwrap').innerHTML = (!s.on3 ? '' : c ? `<div class="g thick c3"><span class="ax" role="group" aria-label="${m.axis}">${['X', 'Y', 'Z'].map((n, i) => `<button data-a="s3axis:${i}" aria-pressed="${c.axis === i}" class="pill ${c.axis === i ? 'solid' : 'quiet'}">${n}</button>`).join('')}</span><input type="range" id="s3pos" min="0" max="1000" value="${Math.round(c.pos * 1000)}" aria-label="${m.where}"><output id="s3at"></output>${tb('s3flip', D.flip, m.flip)}</div>` : s.tool ? `<div class="g thick c3 tip3">${m.hint}</div>` : '')
    + `<div class="g bar" id="bar">${GRIP()}` + (s.on3 ? VIEWS3.map((k, i) => tb('s3view:' + k, k, `${m[k]}, ${i + 1}`, s.on === k ? 'on' : '')).join('') + sep + tb('s3fit', D.fitp, m.fit + ', F') + tb('s3rule', D.ruler, m.ruler + ', L', s.tool ? 'on' : '') + tb('s3cut', D.cut3, m.cut + ', C', c ? 'on' : '') + sep : '')
    + `<button class="pill quiet pg3" data-a="s3close" title="${m.page}">${ic(D.back)}<span>${m.page}</span></button>` + tb('zen', zen ? D.unfull : D.full, zen ? t.zenExit : t.zen) + '</div>';
  solidAt(); Glass(document);
}
const VIEWS3 = ['front', 'top', 'left', 'iso'];
/** Возврат к странице документа. */
const leave3 = () => { closeSolid(); chrome(); draw(); };
/** Положение плоскости в миллиметрах модели. */
const solidAt = () => { const o = $('#s3at'), c = S3?.cut; if (o && c && S3.v) { const { lo, hi, unit } = S3.v.m; o.textContent = num((lo[c.axis] + (hi[c.axis] - lo[c.axis]) * c.pos) * unit) + ' ' + t.m3.mm; } };
const solidCut = c => { S3.cut = c; S3.v.section(c); };
/** Первый срез идёт поперёк взгляда и убирает ближнюю половину: разрез виден сразу. */
const solidAxis = a => { const v = S3.v, q = v.q, z = [2 * (q[0] * q[2] - q[1] * q[3]), 2 * (q[1] * q[2] + q[0] * q[3]), 1 - 2 * (q[0] * q[0] + q[1] * q[1])]; a ??= z.map(Math.abs).indexOf(Math.max(...z.map(Math.abs))); solidCut({ axis: a, pos: .5, flip: z[a] < 0 }); };
const solidKey = e => {
  if (!S3 || panel) return false; const k = { Digit1: 'front', Digit2: 'top', Digit3: 'left', Digit4: 'iso' }[e.code]; if (e.key === 'Escape') { if (S3.tool) hand.s3rule(); else if (S3.cut) hand.s3cut(); else if (zen) act.zen(); else leave3(); return true; }
  if (!S3.on3 || e.ctrlKey || e.metaKey || e.altKey) return false; if (k) hand['s3view'](k); else if (e.code === 'KeyF') hand.s3fit(); else if (e.code === 'KeyL') hand.s3rule(); else if (e.code === 'KeyC') hand.s3cut(); else return false; return true;
};

/* ---------- стеклянный фон ---------- */
// Стекло здесь — обои рабочего стола, размытые ядром, с яркостью и тоном по рецепту Space.desk. Картинка неподвижна относительно экрана: окно едет по ней, как стекло.
const wall = { mons: null, key: '', at: [0, 0], el: $('#wall'), sig: '' };
const glassOn = () => !!(cfg.glass && wall.mons);
/** Яркость берётся от тона, цвет от обоев, сверху тонкий слой самого тона. */
function wallTint() {
  if (!glassOn()) return;
  B.style.setProperty('--ta', (.8 - .4 * cfg.clear / 100).toFixed(3)); // тем же ползунком и раскрывающиеся панели
  const T = { white: [246, 247, 249], grey: [226, 228, 232], night: [28, 29, 33] }[cfg.paper] || [246, 247, 249], t = cfg.clear / 100, to = .66 - .3 * t, lo = .8 - .3 * t, lum = (r, g, b) => .3 * r + .59 * g + .11 * b, tl = lum(...T), sat = cfg.paper === 'night' ? .45 : .85; // в темноте цвет звучит громче
  for (const m of wall.mons) { if (!m.px) continue; const o = new ImageData(m.px.width, m.px.height), a = m.px.data, d = o.data;
    for (let i = 0; i < a.length; i += 4) { const q = tl - lum(a[i], a[i + 1], a[i + 2]); let c = [tl + (a[i] + q - tl) * sat, tl + (a[i + 1] + q - tl) * sat, tl + (a[i + 2] + q - tl) * sat]; const n = Math.min(...c), x = Math.max(...c); if (n < 0) c = c.map(v => tl + (v - tl) * tl / (tl - n)); if (x > 255) c = c.map(v => tl + (v - tl) * (255 - tl) / (x - tl)); for (let j = 0; j < 3; j++) { const s = a[i + j] + (c[j] - a[i + j]) * lo; d[i + j] = s + (T[j] - s) * to; } d[i + 3] = 255; }
    m.cv.getContext('2d').putImageData(o, 0, 0); }
}
const wallMove = () => { if (wall.mons) for (const m of wall.mons) if (m.cv) { const k = devicePixelRatio, [l, top, r, b] = m.r; m.cv.style.transform = `translate(${(l - wall.at[0]) / k}px,${(top - wall.at[1]) / k}px) scale(${(r - l) / k / m.cv.width},${(b - top) / k / m.cv.height})`; } };
async function wallShow() {
  if (!glassOn()) return;
  await Promise.all(wall.mons.filter(m => !m.px).map(async m => { const im = new Image(); im.src = m.u; await im.decode(); const c = document.createElement('canvas'); c.width = im.naturalWidth; c.height = im.naturalHeight; const g = c.getContext('2d', { willReadFrequently: true }); g.drawImage(im, 0, 0); m.px = g.getImageData(0, 0, c.width, c.height); m.cv = document.createElement('canvas'); m.cv.width = c.width; m.cv.height = c.height; }));
  wallTint(); wall.el.replaceChildren(...wall.mons.map(m => m.cv).filter(Boolean)); wallMove();
}
/** Обои сменились или окно только открылось. Прошлая картинка лежит в хранилище, поэтому фон готов с первого кадра. */
async function wallLoad() {
  const r = await api('wall', { key: wall.key }).catch(() => null); if (!r || r.same) return;
  const first = !wall.mons; wall.mons = r.mons; wall.key = r.key; store.set('wall', r); await wallShow().catch(console.error); if (first) { chrome(); ruler(); }
}
function wallStart() {
  const w = store.get('wall', null); if (w?.mons) { wall.mons = w.mons; wall.key = w.key; chrome(); ruler(); wallShow().catch(console.error); }
  win('place').then(p => { if (p) { wall.at = p; wallMove(); } }).catch(() => {}); setTimeout(wallLoad, 60);
  addEventListener('focus', wallLoad); addEventListener('resize', wallMove);
}

/* ---------- пометки ---------- */
const pt = (f, x, y) => f(x, y);
/** Поворот страницы на четверть по часовой: h — её прежняя высота. */
const turn = h => (x, y) => [h - y, x];
function map(a, f, quarter = 0) {
  if (a.k === 'edit' && quarter) return a; // правка текста живёт в координатах неповёрнутой страницы
  if (a.k === 'img') { const b = box([f(a.x, a.y), f(a.x + a.w, a.y + a.h)]); return { ...a, x: b[0], y: b[1], w: b[2] - b[0], h: b[3] - b[1], r: ((a.r || 0) + quarter) % 4 }; }
  if (a.k === 'cover') return { ...a, rect: box([f(a.rect[0], a.rect[1]), f(a.rect[2], a.rect[3])]) };
  if (a.k === 'hl') return { ...a, rects: a.rects.map(r => box([pt(f, r[0], r[1]), pt(f, r[2], r[3])])) };
  if (a.k === 'path') return { ...a, ops: a.ops.map(([o, n]) => { const m = []; for (let i = 0; i < n.length; i += 2) m.push(...f(n[i], n[i + 1])); return [o, m]; }) };
  const [x, y] = f(a.x, a.y); return { ...a, x, y };
}
const box = ps => [Math.min(...ps.map(p => p[0])), Math.min(...ps.map(p => p[1])), Math.max(...ps.map(p => p[0])), Math.max(...ps.map(p => p[1]))];
const mctx = document.createElement('canvas').getContext('2d');
const FONTS = { sans: 'PdfSans', serif: 'PdfSerif', mono: 'PdfMono' };
const fontCss = a => `${a.i ? 'italic ' : ''}${a.b ? '700 ' : ''}${a.size}px ${FONTS[a.font] || 'PdfSans'}`;
function bounds(a) {
  if (a.k === 'hl') return box(a.rects.flatMap(r => [[r[0], r[1]], [r[2], r[3]]]));
  if (a.k === 'path') return box(flat(a).flat());
  if (a.k === 'edit') return [a.x, a.y, a.x + (a.re ? a.w : Math.min(a.w, Math.max(10, a.fit?.ww || a.w))), a.y + (a.fit?.h || a.lh)];
  if (a.k === 'text') { mctx.font = fontCss(a); const l = a.text.split('\n'); return [a.x, a.y, a.x + Math.max(10, ...l.map(s => mctx.measureText(s).width)), a.y + l.length * a.size * 1.35]; }
  if (a.k === 'img') return [a.x, a.y, a.x + a.w, a.y + a.h];
  if (a.k === 'cover') return a.rect;
  return [a.x, a.y - 20, a.x + 20, a.y];
}
function imgTag(a) { const odd = (a.r || 0) % 2, w = odd ? a.h : a.w, h = odd ? a.w : a.h, cx = a.x + a.w / 2, cy = a.y + a.h / 2; return `<image href="${esc(a.data)}" x="${cx - w / 2}" y="${cy - h / 2}" width="${w}" height="${h}" preserveAspectRatio="none" transform="rotate(${(a.r || 0) * 90} ${cx} ${cy})"/>`; }
/** Контур ломаными: для ластика и рамок. */
function flat(a) {
  const out = []; let c = null, p = [0, 0];
  for (const [o, n] of a.ops) {
    if (o === 'M') { c = [p = [n[0], n[1]]]; out.push(c); }
    else if (o === 'L') c.push(p = [n[0], n[1]]);
    else if (o === 'C') { const q = p; for (let i = 1; i <= 12; i++) { const s = i / 12, r = 1 - s; c.push(p = [0, 1].map(k => r * r * r * q[k] + 3 * r * r * s * n[k] + 3 * r * s * s * n[2 + k] + s * s * s * n[4 + k])); } }
    else if (o === 'Z') c.push(c[0]);
  }
  return out;
}
const dstr = ops => ops.map(([o, n]) => o + n.map(v => +v.toFixed(2)).join(' ')).join('');
const dashes = w => `${w * 3} ${w * 2.2}`;
const pathTag = (a, x = '') => `<path d="${dstr(a.ops)}" fill="${a.f ? esc(inkOf(a.f)) : 'none'}"${a.f && a.fa < 1 ? ` fill-opacity="${a.fa}"` : ''} stroke="${esc(inkOf(a.c))}" stroke-width="${a.w}" stroke-linejoin="round" stroke-linecap="${a.dash ? 'butt' : 'round'}"${a.dash ? ` stroke-dasharray="${dashes(a.w)}"` : ''}${x}/>`;
/** Бумага, которой рисуются страницы: в тёмной теме их можно оставить белыми, без инверсии. */
const pap = () => cfg.paper === 'night' && cfg.keepw ? 'white' : cfg.paper;
const inkOf = c => pap() === 'night' && c === '#17181a' ? '#eceded' : c;
const textTag = a => a.text.split('\n').map((l, i) => `<text x="${a.x}" y="${a.y + a.size * (1.05 + 1.35 * i)}" font-size="${a.size}" font-family="${FONTS[a.font] || 'PdfSans'}"${a.b ? ' font-weight="700"' : ''}${a.i ? ' font-style="italic"' : ''} fill="${esc(inkOf(a.c))}" xml:space="preserve">${esc(l)}</text>`).join('');
/** Исправленный блок: изменившиеся строки закрыты цветом бумаги, новые рисует ядро шрифтом самого документа. Остальные строки видны как были. */
function editTag(a, p) {
  const g = p.rot % 4 && `<g transform="matrix(${[0, `0 1 -1 0 ${p.h} 0`, `-1 0 0 -1 ${p.w} ${p.h}`, `0 -1 1 0 0 ${p.w}`][p.rot % 4]})">`; return g ? g + editIn(a, p) + '</g>' : editIn(a, p);
}
function editIn(a, p) {
  const box = r => r ? `<rect x="${r[0]}" y="${r[1]}" width="${r[2] - r[0]}" height="${r[3] - r[1]}" fill="var(--paper)"/>` : '';
  if (editing === a.id) return box([a.rect[0] - 1, a.rect[1] - 1, a.rect[2] + 1, a.rect[3] + 1]);
  const moved = a.re || Math.abs(a.x - a.at[0]) > .05 || Math.abs(a.y - a.at[1]) > .05, f = a.fit || {}, { w, h } = p, cov = box(moved ? [a.rect[0] - .6, a.rect[1] - .6, a.rect[2] + .6, a.rect[3] + .6] : f.cov);
  let r = moved ? [a.x - 2, a.y - a.size * .05, a.x + Math.max(f.ww || 0, 8) + a.size * .4, a.y + (f.h || a.lh)] : f.reg; if (!r || !p.doc) return cov;
  r = [Math.max(0, Math.floor(r[0])), Math.max(0, r[1]), Math.min(w, Math.ceil(r[2])), Math.min(h, r[3])]; if (r[2] <= r[0] || r[3] <= r[1]) return cov;
  const s = Math.min(8, 2 ** Math.ceil(Math.log2(Math.max(1, ppt() * devicePixelRatio))));
  // Верх и низ точно по точкам картинки, чтобы не задеть соседние строки.
  r[1] = Math.ceil(r[1] * s) / s; r[3] = Math.floor(r[3] * s) / s;
  const { id, fit, k, ...e } = a, key = JSON.stringify([p.doc, p.index, s, pap(), r]) + a.rev; let url = blkUrl.get(key);
  if (!url) { url = TILE + '?ed=' + encodeURIComponent(JSON.stringify({ id: p.doc, i: p.index, s, p: pap(), r, a: { k: 'edit', ...e } })); if (blkUrl.size > 200) blkUrl.clear(); blkUrl.set(key, url); }
  return cov + `<image href="${esc(url)}" x="${r[0]}" y="${r[1]}" width="${r[2] - r[0]}" height="${r[3] - r[1]}" preserveAspectRatio="none"/>`;
}
const blkUrl = new Map();
function paint(n) {
  const [w, h] = dims(n.p), vb = `0 0 ${w} ${h}`, A = n.p.annots;
  n.hl.setAttribute('viewBox', vb); n.ov.setAttribute('viewBox', vb);
  n.hl.innerHTML = A.filter(a => a.k === 'hl').map(a => a.rects.map(r => `<rect x="${r[0]}" y="${r[1]}" width="${r[2] - r[0]}" height="${r[3] - r[1]}" fill="${esc(a.c)}"/>`).join('')).join('');
  let s = A.map(a => a.k === 'cover' ? `<rect x="${a.rect[0]}" y="${a.rect[1]}" width="${a.rect[2] - a.rect[0]}" height="${a.rect[3] - a.rect[1]}" fill="var(--paper)"/>` : a.k === 'img' ? imgTag(a) : a.k === 'path' ? pathTag(a) : a.k === 'edit' ? editTag(a, n.p) : a.k === 'text' ? (editing === a.id ? '' : textTag(a)) : '').join('');
  const g = picked && picked.u === n.p.uid && A.find(a => a.id === picked.id), sc = 1 / ppt();
  if (g) { const b = bounds(g); s += `<rect x="${b[0] - 4 * sc}" y="${b[1] - 4 * sc}" width="${b[2] - b[0] + 8 * sc}" height="${b[3] - b[1] + 8 * sc}" fill="none" stroke="var(--ink)" stroke-width="${1.2 * sc}" stroke-dasharray="${5 * sc} ${4 * sc}"/>${g.k === 'hl' ? '' : `<circle cx="${b[2] + 4 * sc}" cy="${b[3] + 4 * sc}" r="${7 * sc}" fill="var(--paper)" stroke="var(--ink)" stroke-width="${1.6 * sc}"/>`}`; }
  const pk = pic && pic.u === n.p.uid && pic.r;
  if (pk) s += `<rect class="pk" x="${pk[0]}" y="${pk[1]}" width="${pk[2] - pk[0]}" height="${pk[3] - pk[1]}" rx="${3 * sc}" fill="none" stroke-width="${2 * sc}"/>`;
  n.ov.innerHTML = s; n.el.classList.toggle('sel', pgSel?.u === n.p.uid);
  const pc = (x, y) => `left:${x / w * 100}%;top:${y / h * 100}%`;
  if (!n.nt.contains(document.activeElement) || document.activeElement === B) {
    n.nt.innerHTML = (solids.get(n.p.doc + ':' + n.p.index) || []).map((r, i) => `<button class="btn solid m3b" data-a="solid:${n.p.uid}:${i}" style="${n.p.rot ? 'left:50%;top:50%' : pc((r[0] + r[2]) / 2, (r[1] + r[3]) / 2)}">${ic(D.cube)}${t.m3.open}</button>`).join('') + A.filter(a => a.k === 'note').map(a => `<button class="dot" data-note="${a.id}" style="${pc(a.x, a.y)};transform:scale(${Math.min(1, Math.max(.35, ppt() * .8)).toFixed(2)})" aria-label="${esc(t.tools.note)}" title="${esc(a.text)}">${ic('M6 9h12M6 14h8')}</button>` + (noteOpen === a.id ? `<div class="card g thick" style="${pc(a.x, a.y)};${a.x > w * .6 ? 'transform:translateX(-100%)' : ''}"><textarea rows="3" data-nt="${a.id}" placeholder="${esc(t.notePh)}">${esc(a.text)}</textarea><div style="display:flex;justify-content:space-between"><button data-nd="${a.id}" style="color:var(--soft);height:36px">${t.del}</button><button class="quiet" data-nk="1" style="height:36px;border-radius:18px;padding:0 14px">${t.done}</button></div></div>` : '')).join('')
      + (pgSel?.menu && pgSel.u === n.p.uid ? pagePop(n, pc) : '') + (pk ? picPop(pk, pc, doc.view ? ['copy', 'pic'] : ['lift', 'rot', 'copy', 'cut', 'pic']) : '') + (g && g.k === 'img' ? picPop(bounds(g), pc, ['rot', 'copy', 'cut', 'pic', 'del']) : '')
      + (g && g.k !== 'img' ? `<div class="g thick inkbar" style="${pc(bounds(g)[2], bounds(g)[1])}">${['path', 'text', 'hl'].includes(g.k) ? `<button class="sw" data-pc="pl" data-hue="pl" aria-haspopup="dialog" aria-label="${t.hue.color}" title="${t.hue.color}"><i style="background:${g.k === 'hl' ? g.c : inkOf(g.c)};box-shadow:inset 0 0 0 1px rgba(0,0,0,.12)"></i></button>` : ''}${g.k === 'path' && g.ops.at(-1)?.[0] === 'Z' ? fillBtn('pf', g.f, g.fa) : ''}<button class="t" data-del="1" aria-label="${t.del}" title="${t.del}">${ic(D.trash)}</button></div>` : '');
  }
  shade(n);
}
const pb = (k, d, name) => `<button class="t" data-pa="${k}" aria-label="${esc(name)}" title="${esc(name)}">${ic(d)}</button>`;
/** Меню выделенной картинки: каждое действие названо словами. */
function picPop(b, pc, list) {
  const G = t.pg, M = { lift: [D.move, G.lift], rot: [D.rot, G.picRot], copy: [D.copy, G.copy], cut: [D.cut, G.picCut], pic: [D.out, G.pic], del: [D.trash, t.del] };
  return `<div class="g thick pop pmenu" style="${pc(b[2], b[1])}">${list.map(k => `<button class="row" data-pa="i${k}">${ic(M[k][0])}<span>${esc(M[k][1])}</span></button>`).join('')}</div>`;
}
/** Панелька выделенной страницы: перетащить, вставить слева и справа, вырезать, сохранить как PNG, повернуть, удалить. */
function pagePop(n, pc) {
  const low = pgSel.y * ppt() < 80, G = t.pg;
  if (doc.view) return `<div class="g thick pop${low ? ' low' : ''}" style="${pc(pgSel.x, pgSel.y)}">${pb('png', D.img, G.png)}</div>`;
  return `<div class="g thick pop${low ? ' low' : ''}" style="${pc(pgSel.x, pgSel.y)}"><span class="grip" data-pg="1" title="${esc(G.move)}"><svg width="6" height="18" viewBox="0 0 6 18" fill="currentColor" aria-hidden="true"><circle cx="1.5" cy="3" r="1.3"/><circle cx="4.5" cy="3" r="1.3"/><circle cx="1.5" cy="9" r="1.3"/><circle cx="4.5" cy="9" r="1.3"/><circle cx="1.5" cy="15" r="1.3"/><circle cx="4.5" cy="15" r="1.3"/></svg></span>`
    + pb('l', D.insL, clip ? G.lClip : G.l) + pb('r', D.insR, clip ? G.rClip : G.r) + pb('cut', D.cut, G.cut) + pb('png', D.img, G.png) + pb('rot', D.rot, t.rotate) + pb('del', D.trash, t.del) + (imgClip ? `<button class="btn solid" data-pa="paste" style="margin-left:4px">${esc(G.paste)}</button>` : '') + '</div>';
}
/** Выделенный текст и найденные совпадения. */
function shade(n) {
  const [w, h] = dims(n.p), bar = (r, c) => `<i class="${c}" style="left:${r[0] / w * 100}%;top:${r[1] / h * 100}%;width:${(r[2] - r[0]) / w * 100}%;height:${(r[3] - r[1]) / h * 100}%"></i>`;
  let s = selRects(n.p).map(r => bar(r, '')).join('');
  hits.list.forEach((x, i) => { if (x.u === n.p.uid) s += spin(x.rects, n.p).map(r => bar(r, 'f' + (i === hits.at ? ' cur' : ''))).join(''); });
  n.marks.innerHTML = s;
}
const spin = (rects, p) => { let w = p.w, h = p.h, r = rects; for (let k = 0; k < p.rot; k++) { const f = turn(h); r = r.map(q => box([f(q[0], q[1]), f(q[2], q[3])])); [w, h] = [h, w]; } return r; };

function commit(next) { if (doc?.view) return say(t.viewOnly); undo.push(pages); if (undo.length > 200) undo.shift(); redo = []; swap(next); }
function swap(next) {
  const geo = next.length !== pages.length || next.some((p, i) => p.uid !== pages[i].uid || p.rot !== pages[i].rot);
  const at = geo && spot();
  pages = next; if (geo) { sel = null; lay(); size(); restore(at); marksOf(); }
  for (const n of nodes.values()) { const p = pages.find(q => q.uid === n.p.uid); if (p && p !== n.p) { if (p.rot !== n.p.rot) texts.delete(p.uid); n.p = p; paint(n); } }
  place(); draw(); chrome(); if (panel === 'nav') navList();
}
const edit = (u, f) => commit(pages.map(p => p.uid === u ? { ...p, annots: f(p.annots) } : p));
const step = back => { const a = back ? undo : redo, b = back ? redo : undo; if (!a.length) return; b.push(pages); picked = null; swap(a.pop()); repaint(); };
const dirty = () => doc && pages !== saved;

/* ---------- текст ---------- */
async function textOf(p) {
  if (!p.doc) return [];
  let x = texts.get(p.uid);
  if (!x) { x = api('text', { id: p.doc, index: p.index, rot: p.rot }).then(a => Float32Array.from(a)).catch(() => new Float32Array()); texts.set(p.uid, x); x.then(a => texts.set(p.uid, a)); }
  return x;
}
const chars = p => { const a = texts.get(p.uid); return a instanceof Float32Array ? a : null; };
/** Ближайшее место между символами; hit — курсор прямо над буквой. */
function charAt(a, x, y) {
  let best = 1e9, k = 0, hit = false;
  for (let i = 0; i < a.length; i += 5) {
    const l = a[i + 1], tp = a[i + 2], r = a[i + 3], b = a[i + 4]; if (r <= l) continue;
    const dx = x < l ? l - x : x > r ? x - r : 0, dy = y < tp ? tp - y : y > b ? y - b : 0, d = dy * 4 + dx;
    if (d < best) { best = d; k = i / 5 + (x > (l + r) / 2 ? 1 : 0); hit = d === 0; if (hit) break; }
  }
  return { k, hit, d: best };
}
function range() {
  if (!sel) return null;
  const ia = pages.findIndex(p => p.uid === sel.a.u), ib = pages.findIndex(p => p.uid === sel.b.u);
  if (ia < 0 || ib < 0) return null;
  return ia < ib || (ia === ib && sel.a.k <= sel.b.k) ? { i0: ia, k0: sel.a.k, i1: ib, k1: sel.b.k } : { i0: ib, k0: sel.b.k, i1: ia, k1: sel.a.k };
}
function selRects(p) {
  const r = range(), a = chars(p); if (!r || !a) return [];
  const i = pages.findIndex(q => q.uid === p.uid); if (i < r.i0 || i > r.i1) return [];
  const from = i === r.i0 ? r.k0 : 0, to = i === r.i1 ? r.k1 : a.length / 5, out = []; let c = null;
  for (let k = from; k < to; k++) {
    const l = a[k * 5 + 1], tp = a[k * 5 + 2], rr = a[k * 5 + 3], b = a[k * 5 + 4]; if (rr <= l || b <= tp) continue;
    const over = c && Math.min(c[3], b) - Math.max(c[1], tp);
    if (c && over > .5 * Math.min(c[3] - c[1], b - tp) && l > c[0] - 1 && l - c[2] < 3 * (b - tp)) { c[1] = Math.min(c[1], tp); c[2] = Math.max(c[2], rr); c[3] = Math.max(c[3], b); }
    else out.push(c = [l, tp, rr, b]);
  }
  return out;
}
async function copy() {
  const r = range(); if (!r) return; let s = '';
  for (let i = r.i0; i <= r.i1; i++) { const a = await textOf(pages[i]); for (let k = i === r.i0 ? r.k0 : 0; k < (i === r.i1 ? r.k1 : a.length / 5); k++) if (a[k * 5] && a[k * 5] < 0x110000) s += String.fromCodePoint(a[k * 5]); if (i < r.i1) s += '\n'; }
  if (s) navigator.clipboard.writeText(s.replace(/\r\n?/g, '\n').replace(/[\ufffe\u0002]\n?/g, '')).then(() => say(t.copied), fail);
}

/* ---------- положение, возврат, камера ---------- */
const spot = () => { const p = pages[cur]; if (!p) return null; const c = cam(); return { u: p.uid, dx: c.x - L.x[cur], dy: c.y - L.y[cur], z: Z, i: cur }; };
const toCam = s => { let i = pages.findIndex(p => p.uid === s.u); if (i < 0) i = Math.min(s.i, pages.length - 1); return { x: L.x[i] + s.dx, y: L.y[i] + s.dy, z: s.z, i }; };
const restore = s => { if (s) setCam(toCam(s)); };
function mark() { const s = spot(); if (!s) return; const l = places.at(-1); if (l && l.u === s.u && Math.abs(l.dy - s.dy) < 40) return; places.push(s); if (places.length > 50) places.shift(); ahead = []; counter(); }
function hop(back) { const a = back ? places : ahead, b = back ? ahead : places; if (!a.length) return; b.push(spot()); const c = toCam(a.pop()); counter(); fly(c, pages[c.i].uid); }
function where() {
  if (!pages.length) return;
  const c = cam(); let best = 1e12, k = cur;
  for (let i = 0; i < pages.length; i++) {
    const [w, h] = dims(pages[i]), dx = Math.max(L.x[i] - c.x, 0, c.x - L.x[i] - w), dy = Math.max(L.y[i] - c.y, 0, c.y - L.y[i] - h), d = dx * dx + dy * dy;
    if (d < best) { best = d; k = i; if (!d) break; }
  }
  if (k !== cur) { cur = k; counter(); if (panel === 'nav') navList(true); recent(); }
}
const stop = () => { if (flying) { cancelAnimationFrame(flying); flying = null; target = null; } };
/** Камера: отъезжает, переносится и приближается к цели, как взгляд, а не как лифт. */
function fly(c, u) {
  stop();
  const a = cam(), end = () => { flying = null; target = null; setCam(c); if (u) light(u); };
  c = { ...c, z: Math.max(.1, Math.min(8, c.z)) };
  if (still.matches) return end();
  const w0 = vw / ppt(a.z), w1 = vw / ppt(c.z), dx = c.x - a.x, dy = c.y - a.y, u1 = Math.hypot(dx, dy), far = u1 / Math.max(w0, w1), t0 = performance.now();
  target = u; finalZ = c.z; ahead1(u, c.z);
  let frame, T;
  if (far < 5) {
    const rho = 1.3, r2 = rho * rho; let S, at;
    if (u1 < 1) { S = Math.abs(Math.log(w1 / w0)) / rho; at = s => ({ k: s / (S || 1), w: w0 * Math.exp(Math.sign(w1 - w0) * rho * s) }); }
    else {
      const b0 = (w1 * w1 - w0 * w0 + r2 * r2 * u1 * u1) / (2 * w0 * r2 * u1), b1 = (w1 * w1 - w0 * w0 - r2 * r2 * u1 * u1) / (2 * w1 * r2 * u1), r0 = Math.log(Math.sqrt(b0 * b0 + 1) - b0), r1 = Math.log(Math.sqrt(b1 * b1 + 1) - b1);
      S = (r1 - r0) / rho; at = s => ({ k: w0 / (r2 * u1) * (Math.cosh(r0) * Math.tanh(rho * s + r0) - Math.sinh(r0)), w: w0 * Math.cosh(r0) / Math.cosh(rho * s + r0) });
    }
    T = Math.max(280, Math.min(900, 330 * Math.abs(S) + 160));
    frame = e => { const q = at(e * S); setCam({ x: a.x + dx * q.k, y: a.y + dy * q.k, z: vw / q.w * 72 / 96 }); };
  } else {
    // Очень далеко: пролетать сотни страниц незачем, середина пути пропускается.
    const ux = dx / u1, uy = dy / u1, zo = .55, out = 1.4; T = 820;
    frame = e => {
      if (e < .4) { const q = e / .4, k = q * q; setCam({ x: a.x + ux * k * out * w0, y: a.y + uy * k * out * w0, z: a.z * (1 - (1 - zo) * k) }); }
      else { const q = (e - .4) / .6, k = 1 - (1 - q) ** 3; setCam({ x: c.x - ux * (1 - k) * out * w1, y: c.y - uy * (1 - k) * out * w1, z: c.z * (zo + (1 - zo) * k) }); }
    };
  }
  const run = now => { const e = Math.min(1, (now - t0) / T); if (e >= 1) return end(); frame(far < 5 ? e * e * (3 - 2 * e) : e); flying = requestAnimationFrame(run); };
  flying = requestAnimationFrame(run);
}
/** Цель начинает рисоваться ещё до того, как камера к ней долетит. */
const early = new Map();
function ahead1(u, z) {
  early.clear(); const p = pages.find(q => q.uid === u); if (!p?.doc || nodes.has(u)) return;
  const ds = ppt(z) * devicePixelRatio, [w, h] = dims(p), pw = Math.round(w * ds), ph = Math.round(h * ds); if (pw * ph >= 7e6 || pw >= 4096 || ph >= 4096) return;
  const url = `${TILE}?id=${p.doc}&i=${p.index}&r=${p.rot}&p=${pap()}&s=${ds.toFixed(5)}&x=0&y=0&w=${pw}&h=${ph}`, im = new Image();
  api('page', { id: p.doc, index: p.index }).then(() => { im.src = url; early.set(url, im); }, () => {});
}
/** Страница, на которую перешли, мигает синей обводкой и гаснет сама. */
const light = u => { pgSel = pic = null; update(); selCls(); const n = nodes.get(u); if (n) { n.el.classList.remove('lit'); void n.el.offsetWidth; n.el.classList.add('lit'); clearTimeout(n.litT); n.litT = setTimeout(() => n.el.classList.remove('lit'), 1700); } };
function pageCam(i, y = null) {
  const [w, h] = dims(pages[i]), z = Math.max(Z, fitZ(i)), s = ppt(z), tall = h * s > vh - 100;
  const cy = y != null ? y + vh * .2 / s : tall ? (vh / 2 - 76) / s : h / 2;
  return { x: L.x[i] + w / 2, y: L.y[i] + cy, z };
}
/** Страница, вписанная в окно, в середине. Одно и то же положение для команды «до 7», линейки, кнопки, двойного щелчка, миниатюр и ссылок.
 *  Очень длинный лист (таблица, лента) вписывается по ширине и встаёт началом вверх. */
function focusCam(i) {
  const [w, h] = dims(pages[i]), zw = Math.max(vw - 200, vw * .6) / ppt(w), zh = Math.max(vh - 120, vh * .6) / ppt(h), long = zh < zw * .3, z = Math.max(.05, Math.min(8, long ? zw : zh, zw));
  return { x: L.x[i] + w / 2, y: L.y[i] + (long ? (vh / 2 - 76) / ppt(z) : h / 2), z };
}
const inFocus = (i = cur, a = cam()) => { if (!pages[i]) return false; const b = focusCam(i), k = ppt(); return Math.abs(a.z / b.z - 1) < .02 && Math.abs(a.x - b.x) * k < 12 && Math.abs(a.y - b.y) * k < 12; };
function focus(i = cur, note = true) {
  if (!pages[i]) return; leaveLib(); if (note) mark(); sel = null; noteOpen = null; repaint(); fly(focusCam(i), pages[i].uid);
}
function goTo(i, y = null, note = true) { if (!pages[i]) return; if (y == null) return focus(i, note); if (note) mark(); fly(pageCam(i, y), pages[i].uid); }

/* ---------- шкала-линейка ---------- */
const rc = $('#ruler'), tip = $('#tip');
let hover = null, scrub = false;
const posNow = () => { const c = cam(), h = pages[cur] ? dims(pages[cur])[1] : 1; return cur + (cfg.arr === 'cols' ? .5 : Math.max(0, Math.min(.999, (c.y - L.y[cur]) / h))); };
const secAt = i => { let s = null; for (const x of secs) if (x.pos <= i) s = x; return s; };
/** Белые области под линейкой в её координатах: весь прямоугольник страниц или, если листы разделены, каждый видимый лист. */
function whiteAreas() {
  if (pap() === cfg.paper) return [];
  const o = rc.getBoundingClientRect(), k = ppt(), x0 = offX() - scroll.scrollLeft - o.left, y0 = padY() - scroll.scrollTop - o.top;
  if (!cfg.split) return cfg.deskd || glassOn() ? [[x0, y0, L.W * k, L.H * k]] : [[0, 0, o.width, o.height]];
  return [...nodes.values()].map(n => { const [w, h] = dims(n.p); return [x0 + L.x[n.i] * k, y0 + L.y[n.i] * k, w * k, h * k]; }).filter(r => r[0] < o.width && r[0] + r[2] > 0);
}
let rulerT = 0, rst = null;
const ruler = () => { if (!rulerT) rulerT = setTimeout(() => { rulerT = 0; rulerNow(); }, pap() === cfg.paper ? 60 : 0); };
function rulerNow() {
  const w = 52, h = rc.clientHeight, f = devicePixelRatio, n = pages.length, side = cfg.dock === 'right'; if (!n || h < 40) return;
  if (rc.width !== w * f || rc.height !== Math.round(h * f)) { rc.width = w * f; rc.height = Math.round(h * f); }
  if (!rst) { const q = getComputedStyle(B), m = {}; rst = { getPropertyValue: k => m[k] ??= q.getPropertyValue(k) }; }
  const c = rc.getContext('2d'), st = rst, white = whiteAreas();
  c.setTransform(f, 0, 0, f, 0, 0); c.clearRect(0, 0, w, h);
  const m = 10, H = h - 2 * m, y = p => m + p / n * H, per = H / n;
  const unit = [.1, .2, .5, 1, 2, 5, 10, 20, 50, 100].find(u => per * u >= 6) || 200, big = unit < 1 ? 1 : unit * (unit === 2 || unit === 20 ? 5 : 5);
  const now = y(posNow()), at = hover == null ? now : hover, near = v => Math.exp(-((v - at) ** 2) / 700);
  c.lineCap = 'round';
  const draw = (tick, ink) => {
    const line = (p, len, col, wd) => { const v = Math.round(p * f) / f; c.strokeStyle = col; c.lineWidth = wd; c.beginPath(); c.moveTo(side ? 8 : w - 8, v); c.lineTo(side ? 8 + len : w - 8 - len, v); c.stroke(); };
    for (let k = 0; k * unit <= n + 1e-6; k++) { const p = k * unit, major = Math.abs(p / big - Math.round(p / big)) < 1e-6; line(y(p), (major ? 11 : 6) + 9 * near(y(p)), tick, 1); }
    c.globalAlpha = .62; for (const s of secs) if (s.l === 0) line(y(s.pos), 18 + 9 * near(y(s.pos)), ink, 1.4); c.globalAlpha = 1;
    line(now, 34, ink, 2.6);
  };
  draw(st.getPropertyValue('--tick'), st.getPropertyValue('--ink'));
  // Тёмная тема с белыми страницами: над белым листом те же деления рисуются тёмными, граница проходит точно по краю листа.
  if (white.length) { c.save(); c.beginPath(); for (const r of white) c.rect(...r); c.clip(); c.clearRect(0, 0, w, h); draw('rgba(20,22,26,.34)', '#17181a'); c.restore(); }
  rc.setAttribute('aria-valuemin', 1); rc.setAttribute('aria-valuemax', n); rc.setAttribute('aria-valuenow', cur + 1); rc.setAttribute('aria-label', t.pages);
}
let tipT;
function tipAt(cy) {
  const h = rc.clientHeight, n = pages.length, pos = Math.max(0, Math.min(n - .001, (cy - 10) / (h - 20) * n)), i = Math.floor(pos), s = secAt(i), p = pages[i], [w, hh] = dims(p);
  tip.hidden = false; tip.style.top = Math.max(0, Math.min(h - 250, cy - 110)) + 'px';
  if (tip.dataset.i !== String(p.uid)) {
    tip.dataset.i = p.uid; tip.innerHTML = `<img alt="" style="aspect-ratio:${w}/${hh}">${s ? `<b>${esc(s.t)}</b>` : ''}<small>${i + 1} ${t.of} ${n}</small>`;
    clearTimeout(tipT); if (p.doc) tipT = setTimeout(() => { const im = tip.querySelector('img'); if (im && tip.dataset.i === String(p.uid)) im.src = thumb(p, 154); }, 60);
  }
  return { i, f: pos - i };
}
const thumb = (p, width) => { const [w, h] = dims(p), s = width * devicePixelRatio / w; return `${TILE}?id=${p.doc}&i=${p.index}&r=${p.rot}&p=${pap()}&s=${s.toFixed(5)}&x=0&y=0&w=${Math.round(w * s)}&h=${Math.round(h * s)}`; };
rc.addEventListener('pointermove', e => {
  if (!doc) return; hover = e.offsetY; const q = tipAt(e.offsetY);
  if (scrub && Math.abs(e.clientY - scrubY) > 4) scrubbed = true;
  if (scrub && scrubbed) { stop(); const [w, h] = dims(pages[q.i]); setCam({ x: L.x[q.i] + w / 2, y: L.y[q.i] + (cfg.arr === 'cols' ? .5 : q.f) * h, z: focusCam(q.i).z }); }
  ruler();
});
// Щелчок по шкале ставит страницу в фокус; если вести, документ листается в том же масштабе, а при отпускании страница встаёт ровно.
let scrubY = 0, scrubbed = false;
rc.addEventListener('pointerdown', e => { if (!doc) return; const q = tipAt(e.offsetY); scrub = true; scrubbed = false; scrubY = e.clientY; rc.setPointerCapture(e.pointerId); focus(q.i); });
rc.addEventListener('pointerup', () => { if (scrub && scrubbed && doc) fly(focusCam(cur), pages[cur].uid); scrub = false; });
rc.addEventListener('pointercancel', () => { scrub = false; });
rc.addEventListener('pointerleave', () => { if (scrub) return; hover = null; tip.hidden = true; tip.dataset.i = ''; ruler(); });
rc.addEventListener('keydown', e => { const d = { ArrowDown: 1, ArrowUp: -1 }[e.key]; if (d) { e.preventDefault(); goTo(Math.max(0, Math.min(pages.length - 1, cur + d)), null, false); } });
function marksOf() {
  const at = new Map(); pages.forEach((p, i) => { if (p.doc === doc?.id) at.set(p.index, i); });
  secs = outline.filter(o => o.page >= 0 && at.has(o.page)).map(o => ({ t: o.t, l: o.l, pos: at.get(o.page) }));
  const top = Math.min(...secs.map(s => s.l)); secs.forEach(s => s.l -= top);
  // Один общий заголовок на весь документ разделом не считается.
  if (secs.filter(s => s.l === 0).length === 1 && secs.some(s => s.l === 1)) secs.forEach(s => s.l = Math.max(0, s.l - 1));
  secs.sort((a, b) => a.pos - b.pos);
}

/* ---------- панели ---------- */
function chrome() {
  rst = null;
  B.className = ['app', cfg.paper, pap() !== cfg.paper && 'keepw', cfg.deskd && 'deskd', glassOn() && 'glass', S3 && 'solid3', doc?.m3 && 'm3', doc?.view && 'view', cfg.split && 'split', 'd-' + cfg.dock, /left|right/.test(cfg.dock) && 'vert', !doc && 'nodoc', zen && 'zen', (zen || hidden) && 'hide', pgSel && 'haspg', pic && 'haspic', (panel === 'lib' || layered && doc) && 'inlib'].filter(Boolean).join(' ');
  document.documentElement.lang = cfg.lang;
  $('#tl').innerHTML = doc ? `<button class="g pill" data-a="lib" title="${esc(t.lib)}"><span>${esc(doc.name)}</span>${dirty() ? '<i></i>' : ''}</button><nav class="menu">${menus()}</nav>` : '';
  $('#tr').innerHTML = (DEV ? '<em class="devt">Dev</em>' : '') + `<button class="g t inf" data-a="info" aria-label="${t.c.about}" title="${t.c.about}">${ic(D.info)}</button><button class="g t" data-a="view" aria-label="${t.c.prefs}" title="${t.c.prefs}" style="margin-right:8px">${ic(D.view)}</button>` + (TI ? tb('min', D.min, t.min, 'wb') + tb('max', D.max, t.max, 'wb') + tb('quit', D.x, t.close, 'wb') : '');
  if (wall.sig !== cfg.paper) { wall.sig = cfg.paper; wallTint(); }
  bar(); counter(); ruler();
}
const GRIP = () => `<span class="grip" title="${t.grip}"><svg width="6" height="18" viewBox="0 0 6 18" fill="currentColor" aria-hidden="true"><circle cx="1.500" cy="3" r="1.300"/><circle cx="4.500" cy="3" r="1.300"/><circle cx="1.500" cy="9" r="1.300"/><circle cx="4.500" cy="9" r="1.300"/><circle cx="1.500" cy="15" r="1.300"/><circle cx="4.500" cy="15" r="1.300"/></svg></span>`;
/** Свой цвет: радуга, пока выбран готовый, и сам цвет, когда выбран свой. */
const ownBtn = c => `<button class="sw own" data-a="own" data-hue="own" aria-haspopup="dialog" aria-label="${t.hue.own}" title="${t.hue.own}"><i style="${c ? `background:${c};box-shadow:0 0 0 2.5px var(--ink),inset 0 0 0 1px rgba(0,0,0,.12)` : ''}"></i></button>`;
const fillBtn = (k, c, a = 1) => `<button class="sw fil" ${k === 'fill' ? 'data-a="fill"' : `data-pc="${k}"`} data-hue="${k}" aria-haspopup="dialog" aria-label="${t.hue.fill}" title="${t.hue.fill}"><i class="${c ? '' : 'no'}"><b style="${c ? `background:${c};opacity:${a}` : ''}"></b></i></button>`;
/** Цвет вне готовых запоминается, чтобы его можно было выбрать снова. */
const mineAdd = c => { if (!c || SHADES.includes(c) || MARK.includes(c)) return; cfg.mine = [c, ...cfg.mine.filter(x => x !== c)].slice(0, 6); keep(); };
/** Палитра для уже нарисованного: цвет линии, текста, выделения или заливка фигуры. */
function recolor(k, el) {
  const u = picked?.u, id = picked?.id, a = pages.find(p => p.uid === u)?.annots.find(a => a.id === id); if (!a) return;
  const r = el.getBoundingClientRect(); el.blur(); // пока фокус в этой панельке, она не перерисовывается
  hueOpen({ key: k, r, c: k === 'pf' ? a.f || null : a.c, none: k === 'pf', a: k === 'pf' ? a.fa ?? 1 : undefined, mine: cfg.mine, w: t.hue, done: mineAdd,
    pick: (c, o) => edit(u, l => l.map(x => x.id !== id ? x : k === 'pf' ? { ...x, f: c, fa: o } : { ...x, c })) });
}
function bar() {
  if (S3) return solidBar();
  const pen = tool === 'pen', mk = tool === 'marker', tx = tool === 'text', sep = '<span class="sep"></span>';
  let sub = '';
  if (pen || mk || tx) {
    const cols = mk ? MARK : PEN, now = mk ? cfg.ink : cfg.pen;
    sub = `<div class="g bar sub">` + (pen ? D.sh.map((d, i) => tb('shape:' + i, d, t.shapes[i], !erase && cfg.shape === i ? 'on' : '')).join('') + sep : '')
      + (tx ? `${pick('ff', Object.keys(FONTS).map(k => [k, t.fonts[k]]), cfg.font, t.font)}` + tb('bold', D.bold, t.bold, cfg.bold ? 'lit' : '') + tb('ital', D.ital, t.ital, cfg.ital ? 'lit' : '') + sep : '')
      + cols.map(c => `<button class="sw" data-a="color:${c}" aria-label="${t.colors[c]}" title="${t.colors[c]}"><i style="background:${mk ? c : inkOf(c)};box-shadow:0 0 0 ${c === now ? '2.5px' : '0'} var(--ink),inset 0 0 0 1px rgba(0,0,0,.12)"></i></button>`).join('')
      + ownBtn(cols.includes(now) ? null : now) + (pen && !erase && cfg.shape ? fillBtn('fill', cfg.fill, cfg.fa) : '')
      + (pen ? sep + D.ln.map((d, i) => tb('dash:' + i, d, t.lines[i], +cfg.dash === i ? 'lit' : '')).join('') + WID.map((w, i) => `<button class="t ${cfg.w === w ? 'lit' : ''}" data-a="width:${w}" aria-label="${t.sizes[i]}" title="${t.sizes[i]}"><span style="width:${5 + i * 5}px;height:${5 + i * 5}px;border-radius:9px;background:currentColor"></span></button>`).join('') : '')
      + (tx ? sep + `<label class="range">${t.textSize}<input id="fs" type="range" min="6" max="48" value="${cfg.size}"></label>` : sep + tb('erase', D.erase, t.eraser, erase ? 'on' : ''))
      + (pen && !erase && cfg.shape === 2 ? sep + `<label class="range">${t.radius}<input id="rad" type="range" min="0" max="60" value="${cfg.rad}"></label>` : '')
      + (pen && !erase && cfg.shape === 3 ? sep + `<div class="range" style="gap:2px">${t.sides}${tb('sides:-1', D.minus, t.less)}<b style="font-weight:500;min-width:18px;text-align:center">${cfg.sides}</b>${tb('sides:1', D.plus, t.more)}</div>` : '')
      + sep + tb('undo', D.undo, t.undo) + '</div>';
  }
  $('#barwrap').innerHTML = sub + `<div class="g bar" id="bar">${GRIP()}`
    + (doc?.view ? `<i class="tag ${doc.view}">${TAG[doc.view]}</i><span class="ro">${t.viewOnly}</span><button class="btn quiet" data-a="do:saveas">${t.c.savepdf}</button>${can('exact') ? `<button class="btn quiet" data-a="do:exact" title="${esc(doc.own ? t.exactT : t.quickT)}">${label('exact')}</button>` : ''}` : [['select', D.sel], ['text', D.text], ['marker', D.mark], ['pen', D.pen], ['note', D.note], ['sign', D.sign]].map(([k, d]) => tb('tool:' + k, d, t.tools[k], tool === k ? 'on' : '')).join('')) + sep + tb('cmd', D.find, t.all) + tb('do:whole', D.focus, t.c.whole) + tb('zen', zen ? D.unfull : D.full, zen ? t.zenExit : t.zen) + '</div>';
  Glass(document);
  scroll.style.cursor = erase ? 'cell' : { pen: 'crosshair', marker: 'text', text: 'text', note: 'copy' }[tool] || '';
}
let cntKey = '';
function counter() {
  if (!doc) return;
  const b = places.at(-1), i = b ? pages.findIndex(p => p.uid === b.u) : -1, txt = `${cur + 1} ${t.of} ${pages.length}`, key = [i, zen, panel === 'nav', cfg.lang, D.back].join(), old = $('#count [data-a=nav]');
  // При прокрутке меняется только номер страницы: кнопка остаётся на месте, переписывается одна строка.
  if (old && key === cntKey) { if (old.textContent !== txt) old.textContent = txt; return; }
  cntKey = key;
  $('#count').innerHTML = (i >= 0 ? `<button class="${zen ? 'pill bare' : 'g pill'}" data-a="back" title="${t.c.back}, Alt ←">${ic(D.back)}${t.back}: ${i + 1}</button>` : '') + `<button class="${zen ? 'pill bare' : 'g pill'}" data-a="nav" aria-expanded="${panel === 'nav'}" title="${t.pages}, ${t.contents}">${txt}</button>`;
  Glass($('#nav'));
}
let modal = null, shelfEye;
/** Зерно ткани и картона задано шумом SVG, а он считается заново при каждой перерисовке грани. Один раз превращаем его в обычные картинки. */
(async () => {
  const R = document.documentElement, st = getComputedStyle(R);
  for (let i = 0; i < 3; i++) try {
    const im = new Image(); im.src = st.getPropertyValue('--n' + i).trim().slice(5, -2); await im.decode();
    const c = document.createElement('canvas'); c.width = im.width * 2; c.height = im.height * 2; c.getContext('2d').drawImage(im, 0, 0, c.width, c.height);
    const d = c.toDataURL(); R.style.setProperty('--n' + i, `url("${d}")`);
  } catch (e) { console.error(e); }
})();
/** Полки за краем окна не рисуются: у каждой папки шесть граней, и сорок папок сразу видеокарте ни к чему. */
function shelves() {
  shelfEye?.disconnect(); const l = $('.lib.rk'); if (!l) return;
  shelfEye = new IntersectionObserver(es => es.forEach(e => e.target.classList.toggle('far', !e.isIntersecting)), { root: l, rootMargin: '60% 0px' });
  l.querySelectorAll('.shelf').forEach(e => shelfEye.observe(e));
}
/** Настройки, команды и окна, вызванные из библиотеки, ложатся поверх полок. Закрылись, и библиотека на месте, что бы ни было открыто под ней: PDF, Word или модель. */
let layered = false;
const libEl = () => $('#panel>.lib'), leaveLib = () => { if (doc && libEl()) { layered = false; show(null); } };
function show(k, html = '') {
  const P = $('#panel'), over = ['view', 'cmd', 'box'].includes(k) && !!libEl(); $('#panel>.ovl')?.remove();
  if (!k && layered) { layered = false; panel = doc ? 'lib' : null; return; }
  layered = over; panel = k; B.classList.toggle('inlib', k === 'lib' || over && !!doc); if (!k || k === 'lib') setTimeout(shelves, 0);
  if (!k) { P.innerHTML = doc ? '' : home(); if (hits.list.length && doc) { hits = { q: '', list: [], at: -1 }; repaint(); } counter(); return; }
  const put = h => { if (over) P.insertAdjacentHTML('beforeend', `<div class="ovl">${h}</div>`); else P.innerHTML = h; };
  const back = '<div class="back" data-a="shut"></div>';
  if (k === 'lib') { libQ = ''; P.innerHTML = libHtml(); }
  if (k === 'nav') P.innerHTML = back + `<div class="g thick side"><header><label class="go">${ic(D.goto)}<input id="pn" inputmode="numeric" placeholder="${t.goPh}, 1–${pages.length}" aria-label="${t.goPh}" autocomplete="off"></label><div class="tabs"><button data-a="tab:pages" class="${tab === 'pages' ? 'on' : 'quiet'}">${t.pages}</button><button data-a="tab:contents" class="${tab === 'contents' ? 'on' : 'quiet'}">${t.contents}</button></div></header><div class="list scr" id="list"></div></div>`;
  if (k === 'view') put(back + (S3 || over ? view3Html() : viewHtml()));
  if (k === 'cmd') put(back + `<div class="g thick palette"><label>${ic(D.find)}<input id="cmd" placeholder="${t.cmdPh}" aria-label="${t.cmdPh}" autocomplete="off" spellcheck="false" value="${esc(html)}"></label><div class="list scr" id="cl"></div></div>`);
  if (k === 'find') P.innerHTML = `<div class="g thick find"><input id="fq" placeholder="${t.findPh}" aria-label="${t.findPh}" autocomplete="off" value="${esc(hits.q)}"><span id="fn"></span>${tb('hit:-1', D.up, t.prev)}${tb('hit:1', D.down, t.next)}${tb('shut', D.x, t.close)}</div>`;
  if (k === 'box') put(back + `<div class="g thick box">${html}</div>`);
  if (k === 'nav') { navList(); $('#list').onscroll = () => navList(); const s = tab === 'pages' ? cur * 150 - 120 : 0; $('#list').scrollTop = s; }
  if (k === 'cmd') { ci = 0; cmdList(); }
  const f = (over ? $('#panel>.ovl') : P).querySelector('input:not([type=range]):not([type=checkbox])'); f?.focus(); if (k === 'cmd') f.setSelectionRange(f.value.length, f.value.length); counter();
}
/** Путь папки от её места на полке до середины экрана. */
function toMiddle(b) {
  const r = b.getBoundingClientRect(), z = +b.closest('.rack').style.zoom || 1;
  b.style.setProperty('--tx', ((vw / 2 - (r.left + r.width / 2)) / z - 107) + 'px'); b.style.setProperty('--ty', ((vh * .52 - (r.top + r.height / 2)) / z) + 'px');
}
/** Выход в библиотеку: открытие наоборот и вдвое быстрее. Папка закрывается и становится на своё место. */
function shelve() {
  const path = doc?.path; show('lib'); if (!path || still.matches) return;
  const i = store.get('recent', []).findIndex(x => x.path === path), b = i < 0 ? null : $(`#lb [data-a="rec:${i}"]`); if (!b) return;
  const l = $('.lib'), r = b.getBoundingClientRect(); if (r.bottom > vh - 20 || r.top < 60) l.scrollTop += r.top + r.height / 2 - vh / 2;
  if (b.classList.contains('bd')) { toMiddle(b); b.classList.add('pull', 'push'); const end = () => b.classList.remove('pull', 'push'); b.addEventListener('animationend', e => { if (e.target === b) end(); }); setTimeout(end, 700); return; }
  // В остальных видах обложка уменьшается из середины экрана до своего места в списке.
  const q = b.getBoundingClientRect(), k = cfg.lib === 'list' ? 1.04 : Math.min(3.4, vh * .7 / q.height);
  b.style.animation = 'none';
  b.animate([{ transform: `translate(${vw / 2 - q.left - q.width / 2}px,${vh / 2 - q.top - q.height / 2}px) scale(${k})`, zIndex: 9, position: 'relative' }, { transform: 'none', zIndex: 9, position: 'relative' }], { duration: 340, easing: 'cubic-bezier(.25,.8,.3,1)' });
}
const home = () => libHtml(true);
/** Библиотека: недавние документы разложены по скоросшивателям, один скоросшиватель на папку диска. */
let libAt = null;
// Синий, зелёный и оранжевый заняты: это Word, Excel и презентации.
const TONE = ['#a33b3b', '#6b5fa8', '#5d6875', '#8f4668', '#a08a3e', '#3d4148'];
/** Вид файла узнаётся по папке: PDF стоит в регистраторах (толщина по числу страниц), Word в картонной папке на резинке,
    Excel в книге учёта с тканевым переплётом, презентация в прозрачной обложке на пружине.
    Класс, ширина, высота и глубина в условных единицах сцены. */
const kindOf = d => { const k = kindDoc(d); return k === 'solid' ? ['cd', 26, 134, 126] : k === 'word' ? ['word', d.n > 60 ? 38 : 28, 182, 154] : k === 'sheet' ? ['sheet', 32, 166, 142] : k === 'slides' ? ['slides', 28, 140, 176] : d.n > 150 ? ['thick', 58, 190, 168] : d.n > 20 ? ['thin', 39, 190, 168] : ['slim', 29, 190, 168]; };
let libQ = '';
/** Папки диска с их документами: отобранные поиском и в выбранном порядке. Искать можно по имени, папке и виду файла. */
function libSets() {
  const words = libQ.toLowerCase().split(/\s+/).filter(Boolean), m = new Map(), by = (x, y) => x.localeCompare(y, cfg.lang, { numeric: true, sensitivity: 'base' }), O = { pdf: 0, solid: 1, word: 2, sheet: 3, slides: 4 };
  store.get('recent', []).forEach((x, i) => {
    const dir = x.path.replace(/[\\/][^\\/]*$/, ''), k = kindDoc(x), hay = (x.name + ' ' + (dir.split(/[\\/]/).pop() || dir) + ' ' + TAG[k] + ' ' + { pdf: '', solid: 'model модель cd диск', word: 'word', sheet: 'excel', slides: 'powerpoint' }[k]).toLowerCase();
    if (!words.every(w => hay.includes(w))) return; if (!m.has(dir)) m.set(dir, []); m.get(dir).push({ ...x, i });
  });
  const S = [...m].map(([dir, docs]) => ({ dir, name: dir.split(/[\\/]/).pop() || dir, docs }));
  if (cfg.sort === 'name') { S.sort((x, y) => by(x.name, y.name)); S.forEach(s => s.docs.sort((x, y) => by(x.name, y.name))); }
  if (cfg.sort === 'kind') S.forEach(s => s.docs.sort((x, y) => O[kindDoc(x)] - O[kindDoc(y)] || by(x.name, y.name)));
  return S;
}
function libHtml(isHome) {
  const any = store.get('recent', []).length, v = cfg.lib;
  return `<div class="lib ${isHome ? 'home' : 'g thick'} ${v === 'rack' || !any ? 'rk' : ''}">${LOGO()}<header><div><h1>${t.lib}</h1><p>${t.homeT}</p></div><span>${isHome ? '' : `<button class="btn quiet todoc" data-a="shut">${ic(D.back)}${t.toDoc}</button>`}<button class="btn solid" data-a="open">${t.open}</button></span></header>`
    + (any ? `<div class="seek"><label class="sk">${ic(D.find)}<input id="lq" type="search" placeholder="${t.libFind}" aria-label="${t.libFind}" autocomplete="off" spellcheck="false" value="${esc(libQ)}"></label><label class="so">${t.sortT}${pick('ls', Object.entries(t.sorts), cfg.sort, t.sortT)}</label><span class="vs">${['rack', 'tiles', 'small', 'list'].map((k, i) => tb('libv:' + k, [D.rack, D.grid, D.gridS, D.list][i], t.libv[i], v === k ? 'lit' : '')).join('')}</span></div>` : '')
    + `<div id="lb">${libBody()}</div></div>`;
}
function libBody() {
  let S = libSets(); const v = cfg.lib; if (libQ.trim() && !S.length) return `<p class="none">${t.libNone}</p>`;
  // Найденное стоит вместе, а не по одной папке на полку.
  if (libQ.trim()) { const docs = S.flatMap(s => s.docs.map(d => ({ ...d, from: s.name }))); S = [{ dir: '', name: t.libGot + ': ' + docs.length, docs }]; }
  const meta = d => (d.from ? esc(d.from) + ', ' : '') + `${t.pageS} ${d.page + 1} ${t.of} ${d.n}`;
  // Длинное имя сокращается в середине: в конце обычно версия или номер, по ним файлы и различают.
  const brief = n => { n = n.replace(/\.[a-z]{3,4}$/i, ''); return n.length > 34 ? n.slice(0, 21).trimEnd() + '…' + n.slice(-12).trimStart() : n; };
  let body = '';
  if (v === 'rack' || !S.length) {
    // Одна папка диска занимает одну полку; если регистраторы не помещаются, полка продолжается ниже.
    // В кадре две полки целиком и начало третьей: видно и коллекцию, и что она продолжается.
    const sc = Math.max(1, Math.min(2.2, (vh - 208) / 2.3 / 226)), RW = Math.round((vw - 2 * Math.max(vw * .06, 24)) / sc), W = RW - 12, rows = [];
    for (const s of S) { let row = null, used = 1e9; for (const d of s.docs) { const k = kindOf(d); if (used + k[1] + 3 > W) { rows.push(row = { name: used === 1e9 ? s.name : '', dir: s.dir, docs: [] }); used = 0; } row.docs.push([d, k, used]); used += k[1] + 3; } }
    if (!S.length) rows.push({ name: t.libEmpty, docs: [] });
    let hsh = 0; const tone = s => { hsh = 0; for (const c of s) hsh = (hsh * 31 + c.charCodeAt(0)) >>> 0; return TONE[hsh % 6]; };
    body = `<div class="rack" style="zoom:${sc.toFixed(3)};width:${RW}px;--s:${sc.toFixed(3)}">${rows.map(r => `<div class="shelf"><i class="board">${r.docs.map(([, k, x]) => `<i class="sd" style="left:${x}px;width:${k[1] + 30}px;--w:${k[1] + 6}px"></i>`).join('')}</i><div class="bds">${r.docs.map(([d, k, x]) => `<button class="bd k-${k[0]} ${x + k[1] / 2 < W / 2 ? 'lf' : 'rt'}" data-a="rec:${d.i}" style="--c:${tone(d.name)};--w:${k[1]}px;--h:${k[2]}px;--d:${k[3]}px" aria-label="${esc(d.name)}"><i class="f in"${d.cover ? ` style="background-image:url(${esc(d.cover)})"` : ''}></i><i class="f sl"></i><i class="f sr"></i><i class="f tp"></i><i class="f sp"><span class="lb"><b>${TAG[kindDoc(d)]}</b><span>${esc(brief(d.name))}</span></span><i class="ring"></i></i><span class="nm"><b>${esc(d.name)}</b>${meta(d)}</span></button>`).join('')}</div><div class="beam" title="${esc(r.dir || '')}">${r.name ? `<b>${esc(r.name)}</b>` : ''}</div></div>`).join('')}</div>`;
  } else body = S.map(s => `<h2 title="${esc(s.dir)}">${esc(s.name)}</h2><div class="docs v-${v}">${s.docs.map((d, k) => `<button data-a="rec:${d.i}" style="--i:${k}" title="${esc(d.path)}">${`<i class="tag ${kindDoc(d)}">${TAG[kindDoc(d)]}</i>`}${v === 'list' ? '' : d.cover ? `<img alt="" src="${esc(d.cover)}">` : `<span class="nocover">${ic(D.file)}</span>`}<b>${esc(d.name)}</b><small>${meta(d)}</small></button>`).join('')}</div>`).join('');
  return body;
}
function cover() {
  const d = doc, p = pages[0]; if (!d || !p?.doc || d.cover) return; const im = new Image(); im.crossOrigin = 'anonymous';
  im.onload = () => { try { const c = document.createElement('canvas'); c.width = im.naturalWidth; c.height = im.naturalHeight; c.getContext('2d').drawImage(im, 0, 0); const u = c.toDataURL('image/jpeg', .82); if (doc?.path === d.path) { doc.cover = u; recent(); } } catch (e) { console.error(e); } };
  im.src = thumb(p, 170).replace(/p=\w+/, 'p=white');
}
const three = (list, act, on, names, extra = () => '') => `<div class="three">${list.map((v, i) => `<button data-a="${act}:${v}" aria-pressed="${on === v}" class="${on === v ? 'solid' : 'quiet'}">${extra(i)}${names[i]}</button>`).join('')}</div>`;
const glassHtml = () => `<label>${t.glass}<input type="checkbox" id="glass" ${cfg.glass ? 'checked' : ''}></label>${cfg.glass ? `<label class="ln">${t.glassT}<input type="range" id="clear" min="0" max="100" value="${cfg.clear}" style="width:120px"></label>` : ''}`;
/** Градиент нравится не всем: значок можно сделать чёрно-белым. */
const appIcon = () => win('icon', { mono: cfg.icon === 'mono' }).catch(() => {});
const iconHtml = () => `<div class="ln">${t.icon}${pick('ic', Object.entries(t.icons), cfg.icon, t.icon)}</div>`;
const site = p => win('url', { url: 'https://github.com/soobshoob/Space.pdf' + p }).catch(fail);
const langHtml = () => iconHtml() + `<div class="ln">${t.lang}<span style="display:flex;gap:6px">${[['uk', 'Українська'], ['en', 'English']].map(([k, n]) => `<button class="pill ${cfg.lang === k ? 'solid' : 'quiet'}" data-a="lang:${k}">${n}</button>`).join('')}</span></div><label>${t.upd.auto}<input type="checkbox" id="upd1" ${cfg.upd ? 'checked' : ''}></label>`;
/** Настройки при открытой модели: страницам незачем быть здесь, а тема, стекло, место панели и язык нужны. */
const view3Html = () => `<div class="g thick view"><small>${t.m3.back}</small>${three(['white', 'grey', 'night'], 'paper', cfg.paper, t.papers)}${glassHtml()}<div class="ln">${t.m3.dock}${pick('dk', ['bottom', 'left', 'top', 'right'].map(k => [k, t.dockTo[k]]), cfg.dock, t.m3.dock)}</div>${langHtml()}</div>`;
const viewHtml = () => `<div class="g thick view"><small>${t.order}</small>${three(['col', 'rows', 'cols'], 'arr', cfg.arr, t.arr, i => ic(D.arr[i], '0 0 40 34'))}
${cfg.arr === 'col' ? '' : `<div class="ln">${cfg.arr === 'rows' ? t.perRow : t.perCol}<span style="display:flex;align-items:center">${tb('per:-1', D.minus, t.less)}<b style="font-weight:500;min-width:22px;text-align:center">${cfg.per}</b>${tb('per:1', D.plus, t.more)}</span></div>`}
<label>${t.split}<input type="checkbox" id="split" ${cfg.split ? 'checked' : ''}></label><small>${t.paper}</small>${three(['white', 'grey', 'night'], 'paper', cfg.paper, t.papers)}${cfg.paper === 'night' ? `<label>${t.keepw}<input type="checkbox" id="keepw" ${cfg.keepw ? 'checked' : ''}></label>${cfg.keepw && !glassOn() ? `<label>${t.deskd}<input type="checkbox" id="deskd" ${cfg.deskd ? 'checked' : ''}></label>` : ''}` : ''}
${glassHtml()}
<div><div class="ln"><small>${t.zoom}</small><span id="zv">${Math.round(Z * 100)}%</span></div><input type="range" id="zoom" aria-label="${t.zoom}" min="-332" max="300" value="${Math.round(Math.log2(Z) * 100)}"></div>
<label>${t.autohide}<input type="checkbox" id="auto" ${cfg.auto ? 'checked' : ''}></label>${langHtml()}</div>`;
function navList(follow) {
  const l = $('#list'); if (!l) return;
  if (tab === 'contents') {
    const now = secAt(cur);
    if (!l._c || !follow) l.innerHTML = secs.length ? secs.map((s, i) => `<button class="ol row" data-a="sec:${i}" style="padding-left:${12 + s.l * 16}px;${s === now ? 'background:var(--press)' : ''}"><span>${esc(s.t)}</span><span>${s.pos + 1}</span></button>`).join('') : `<div class="empty">${t.noContents}</div>`;
    return;
  }
  const H = 150, a = Math.max(0, Math.floor(l.scrollTop / H) - 1), b = Math.min(pages.length, a + Math.ceil(l.clientHeight / H) + 3);
  let s = l.querySelector('.sz'); if (!s) { l.innerHTML = '<div class="sz"></div>'; s = l.firstChild; }
  s.style.height = pages.length * H + 'px';
  const want = new Map(); for (let i = a; i < b; i++) want.set(pages[i].uid + '/' + pages[i].rot + '/' + pap(), i);
  for (const e of [...l.querySelectorAll('.th')]) if (!want.has(e.dataset.k)) e.remove();
  for (const [k, i] of want) {
    let e = l.querySelector(`.th[data-k="${k}"]`); const p = pages[i];
    if (!e) { e = document.createElement('div'); e.dataset.k = k; const [w, h] = dims(p), tw = Math.min(180, 136 * w / h); e.innerHTML = `<button aria-label="${t.goPage}${i + 1}"><img alt="" draggable="false" style="width:${tw}px;aspect-ratio:${w}/${h}" ${p.doc ? `src="${thumb(p, tw)}"` : ''}></button><div>${tb('', D.rot, t.rotate)}<span></span>${tb('', D.trash, t.del)}</div>`; l.appendChild(e); }
    e.className = 'th' + (i === cur ? ' cur' : ''); e.style.top = i * H + 'px'; e.dataset.i = i; e.querySelector('span').textContent = i + 1;
    const [r, d] = e.querySelectorAll('.t'); r.dataset.a = 'rot1:' + i; d.dataset.a = 'del1:' + i;
  }
}

/* ---------- команды ---------- */
let ci = 0, cl = [];
const COMMANDS = [
  ['file', [['open', D.file, 'Ctrl O'], ['lib', D.lib], ['save', D.save, 'Ctrl S'], ['saveas', D.save, 'Ctrl Shift S'], ['word', D.out, '', 'word docx export convert експорт конвертувати ворд'], ['txt', D.out, '', 'txt text export експорт'], ['print', D.print, 'Ctrl P', 'друкувати'], ['exact', D.view, '', 'office word powerpoint точний вигляд exact швидкий quick'], ['image', D.img, '', 'png сторінку page'], ['images', D.out, '', 'picture extract витягти ілюстрацію картинку']]],
  ['edit', [['undo', D.undo, 'Ctrl Z'], ['redo', D.redo, 'Ctrl Y'], ['text', D.text, '', 'add text додати текст шрифт font'], ['marker', D.mark, '', 'highlight виділити'], ['pen', D.pen, '', 'shapes'], ['note', D.note], ['sign', D.sign, '', 'підпис'], ['eraser', D.erase], ['picture', D.img, '', 'image photo картинка ілюстрація']]],
  ['pages', [['order', D.pages, '', 'reorder thumbnails'], ['merge', D.merge, '', 'об’єднати merge'], ['extract', D.out, '', 'split розділити'], ['delete', D.trash], ['rotate', D.rot], ['insert', D.plus]]],
  ['nav', [['goto', D.goto, 'Ctrl G', 'go to goto до на'], ['find', D.find, 'Ctrl F', 'search пошук'], ['contents', D.list, '', 'outline закладки'], ['back', D.back, 'Alt ←'], ['fwd', D.fwd, 'Alt →'], ['first', D.up, 'Ctrl Home'], ['last', D.down, 'Ctrl End']]],
  ['view', [['zen', D.full, 'F11', 'focus фокус full screen весь екран'], ['fit', D.fitw, 'Ctrl 0'], ['whole', D.focus, 'Ctrl 9', 'фокус сторінка цілком focus whole page fit'], ['col', D.list], ['rows', D.grid, '', 'matrix матриця'], ['cols', D.grid, '', 'matrix матриця'], ['split', D.pages, '', 'sheets аркуші'], ['solid', D.cube, '', '3d модель model'], ['glass', D.night || D.pages, '', 'liquid glass скло скляне тло тема theme фон background'], ['night', D.moon, '', 'dark темна'], ['keepw', D.pages, '', 'white pages dark theme білі сторінки темна тема'], ['dock', D.dock, '', 'toolbar'], ['lang', D.lang, '', 'language мова english українська ua укр англ'], ['prefs', D.view, '', 'settings параметри вигляд view']]],
  ['about', [['about', D.info], ['tour', D.info, '', 'tour help довідка навчання'], ['update', D.down, '', 'версія version'], ['default', D.file, '', 'за замовчуванням програма default app windows'], ['cmd', D.find, 'Ctrl Shift P']]]
];
/** Меню просмотра 3D: только то, что относится к модели, и общие настройки. */
const MENU3 = [
  ['file', [['open', D.file, 'Ctrl O'], ['lib', D.lib], ['saveas', D.save, 'Ctrl Shift S'], ['s3png', D.img, '', 'image картинка зображення'], ['print', D.print, 'Ctrl P', 'друкувати'], ['s3page', D.back, 'Esc', 'page сторінка']]],
  ['look', [['s3front', 'front', '1'], ['s3top', 'top', '2'], ['s3left', 'left', '3'], ['s3iso', 'iso', '4'], ['s3fit', D.fitp, 'F'], ['s3rule', D.ruler, 'L', 'виміряти відстань measure'], ['s3cut', D.cut3, 'C', 'розріз сечение cut'], ['zen', D.full, 'F11', 'full screen весь екран']]],
  ['set', [['prefs', D.view, '', 'settings параметри'], ['glass', D.pages, '', 'liquid glass скло тло тема theme фон background'], ['night', D.moon, '', 'dark темна'], ['dock', D.dock, '', 'toolbar'], ['lang', D.lang, '', 'language мова english українська']]],
  ['help', [['s3help', D.info, '', 'help клавіші миша keys mouse'], ['about', D.info], ['tour', D.info, '', 'tour help довідка навчання'], ['update', D.down, '', 'версія version'], ['default', D.file, '', 'за замовчуванням програма default app windows'], ['cmd', D.find, 'Ctrl Shift P']]]
];
const cmds = () => S3 ? MENU3 : COMMANDS;
/** Чего нет у файла, который открыт только для просмотра. */
const EDITS = new Set(['save', 'undo', 'redo', 'text', 'marker', 'pen', 'note', 'sign', 'eraser', 'picture', 'order', 'merge', 'delete', 'rotate', 'insert']);
/** Точный вид есть только у файлов, которые программа рисует сама: остальные и так готовит Office. */
const OWN = /\.(docx|docm|dotx|pptx|pptm|ppsx)$/i;
const can = k => DEV && k === 'default' || S3 && k === 'tour' ? false : S3 ? !/^s3/.test(k) || S3.on3 || k === 's3page' || k === 's3help' : k === 'solid' ? !!doc?.m3 : k === 'exact' ? !!doc?.view && OWN.test(doc.path) : !doc?.view || !(EDITS.has(k) || k === doc.view);
const NEXT = { bottom: 'left', left: 'top', top: 'right', right: 'bottom' };
/** Название команды говорит, что случится сейчас, а не как она называется вообще. */
const label = k => k === 'saveas' && doc?.view ? t.c.savepdf : k === 'exact' && doc && !doc.own ? t.c.quick : k === 'keepw' ? (pap() !== cfg.paper ? t.c.keepwOff : t.c.keepw) : k === 'night' ? (cfg.paper === 'night' ? t.c.day : t.c.night) : k === 'split' ? (cfg.split ? t.c.splitOff : t.c.split) : k === 'glass' ? (cfg.glass ? t.c.glassOff : t.c.glass) : k === 'zen' && zen ? t.zenExit : k === 'dock' ? t.c.dock + ': ' + t.dockTo[NEXT[cfg.dock]] : t.c[k];
const tick = k => S3 ? (k === 's3' + S3.on || k === 's3rule' && S3.tool || k === 's3cut' && S3.cut ? '✓' : '') : k === cfg.arr ? '✓' : '';
/** Настройки живут в кнопке справа вверху, поэтому в меню их нет; в палитре команд они находятся. */
const menus = () => cmds().filter(([g]) => g !== 'set').map(([g, items]) => [g, items.filter(([k]) => k !== 'prefs' && can(k))]).filter(x => x[1].length).map(([g, items]) => `<div class="mi"><button class="mt" aria-haspopup="true">${t.g[g]}</button><div class="ddw"><div class="dd g thick">${items.map(([k, d, hint = '']) => `<button class="row" data-a="do:${k}">${ic3(d)}<span>${esc(label(k))}</span><em>${tick(k) || hint}</em></button>`).join('')}</div></div></div>`).join('') + tb('do:cmd', D.find, t.all) + tb('do:zen', D.full, t.c.zen);
const VERB = { delete: 'delete|видалити', extract: 'extract|витягти', rotate: 'rotate|повернути', print: 'print|друк|друкувати' };
const parse = s => { const out = []; for (const part of s.split(',')) { const m = part.trim().match(/^(\d+)(?:\s*[-–]\s*(\d+))?$/); if (!m) return null; const a = +m[1], b = +(m[2] || m[1]); if (a < 1 || b > pages.length || a > b) return null; for (let i = a; i <= b; i++) if (!out.includes(i - 1)) out.push(i - 1); } return out; };
function cmdList() {
  const raw = $('#cmd').value.trim(), q = raw.toLowerCase(), groups = []; cl = [];
  const add = (g, d, name, hint, run) => { let x = groups.at(-1); if (!x || x.g !== g) groups.push(x = { g, h: '' }); const i = cl.push(run) - 1; x.h += `<button class="row ${i === ci ? 'sel' : ''}" data-a="run:${i}">${ic3(d)}<span>${esc(name)}</span><em>${hint}</em></button>`; };
  const go = doc && !S3 && q.match(/^(?:(?:go\s*to|goto|to|до|на|перейти(?:\s+(?:на|до))?|сторінка|стор\.?|page)\s*(\d*)|(\d+))$/);
  if (go) { const n = +(go[1] || go[2] || 0); if (n >= 1 && n <= pages.length) add(t.goG, D.goto, t.goPage + n, 'Enter', () => { show(null); goTo(n - 1); }); else add(t.goG, D.goto, n ? t.goNo + pages.length : t.goHint + pages.length, '', () => {}); }
  for (const k in VERB) { const m = doc && !S3 && !layered && can(k) && q.match(new RegExp('^(?:' + VERB[k] + ')\\s+([\\d,\\s–-]+)$')); if (m) { const l = parse(m[1]); add(t.g.pages, D.pages, t.c[k] + ': ' + (l ? t.pgs + m[1].trim() : t.rangeTip), l ? 'Enter' : '', () => { if (l) { show(null); act[k](l); } }); } }
  for (const [g, items] of cmds()) for (const [k, d, hint = '', x = ''] of items) {
    if ((!doc || layered) && !['open', 'lang', 'night', 'zen', 'glass', 'lib', 'about', 'update', 'tour', 'default', ...(layered ? ['prefs', 'dock'] : [])].includes(k)) continue; if (!can(k)) continue;
    if (!q || [T.uk.c[k], T.en.c[k], T.uk.g[g], T.en.g[g], x].join(' ').toLowerCase().includes(q)) add(t.g[g], d, label(k), hint || tick(k), () => { show(null); act[k](); });
  }
  // Слово, которого нет среди команд, скорее всего ищут в самом документе.
  if (doc && !S3 && q.length > 1 && !go) add(t.c.find, D.find, t.inDoc + (cfg.lang === 'en' ? ' “' + raw + '”' : ' «' + raw + '»'), cl.length ? '' : 'Enter', () => { show('find'); const f = $('#fq'); f.value = raw; f.dispatchEvent(new Event('input', { bubbles: true })); });
  ci = Math.min(ci, Math.max(0, cl.length - 1));
  $('#cl').innerHTML = cl.length ? groups.map(g => `<small>${g.g}</small>${g.h}`).join('') : `<div class="empty">${t.noCmd}</div>`;
  $('#cl .sel')?.scrollIntoView({ block: 'nearest' });
}
const relay = (keepAt = true) => { const s = spot(); lay(); size(); if (keepAt) restore(s); update(); };
function setArr(a) {
  if (cfg.arr === a) return; setTimeout(chrome, 0); const u = cur; cfg.arr = a; keep(); lay();
  const z = a === 'col' ? Math.max(.4, wideZ()) : a === 'rows' ? Math.min(1.35, (vw - 160) / ppt(L.W)) : Math.min(1.35, (vh - 150) / ppt(L.H)), [w, h] = dims(pages[u]);
  Z = z; size(); setCam({ x: a === 'rows' ? L.W / 2 : L.x[u] + w / 2, y: a === 'cols' ? L.H / 2 : L.y[u] + Math.min(h / 2, (vh / 2 - 76) / ppt()), z });
}
const setTool = k => { if (doc?.view && k !== 'select') return say(t.viewOnly); sel = null; picked = null; erase = false; if (k === 'sign') { signBox(); return; } tool = k; hidden = false; chrome(); repaint(); };
const act = {
  async tour() { if (!await safe()) return; show(doc ? 'lib' : null); tour.start(); },
  async open() { if (tour.on && tour.step >= 0 && !doc?.demo) return sample(); if (!await safe()) return; const l = await win('pick', {}); if (l?.[0]) open(l[0]); },
  save: () => save(), exact: () => exact(), saveas: () => save(true), print: l => print(l), word: () => turn2('docx'), txt: () => turn2('txt'),
  async image(i) { if (i == null) i = pages.findIndex(p => p.uid === pgSel?.u); if (i < 0) return say(t.pickPage); const f = await win('target', { ext: 'png', name: base() + ' ' + (i + 1) + '.png' }); if (f) api('png', { path: f, page: wire(pages[i]) }).then(() => say(t.saved), fail); },
  goto: () => show('cmd', cfg.lang === 'en' ? 'to ' : 'до '), find: () => show('find'), contents: () => { tab = 'contents'; show('nav'); }, order: () => { tab = 'pages'; show('nav'); },
  back: () => hop(true), fwd: () => hop(false), first: () => goTo(0), last: () => goTo(pages.length - 1),
  async merge() { const l = await win('pick', { many: true }); if (l?.length) merge(l); },
  async extract(l) { if (!l) return show('cmd', cfg.lang === 'en' ? 'extract ' : 'витягти '); const f = await win('target', { name: base() + t.part + '.pdf' }); if (f) api('save', { id: 0, path: f, pages: l.map(i => wire(pages[i])) }).then(() => say(t.saved), fail); },
  delete(l) { if (!l) return show('cmd', cfg.lang === 'en' ? 'delete ' : 'видалити '); if (l.length >= pages.length) return say(t.onePage); const s = new Set(l); commit(pages.filter((_, i) => !s.has(i))); },
  async rotate(l = [cur]) { await finish(); picked = null; const s = new Set(l); commit(pages.map((p, i) => s.has(i) ? { ...p, rot: (p.rot + 1) % 4, annots: p.annots.map(a => map(a, turn(dims(p)[1]), 1)) } : p)); },
  insert() { const [w, h] = dims(pages[cur]), n = pages.slice(); n.splice(cur + 1, 0, { uid: ++uid, doc: 0, index: 0, rot: 0, w, h, annots: [], seen: true }); commit(n); goTo(cur + 1); },
  text: () => setTool('text'), marker: () => setTool('marker'), pen: () => setTool('pen'), note: () => setTool('note'), sign: () => setTool('sign'), eraser() { if (doc.view) return say(t.viewOnly); if (tool !== 'marker' && tool !== 'pen') setTool('pen'); erase = true; bar(); }, undo: () => step(true), redo: () => step(false),
  zen() { zen = !zen; hidden = false; if (zen) { tool = 'select'; erase = false; } win('full', { on: zen }); chrome(); repaint(); if (zen) wake(4500); say(zen ? S3 ? t.zenOn3 : t.zenOn : t.zenOff); }, fit() { const s = spot(); s.z = Math.min(8, (vw - 60) / ppt(cfg.arr === 'col' ? L.W : dims(pages[cur])[0])); s.dx = dims(pages[cur])[0] / 2; fly(toCam(s)); }, whole: () => focus(),
  col: () => setArr('col'), rows: () => setArr('rows'), cols: () => setArr('cols'), split() { cfg.split = !cfg.split; keep(); chrome(); relay(); }, night() { cfg.paper = cfg.paper === 'night' ? 'white' : 'night'; keep(); chrome(); repaint(); draw(); }, dock() { cfg.dock = NEXT[cfg.dock]; keep(); chrome(); },
  lang: () => lang(cfg.lang === 'uk' ? 'en' : 'uk'),
  glass(v) { cfg.glass = v == null ? !cfg.glass : v; keep(); chrome(); wallShow(); ruler(); },
  keepw(v) { cfg.keepw = v == null ? !cfg.keepw : v; if (cfg.keepw && cfg.paper !== 'night') cfg.paper = 'night'; keep(); chrome(); repaint(); draw(); },
  lib: () => shelve(), cmd: () => show('cmd'),
  github: () => win('url', { url: 'https://github.com/soobshoob' }).catch(fail),
  update: () => updCheck(true), prefs: () => show('view'), s3page: () => leave3(), ...Object.fromEntries(VIEWS3.map(k => ['s3' + k, () => hand.s3view(k)])), s3fit: () => hand.s3fit(), s3rule: () => hand.s3rule(), s3cut: () => hand.s3cut(),
  async s3png() { const u = S3.v.shot(), f = await win('target', { ext: 'png', name: base() + '.png' }); if (f) api('write', { path: f, data: u }).then(() => say(t.saved), fail); },
  s3help: () => show('box', `<b>${t.m3.helpT}</b><dl class="facts keys3">${t.m3.keys.map(([k, v]) => `<dt>${k}</dt><dd>${v}</dd>`).join('')}</dl><div class="fl"><button class="btn solid" data-a="shut">${t.done}</button></div>`),
  solid() { const i = pages.findIndex(p => solids.has(p.doc + ':' + p.index)); if (i >= 0) openSolid(pages[solids.has(pages[cur]?.doc + ':' + pages[cur]?.index) ? cur : i].uid, 0); },
  async default() { if (await win('default', {}).catch(() => false)) return say(t.defOk); say(t.defT); defWait = true; win('default', { ask: true }).catch(fail); },
  about: () => show('box', `${LOGO()}<span>${t.aboutT}</span><dl class="facts"><dt>${t.aboutV}</dt><dd>${VERSION}<span class="lk"><button data-a="upd:check">${t.upd.check}</button></span></dd><dt>${t.tour.help}</dt><dd><button data-a="cmd">${ic(D.find)}${t.allT}</button><kbd>Ctrl Shift P</kbd><span class="lk"><button data-a="do:tour">${ic(D.view)}${t.tour.name}</button></span></dd><dt>${t.aboutA}</dt><dd><button data-a="github">${ic(D.link)}github.com/soobshoob</button></dd><dt>${t.aboutL}</dt><dd>${t.aboutLT}<span class="lk"><button data-a="licence">${ic(D.link)}${t.aboutLR}</button><button data-a="parts">${ic(D.link)}${t.aboutLP}</button></span></dd><dt>${t.aboutE}</dt><dd>PDFium</dd></dl><div class="fl">${DEV ? '' : `<button class="btn quiet" data-a="do:default">${t.def}</button>`}<button class="btn solid" data-a="shut">${t.done}</button></div>`),
  async picture() {
    if (TI) { const l = await win('pick', { kind: 'image' }); if (l?.[0]) addImage(TILE + '?img=' + encodeURIComponent(l[0]), null, /\.jpe?g$/i.test(l[0])); return; }
    const i = document.createElement('input'); i.type = 'file'; i.accept = 'image/*'; i.onchange = () => i.files[0] && addImage(URL.createObjectURL(i.files[0]), null, i.files[0].type === 'image/jpeg'); i.click();
  },
  async images() { const p = pic && pages.find(p => p.uid === pic.u); if (!p?.doc) return say(t.pickPic); const f = await win('target', { ext: 'png', name: base() + ' ' + (pages.indexOf(p) + 1) + ' ' + t.pg.picName + '.png' }); if (f) api('images', { id: p.doc, index: p.index, path: f, only: pic.i }).then(r => say(r.count ? t.saved : t.imgNone), fail); }
};
function lang(k) { cfg.lang = k; keep(); t = T[k]; chrome(); if (layered) { const k = panel; layered = false; $('#panel>.ovl')?.remove(); show(doc ? 'lib' : null); show(k); } else if (panel === 'view') show('view'); else if (!doc) show(null); repaint(); ruler(); }

/* ---------- файлы ---------- */
const base = () => doc.name.replace(/\.[a-z]{3,4}$/i, '');
/** Документ в другом формате. В файл попадает то, что сейчас на экране, вместе с несохранёнными правками. */
async function turn2(ext) {
  await finish(); const path = await win('target', { ext, name: base() + '.' + ext }); if (!path) return;
  try { await track('export', { path, to: ext, id: pages.some(p => p.doc === doc.id) ? doc.id : 0, pages: pages.map(wire) }, path.split(/[\\/]/).pop()); ready(path); } catch (e) { if (e !== 'cancel') fail(e); }
}
const wire = p => ({ doc: p.doc, index: p.index, rot: p.rot, seen: p.seen, w: dims(p)[0], h: dims(p)[1], annots: p.annots.map(({ id, ...a }) => a) });
const load = r => r.sizes.map(([w, h], index) => ({ uid: ++uid, doc: r.id, index, rot: 0, w, h, annots: [], seen: false, top: r.tops?.[index] }));
let openN = 0;
async function open(path, password) {
  const n = ++openN;
  // Если за время подготовки открыли другой файл, первый уже не нужен.
  try { const r = await (kindName(path) === 'pdf' ? api('open', { path, password, lang: cfg.lang }) : track('open', { path, lang: cfg.lang }, path.split(/[\\/]/).pop())); if (n === openN) shown(r, password); else api('close', { id: r.id }); } catch (e) { if (e === 'cancel') { if (n === openN && !doc) show(null); } else if (n === openN) broken(e, path, password); }
}
/** Тот же файл, подготовленный самим Office, и обратно. Место в документе сохраняется. */
async function exact() {
  const d = doc, n = ++openN, i = cur, h = pages.length > i ? dims(pages[i])[1] : 1, f = (cam().y - L.y[i]) / h, z = Z, x = cam().x;
  try {
    const r = await track('open', { path: d.path, exact: !!d.own, lang: cfg.lang }, d.name); if (n !== openN || doc !== d) return api('close', { id: r.id });
    shown(r); const k = Math.min(i, pages.length - 1); calm = -1; setCam({ x, y: L.y[k] + f * dims(pages[k])[1], z });
  } catch (e) { if (e !== 'cancel' && n === openN) fail(e); }
}
function broken(e, path, password) {
  if (e !== 'password') { forget(path); if (!doc) show(null); return fail(e); }
  show('box', `<b>${password ? t.passBad : t.pass}</b><input type="password" id="pw" aria-label="${t.pass}"><div class="fl"><button class="btn quiet" data-a="shut">${t.cancel}</button><button class="btn solid" data-a="pw">${t.ok}</button></div>`);
  modal = () => { const v = $('#pw').value; show(null); open(path, v); };
}
function shown(r, password) {
  findN++; // поиск по прежнему документу больше не нужен
  const old = new Set(pages.map(p => p.doc)); if (doc) old.add(doc.id);
  nodes.forEach(n => { n.dead = true; n.el.remove(); }); nodes.clear(); jobs = []; links.clear(); texts.clear(); pics.clear(); pgSel = pic = clip = null;
  doc = { id: r.id, name: r.name, path: r.path, view: r.view, own: r.own, password, demo: r.path === demoAt, count: r.sizes.length }; pages = saved = load(r); undo = []; redo = []; places = []; ahead = []; outline = []; secs = []; sel = picked = noteOpen = null; hits = { q: '', list: [], at: -1 }; cur = 0; tool = 'select'; erase = false; zen = hidden = false;
  old.forEach(id => id && api('close', { id }));
  // Документ открывается так, как его оставили: страница, масштаб и раскладка.
  const rec = store.get('recent', []).find(x => x.path === r.path), i = rec ? Math.min(rec.page, pages.length - 1) : 0, v = rec?.view;
  if (v) { cfg.arr = v.arr || 'col'; cfg.per = v.per || cfg.per; cfg.split = !!v.split; keep(); }
  doc.cover = rec?.cover; closeSolid(); lay(); layered = false; chrome(); show(null); first(i);
  if (v?.z) { calm = -1; setCam({ x: cam().x, y: L.y[i] + (vh / 2 - 72) / ppt(v.z), z: v.z }); }
  setTimeout(cover, 700);
  if (tour.away()) keep(); win('title', { text: r.name + ' — ' + NAME }); scroll.focus(); recent();
  api('outline', { id: r.id }).then(o => { if (doc?.id === r.id) { outline = o; marksOf(); ruler(); } }, console.error);
}
/** Начальный вид. Пока человек ничего не тронул, он подстраивается под размер окна. */
let calm = -1;
function first(i) {
  calm = i; Z = Math.max(.3, cfg.arr === 'cols' ? Math.min(1.35, (vh - 150) / ppt(L.H)) : wideZ()); size();
  const [w] = dims(pages[i]); setCam({ x: cfg.arr === 'rows' ? L.W / 2 : L.x[i] + w / 2, y: L.y[i] + (vh / 2 - (doc.view === 'sheet' ? 116 : i ? 76 : 72)) / ppt(), z: Z });
}
for (const k of ['pointerdown', 'wheel', 'keydown']) addEventListener(k, () => { calm = -1; }, { capture: true, passive: true });
let recT;
const recent = () => { clearTimeout(recT); recT = setTimeout(() => { if (doc && !doc.demo) store.set('recent', [{ path: doc.path, name: doc.name, page: cur, n: pages.length, cover: doc.cover, m3: doc.m3 || undefined, view: { z: Z, arr: cfg.arr, per: cfg.per, split: cfg.split } }, ...store.get('recent', []).filter(x => x.path !== doc.path)].slice(0, 300).map((x, i) => i < 100 ? x : { ...x, cover: null })); /* обложки только у сотни последних: место в хранилище ограничено */ }, 400); };
const forget = p => store.set('recent', store.get('recent', []).filter(x => x.path !== p));
const plain = l => l.length === doc.count && l.every((p, i) => p.doc === doc.id && p.index === i && !p.rot);
async function save(as) {
  if (!doc) return false;
  await finish();
  let path = doc.path; as ||= !!doc.view || doc.demo; // исходный файл Word или Excel не трогаем: сохраняется новый PDF
  if (as) { path = await win('target', { name: base() + (doc.view ? '' : t.copy) + '.pdf' }); if (!path) return false; }
  try {
    const was = pages, old = new Set(was.map(p => p.doc)); old.add(doc.id);
    await api('save', { id: was.some(p => p.doc === doc.id) ? doc.id : 0, path, pages: was.map(wire) });
    const r = await api('open', { path, password: doc.password }), same = [was, ...undo, ...redo].every(plain) && !was.some(p => p.annots.some(a => a.k === 'edit'));
    const baked = was.some(p => p.annots.some(a => a.k === 'edit')); // правки текста теперь часть страницы
    const move = l => l.map((p, i) => ({ ...p, doc: r.id, index: i, rot: 0, w: dims(p)[0], h: dims(p)[1], annots: p.annots.filter(a => a.k !== 'edit') }));
    const next = move(was);
    if (same) { undo = undo.map(move); redo = redo.map(move); } else { undo = []; redo = []; }
    const inv = new Map(was.map((p, i) => [p.index, i]));
    if (!same) outline = await api('outline', { id: r.id }).catch(() => outline.filter(o => inv.has(o.page)));
    old.forEach(id => id && api('close', { id }));
    doc = { ...doc, id: r.id, name: r.name, path, view: null, demo: false, count: next.length };
    pages = saved = next; links.clear();
    texts.clear(); for (const n of nodes.values()) { n.p = pages[n.i]; learn(n.p); paint(n); }
    marksOf(); chrome(); draw(); recent(); say(t.saved); return true;
  } catch (e) { fail(e); return false; }
}
async function merge(list) {
  let add = []; for (const path of list) try { add = add.concat(load(await api('open', { path, lang: cfg.lang }))); } catch (e) { fail(e); }
  if (add.length) { const at = pages.length; commit(pages.concat(add)); say(t.merged); goTo(at); }
}
const safe = () => dirty() && !doc.demo ? new Promise(ok => {
  show('box', `<b>${t.unsaved}</b><span>${t.unsavedT}</span><div class="fl"><button class="btn quiet" data-a="shut">${t.cancel}</button><button class="btn quiet" data-a="ans:0">${t.dont}</button><button class="btn solid" data-a="ans:1">${t.save}</button></div>`);
  modal = async v => { modal = null; show(null); ok(v == null ? false : +v ? await save() : true); };
}) : Promise.resolve(true);
async function print(l) {
  l ||= pages.map((_, i) => i); if (l.length > 60) return say(t.printMany);
  try {
    const path = await api('temp'), P = $('#print'); await api('save', { id: 0, path, pages: l.map(i => wire(pages[i])) });
    const r = await api('open', { path, raw: true });
    P.innerHTML = r.sizes.map(([w, h], i) => { const s = Math.min(150 / 72, 4000 / Math.max(w, h)); return `<img alt="" src="${TILE}?id=${r.id}&i=${i}&s=${s}&x=0&y=0&w=${Math.round(w * s)}&h=${Math.round(h * s)}&p=white">`; }).join('');
    await Promise.all([...P.children].map(i => i.decode())); window.print(); P.innerHTML = ''; api('close', { id: r.id });
  } catch (e) { fail(e); }
}

/* ---------- поиск по тексту ---------- */
let findN = 0;
async function find(q) {
  const run = ++findN; hits = { q, list: [], at: -1 }; repaint(); hitCount();
  if (q.trim().length < 2) return;
  const n = pages.length, from = cur; hits.busy = true;
  for (let a = 0; a < n; a += 20) {
    const part = []; for (let k = a; k < Math.min(n, a + 20); k++) part.push(pages[(from + k) % n]);
    for (const id of new Set(part.map(p => p.doc).filter(Boolean))) {
      const r = await api('find', { id, q, pages: part.filter(p => p.doc === id).map(p => p.index) }).catch(() => []); if (run !== findN) return;
      for (const x of r) { const p = part.find(p => p.doc === id && p.index === x.index); hits.list.push({ u: p.uid, rects: x.rects }); }
    }
    if (hits.at < 0 && hits.list.length) hit(1);
    hitCount(); if (hits.list.length > 5000) break;
  }
  hits.busy = false; const now = hits.list[hits.at], ord = new Map(pages.map((p, i) => [p.uid, i]));
  hits.list.sort((a, b) => ord.get(a.u) - ord.get(b.u)); hits.at = hits.list.indexOf(now); hitCount(); repaint();
}
const hitCount = () => { const e = $('#fn'); if (e) e.textContent = hits.list.length ? `${hits.at + 1} ${t.of} ${hits.list.length}${hits.busy ? '…' : ''}` : hits.q.length > 1 && !hits.busy ? t.noHit : ''; };
function hit(d) {
  const n = hits.list.length; if (!n) return; const first = hits.at < 0;
  hits.at = first ? 0 : (hits.at + d + n) % n; const h = hits.list[hits.at], i = pages.findIndex(p => p.uid === h.u); if (i < 0) return;
  const r = spin(h.rects, pages[i])[0]; if (!r) return;
  const s = ppt(), y = (L.y[i] + r[1]) * s + padY() - scroll.scrollTop, x = (L.x[i] + r[0]) * s + offX() - scroll.scrollLeft;
  if (y < 80 || y > vh - 120 || x < 20 || x > vw - 80) { if (first) mark(); fly({ x: L.x[i] + (cfg.arr === 'col' && dims(pages[i])[0] * s < vw ? dims(pages[i])[0] / 2 : r[0]), y: L.y[i] + r[1] + vh * .12 / s, z: Math.max(Z, fitZ(i)) }); }
  hitCount(); repaint();
}

/* ---------- подпись ---------- */
let sigOps = store.get('sig', []);
function signBox() {
  show('box', `<b>${t.signHere}</b><svg class="pad" viewBox="0 0 380 150" role="img" aria-label="${t.signHere}"><path d="M28 116H352" stroke="#d9dbde" stroke-width="1.500"/><path id="sig" d="${dstr(sigOps)}" fill="none" stroke="#1e3fae" stroke-width="3" stroke-linecap="round" stroke-linejoin="round"/></svg><div class="fl" style="justify-content:space-between"><button class="btn quiet" data-a="sigx">${t.clear}</button><button class="btn solid" data-a="sigok">${t.place}</button></div>`);
  const pad = $('.pad'); let on = false; const at = e => { const r = pad.getBoundingClientRect(); return [(e.clientX - r.left) * 380 / r.width, (e.clientY - r.top) * 150 / r.height]; }, put = o => { sigOps.push(o); $('#sig').setAttribute('d', dstr(sigOps)); };
  pad.onpointerdown = e => { on = true; pad.setPointerCapture(e.pointerId); put(['M', at(e)]); }; pad.onpointermove = e => on && put(['L', at(e)]); pad.onpointerup = () => on = false;
}
function signPlace() {
  if (!sigOps.some(o => o[0] === 'L')) return say(t.signFirst);
  store.set('sig', sigOps); show(null);
  const a0 = { k: 'path', c: '#1e3fae', w: 1.4, dash: false, ops: sigOps }, b = bounds(a0), k = 150 / Math.max(40, b[2] - b[0]), p = pages[cur], [w, h] = dims(p), c = cam();
  const cx = Math.max(90, Math.min(w - 90, c.x - L.x[cur])), cy = Math.max(50, Math.min(h - 50, c.y - L.y[cur])), a = { ...map(a0, (x, y) => [(x - (b[0] + b[2]) / 2) * k + cx, (y - (b[1] + b[3]) / 2) * k + cy]), id: ++uid };
  tool = 'select'; picked = { u: p.uid, id: a.id }; edit(p.uid, l => l.concat(a)); say(t.signTip);
}

/* ---------- картинки ---------- */
function addImage(src, at, jpeg) {
  const im = new Image(); im.crossOrigin = 'anonymous'; im.onerror = () => fail('image');
  im.onload = () => {
    try {
      const k = Math.min(1, 2400 / Math.max(im.naturalWidth, im.naturalHeight)), c = document.createElement('canvas'); c.width = Math.round(im.naturalWidth * k); c.height = Math.round(im.naturalHeight * k);
      const g = c.getContext('2d'); g.fillStyle = '#fff'; g.fillRect(0, 0, c.width, c.height); g.drawImage(im, 0, 0, c.width, c.height);
      const i = at?.in ? at.n.i : cur, p = pages[i], [pw, ph] = dims(p), s = Math.min(1, pw * .6 / (c.width * .75), ph * .6 / (c.height * .75)), w = c.width * .75 * s, h = c.height * .75 * s;
      const cx = at?.in ? at.x : Math.max(w / 2, Math.min(pw - w / 2, cam().x - L.x[i])), cy = at?.in ? at.y : Math.max(h / 2, Math.min(ph - h / 2, cam().y - L.y[i]));
      const a = { k: 'img', id: ++uid, x: cx - w / 2, y: cy - h / 2, w, h, r: 0, data: c.toDataURL(jpeg ? 'image/jpeg' : 'image/png', .9) };
      tool = 'select'; erase = false; sel = null; picked = { u: p.uid, id: a.id }; edit(p.uid, l => l.concat(a)); repaint(); say(t.imgAdded);
    } catch (e) { fail(e.message || e); }
  };
  im.src = src;
}
// В браузере файлы приходят объектами; в окне программы их пути присылает Tauri (см. dropped).
addEventListener('dragover', e => e.preventDefault());
addEventListener('drop', e => { e.preventDefault(); if (!doc) return; for (const f of e.dataTransfer?.files || []) if (/^image\//.test(f.type)) addImage(URL.createObjectURL(f), under(e), f.type === 'image/jpeg'); });

/* ---------- мышь, перо, жесты ---------- */
const under = e => {
  const r = scroll.getBoundingClientRect(), X = (e.clientX - r.left + scroll.scrollLeft - offX()) / ppt(), Y = (e.clientY - r.top + scroll.scrollTop - padY()) / ppt(); let best = null, bd = 1e12;
  for (const n of nodes.values()) { const [w, h] = dims(n.p), x = X - L.x[n.i], y = Y - L.y[n.i], d = Math.hypot(Math.max(-x, 0, x - w), Math.max(-y, 0, y - h)); if (d < bd) { bd = d; best = { n, p: n.p, x, y, in: d === 0 }; } }
  return best;
};
const local = (e, i) => { const r = scroll.getBoundingClientRect(); return [(e.clientX - r.left + scroll.scrollLeft - offX()) / ppt() - L.x[i], (e.clientY - r.top + scroll.scrollTop - padY()) / ppt() - L.y[i]]; };
const segD = (p, a, b) => { const dx = b[0] - a[0], dy = b[1] - a[1], l = dx * dx + dy * dy, s = l ? Math.max(0, Math.min(1, ((p[0] - a[0]) * dx + (p[1] - a[1]) * dy) / l)) : 0; return Math.hypot(p[0] - a[0] - s * dx, p[1] - a[1] - s * dy); };
const inBox = (b, x, y, m = 0) => x >= b[0] - m && x <= b[2] + m && y >= b[1] - m && y <= b[3] + m;
/** Точка внутри залитой фигуры: считаем, сколько раз луч вправо пересёк контур. */
const inside = (a, x, y) => flat(a).reduce((n, l) => { for (let i = 0, j = l.length - 1; i < l.length; j = i++) if (l[i][1] > y !== l[j][1] > y && x < (l[j][0] - l[i][0]) * (y - l[i][1]) / (l[j][1] - l[i][1]) + l[i][0]) n++; return n; }, 0) % 2 === 1;
const touches = (a, x, y, m) => a.k === 'hl' ? a.rects.some(r => inBox(r, x, y, 1)) : a.k === 'path' ? inBox(bounds(a), x, y, m + a.w) && (a.f && inside(a, x, y) || flat(a).some(l => l.some((q, i) => i && segD([x, y], l[i - 1], q) < m + a.w / 2))) : (a.k === 'text' || a.k === 'img' || a.k === 'edit') && inBox(bounds(a), x, y);
const fillNow = () => cfg.shape && cfg.fill ? { f: cfg.fill, fa: cfg.fa } : {};
function shapeOps(a, b) {
  const x0 = Math.min(a[0], b[0]), y0 = Math.min(a[1], b[1]), x1 = Math.max(a[0], b[0]), y1 = Math.max(a[1], b[1]), w = x1 - x0, h = y1 - y0, K = .5523;
  if (cfg.shape === 1) { const cx = x0 + w / 2, cy = y0 + h / 2, kx = w / 2 * K, ky = h / 2 * K; return [['M', [x0, cy]], ['C', [x0, cy - ky, cx - kx, y0, cx, y0]], ['C', [cx + kx, y0, x1, cy - ky, x1, cy]], ['C', [x1, cy + ky, cx + kx, y1, cx, y1]], ['C', [cx - kx, y1, x0, cy + ky, x0, cy]], ['Z', []]]; }
  if (cfg.shape === 2) { const r = Math.min(cfg.rad, w / 2, h / 2), q = r * (1 - K); if (!r) return [['M', [x0, y0]], ['L', [x1, y0]], ['L', [x1, y1]], ['L', [x0, y1]], ['Z', []]]; return [['M', [x0 + r, y0]], ['L', [x1 - r, y0]], ['C', [x1 - q, y0, x1, y0 + q, x1, y0 + r]], ['L', [x1, y1 - r]], ['C', [x1, y1 - q, x1 - q, y1, x1 - r, y1]], ['L', [x0 + r, y1]], ['C', [x0 + q, y1, x0, y1 - q, x0, y1 - r]], ['L', [x0, y0 + r]], ['C', [x0, y0 + q, x0 + q, y0, x0 + r, y0]], ['Z', []]]; }
  const o = []; for (let i = 0; i < cfg.sides; i++) { const g = -Math.PI / 2 + i * 2 * Math.PI / cfg.sides; o.push([i ? 'L' : 'M', [x0 + w / 2 + w / 2 * Math.cos(g), y0 + h / 2 + h / 2 * Math.sin(g)]]); } return o.concat([['Z', []]]);
}
let drag = null, space = false, editing = null;
/** Значок заметки целиком остаётся на листе. */
const onSheet = (p, x, y) => { const [w, h] = dims(p), k = 34 / ppt(); return [Math.max(2, Math.min(w - Math.min(k, w / 2), x)), Math.max(Math.min(k, h / 2), Math.min(h - 2, y))]; };
const busy = v => B.classList.toggle('busy', v);
scroll.addEventListener('mousedown', e => { if (e.button === 1) e.preventDefault(); });
let finger = false; // пальцем по экрану: щелчки обрабатывает прокрутка, поэтому двойное касание ловится отдельно
scroll.addEventListener('dblclick', e => { if (!finger || !doc || tool !== 'select') return; const h = under(e); if (h?.in) focus(h.n.i); });
/** Номер щелчка подряд. У pointerdown поле detail всегда ноль, поэтому счёт свой. */
let clicks = 0, clickWas = null;
addEventListener('pointerdown', e => { const w = clickWas; clicks = w && e.button === w.b && e.timeStamp - w.t < 500 && Math.hypot(e.clientX - w.x, e.clientY - w.y) < 6 ? clicks + 1 : 1; clickWas = { b: e.button, t: e.timeStamp, x: e.clientX, y: e.clientY }; clearTimeout(menuT); }, true);
let menuT; // меню страницы ждёт, не будет ли второго щелчка
scroll.addEventListener('pointerdown', async e => {
  finger = e.pointerType === 'touch'; if (!doc || finger && !e.isPrimary) return;
  stop(); if (e.target.closest('.nt button,.nt .card,.nt .pop,.typing')) return;
  if (pgSel?.menu || pic) { if (pgSel) pgSel.menu = false; pic = null; selCls(); repaint(); }
  finish(); if (noteOpen) { noteOpen = null; repaint(); }
  if (e.button === 1 || (space && e.button === 0)) { drag = { k: 'pan', x: e.clientX, y: e.clientY, l: scroll.scrollLeft, t: scroll.scrollTop }; scroll.setPointerCapture(e.pointerId); scroll.style.cursor = 'grabbing'; return; }
  if (e.button || e.pointerType === 'touch' && tool === 'select') return;
  const h = under(e); if (!h) return; const { n, p, x, y } = h, m = 6 / ppt();
  scroll.focus({ preventScroll: true });
  if (erase) { drag = { k: 'erase', next: pages }; scroll.setPointerCapture(e.pointerId); rub(e); return; }
  if (tool === 'pen') { drag = { k: 'draw', n, i: n.i, a: [x, y], pts: [[x, y]] }; scroll.setPointerCapture(e.pointerId); return; }
  if (tool === 'note') { const [nx, ny] = onSheet(p, x, y), a = { k: 'note', id: ++uid, x: nx, y: ny, text: '' }; tool = 'select'; noteOpen = a.id; edit(p.uid, l => l.concat(a)); chrome(); n.nt.querySelector('textarea')?.focus(); e.preventDefault(); return; }
  if (tool === 'text') {
    e.preventDefault();
    const old = p.annots.find(a => (a.k === 'text' || a.k === 'edit' && !p.rot) && inBox(bounds(a), x, y));
    if (!old && p.doc && !p.rot) {
      // Щелчок по тексту документа: редактируемым становится весь блок.
      const r = await api('block', { id: p.doc, index: p.index, x, y }).catch(() => null);
      if (r && tool === 'text' && !typeNow) return typeBlock(n, { k: 'edit', id: ++uid, ...r, rev: 0 }, true, [e.clientX, e.clientY]);
    }
    if (old?.k === 'edit') return typeBlock(n, old, false, [e.clientX, e.clientY]);
    type(n, old || { k: 'text', id: ++uid, x, y: y - cfg.size * .7, size: cfg.size, c: cfg.pen, text: '', font: cfg.font, b: cfg.bold, i: cfg.ital }, !old); return;
  }
  if (tool === 'select') {
    const g = picked && picked.u === p.uid && p.annots.find(a => a.id === picked.id);
    if (g && g.k !== 'hl') { const b = bounds(g); if (Math.hypot(x - b[2] - m, y - b[3] - m) < 14 / ppt()) { drag = { k: 'scale', n, i: n.i, a: g, b }; scroll.setPointerCapture(e.pointerId); return; } }
    const a = [...p.annots].reverse().find(a => a.k !== 'hl' && a.k !== 'note' && !(a.k === 'edit' && p.rot) && (touches(a, x, y, m) || g === a && inBox(bounds(a), x, y, m)));
    if (a) { if (clicks === 2 && a.k === 'edit') { tool = 'text'; bar(); return typeBlock(n, a, false, [e.clientX, e.clientY]); } if (clicks === 2 && a.k === 'text') { tool = 'text'; Object.assign(cfg, { font: a.font || 'sans', bold: !!a.b, ital: !!a.i, size: Math.round(a.size) }); bar(); return type(n, a); } picked = { u: p.uid, id: a.id }; sel = null; repaint(); drag = { k: 'move', n, i: n.i, a, from: [x, y] }; scroll.setPointerCapture(e.pointerId); return; }
  }
  if (picked) { picked = null; repaint(); }
  // Двойной щелчок ставит страницу в фокус. На уже вписанной странице он выделяет слово.
  const twice = tool === 'select' && clicks === 2 && !e.shiftKey, held = twice && inFocus(n.i);
  if (twice && !held) { if (h.in) focus(n.i); return; }
  const start = { u: p.uid, x, y, cx: e.clientX, cy: e.clientY, shift: e.shiftKey }; drag = { k: 'sel', start, clicks }; scroll.setPointerCapture(e.pointerId);
  const a = await textOf(p); if (!drag || drag.start !== start) return;
  const c = charAt(a, x, y); if (held && (!a.length || c.d > 8)) { drag = null; sel = null; repaint(); return; } drag.over = c.d < 60; if (!a.length) return;
  if (start.shift && sel) sel.b = { u: p.uid, k: c.k };
  else if (clicks === 2) { const wd = k => /[\p{L}\p{N}_'’-]/u.test(String.fromCodePoint(a[k * 5] || 32)); let k = Math.min(c.k, a.length / 5 - 1); if (!wd(k) && k) k--; let s = k, f = k; while (s > 0 && wd(s - 1)) s--; while (f < a.length / 5 && wd(f)) f++; sel = { a: { u: p.uid, k: s }, b: { u: p.uid, k: f } }; }
  else sel = { a: { u: p.uid, k: c.k }, b: { u: p.uid, k: c.k } };
  for (const q of nodes.values()) { shade(q); textOf(q.p); }
});
function rub(e) {
  const h = under(e); if (!h?.in) return; const p = drag.next.find(q => q.uid === h.p.uid), hitA = a => (tool === 'marker' ? a.k === 'hl' : a.k === 'path') && touches(a, h.x, h.y, 7 / ppt());
  if (p.annots.some(hitA)) { drag.next = drag.next.map(q => q === p ? { ...q, annots: q.annots.filter(a => !hitA(a)) } : q); h.n.p = drag.next.find(q => q.uid === p.uid); paint(h.n); }
}
let tip2;
scroll.addEventListener('pointermove', e => {
  if (!doc) return;
  if (!drag) {
    if (tool !== 'select' || erase || space) return; cancelAnimationFrame(tip2);
    tip2 = requestAnimationFrame(() => { const h = under(e); if (!h?.in) { scroll.style.cursor = ''; return; } const a = chars(h.p); if (!a) textOf(h.p); scroll.style.cursor = linkAt(h) ? 'pointer' : h.p.annots.some(q => q.k !== 'hl' && !(q.k === 'edit' && h.p.rot) && touches(q, h.x, h.y, 6 / ppt())) ? 'move' : a && charAt(a, h.x, h.y).hit ? 'text' : ''; });
    return;
  }
  const d = drag;
  if (d.k === 'pan') { scroll.scrollLeft = d.l - e.clientX + d.x; scroll.scrollTop = d.t - e.clientY + d.y; return; }
  busy(true);
  if (d.k === 'erase') return rub(e);
  if (d.k === 'pg') {
    const h = under(e); dropOff(); if (!h) return;
    const [w, hh] = dims(h.p), row = cfg.arr === 'rows', after = row ? h.x > w / 2 : h.y > hh / 2;
    d.to = { i: h.n.i, after }; h.n.el.classList.add(row ? (after ? 'dr' : 'dl') : (after ? 'db' : 'dt'));
    if (e.clientY > vh - 60) scroll.scrollTop += 18; if (e.clientY < 60) scroll.scrollTop -= 18; if (e.clientX > vw - 60) scroll.scrollLeft += 18; if (e.clientX < 60) scroll.scrollLeft -= 18;
    return;
  }
  if (d.k === 'draw') {
    const q = local(e, d.i), [w, h] = dims(d.n.p); q[0] = Math.max(0, Math.min(w, q[0])); q[1] = Math.max(0, Math.min(h, q[1]));
    if (cfg.shape === 0) { const l = d.pts.at(-1); if (Math.hypot(q[0] - l[0], q[1] - l[1]) * ppt() > 1.5) d.pts.push(q); d.ops = smooth(d.pts); }
    else { if (e.shiftKey) { const s = Math.max(Math.abs(q[0] - d.a[0]), Math.abs(q[1] - d.a[1])); q[0] = d.a[0] + s * Math.sign(q[0] - d.a[0]); q[1] = d.a[1] + s * Math.sign(q[1] - d.a[1]); } d.ops = shapeOps(d.a, q); d.far = Math.hypot(q[0] - d.a[0], q[1] - d.a[1]) * ppt() > 6; }
    d.live ||= d.n.ov.appendChild(document.createElementNS('http://www.w3.org/2000/svg', 'g')); d.live.innerHTML = pathTag({ ops: d.ops, c: cfg.pen, w: cfg.w, dash: cfg.dash, ...fillNow() }); return;
  }
  if (d.k === 'move' || d.k === 'scale') {
    const q = local(e, d.i); let a;
    if (d.k === 'move') { const dx = q[0] - d.from[0], dy = q[1] - d.from[1]; a = map(d.a, (x, y) => [x + dx, y + dy]); }
    else if (d.a.k === 'edit') a = { ...d.a, w: Math.max(d.a.size * 3, q[0] - d.a.x), re: true, wide: true }; // у блока текста угол меняет ширину, строки переносятся заново
    else { const b = d.b, k = Math.max(.15, Math.max((q[0] - b[0]) / (b[2] - b[0] || 1), (q[1] - b[1]) / (b[3] - b[1] || 1))); a = map(d.a, (x, y) => [b[0] + (x - b[0]) * k, b[1] + (y - b[1]) * k]); if (a.k === 'text') a.size = Math.max(4, d.a.size * k); }
    d.next = a; const p = d.n.p; d.n.p = { ...p, annots: p.annots.map(o => o.id === a.id ? a : o) }; paint(d.n); return;
  }
  if (d.k === 'sel' && sel) {
    if (Math.hypot(e.clientX - d.start.cx, e.clientY - d.start.cy) > 3) d.moved = true; if (!d.moved) return;
    const h = under(e), a = h && chars(h.p); if (!a?.length) return; if (d.clicks !== 2 || d.moved) sel.b = { u: h.p.uid, k: charAt(a, h.x, h.y).k };
    for (const n of nodes.values()) shade(n);
    if (e.clientY > vh - 40) scroll.scrollTop += 14; if (e.clientY < 40) scroll.scrollTop -= 14;
  }
});
const spinPics = p => { const cv = p.annots.filter(a => a.k === 'cover'); return (pics.get(p.uid) || []).map(q => ({ i: q.i, r: spin([q.r], p)[0] })).filter(q => !cv.some(c => inBox(c.rect, (q.r[0] + q.r[2]) / 2, (q.r[1] + q.r[3]) / 2))); };
const linkAt = h => h.p.rot ? null : links.get(h.p.uid)?.find(l => inBox(l.r, h.x, h.y));
const smooth = p => { if (p.length < 3) return p.map((q, i) => [i ? 'L' : 'M', q]); const o = [['M', p[0]]]; for (let i = 1; i < p.length - 1; i++) { const a = i === 1 ? p[0] : mid(p[i - 1], p[i]), c = p[i], b = mid(p[i], p[i + 1]); o.push(['C', [a[0] + (c[0] - a[0]) * 2 / 3, a[1] + (c[1] - a[1]) * 2 / 3, b[0] + (c[0] - b[0]) * 2 / 3, b[1] + (c[1] - b[1]) * 2 / 3, b[0], b[1]]]); } o.push(['L', p.at(-1)]); return o; };
const mid = (a, b) => [(a[0] + b[0]) / 2, (a[1] + b[1]) / 2];
const dropOff = () => { for (const n of nodes.values()) n.el.classList.remove('dl', 'dr', 'dt', 'db'); };
const up = e => {
  const d = drag; if (!d) return; drag = null; busy(false);
  if (d.k === 'pg') {
    dropOff(); B.classList.remove('pgmove'); const from = pages.findIndex(p => p.uid === d.u);
    if (d.to && from >= 0) { let to = d.to.i + (d.to.after ? 1 : 0); if (to > from) to--; if (to !== from) { const l = pages.slice(), [x] = l.splice(from, 1); l.splice(to, 0, x); pgSel = { u: d.u }; commit(l); selCls(); return; } }
    repaint(); return;
  }
  if (d.k === 'pan') { bar(); return; }
  if (d.k === 'erase') { if (d.next !== pages) commit(d.next); return; }
  if (d.k === 'draw') { d.live?.remove(); if (d.ops && (cfg.shape === 0 ? d.pts.length > 1 : d.far)) edit(d.n.p.uid, l => l.concat({ k: 'path', id: ++uid, c: cfg.pen, w: cfg.w, dash: cfg.dash, ops: d.ops, ...fillNow() })); return; }
  if (d.next?.wide) { const { wide, fit, id, k, ...b } = d.next, p = d.n.p; api('fit', { id: p.doc, index: p.index, b }).then(f => edit(p.uid, l => l.map(o => o.id === id ? { ...b, id, k, fit: f, rev: (b.rev || 0) + 1 } : o)), fail); return; }
  if (d.k === 'move' || d.k === 'scale') { if (d.next) edit(d.n.p.uid, l => l.map(o => o.id === d.next.id ? d.next : o)); return; }
  if (d.k === 'sel') {
    const h = under(e);
    if (!d.moved && d.clicks < 2 && !d.start.shift) {
      sel = null; repaint(); const l = h && tool === 'select' && linkAt(h);
      if (l) { if (l.url) win('url', { url: l.url }).catch(fail); else { const i = pages.findIndex(p => p.doc === h.p.doc && p.index === l.page); if (i >= 0) goTo(i); } return; }
      const a = h && tool === 'select' && h.p.annots.find(a => a.k === 'hl' && touches(a, h.x, h.y, 0)); if (a) { picked = { u: h.p.uid, id: a.id }; repaint(); }
      else if (tool === 'select') {
        const q = h?.in && spinPics(h.p).filter(q => inBox(q.r, h.x, h.y)).sort((a, b) => (a.r[2] - a.r[0]) * (a.r[3] - a.r[1]) - (b.r[2] - b.r[0]) * (b.r[3] - b.r[1]))[0];
        pic = q ? { u: h.p.uid, i: q.i, r: q.r } : null; pgSel = h?.in && !q ? { u: h.p.uid, menu: false, x: h.x, y: h.y } : null; selCls(); repaint();
        if (pgSel) { const w = pgSel; clearTimeout(menuT); menuT = setTimeout(() => { if (pgSel === w && !drag && !flying) { w.menu = true; repaint(); } }, 260); }
      }
    } else if (tool === 'marker' && sel) {
      const add = new Map(); for (const p of pages) { const r = selRects(p); if (r.length) add.set(p.uid, { k: 'hl', id: ++uid, c: cfg.ink, rects: r, note: '' }); }
      sel = null; if (add.size) commit(pages.map(p => add.has(p.uid) ? { ...p, annots: p.annots.concat(add.get(p.uid)) } : p)); repaint();
    }
  }
};
scroll.addEventListener('pointerup', up); scroll.addEventListener('pointercancel', () => { if (drag) { const n = drag.n; drag.live?.remove(); drag = null; busy(false); if (n) n.p = pages[n.i]; repaint(); } });
/** Набор текста прямо на странице. */
var typeNow = null; // var: размеры листа считаются раньше, чем загрузится этот раздел
function type(n, a, isNew) {
  finish(); picked = null; editing = a.id; paint(n);
  const el = document.createElement('textarea'), [w, h] = dims(n.p); el.className = 'typing'; el.value = a.text; el.spellcheck = false; el.rows = 1;
  const fit = () => { const b = bounds({ ...a, text: el.value || ' ' }), s = ppt(); el.style.cssText = `left:${a.x / w * 100}%;top:${a.y / h * 100}%;font:${fontCss({ ...a, size: a.size * s })};line-height:1.35;color:${inkOf(a.c)};width:${(b[2] - b[0] + a.size) * s}px;height:${(b[3] - b[1]) * s}px`; };
  fit(); el.oninput = fit; n.nt.appendChild(el); setTimeout(() => el.focus(), 0);
  typeNow = { fit, a, done() { typeNow = null; editing = null; const v = el.value.replace(/\s+$/, ''); el.remove();
    const o = { ...a, text: v }; delete o.dirty;
    if (isNew ? v : v !== a.text || a.dirty) edit(n.p.uid, l => isNew ? l.concat(o) : v ? l.map(q => q.id === a.id ? o : q) : l.filter(q => q.id !== a.id));
    const m = nodes.get(n.p.uid); if (m) paint(m); } };
  el.onkeydown = e => { e.stopPropagation(); if (e.key === 'Escape') finish(); };
}
/* ---------- правка текста блоком ---------- */
const spreadS = r => r.flatMap(([n, s]) => Array(n).fill(s)), packS = v => { const o = []; for (const s of v) if (o.length && o[o.length - 1][1] === s) o[o.length - 1][0]++; else o.push([1, s]); return o; };
/** Абзац документа становится полем ввода на своём месте: строки переносятся сами, у каждого слова остаются свой размер, цвет и начертание. */
function typeBlock(n, src, isNew, at) {
  finish(); picked = null; sel = null;
  const a = { ...src, styles: src.styles.map(s => ({ ...s })) }, p = n.p, [w, h] = dims(p); editing = a.id; paint(n);
  const el = document.createElement('div'); el.className = 'typing blk'; el.contentEditable = 'true'; el.spellcheck = false; el.setAttribute('role', 'textbox'); el.setAttribute('aria-multiline', 'true'); el.setAttribute('aria-label', t.tools.text);
  const css = s => `font-family:${FONTS[s.font] || 'PdfSans'};line-height:0;font-size:calc(var(--k)*${s.size}px);font-weight:${s.b ? 700 : 400};font-style:${s.i ? 'italic' : 'normal'};color:${inkOf(s.c)}${s.up ? `;position:relative;top:calc(var(--k)*${-s.up}px)` : ''}`;
  const write = (text, sty) => {
    let q = 0; el.innerHTML = text.split('\n').map((l, i) => { const c = sty.slice(q, q + l.length); q += l.length + 1; let o = 0; const j = Math.min(i, a.ind.length - 1), first = a.ind[j] || 0, rest = a.pad[j] || 0;
      return `<div style="padding-left:calc(var(--k)*${rest}px);text-indent:calc(var(--k)*${first - rest}px)">` + (packS(c).map(([m, s]) => { const v = l.slice(o, o += m); return `<span data-s="${s}" style="${css(a.styles[s])}">${esc(v)}</span>`; }).join('') || '<br>') + '</div>'; }).join('');
  };
  // Разметка поля читается обратно посимвольно; куда бы браузер ни вставил букву, она берёт начертание соседней.
  const read = () => {
    const out = [], sty = [], pos = []; let last = 0; const rows = [...el.childNodes].filter(x => x.nodeType === 1 && x.tagName === 'DIV').length ? [...el.childNodes] : [el];
    rows.forEach((row, i) => { if (i) { out.push('\n'); sty.push(last); } const tw = document.createTreeWalker(row, 5); let x = row.nodeType === 3 ? row : tw.nextNode(), br = 0; for (; x; x = row.nodeType === 3 ? null : tw.nextNode()) {
      if (x.nodeType === 1) { if (x.tagName === 'BR') br++; else if (x.tagName === 'DIV' && out.length && out[out.length - 1] !== '\n') { out.push('\n'); sty.push(last); } continue; }
      const s = +(x.parentElement.closest('[data-s]')?.dataset.s ?? last); pos.push([x, out.length]); for (const ch of x.data.replace(/\u00a0/g, ' ')) { out.push(ch); sty.push(s); } last = s; } });
    // Emoji занимают два места в строке браузера и одно здесь, поэтому счёт идёт по символам.
    return { text: out.join(''), chars: out, sty, pos };
  };
  const fit = () => { const k = ppt(), base = a.size * 1.05, asc = a.lh / 2 + .3465 * a.size; el.style.cssText = `--k:${k};left:${a.x / w * 100}%;top:${(a.y + base - asc) / h * 100}%;width:${(a.w + .6) * k}px;line-height:${a.lh * k}px;text-align:${{ j: 'justify', c: 'center', r: 'right' }[a.al] || 'left'};min-height:${a.lh * a.rows.length * k}px`; };
  // Поле не прячется под нижней панелью.
  const show = () => { const b = el.getBoundingClientRect(), lo = innerHeight - 150; if (b.bottom > lo && b.top > 90) scroll.scrollTop += Math.min(b.bottom - lo, b.top - 90); };
  const span = () => { const s = getSelection(); if (!s.rangeCount || !el.contains(s.anchorNode)) return null; const { pos } = read(), r = s.getRangeAt(0), f = (nd, o) => { const q = pos.find(q => q[0] === nd); if (q) return q[1] + [...nd.data.slice(0, o)].length; const nx = pos.find(q => !(nd.compareDocumentPosition(q[0]) & 2) && (nd.childNodes[o] ? !(nd.childNodes[o].compareDocumentPosition(q[0]) & 2) : false)); return nx ? nx[1] : pos.length ? pos[pos.length - 1][1] + [...pos[pos.length - 1][0].data].length : 0; }; return [f(r.startContainer, r.startOffset), f(r.endContainer, r.endOffset)]; };
  const select = (x, y) => { const { pos } = read(), f = v => { const q = [...pos].reverse().find(q => q[1] <= v) || pos[0]; return q ? [q[0], [...q[0].data].slice(0, v - q[1]).join('').length] : [el, 0]; }, r = document.createRange(); r.setStart(...f(x)); r.setEnd(...f(y)); const s = getSelection(); s.removeAllRanges(); s.addRange(r); };
  write(a.text, spreadS(a.sty)); fit(); n.nt.appendChild(el);
  const was = JSON.stringify([a.text, a.sty, a.styles]);
  setTimeout(() => { el.focus({ preventScroll: true }); const c = at && document.caretRangeFromPoint?.(...at); if (c && el.contains(c.startContainer)) { const s = getSelection(); s.removeAllRanges(); s.addRange(c); } look(); show(); }, 0);
  /** Панель показывает начертание там, где стоит курсор. */
  const look = () => { const q = span(), { sty } = read(), s = a.styles[sty[Math.max(0, (q ? q[0] : 1) - (q && q[0] === q[1] ? 1 : 0))] ?? 0]; if (!s) return; const o = { font: s.font, bold: !!s.b, ital: !!s.i, size: Math.round(s.size), pen: s.c }; if (Object.keys(o).some(k => cfg[k] !== o[k])) { Object.assign(cfg, o); bar(); } };
  el.onkeyup = el.onpointerup = () => look(); el.onpointerdown = e => e.stopPropagation();
  el.onpaste = e => { e.preventDefault(); document.execCommand('insertText', false, e.clipboardData.getData('text/plain').replace(/\r/g, '')); };
  el.ondrop = e => e.preventDefault();
  el.onkeydown = e => { e.stopPropagation(); if (e.key === 'Escape') { e.preventDefault(); finish(); } else if ((e.ctrlKey || e.metaKey) && 'bi'.includes(e.key.toLowerCase())) { e.preventDefault(); hand[e.key.toLowerCase() === 'b' ? 'bold' : 'ital'](); } };
  typeNow = { fit, a, block: true,
    // Выделенное меняется отдельно, без выделения меняется весь блок.
    set(o) { const q = span(), r = read(), sty = r.sty.length ? r.sty : [0], all = !q || q[0] === q[1], [x, y] = all ? [0, sty.length] : q, made = new Map(); for (let i = x; i < y; i++) { const s = sty[i]; if (!made.has(s)) { const z = { ...a.styles[s] }; if ('c' in o) z.c = o.c; if ('size' in o) z.size = o.size; if ('font' in o && o.font !== z.font) { z.font = o.font; z.name = ''; z.o = -1; z.hz = 1; } if ('b' in o && o.b !== z.b) { z.b = o.b; z.o = -1; } if ('i' in o && o.i !== z.i) { z.i = o.i; z.o = -1; } let k = a.styles.findIndex(v => JSON.stringify(v) === JSON.stringify(z)); if (k < 0) k = a.styles.push(z) - 1; made.set(s, k); } sty[i] = made.get(s); }
      if (all && 'size' in o) { a.lh *= o.size / a.size; a.size = o.size; a.dirty = true; } write(r.text, sty); fit(); el.focus({ preventScroll: true }); if (q) select(...q); },
    async done() {
      typeNow = null; const r = read(), chars = r.chars, sty = r.sty; while (chars.length && /\s/.test(chars[chars.length - 1])) { chars.pop(); sty.pop(); } el.remove();
      const o = { ...a, text: chars.join(''), sty: packS(sty), rev: (a.rev || 0) + 1 }, end = () => { if (editing === a.id) editing = null; const m = nodes.get(p.uid); if (m) paint(m); };
      if (JSON.stringify([o.text, o.sty, o.styles]) === was) return end();
      const { id, k, fit, ...b } = o; o.fit = await api('fit', { id: p.doc, index: p.index, b }).catch(e => (fail(e), null)); if (!o.fit) return end();
      if (o.fit.sub) say(t.fontSub); editing = null; edit(p.uid, l => l.some(q => q.id === a.id) ? l.map(q => q.id === a.id ? o : q) : l.concat(o)); end();
    } };
}
const finish = () => { const r = typeNow?.done(), x = document.activeElement; if (x?.dataset?.nt) noteSave(x); return r; };
const noteSave = el => { const id = +el.dataset.nt, p = pages.find(p => p.annots.some(a => a.id === id)), a = p?.annots.find(a => a.id === id); if (a && a.text !== el.value) edit(p.uid, l => l.map(o => o.id === id ? { ...o, text: el.value } : o)); };
sizer.addEventListener('focusout', e => { if (e.target.dataset?.nt) noteSave(e.target); });
sizer.addEventListener('click', e => {
  const b = e.target.closest('button'); if (!b) return; const s = b.dataset;
  if (s.note) { finish(); document.activeElement.blur(); noteOpen = noteOpen === +s.note ? null : +s.note; repaint(); sizer.querySelector('.card textarea')?.focus(); }
  if (s.nk) { document.activeElement.blur(); noteOpen = null; repaint(); }
  if (s.nd) { const p = pages.find(p => p.annots.some(a => a.id === +s.nd)); noteOpen = null; document.activeElement.blur(); edit(p.uid, l => l.filter(a => a.id !== +s.nd)); }
  if (s.del) drop();
  if (s.pc && hueWas !== s.pc) recolor(s.pc, b);
  if (s.pa) { document.activeElement?.blur(); pageDo(s.pa); }
});
/** Данные выделенной картинки: вставленной в программу или лежащей в самом документе. */
async function picNow() {
  const g = picked && pages.find(p => p.uid === picked.u)?.annots.find(a => a.id === picked.id);
  if (g?.k === 'img') return { p: pages.find(p => p.uid === picked.u), a: g, data: g.data, r: bounds(g), rot: g.r || 0 };
  const p = pic && pages.find(p => p.uid === pic.u); if (!p?.doc) return null;
  const d = await api('pic', { id: p.doc, index: p.index, only: pic.i }); return { p, data: d.data, r: pic.r, rot: p.rot };
}
/** Картинка документа становится обычной вставленной: старая закрывается заплаткой, новую можно двигать, тянуть за угол и поворачивать. */
function lift(x, change = a => a) {
  const r = x.r, a = change({ k: 'img', id: ++uid, x: r[0], y: r[1], w: r[2] - r[0], h: r[3] - r[1], r: x.rot, data: x.data });
  pic = null; picked = { u: x.p.uid, id: a.id }; edit(x.p.uid, l => l.concat({ k: 'cover', id: ++uid, rect: r }, a)); selCls(); return a;
}
const quarter = a => { const cx = a.x + a.w / 2, cy = a.y + a.h / 2; return { ...a, x: cx - a.h / 2, y: cy - a.w / 2, w: a.h, h: a.w, r: ((a.r || 0) + 1) % 4 }; };
async function picDo(k) {
  const x = await picNow().catch(fail); if (!x) return;
  if (k === 'lift') { lift(x); return say(t.pg.lifted); }
  if (k === 'rot') { if (x.a) edit(x.p.uid, l => l.map(a => a.id === x.a.id ? quarter(a) : a)); else lift(x, quarter); return; }
  if (k === 'del') return drop();
  if (k === 'pic') {
    if (!x.a) return act.images();
    const jpg = x.data.startsWith('data:image/jpeg'), f = await win('target', { ext: jpg ? 'jpg' : 'png', name: base() + ' ' + t.pg.picName + (jpg ? '.jpg' : '.png') }); if (f) api('write', { path: f, data: x.data }).then(() => say(t.saved), fail); return;
  }
  imgClip = { data: x.data, w: x.r[2] - x.r[0], h: x.r[3] - x.r[1], r: x.rot };
  fetch(x.data).then(q => q.blob()).then(b => b.type === 'image/png' && navigator.clipboard?.write?.([new ClipboardItem({ 'image/png': b })])).catch(() => {});
  if (k === 'cut') { if (x.a) drop(); else { pic = null; edit(x.p.uid, l => l.concat({ k: 'cover', id: ++uid, rect: x.r })); selCls(); } }
  say(k === 'cut' ? t.pg.cutPic : t.pg.copied);
}
/** Скопированная картинка ложится на страницу: в точку щелчка или в середину того, что видно. */
function pasteImg() {
  if (!imgClip) return; const i = pgSel ? Math.max(0, pages.findIndex(p => p.uid === pgSel.u)) : cur, p = pages[i], [pw, ph] = dims(p), k = Math.min(1, pw * .9 / imgClip.w, ph * .9 / imgClip.h), w = imgClip.w * k, h = imgClip.h * k;
  const cx = Math.max(w / 2, Math.min(pw - w / 2, pgSel?.x ?? cam().x - L.x[i])), cy = Math.max(h / 2, Math.min(ph - h / 2, pgSel?.y ?? cam().y - L.y[i]));
  const a = { k: 'img', id: ++uid, x: cx - w / 2, y: cy - h / 2, w, h, r: imgClip.r, data: imgClip.data };
  tool = 'select'; pgSel = null; picked = { u: p.uid, id: a.id }; edit(p.uid, l => l.concat(a)); selCls(); repaint(); say(t.imgAdded);
}
function pageDo(k) {
  if (k === 'paste') return pasteImg();
  if (/^i(lift|rot|copy|cut|pic|del)$/.test(k)) return picDo(k.slice(1));
  if (k === 'pic') return act.images();
  const i = pages.findIndex(p => p.uid === pgSel?.u); if (i < 0) return;
  if (k === 'png') return act.image(i);
  if (k === 'rot') { act.rotate([i]); return; }
  if (k === 'del') { pgSel = null; act.delete([i]); selCls(); return; }
  if (k === 'cut') { if (pages.length < 2) return say(t.onePage); clip = pages[i]; pgSel = null; commit(pages.filter((_, j) => j !== i)); selCls(); say(t.cutDone); return; }
  const [w, h] = dims(pages[i]), n = pages.slice(), x = clip ? { ...clip, uid: ++uid } : { uid: ++uid, doc: 0, index: 0, rot: 0, w, h, annots: [], seen: true };
  clip = null; n.splice(i + (k === 'r' ? 1 : 0), 0, x); pgSel = { u: x.uid }; commit(n); selCls();
}
// Страницу тянут за ручку панельки, заметку за её значок.
let nd = null, skipClick = false;
sizer.addEventListener('click', e => { if (skipClick) { skipClick = false; e.stopPropagation(); e.preventDefault(); } }, true);
sizer.addEventListener('pointerdown', e => {
  if (e.button) return;
  if (e.target.closest('[data-pg]') && pgSel) { e.preventDefault(); e.stopPropagation(); drag = { k: 'pg', u: pgSel.u }; pgSel.menu = false; B.classList.add('pgmove'); repaint(); scroll.setPointerCapture(e.pointerId); return; }
  const b = e.target.closest('.dot'); if (!b) return;
  const n = nodes.get(+b.closest('.pg').dataset.u); if (!n) return;
  nd = { id: +b.dataset.note, n, b, cx: e.clientX, cy: e.clientY }; b.setPointerCapture(e.pointerId);
});
sizer.addEventListener('pointermove', e => {
  if (!nd) return; if (!nd.moved && Math.hypot(e.clientX - nd.cx, e.clientY - nd.cy) < 5) return; nd.moved = true;
  const [w, h] = dims(nd.n.p), q = onSheet(nd.n.p, ...local(e, nd.n.i)); nd.at = q;
  for (const el of [nd.b, nd.n.nt.querySelector('.card')]) if (el && (el === nd.b || noteOpen === nd.id)) { el.style.left = q[0] / w * 100 + '%'; el.style.top = q[1] / h * 100 + '%'; }
});
const noteDrop = () => {
  const d = nd; nd = null; if (!d?.moved || !d.at) return; skipClick = true; setTimeout(() => skipClick = false, 50);
  const ta = d.n.nt.querySelector(`textarea[data-nt="${d.id}"]`);
  edit(d.n.p.uid, l => l.map(a => a.id === d.id ? { ...a, x: d.at[0], y: d.at[1], text: ta ? ta.value : a.text } : a));
};
sizer.addEventListener('pointerup', noteDrop); sizer.addEventListener('pointercancel', () => { nd = null; });
const drop = () => { if (picked) { const { u, id } = picked; picked = null; edit(u, l => l.filter(a => a.id !== id)); } };

// Щипок на трекпаде приходит как колесо с Ctrl; два пальца на сенсорном экране считаются отдельно.
scroll.addEventListener('wheel', e => { if (flying) stop(); if (!e.ctrlKey) return; e.preventDefault(); const d = e.deltaMode ? e.deltaY * 33 : e.deltaY; zoomBy(Math.abs(d) >= 50 ? (d < 0 ? 1.18 : 1 / 1.18) : Math.exp(-d * .0095), e.clientX, e.clientY); }, { passive: false });
let pinch = null;
const two = e => { const [a, b] = e.touches; return { d: Math.hypot(a.clientX - b.clientX, a.clientY - b.clientY), x: (a.clientX + b.clientX) / 2, y: (a.clientY + b.clientY) / 2 }; };
scroll.addEventListener('touchstart', e => { if (e.touches.length === 2) { pinch = two(e); e.preventDefault(); } }, { passive: false });
scroll.addEventListener('touchmove', e => { if (pinch && e.touches.length === 2) { e.preventDefault(); const q = two(e); scroll.scrollLeft -= q.x - pinch.x; scroll.scrollTop -= q.y - pinch.y; zoomBy(q.d / pinch.d, q.x, q.y); pinch = q; } }, { passive: false });
scroll.addEventListener('touchend', () => pinch = null);
let lastTop = 0;
scroll.addEventListener('scroll', () => {
  const y = scroll.scrollTop, d = y - lastTop; lastTop = y; draw();
  if (cfg.auto && tool === 'select' && !panel && !flying && !scrub && !zen && doc && Math.abs(d) > 5 && performance.now() - zoomed > 250) { const v = d > 0 && y > padY(); if (v !== hidden) { hidden = v; B.classList.toggle('hide', v); } }
}, { passive: true });
/** В режиме «лише документ» кнопка возврата видна, пока движется мышь, и гаснет, когда человек смотрит на документ. */
let wakeT, wakeTo = 0;
function wake(ms = 2200) {
  if (!zen) return; const u = $('#unzen'), end = performance.now() + ms; if (!u.classList.contains('up')) { u.innerHTML = ic(D.unfull) + `<span>${t.zenBack}</span>`; u.classList.add('up'); }
  if (end < wakeTo) return; wakeTo = end; clearTimeout(wakeT); wakeT = setTimeout(() => { wakeTo = 0; if (u.matches(':hover')) return wake(); u.classList.remove('up'); }, ms);
}
addEventListener('pointermove', e => { if (zen && (e.movementX || e.movementY)) wake(); }, { passive: true });
$('#peek').addEventListener('pointerenter', () => { hidden = false; B.classList.remove('hide'); });
$('#barwrap').addEventListener('pointerleave', () => { if (zen && tool === 'select' && !drag) setTimeout(() => zen && !$('#barwrap').matches(':hover') && B.classList.add('hide'), 500); });
let libT; addEventListener('resize', () => { clearTimeout(libT); libT = setTimeout(() => { if (cfg.lib === 'rack' && !layered && (panel === 'lib' || !doc)) show(doc ? 'lib' : null); }, 150); });
// Окно, став больше, успевает само сдвинуть прокрутку, поэтому положение берётся из последнего кадра до этого.
let eye = null; scroll.addEventListener('scroll', () => { eye = doc ? { c: cam(), i: cur } : null; }, { passive: true });
addEventListener('resize', () => { const s = doc && spot(), f = s && !flying && eye && inFocus(eye.i, eye.c) && eye; vw = innerWidth; vh = innerHeight; if (doc && calm >= 0) first(calm); else if (f) setCam(focusCam(f.i)); else if (s) { size(); restore(s); } });

/* ---------- нажатия в панелях ---------- */
const hand = {
  upd: k => { if (k === 'later') updGone?.(0, -40); else if (k === 'page') { updLater(); updShow(''); site('/releases/latest'); } else if (k === 'go') updGo(); else updCheck(true); },
  info: () => act.about(), tour: k => tour.hit(k),
  github: () => act.github(),
  licence: () => site(`/blob/main/LICENSE${cfg.lang === 'uk' ? '.uk' : ''}.md`), parts: () => site('/blob/main/THIRD-PARTY-LICENSES.txt'),
  lib: () => { document.activeElement?.blur(); if (panel === 'lib') show(null); else shelve(); }, bind: i => { libAt = +i; show(doc ? 'lib' : null); },
  do: k => { const e = $('#tl'); e.classList.add('shut'); document.activeElement?.blur(); e.addEventListener('pointerleave', () => e.classList.remove('shut'), { once: true }); act[k](); },
  bold: () => style({ b: cfg.bold = !cfg.bold }), ital: () => style({ i: cfg.ital = !cfg.ital }),
  cmd: () => show('cmd'), view: () => show(panel === 'view' ? null : 'view'), nav: () => show(panel === 'nav' ? null : 'nav'), shut: () => { if (modal && panel === 'box') { const m = modal; modal = null; if ($('#pw')) show(null); else m(null); } else show(null); }, zen: act.zen, back: act.back, undo: act.undo, open: act.open,
  own: () => { if (hueWas === 'own') return; const mk = tool === 'marker'; hueOpen({ key: 'own', r: $('[data-hue=own]').getBoundingClientRect(), c: mk ? cfg.ink : cfg.pen, mine: cfg.mine, w: t.hue, done: mineAdd, pick: c => hand.color(c) }); },
  fill: () => { if (hueWas === 'fill') return; hueOpen({ key: 'fill', r: $('[data-hue=fill]').getBoundingClientRect(), c: cfg.fill, none: true, a: cfg.fa, mine: cfg.mine, w: t.hue, done: mineAdd, pick: (c, a) => { cfg.fill = c; cfg.fa = a; keep(); bar(); } }); },
  min: () => win('min'), max: () => win('max'), quit, tool: setTool, shape: v => { cfg.shape = +v; erase = false; keep(); bar(); }, color: c => { if (tool === 'marker') cfg.ink = c; else cfg.pen = c; erase = false; keep(); bar(); if (typeNow?.block) typeNow.set({ c }); else if (typeNow) { typeNow.a.c = c; typeNow.a.dirty = true; typeNow.fit(); } },
  dash: v => { cfg.dash = !!+v; keep(); bar(); }, width: v => { cfg.w = +v; keep(); bar(); }, sides: v => { cfg.sides = Math.max(3, Math.min(12, cfg.sides + +v)); keep(); bar(); }, erase: () => { erase = !erase; bar(); },
  solid: v => { const [u, i] = v.split(':'); openSolid(u, i); }, s3close: leave3, s3view: k => S3.v.view(k), s3fit: () => S3.v.fit(),
  s3rule() { S3.tool = !S3.tool; S3.v.measure(S3.tool); chrome(); }, s3cut() { if (S3.cut) solidCut(null); else solidAxis(); chrome(); }, s3axis: a => { solidAxis(+a); solidBar(); }, s3flip: () => { solidCut({ ...S3.cut, flip: !S3.cut.flip }); },
  tab: v => { tab = v; show('nav'); }, sec: i => { show(null); goTo(secs[i].pos); }, run: i => cl[i](), rec: async i => {
    const x = store.get('recent', [])[i]; if (!x || !await safe()) return;
    // Регистратор выезжает с полки, и сразу открывается документ.
    const b = $(`.bd[data-a="rec:${i}"]`);
    if (b && !still.matches) {
      // Папка выезжает к середине экрана, поворачивается обложкой к нам, обложка откидывается быстрее, чем движется сама папка.
      toMiddle(b);
      b.classList.add('pull'); await new Promise(r => setTimeout(r, 900));
    }
    open(x.path);
  },
  libv: v => { cfg.lib = v; keep(); show(doc ? 'lib' : null); }, hit: d => hit(+d), rot1: i => act.rotate([+i]), del1: i => act.delete([+i]),
  arr: v => { setArr(v); show('view'); }, per: v => { cfg.per = Math.max(2, Math.min(20, cfg.per + +v)); const a = cfg.arr; cfg.arr = ''; setArr(a); show('view'); }, paper: v => { cfg.paper = v; keep(); chrome(); show('view'); repaint(); draw(); }, lang,
  pw: () => { const m = modal; modal = null; m(); }, ans: v => modal(v), sigx: () => { sigOps = []; $('#sig').setAttribute('d', ''); }, sigok: signPlace
};
document.addEventListener('mousedown', e => { if (typeNow && e.target.closest('#barwrap') && !e.target.closest('input,select')) e.preventDefault(); });
/** Шрифт, жирность и курсив меняются и у текста, который сейчас набирают. */
function style(o) { keep(); if (typeNow?.block) typeNow.set(o); else if (typeNow) { Object.assign(typeNow.a, o, { dirty: true }); typeNow.fit(); } bar(); }
document.addEventListener('click', async e => { const b = e.target.closest('[data-a]'); if (!b || !b.dataset.a) return; const [k, ...v] = b.dataset.a.split(':'); if (typeNow?.block && !['color', 'own', 'bold', 'ital', 'toast'].includes(k)) await finish(); hand[k]?.(v.join(':')); });
document.addEventListener('input', e => {
  const v = e.target.value;
  switch (e.target.id) {
    case 'cmd': ci = 0; cmdList(); break;
    case 'lq': libQ = v; $('#lb').innerHTML = libBody(); $('.lib').scrollTop = 0; shelves(); break;
    case 'ls': cfg.sort = v; keep(); $('#lb').innerHTML = libBody(); shelves(); break;
    case 'zoom': zoomBy(2 ** (v / 100) / Z); break;
    case 'split': cfg.split = e.target.checked; keep(); chrome(); relay(); break;
    case 'auto': cfg.auto = e.target.checked; keep(); break;
    case 'upd1': cfg.upd = e.target.checked; keep(); if (cfg.upd) updCheck(); else updShow(''); break;
    case 'keepw': act.keepw(e.target.checked); show('view'); break;
    case 'deskd': cfg.deskd = e.target.checked; keep(); chrome(); ruler(); break;
    case 'glass': act.glass(e.target.checked); show('view'); break;
    case 'clear': cfg.clear = +v; keep(); wallTint(); break;
    case 'ic': cfg.icon = v; keep(); appIcon(); document.querySelectorAll('.logo').forEach(x => { x.outerHTML = LOGO(); }); break;
    case 'dk': cfg.dock = v; keep(); chrome(); break;
    case 's3pos': solidCut({ ...S3.cut, pos: v / 1000 }); solidAt(); break;
    case 'rad': cfg.rad = +v; keep(); break;
    case 'ff': cfg.font = v; keep(); if (typeNow?.block) typeNow.set({ font: v }); else if (typeNow) { Object.assign(typeNow.a, { font: v, dirty: true }); typeNow.fit(); } break;
    case 'fs': cfg.size = +v; keep(); if (typeNow?.block) typeNow.set({ size: +v }); else if (typeNow) { typeNow.a.size = +v; typeNow.a.dirty = true; typeNow.fit(); } break;
    case 'fq': clearTimeout(findT); findT = setTimeout(() => find(v), 180); break;
    case 'pn': { const n = parseInt(v); if (n >= 1 && n <= pages.length && tab === 'pages') $('#list').scrollTop = (n - 1) * 150 - 120; }
  }
});
let findT;
// Панель переносится за ручку к нижнему, левому или верхнему краю.
$('#barwrap').addEventListener('pointerdown', e => {
  const g = e.target.closest('.grip'); if (!g) return; e.preventDefault(); const w = $('#barwrap'), x = e.clientX, y = e.clientY, base = getComputedStyle(w).transform; B.classList.add('nob'); g.setPointerCapture(e.pointerId);
  g.onpointermove = m => w.style.transform = `translate(${m.clientX - x}px,${m.clientY - y}px) ${base === 'none' ? '' : base}`;
  g.onpointerup = m => { g.onpointermove = null; B.classList.remove('nob'); w.style.transform = ''; const d = { left: m.clientX / vw * 1.3, right: (1 - m.clientX / vw) * 1.3, top: m.clientY / vh, bottom: 1 - m.clientY / vh }; cfg.dock = Object.keys(d).sort((a, b) => d[a] - d[b])[0]; keep(); chrome(); };
});
// Миниатюры: нажатие ведёт к странице, перетаскивание меняет порядок.
$('#panel').addEventListener('pointerdown', e => {
  const th = e.target.closest('.th>button'); if (!th || e.button) return; const l = $('#list'), from = +th.parentNode.dataset.i, y0 = e.clientY; let line = null, to = from; th.setPointerCapture(e.pointerId);
  th.onpointermove = m => { if (!line && Math.abs(m.clientY - y0) < 6) return; if (!line) { line = document.createElement('div'); line.className = 'drop'; l.appendChild(line); th.style.opacity = .4; } const r = l.getBoundingClientRect(); if (m.clientY > r.bottom - 30) l.scrollTop += 12; if (m.clientY < r.top + 30) l.scrollTop -= 12; to = Math.max(0, Math.min(pages.length, Math.round((m.clientY - r.top + l.scrollTop) / 150))); line.style.top = to * 150 - 2 + 'px'; };
  th.onpointerup = () => { th.onpointermove = th.onpointerup = null; th.style.opacity = ''; if (!line) { show(null); return goTo(from); } line.remove(); if (to !== from && to !== from + 1) { const n = pages.slice(), [p] = n.splice(from, 1); n.splice(to > from ? to - 1 : to, 0, p); commit(n); } };
});
// Окно без рамки: тащится за верхнюю кромку и за имя файла.
/** Верх окна работает как строка заголовка: за него тянут окно, двойной щелчок разворачивает.
 *  В библиотеке это вся шапка, над документом 34 точки поверх листа и 72 мимо листа. Кнопки и поля остаются собой. */
const caption = e => {
  if (e.button || zen) return false;
  const g = e.target.closest?.('.g'); if (e.target.closest?.('button,a,input,select,textarea,label,.pop,.back,[data-a]') || g && !g.classList.contains('lib')) return false;
  const l = $('#panel .lib'); if (l) return e.clientY < Math.max(34, l.querySelector('header').getBoundingClientRect().bottom);
  return e.clientY < 72 && !e.target.closest?.('.pg') || e.clientY < 34 && tool === 'select';
};
if (TI) {
  document.addEventListener('pointerdown', e => {
    if (!caption(e)) return; e.preventDefault(); e.stopImmediatePropagation();
    const x = e.clientX, y = e.clientY, mv = m => { if (Math.hypot(m.clientX - x, m.clientY - y) > 3) { off(); win('drag').catch(() => {}); } }, off = () => { removeEventListener('pointermove', mv, true); removeEventListener('pointerup', off, true); };
    addEventListener('pointermove', mv, true); addEventListener('pointerup', off, true);
  }, true);
  document.addEventListener('dblclick', e => { if (caption(e)) { e.preventDefault(); win('max'); } }, true);
}
$('#tl').addEventListener('pointerdown', e => { if (!e.target.closest('.pill')) return; const x = e.clientX, y = e.clientY, mv = m => { if (Math.hypot(m.clientX - x, m.clientY - y) > 5) { off(); win('drag'); } }, off = () => { removeEventListener('pointermove', mv); removeEventListener('pointerup', off); }; addEventListener('pointermove', mv); addEventListener('pointerup', off); });
async function quit() { await finish(); if (await safe()) win('quit'); }

// Щипок и Ctrl с колесом над панелями не должны увеличивать сам интерфейс: масштаб меняется только у документа.
addEventListener('wheel', e => { if (e.ctrlKey) e.preventDefault(); }, { passive: false });
addEventListener('keydown', e => { if ((e.ctrlKey || e.metaKey) && ['Equal', 'Minus', 'Digit0', 'NumpadAdd', 'NumpadSubtract', 'Numpad0'].includes(e.code)) e.preventDefault(); }, true);

/* ---------- клавиши ---------- */
addEventListener('keydown', e => {
  const m = e.ctrlKey || e.metaKey, f = e.target, field = /INPUT|TEXTAREA/.test(f.tagName) && !/range|checkbox/.test(f.type), run = x => { e.preventDefault(); x(); };
  if (panel === 'cmd' && f.id === 'cmd') { if (e.key === 'ArrowDown' || e.key === 'ArrowUp') return run(() => { ci = Math.max(0, Math.min(cl.length - 1, ci + (e.key === 'ArrowDown' ? 1 : -1))); cmdList(); }); if (e.key === 'Enter') return run(() => cl[ci]?.()); }
  if (f.id === 'fq' && e.key === 'Enter') return run(() => hits.list.length ? hit(e.shiftKey ? -1 : 1) : find(f.value));
  if (f.id === 'lq' && e.key === 'Enter') return run(() => { const b = $('#lb [data-a^="rec:"]'); if (b) b.click(); });
  if (f.id === 'lq' && e.key === 'Escape' && f.value) return run(() => { f.value = ''; f.dispatchEvent(new Event('input', { bubbles: true })); });
  if (m && e.code === 'KeyF' && $('#lq')) return run(() => $('#lq').select());
  if (f.id === 'pn' && e.key === 'Enter') return run(() => { const n = parseInt(f.value); if (n >= 1 && n <= pages.length) { show(null); goTo(n - 1); } else say(t.goNo + pages.length); });
  if (f.id === 'pw' && e.key === 'Enter') return run(hand.pw);
  if ((e.ctrlKey || e.metaKey) && !e.shiftKey && doc && !typeNow && !panel) { const k = e.key.toLowerCase(), has = pic || picked && pages.find(p => p.uid === picked.u)?.annots.find(a => a.id === picked.id)?.k === 'img'; if (k === 'v' && imgClip) return run(pasteImg); if (has && (k === 'c' || k === 'x')) return run(() => picDo(k === 'c' ? 'copy' : 'cut')); }
  if (S3 && !field && solidKey(e)) return e.preventDefault();
  if (e.key === 'Escape') return run(() => { if (panel) hand.shut(); else if (noteOpen) { document.activeElement.blur(); noteOpen = null; repaint(); } else if (erase) { erase = false; bar(); } else if (zen) act.zen(); else { sel = picked = pgSel = pic = null; tool = 'select'; hidden = false; chrome(); repaint(); } });
  if (e.key === 'F11') return run(act.zen);
  if (m && (e.code === 'KeyK' || e.shiftKey && e.code === 'KeyP')) return run(() => show(panel === 'cmd' ? null : 'cmd'));
  if (m && e.code === 'KeyO') return run(act.open);
  if (S3) { if (m && e.code === 'KeyS') run(() => save(e.shiftKey)); if (m && e.code === 'KeyP') run(() => print()); return; }
  if (!doc) return;
  if (m) {
    const k = { KeyS: () => save(e.shiftKey), KeyP: () => print(), KeyF: act.find, KeyG: act.goto, Digit0: act.fit, Digit9: act.whole, Equal: () => zoomBy(1.2), NumpadAdd: () => zoomBy(1.2), Minus: () => zoomBy(1 / 1.2), NumpadSubtract: () => zoomBy(1 / 1.2), Home: act.first, End: act.last }[e.code]; if (k) return run(k);
    if (!field) { if (e.code === 'KeyZ') return run(() => step(!e.shiftKey)); if (e.code === 'KeyY') return run(act.redo); if (e.code === 'KeyC') return run(copy); }
    return;
  }
  if (field || panel) return;
  if (e.altKey && e.key === 'ArrowLeft') return run(act.back); if (e.altKey && e.key === 'ArrowRight') return run(act.fwd);
  if (e.key === 'Delete' || e.key === 'Backspace') return run(drop);
  if (e.code === 'Space') { e.preventDefault(); if (!space) { space = true; scroll.style.cursor = 'grab'; } }
});
addEventListener('keyup', e => { if (e.code === 'Space' && space) { space = false; bar(); } });
addEventListener('contextmenu', e => { if (!/INPUT|TEXTAREA/.test(e.target.tagName)) e.preventDefault(); });

/* ---------- обновление ---------- */
/** Раз в сутки спрашиваем у GitHub номер последнего релиза. Закрытая плашка вернётся через сутки. Номер помним, поэтому после перезапуска она появится и без сети. */
const DAY = 864e5, short = v => v.replace(/\.0$/, ''), newer = (a, b) => { const p = v => v.split('.').map(Number), x = p(a), y = p(b); for (let i = 0; i < 3; i++) if ((x[i] || 0) !== (y[i] || 0)) return (x[i] || 0) > (y[i] || 0); return false; };
let updBusy = false, updTry = 0;
/** Плашка смахивается в любую сторону, как обычное уведомление, но сама не гаснет. «Пізніше» делает то же, что и смахивание. Пока идёт работа (busy), закрыть её нельзя. */
let updGone = null;
const updShow = (text, buttons = '', busy = false) => { const box = $('#upd'); if (busy && box.dataset.busy) { box.querySelector('span').textContent = text; return; } box.innerHTML = text ? isleHtml(text, buttons, false) : ''; if (busy) box.dataset.busy = 1; else { delete box.dataset.busy; updGone = text ? isle(box.firstChild, { shut: updLater }) : null; } };
const updLater = () => { cfg.updLater = Date.now() + DAY; keep(); };
const updBtn = (k, name, cls) => `<button class="btn ${cls}" data-a="upd:${k}">${name}</button>`;
const updOffer = () => { const n = cfg.updNew; if (n && !updBusy) updShow(t.upd.out + short(n.v), updBtn('later', t.upd.later, 'quiet') + (n.own ? updBtn('go', t.upd.go, 'solid') : updBtn('page', t.upd.get, 'solid'))); };
/** Причина словами: кто проверяет сам, тому важно, ждать или чинить сеть. */
const updWhy = e => /^HTTP (403|429)$/.test(e) ? t.upd.wait : t.upd.off + ': ' + (e === 'release' || e === 'size' ? t.upd.odd : e);
async function updCheck(asked) {
  if (updBusy) return;
  if (!asked) { if (!cfg.upd || DEV) return; if (cfg.updNew && !newer(cfg.updNew.v, VERSION)) { cfg.updNew = null; keep(); } if (cfg.updNew && Date.now() > (cfg.updLater || 0)) updOffer(); if (Date.now() < Math.max(cfg.updAt || 0, updTry)) return; }
  try {
    const r = await win('update', { op: 'check' }); if (!r) return; cfg.updAt = Date.now() + DAY; cfg.updNew = r.newer ? { v: r.version, own: r.installed } : null; keep();
    if (r.newer) { if (asked || Date.now() > (cfg.updLater || 0)) updOffer(); } else { updShow(''); if (asked) say(t.upd.last + VERSION); }
  } catch (e) { console.error(e); updTry = Date.now() + 36e5; if (asked) say(updWhy(String(e))); }
}
async function updGo() {
  if (updBusy) return; updBusy = true; const v = cfg.updNew?.v; let h;
  try {
    updShow(t.upd.load, '', true); h = setInterval(async () => { const n = await win('update', { op: 'progress' }).catch(() => 0); if (h) updShow(t.upd.load + ' ' + n + ' %', '', true); }, 300);
    await win('update', { op: 'load' }); clearInterval(h); h = null;
    // Установщик уже здесь и проверен. Теперь можно спросить о несохранённом и закрыться.
    updShow(''); await finish(); if (!await safe()) { updBusy = false; return updOffer(); }
    updShow(t.upd.start, '', true); cfg.updTry = v; cfg.reopen = doc?.path && !doc.demo && !layered ? { p: doc.path, at: Date.now() } : null; keep(); await win('update', { op: 'apply' });
  } catch (e) { console.error(e); clearInterval(h); h = null; updBusy = false; cfg.updTry = cfg.reopen = null; keep(); updShow(t.upd.fail, updBtn('later', t.upd.later, 'quiet') + updBtn('page', t.upd.get, 'quiet') + updBtn('go', t.upd.again, 'solid')); }
}
/** Первый запуск после обновления: сказать, что получилось, и вернуть открытый документ. */
function updDone() {
  const v = cfg.updTry, d = cfg.reopen; if (!v) return null; cfg.updTry = cfg.reopen = null; const ok = !newer(v, VERSION); if (ok) cfg.updNew = null; keep(); say(ok ? t.upd.done + VERSION : t.upd.fail);
  return d && Date.now() - d.at < 6e5 ? d.p : null;
}
/* ---------- знакомство ---------- */
var demoAt = null;
/** Тестовый файл лежит внутри программы. Его правки не спрашивают о сохранении, и в библиотеку он не попадает. */
async function sample() { try { demoAt = await api('sample', { lang: cfg.lang }); if (doc) closeDoc(); cfg.arr = 'col'; cfg.split = true; await open(demoAt); } catch (e) { tour.end(); fail(e); } }
function closeDoc() {
  const old = new Set(pages.map(p => p.doc)); if (doc) old.add(doc.id); findN++; finish();
  nodes.forEach(n => { n.dead = true; n.el.remove(); }); nodes.clear(); jobs = []; links.clear(); texts.clear(); pics.clear(); pgSel = pic = clip = null;
  if (S3) closeSolid(); doc = null; pages = saved = []; undo = []; redo = []; places = []; ahead = []; outline = []; secs = []; sel = picked = noteOpen = null; hits = { q: '', list: [], at: -1 }; cur = 0; tool = 'select'; erase = false; zen = hidden = layered = false;
  old.forEach(id => id && api('close', { id })); win('title', { text: NAME }); show(null); chrome();
}
/** Место на странице в точках окна: на что показать рамкой. */
function area(i, [a, b, c, d]) { const n = pages[i] && nodes.get(pages[i].uid); if (!n) return null; const r = n.el.getBoundingClientRect(), k = r.width / dims(pages[i])[0]; return { left: r.left + a * k, top: r.top + b * k, width: (c - a) * k, height: (d - b) * k, right: r.left + c * k, bottom: r.top + d * k }; }
const tourBack = () => { const w = cfg.tourWas; if (!w) return; Object.assign(cfg, w); cfg.tourWas = null; keep(); };
const tour = tourMake({ t: () => t, cfg, el: $,
  state: () => ({ doc: !!doc, demo: !!doc?.demo, panel, cur, tool, typing: !!typeNow, edited: pages.some(p => p.annots.some(a => a.k === 'edit')) }),
  act: { cmd: () => show('cmd'), sample, shut: () => show(null), go: i => goTo(i), area, open: () => act.open(), lang: k => lang(k), close: () => { if (doc?.demo) closeDoc(); },
    begin() { cfg.tour = 1; cfg.tourWas ||= { arr: cfg.arr, per: cfg.per, split: cfg.split }; keep(); }, restore() { cfg.tour = 1; keep(); tourBack(); } } });
/* ---------- запуск ---------- */
async function dropped(list, x = 0, y = 0) {
  const pics = list.filter(p => /\.(png|jpe?g|webp|bmp)$/i.test(p)), at = doc && under({ clientX: x / devicePixelRatio, clientY: y / devicePixelRatio });
  if (doc) pics.forEach(p => addImage(TILE + '?img=' + encodeURIComponent(p), at, /\.jpe?g$/i.test(p)));
  list = list.filter(p => /\.pdf$/i.test(p) || kindName(p) !== 'pdf'); if (!list.length) return; if (!doc) { open(list[0]); if (list.length > 1) setTimeout(() => merge(list.slice(1)), 400); } else if (await safe()) open(list[0]); }
window.__app = { get solid() { return S3; }, open, api, wire, goTo: i => goTo(i), get state() { return { doc, pages, Z, cur, cfg, hits, places, secs, dirty: !!dirty(), active, jobs: jobs.length, flying: !!flying }; }, save, act };
(async () => {
  chrome(); show(null);
  wallStart();
  if (TI) window.__TAURI__?.event.listen('app', ({ payload: p }) => { if (p.moved) { wall.at = p.moved; wallMove(); } if (p.close) quit(); if (p.drop) dropped(p.drop, p.x, p.y); });
  appIcon(); win('ready'); // сразу: скрытое окно не рисует кадры, ждать их здесь нельзя
  const r = await win('startup').catch(() => null);
  const again = updDone(); tourBack();
  if (r?.id) shown(r); else if (r?.error) broken(r.error, r.path); else if (again) open(again); else if (cfg.tour === 0) tour.start();
  setTimeout(updCheck, 3000); setInterval(updCheck, 36e5);
})();
}
