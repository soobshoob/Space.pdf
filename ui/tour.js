'use strict';
/** Знакомство: стеклянная карточка у нужного места окна, человек делает сам, шаг засчитывается по результату.
    x: { t, el, state, act } из app.js. Шаг: at — на что показать, k — ключ текста (может зависеть от состояния), done — сделано ли, next — что сделать за человека, enter — подготовка. */
const PARA = [66, 212, 530, 294]; // абзац для правки на 4-й странице, в пунктах: gen/tour.py
function tourMake(x) {
  let i = -1, timer = 0, base = {}, okAt = 0, sig = '', box = null;
  const s = x.state, el = x.el, prefs = () => el('#tr [data-a=view]');
  const STEPS = [
    { k: 'look', at: prefs },
    { k: 'open', at: () => el('.lib [data-a=open]') },
    { k: 'cmd', done: () => s().panel === 'cmd', next: x.act.cmd },
    { k: 'pick', at: () => s().panel === 'cmd' && [...document.querySelectorAll('#cl .row')].find(r => r.querySelector('span')?.textContent === x.t().c.open), by: () => el('.palette'), done: () => s().demo, next: x.act.sample },
    { k: 'rows', enter: () => { base.arr = x.cfg.arr; }, at: () => el('.view .three') || prefs(), by: () => el('.view'), done: () => x.cfg.arr !== base.arr },
    { k: 'split', at: () => el('#split')?.closest('label') || prefs(), by: () => el('.view'), done: () => !x.cfg.split },
    { k: 'ruler', enter: () => { x.act.shut(); base.cur = null; setTimeout(() => { base.cur = s().cur; }, 700); }, at: () => el('#ruler'), done: () => base.cur != null && s().cur !== base.cur },
    { k: () => s().typing ? 'type' : s().tool === 'text' ? 'para' : 'tool', enter: () => { x.act.shut(); x.act.go(3); }, by: () => !s().typing && s().tool !== 'text' && el('#barwrap'), at: () => !s().typing && s().tool !== 'text' ? el('[data-a="tool:text"]') : x.act.area(3, PARA), done: () => s().edited && !s().typing }
  ];
  const btn = (a, name, cls) => `<button class="btn ${cls}" data-a="tour:${a}">${name}</button>`;
  const html = (h, p, foot) => { box.innerHTML = `<b>${h}</b>${[].concat(p).map(v => `<p>${v}</p>`).join('')}<div class="fl">${foot}</div>`; };
  const keys = v => v.replace(/\[(.+?)\]/g, '<kbd>$1</kbd>');
  function make() { const w = el('#tour'); w.innerHTML = '<div class="spot" hidden></div><div class="g thick tcard" role="dialog" aria-live="polite"></div>'; box = w.lastChild; }
  function hello() {
    i = -1; stopTimer(); make(); const T = x.t().tour; box.classList.add('mid');
    html(T.hi, T.why, `<span class="lg">${[['uk', 'Українська'], ['en', 'English']].map(([k, n]) => `<button class="pill ${x.cfg.lang === k ? 'solid' : 'quiet'}" data-a="tour:${k}">${n}</button>`).join('')}</span>${btn('off', T.skip, 'quiet')}${btn('go', T.go, 'solid')}`);
  }
  function step(n) {
    i = n; okAt = 0; sig = ''; if (n >= STEPS.length) return finish();
    STEPS[n].enter?.(); stopTimer(); timer = setInterval(tick, 90); tick();
  }
  function tick() {
    const st = STEPS[i], T = x.t().tour; if (!st) return;
    // Открыли свой файл или закрыли тестовый: человек занялся делом, обучение уходит.
    if (i > 3 && !s().demo || i < 4 && s().doc && !s().demo && !base.doc) return end();
    if (i < 3 && s().demo && !base.demo) return step(4); // файл открыли раньше, чем до этого дошло
    if (!okAt && st.done?.()) { okAt = Date.now(); }
    const k = typeof st.k === 'function' ? st.k() : st.k, now = k + '|' + !!okAt + '|' + x.cfg.lang;
    if (now !== sig) { sig = now; box.classList.remove('mid'); box.classList.toggle('ok', !!okAt); const [h, p] = T.steps[k]; html(okAt ? T.ok : h, okAt ? '' : keys(p), `<small>${i + 1} / ${STEPS.length}</small>${btn('off', T.stop, 'quiet')}${okAt ? '' : btn('next', T.next, st.done ? 'quiet' : 'solid')}`); }
    place(okAt ? null : st.at?.(), okAt ? null : st.by?.());
    if (okAt && Date.now() - okAt > 850) step(i + 1);
  }
  /** Карточка встаёт рядом с тем, о чём говорит, и не закрывает ни его, ни открытую панель. */
  let was = '';
  function place(a, by) {
    const ring = el('#tour .spot'), W = innerWidth, H = innerHeight, r = a && ('left' in a ? a : a.getBoundingClientRect()), seen = r && r.width && r.bottom > 0 && r.top < H;
    ring.hidden = !seen; if (seen) { const g = 6, c = `left:${r.left - g}px;top:${r.top - g}px;width:${r.width + 2 * g}px;height:${r.height + 2 * g}px;border-radius:${Math.min(28, (Math.min(r.width, r.height) + 2 * g) / 2)}px`; if (ring.style.cssText !== c) ring.style.cssText = c; }
    if (okAt) return; // похвала остаётся там же, где было задание
    const w = box.offsetWidth, h = box.offsetHeight, m = 22, b = (by || null)?.getBoundingClientRect() || (seen ? r : null); let p = [W / 2 - w / 2, H - h - 110];
    if (b) {
      const cx = Math.max(14, Math.min(W - w - 14, b.left + b.width / 2 - w / 2)), cy = Math.max(70, Math.min(H - h - 20, (seen ? r.top + r.height / 2 : b.top + b.height / 2) - h / 2));
      p = b.left - w - m > 14 ? [b.left - w - m, cy] : b.right + w + m < W - 14 ? [b.right + m, cy] : b.bottom + h + m < H - 14 ? [cx, b.bottom + m] : b.top - h - m > 14 ? [cx, b.top - h - m] : [W - w - 14, H - h - 14];
    }
    const q = `translate(${Math.round(p[0])}px,${Math.round(p[1])}px)`; if (q !== was) box.style.transform = was = q;
  }
  function finish() { stopTimer(); const T = x.t().tour; el('#tour .spot').hidden = true; was = ''; box.style.transform = ''; box.classList.remove('ok'); box.classList.add('mid'); html(T.end, T.endP.map(keys), btn('lib', T.toLib, 'quiet') + btn('mine', T.mine, 'solid')); }
  function stopTimer() { clearInterval(timer); timer = 0; }
  function end() { stopTimer(); el('#tour').innerHTML = ''; box = null; was = ''; if (i !== -2) { i = -2; x.act.restore(); } }
  return {
    get on() { return !!box; }, get step() { return i; },
    /** Во время приветствия открыли свой файл: карточка уходит, а знакомство предложим в другой раз. */
    away() { if (!box || i !== -1) return false; el('#tour').innerHTML = ''; box = null; was = ''; return true; },
    start() { base = { doc: !!s().doc }; hello(); }, end,
    hit(k) {
      if (k === 'uk' || k === 'en') { x.act.lang(k); hello(); }
      else if (k === 'go') { x.act.begin(); step(0); }
      else if (k === 'next') { const st = STEPS[i]; if (st.next) st.next(); else step(i + 1); }
      else if (k === 'lib') { end(); x.act.close(); } else if (k === 'mine') { end(); x.act.close(); x.act.open(); }
      else { const d = s().demo; end(); if (d) x.act.close(); }
    }
  };
}
