// Преломление на кромке стекла. Работает в Chromium (WebView2); в остальных движках остаётся обычное размытие.
const Glass = (() => {
  const defs = document.getElementById('defs'), on = /Chrom(e|ium)\//.test(navigator.userAgent), NS = 'http://www.w3.org/2000/svg';
  const mk = (t, a, kids = []) => { const e = document.createElementNS(NS, t); for (const k in a) e.setAttribute(k, a[k]); kids.forEach(k => e.appendChild(k)); return e; };
  function lens(el) {
    const w = el.offsetWidth, h = el.offsetHeight;
    if (!w || !h || w * h > 260000 || el._k === w + '/' + h) return;
    el._k = w + '/' + h;
    // Линза зависит только от размера и скругления, поэтому рисуется один раз на каждый размер и служит всем таким же панелям.
    const r = Math.round(Math.min(parseFloat(getComputedStyle(el).borderTopLeftRadius) || 0, w / 2, h / 2)), bz = Math.min(16, h / 2), id = `lens${w}x${h}r${r}`;
    el._id = id; if (document.getElementById(id)) { el.style.backdropFilter = `url(#${id})`; return; }
    const c = document.createElement('canvas'); c.width = w; c.height = h;
    const x = c.getContext('2d'), im = x.createImageData(w, h), a = im.data;
    for (let j = 0, k = 0; j < h; j++) for (let i = 0; i < w; i++, k += 4) {
      const px = i + .5 - w / 2, py = j + .5 - h / 2, qx = Math.abs(px) - (w / 2 - r), qy = Math.abs(py) - (h / 2 - r);
      let nx = 0, ny = 0, d;
      if (qx > 0 && qy > 0) { const l = Math.hypot(qx, qy); d = r - l; nx = qx / l; ny = qy / l; } else if (qx > qy) { d = r - qx; nx = 1; } else { d = r - qy; ny = 1; }
      const t = Math.max(0, Math.min(1, 1 - d / bz)), m = 1 - Math.sqrt(1 - t * t);
      a[k] = 128 - 127 * m * nx * Math.sign(px); a[k + 1] = 128 - 127 * m * ny * Math.sign(py); a[k + 2] = 128; a[k + 3] = 255;
    }
    x.putImageData(im, 0, 0);
    defs.appendChild(mk('filter', { id, x: 0, y: 0, width: w, height: h, filterUnits: 'userSpaceOnUse', primitiveUnits: 'userSpaceOnUse', 'color-interpolation-filters': 'sRGB' }, [
      mk('feImage', { href: c.toDataURL(), x: 0, y: 0, width: w, height: h, result: 'map', preserveAspectRatio: 'none' }),
      mk('feGaussianBlur', { in: 'SourceGraphic', stdDeviation: 7, result: 'b' }),
      mk('feDisplacementMap', { in: 'b', in2: 'map', scale: 46, xChannelSelector: 'R', yChannelSelector: 'G', result: 'd' }),
      mk('feColorMatrix', { in: 'd', type: 'saturate', values: .45 })]));
    el.style.backdropFilter = `url(#${id})`;
  }
  const ro = on && new ResizeObserver(es => es.forEach(e => lens(e.target)));
  return root => {
    if (!on) return;
    root.querySelectorAll('.g:not(.thick)').forEach(e => { if (!e._s) { e._s = 1; ro.observe(e); } });
    const all = defs.querySelectorAll('filter'); if (all.length < 60) return;
    const used = new Set([...document.querySelectorAll('.g')].map(e => e._id)); all.forEach(f => used.has(f.id) || f.remove());
  };
})();
