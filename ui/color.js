/* Палитра программы: готовые и свои цвета, поле оттенка, код, пипетка, непрозрачность. */
'use strict';
const hex2 = v => Math.round(v).toString(16).padStart(2, '0');
function hsv2hex(h, s, v) { const f = n => { const k = (n + h / 60) % 6; return (v - v * s * Math.max(0, Math.min(k, 4 - k, 1))) * 255; }; return '#' + hex2(f(5)) + hex2(f(3)) + hex2(f(1)); }
function hex2hsv(c) {
  const n = parseInt(c.slice(1), 16), r = (n >> 16 & 255) / 255, g = (n >> 8 & 255) / 255, b = (n & 255) / 255, v = Math.max(r, g, b), d = v - Math.min(r, g, b);
  return [d ? (v === r ? ((g - b) / d + 6) % 6 : v === g ? (b - r) / d + 2 : (r - g) / d + 4) * 60 : 0, v ? d / v : 0, v];
}
/** Код цвета как его пишут люди: с решёткой и без, три знака или шесть. */
const readHex = s => { const m = String(s).trim().replace(/^#/, '').toLowerCase(); return /^[0-9a-f]{3}$/.test(m) ? '#' + [...m].map(x => x + x).join('') : /^[0-9a-f]{6}$/.test(m) ? '#' + m : null; };
const SHADES = ['#ff5b35', '#f29f05', '#ffe14d', '#12936f', '#2c62e8', '#7b4bd6', '#d6417f', '#17181a', '#7d838c', '#ffffff'];

let hueNow = null, hueWas = null;
function hueShut() { if (!hueNow) return; const h = hueNow; hueNow = null; h.box.remove(); h.done?.(h.c); }
/** key: какая кнопка открыла, r: её место; c: цвет или null; none: можно без цвета; a: непрозрачность 0…1 или undefined; mine: свои цвета; pick(c, a): цвет выбран; w: слова. */
function hueOpen({ key, r, c, none, a, mine = [], pick, done, w }) {
  hueShut(); dropShut(); tipHide();
  let [h, s, v] = hex2hsv(c || '#ff5b35'); const box = document.createElement('div'); box.id = 'hue'; box.className = 'g thick'; box.setAttribute('role', 'dialog'); box.setAttribute('aria-label', w.own);
  const sw = x => `<button type="button" class="hs" data-c="${x}" aria-label="${x}"><i style="background:${x}"></i></button>`;
  box.innerHTML = `<div class="hg">${none ? `<button type="button" class="hs no" data-c="" aria-label="${xe(w.none)}" title="${xe(w.none)}"><i></i></button>` : ''}${SHADES.map(sw).join('')}${mine.filter(x => !SHADES.includes(x)).slice(0, none ? 5 : 6).map(sw).join('')}</div>
<div class="hv" tabindex="0" role="slider" aria-label="${xe(w.shade)}" aria-valuetext=""><i></i></div><input type="range" class="hr" min="0" max="360" aria-label="${xe(w.hue)}">
${a === undefined ? '' : `<label class="ha">${xe(w.opac)}<input type="range" min="5" max="100" step="5" value="${Math.round(a * 100)}"><output></output></label>`}
<div class="hx"><i></i><input type="text" maxlength="7" spellcheck="false" autocomplete="off" aria-label="${xe(w.code)}">${window.EyeDropper ? `<button type="button" class="t" aria-label="${xe(w.drop)}" title="${xe(w.drop)}"><svg class="i" viewBox="0 0 24 24" aria-hidden="true"><path d="M13.500 6.500l4 4M15 5l1.300-1.300a2.300 2.300 0 0 1 3.200 0l.8.8a2.300 2.300 0 0 1 0 3.200L19 9M12 8l4 4M14 10l-7.500 7.500L4 20l2.500-2.500L5 16z"/></svg></button>` : ''}</div>`;
  document.body.append(box); hueNow = { box, key, done, c };
  const q = x => box.querySelector(x), V = q('.hv'), H = q('.hr'), X = q('.hx input'), A = q('.ha input');
  const paint = typed => {
    const now = hueNow.c, hex = hsv2hex(h, s, v); V.style.background = `linear-gradient(transparent,#000),linear-gradient(90deg,#fff,hsl(${h} 100% 50%))`; V.firstChild.style.cssText = `left:${s * 100}%;top:${(1 - v) * 100}%;background:${hex}`; H.value = h;
    q('.hx i').style.background = now || 'none'; q('.hx i').classList.toggle('no', !now); if (!typed) X.value = (now || hex).toUpperCase(); V.setAttribute('aria-valuetext', hex);
    box.querySelectorAll('.hs').forEach(b => b.classList.toggle('on', (b.dataset.c || null) === now)); if (A) q('.ha output').textContent = A.value + '%';
  };
  const send = () => pick(hueNow.c, A ? A.value / 100 : undefined);
  const set = (x, typed) => { hueNow.c = x; if (x) { const n = hex2hsv(x); if (n[1] && n[2]) h = n[0]; s = n[1]; v = n[2]; } paint(typed); send(); };
  box.onclick = e => { const b = e.target.closest('.hs'); if (b) set(b.dataset.c || null); };
  const at = e => { const o = V.getBoundingClientRect(); s = Math.max(0, Math.min(1, (e.clientX - o.left) / o.width)); v = 1 - Math.max(0, Math.min(1, (e.clientY - o.top) / o.height)); hueNow.c = hsv2hex(h, s, v); paint(); };
  // Пока тянут, меняется только палитра; документ получает цвет, когда отпустили. Так одно движение остаётся одним шагом отмены.
  V.onpointerdown = e => { V.setPointerCapture(e.pointerId); V.onpointermove = at; at(e); }; V.onpointerup = V.onpointercancel = () => { if (!V.onpointermove) return; V.onpointermove = null; send(); };
  V.onkeydown = e => { const d = { ArrowLeft: [-.02, 0], ArrowRight: [.02, 0], ArrowUp: [0, .02], ArrowDown: [0, -.02] }[e.key]; if (!d) return; e.preventDefault(); e.stopPropagation(); s = Math.max(0, Math.min(1, s + d[0])); v = Math.max(0, Math.min(1, v + d[1])); hueNow.c = hsv2hex(h, s, v); paint(); send(); };
  H.oninput = e => { e.stopPropagation(); h = +H.value % 360; if (!s || !v) { s = 1; v = 1; } hueNow.c = hsv2hex(h, s, v); paint(); }; H.onchange = e => { e.stopPropagation(); send(); };
  if (A) { A.oninput = e => { e.stopPropagation(); paint(); }; A.onchange = e => { e.stopPropagation(); send(); }; }
  X.oninput = e => { e.stopPropagation(); const x = readHex(X.value); if (x && X.value.replace('#', '').length === 6) set(x, true); }; X.onchange = e => { e.stopPropagation(); const x = readHex(X.value); if (x) set(x); else paint(); };
  if (q('.hx button')) q('.hx button').onclick = async () => { const keep = hueNow; try { const r = await new EyeDropper().open(); if (hueNow === keep) set(readHex(r.sRGBHex) || keep.c); } catch { /* отменили */ } };
  paint();
  const W = innerWidth, HH = innerHeight, bw = box.offsetWidth, bh = box.offsetHeight, up = r.top - 10 - bh > 8, side = document.querySelector('.vert #barwrap') && (key === 'own' || key === 'fill'), bar = side && document.querySelector('#barwrap').getBoundingClientRect();
  const x = side ? r.left < W / 2 ? bar.right + 10 : bar.left - bw - 10 : r.left + r.width / 2 - bw / 2, y = side ? r.top + r.height / 2 - bh / 2 : up ? r.top - 10 - bh : r.bottom + 10;
  box.style.left = Math.max(8, Math.min(W - bw - 8, x)) + 'px'; box.style.top = Math.max(8, Math.min(HH - bh - 8, y)) + 'px';
}
addEventListener('pointerdown', e => { hueWas = null; if (!hueNow || e.target.closest?.('#hue')) return; hueWas = e.target.closest?.('[data-hue]')?.dataset.hue || null; if (hueWas !== hueNow.key) hueWas = null; hueShut(); }, true);
// Поле кода берёт фокус, остальное нет: набираемый текст остаётся открытым.
addEventListener('mousedown', e => { if (e.target.closest?.('#hue') && !e.target.closest('input')) e.preventDefault(); }, true);
addEventListener('keydown', e => { if (!hueNow) return; if (e.key === 'Escape') { e.preventDefault(); e.stopImmediatePropagation(); hueShut(); } else if (e.key === 'Enter' && e.target.closest?.('.hx')) { e.preventDefault(); e.stopImmediatePropagation(); e.target.blur(); hueShut(); } }, true);
addEventListener('resize', hueShut); addEventListener('wheel', e => { if (hueNow && !e.target.closest?.('#hue')) hueShut(); }, { capture: true, passive: true });
