/* Выпадающие списки и подсказки программы вместо системных. */
'use strict';
const xe = s => String(s).replace(/[&<>"]/g, c => ({ '&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;' })[c]);
const CHEV = '<svg class="cv" width="12" height="12" viewBox="0 0 12 12" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M2.500 4.500 6 8l3.500-3.500"/></svg>';
/** Кнопка со списком. Ведёт себя как <select>: у неё есть value, а выбор присылает событие input. */
const pick = (id, list, now, name) => `<button type="button" class="pick" id="${id}" value="${xe(now)}" data-list="${xe(JSON.stringify(list))}" role="combobox" aria-haspopup="listbox" aria-expanded="false" aria-label="${xe(name)}"><span>${xe((list.find(x => x[0] === now) || list[0])[1])}</span>${CHEV}</button>`;

let dropNow = null, dropWas = null;
function dropShut() {
  if (!dropNow) return; const { b, box, back } = dropNow; dropNow = null; dropWas = b; back.remove(); box.remove();
  b.setAttribute('aria-expanded', 'false'); b.removeAttribute('aria-activedescendant'); b.removeAttribute('aria-controls');
}
function dropMark(i) {
  const d = dropNow, rows = d.box.children; d.i = Math.max(0, Math.min(rows.length - 1, i));
  [...rows].forEach((r, k) => r.classList.toggle('at', k === d.i)); rows[d.i].scrollIntoView({ block: 'nearest' }); d.b.setAttribute('aria-activedescendant', 'dr' + d.i);
}
function dropTake(i) {
  const { b, list } = dropNow, [k, n] = list[i]; dropShut(); if (b.value === k) return;
  b.value = k; b.firstChild.textContent = n; b.dispatchEvent(new Event('input', { bubbles: true }));
}
function dropOpen(b) {
  dropShut(); tipHide();
  const list = JSON.parse(b.dataset.list), back = document.createElement('div'), box = document.createElement('div'), at = Math.max(0, list.findIndex(x => x[0] === b.value));
  back.id = 'dropback'; box.id = 'drop'; box.className = 'g thick scr'; box.setAttribute('role', 'listbox');
  box.innerHTML = list.map(([k, n], i) => `<div class="dr" id="dr${i}" role="option" aria-selected="${i === at}" data-i="${i}"><span>${xe(n)}</span>${i === at ? '<svg width="16" height="16" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="m3 8.500 3.300 3.300L13 5"/></svg>' : ''}</div>`).join('');
  document.body.append(back, box); dropNow = { b, box, back, list, i: at };
  b.setAttribute('aria-expanded', 'true'); b.setAttribute('aria-controls', 'drop');
  // Под кнопкой, а если там не помещается, над ней. Правый край списка держится за правый край кнопки.
  const r = b.getBoundingClientRect(), W = innerWidth, H = innerHeight, gap = 6, m = 8, under = H - r.bottom - gap - m, over = r.top - gap - m;
  box.style.minWidth = Math.max(140, r.width) + 'px';
  const h = box.offsetHeight, up = h > under && over > under; box.style.maxHeight = Math.max(80, up ? over : under) + 'px';
  const w = box.offsetWidth, hh = box.offsetHeight; box.style.left = Math.max(m, Math.min(W - w - m, r.left + r.width / 2 > W / 2 ? r.right - w : r.left)) + 'px'; box.style.top = (up ? r.top - gap - hh : r.bottom + gap) + 'px'; box.style.transformOrigin = up ? '50% 100%' : '50% 0';
  dropMark(at);
  box.onpointermove = e => { const x = e.target.closest('.dr'); if (x && +x.dataset.i !== dropNow?.i) dropMark(+x.dataset.i); };
  box.onclick = e => { const x = e.target.closest('.dr'); if (x) dropTake(+x.dataset.i); };
}
// Фокус остаётся там, где был: текст, который сейчас набирают, не закрывается от выбора шрифта.
addEventListener('pointerdown', e => { dropWas = null; tipHide(); if (!dropNow || e.target.closest('#drop')) return; e.preventDefault(); e.stopImmediatePropagation(); dropShut(); }, true);
addEventListener('mousedown', e => { if (e.target.closest?.('#drop,#dropback')) e.preventDefault(); }, true);
addEventListener('click', e => { const b = e.target.closest?.('.pick'); if (b && !(dropWas === b && e.detail)) dropOpen(b); dropWas = null; });
let dropType = '', dropTypeT;
addEventListener('keydown', e => {
  tipHide(); const b = e.target.closest?.('.pick');
  if (!dropNow) { if (b && (e.key === 'ArrowDown' || e.key === 'ArrowUp')) { e.preventDefault(); e.stopImmediatePropagation(); dropOpen(b); } return; }
  const { i, list } = dropNow, go = { ArrowDown: i + 1, ArrowUp: i - 1, Home: 0, End: list.length - 1, PageUp: 0, PageDown: list.length - 1 }[e.key];
  if (e.key === 'Tab') return dropShut();
  if (['Shift', 'Control', 'Alt', 'Meta'].includes(e.key)) return;
  e.preventDefault(); e.stopImmediatePropagation();
  if (go !== undefined) return dropMark(go);
  if (e.key === 'Escape') return dropShut();
  if (e.key === 'Enter' || e.key === ' ') return dropTake(i);
  if (e.key.length === 1) { clearTimeout(dropTypeT); dropTypeT = setTimeout(() => dropType = '', 700); dropType += e.key.toLowerCase(); const k = list.findIndex(x => x[1].toLowerCase().startsWith(dropType)); if (k >= 0) dropMark(k); }
}, true);
addEventListener('resize', dropShut); addEventListener('blur', () => { dropShut(); tipHide(); });
addEventListener('wheel', e => { tipHide(); if (dropNow && !e.target.closest?.('#drop')) dropShut(); }, { capture: true, passive: true });

/* Подсказка: текст берётся из title, поэтому разметку остальных экранов менять не нужно. */
let hintEl = null, hintT, hintAt = 0;
function tipHide() { clearTimeout(hintT); if (!hintEl) return; hintEl = null; const h = document.getElementById('hint'); if (h?.classList.contains('up')) { h.classList.remove('up'); hintAt = performance.now(); } }
addEventListener('pointerover', e => {
  const el = e.target.closest?.('[title],[data-hint]'); if (el === hintEl) return; tipHide(); if (!el || e.pointerType === 'touch' || e.buttons) return;
  if (el.title) { el.dataset.hint = el.title; if (!el.hasAttribute('aria-label')) el.setAttribute('aria-description', el.title); }
  el.removeAttribute('title'); const text = el.dataset.hint; if (!text || dropNow) return; hintEl = el;
  hintT = setTimeout(() => {
    if (hintEl !== el || !el.isConnected || el.dataset.a === 'view' && document.querySelector('#panel .view')) return; // панель уже открыта, подсказка легла бы на неё
    let h = document.getElementById('hint'); if (!h) { h = document.createElement('div'); h.id = 'hint'; h.setAttribute('aria-hidden', 'true'); document.body.append(h); }
    h.textContent = text; h.className = 'g thick'; const r = el.getBoundingClientRect(), w = h.offsetWidth, hh = h.offsetHeight, m = 8;
    // У вертикальной панели подсказка встаёт сбоку, иначе она закрывает соседние кнопки.
    const side = el.closest('.vert #barwrap'), left = r.left < innerWidth / 2;
    const x = side ? left ? r.right + m : r.left - w - m : r.left + r.width / 2 - w / 2, y = side ? r.top + r.height / 2 - hh / 2 : r.bottom + m + hh > innerHeight - m ? r.top - hh - m : r.bottom + m;
    h.style.left = Math.max(m, Math.min(innerWidth - w - m, x)) + 'px'; h.style.top = Math.max(m, Math.min(innerHeight - hh - m, y)) + 'px'; h.classList.add('up');
  }, performance.now() - hintAt < 400 ? 60 : 500);
}, true);
document.documentElement.addEventListener('pointerleave', tipHide);
