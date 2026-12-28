'use strict';
/** Показ 3D-модели: вращение, стандартные виды, линейка, сечение. Рисует WebGL2 без сторонних библиотек, кадр строится только когда что-то изменилось.
    Проекция параллельная, как в чертежах: размеры на экране не зависят от глубины. */
const Solid = (() => {
  const VS = `#version 300 es
layout(location=0) in vec3 p;layout(location=1) in vec3 n;layout(location=2) in vec4 c;
uniform mat3 R;uniform vec3 T;uniform vec4 S;uniform float bias;out vec3 N;out vec3 W;out vec4 C;
void main(){vec3 q=R*(p-T);gl_Position=vec4(q.x*S.x,q.y*S.y,-q.z*S.z-bias,1.);N=R*n;W=p;C=c;}`;
  const FS = `#version 300 es
precision highp float;in vec3 N;in vec3 W;in vec4 C;uniform vec4 cut;uniform int mode;uniform vec4 ink;uniform float px;out vec4 o;
void main(){if(mode!=3&&dot(cut.xyz,W)>cut.w)discard;
if(mode==1){o=ink;return;}
if(mode==3){vec2 h=gl_FragCoord.xy/px;float d=mod(h.x+h.y*ink.a,7.);float a=smoothstep(.45,1.05,abs(d-3.5));o=vec4(mix(ink.rgb*.42,mix(ink.rgb,vec3(1.),.28),a),1.);return;}
if(mode==0&&C.a<.99||mode==2&&C.a>=.99)discard;
vec3 n=normalize(N);if(n.z<0.)n=-n;
float k=max(dot(n,normalize(vec3(-.45,.7,.75))),0.),f=max(dot(n,normalize(vec3(.8,-.1,.5))),0.),s=pow(max(dot(n,normalize(vec3(-.25,.4,1.))),0.),40.);
vec3 col=C.rgb*(.44+.6*k+.2*f)+.08*s;o=vec4(col*C.a,C.a);}`;
  const dot = (a, b) => a[0] * b[0] + a[1] * b[1] + a[2] * b[2], cross = (a, b) => [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]], sub = (a, b) => [a[0] - b[0], a[1] - b[1], a[2] - b[2]], add = (a, b, k = 1) => [a[0] + b[0] * k, a[1] + b[1] * k, a[2] + b[2] * k], norm = a => { const l = Math.hypot(...a) || 1; return a.map(v => v / l); };
  // Поворот камеры хранится кватернионом: вращение не упирается в полюса, переход между видами плавный.
  const qmul = (a, b) => [a[3] * b[0] + a[0] * b[3] + a[1] * b[2] - a[2] * b[1], a[3] * b[1] - a[0] * b[2] + a[1] * b[3] + a[2] * b[0], a[3] * b[2] + a[0] * b[1] - a[1] * b[0] + a[2] * b[3], a[3] * b[3] - a[0] * b[0] - a[1] * b[1] - a[2] * b[2]];
  const axisq = (x, a) => { const s = Math.sin(a / 2); return [x[0] * s, x[1] * s, x[2] * s, Math.cos(a / 2)]; };
  /** Строки: вправо, вверх, к зрителю. */
  const rows = ([x, y, z, w]) => [[1 - 2 * (y * y + z * z), 2 * (x * y - z * w), 2 * (x * z + y * w)], [2 * (x * y + z * w), 1 - 2 * (x * x + z * z), 2 * (y * z - x * w)], [2 * (x * z - y * w), 2 * (y * z + x * w), 1 - 2 * (x * x + y * y)]];
  const quat = m => { const [a, b, c] = m, t = a[0] + b[1] + c[2]; let q; if (t > 0) { const s = Math.sqrt(t + 1) * 2; q = [(c[1] - b[2]) / s, (a[2] - c[0]) / s, (b[0] - a[1]) / s, s / 4]; } else if (a[0] > b[1] && a[0] > c[2]) { const s = Math.sqrt(1 + a[0] - b[1] - c[2]) * 2; q = [s / 4, (a[1] + b[0]) / s, (a[2] + c[0]) / s, (c[1] - b[2]) / s]; } else if (b[1] > c[2]) { const s = Math.sqrt(1 + b[1] - a[0] - c[2]) * 2; q = [(a[1] + b[0]) / s, s / 4, (b[2] + c[1]) / s, (a[2] - c[0]) / s]; } else { const s = Math.sqrt(1 + c[2] - a[0] - b[1]) * 2; q = [(a[2] + c[0]) / s, (b[2] + c[1]) / s, s / 4, (b[0] - a[1]) / s]; } const l = Math.hypot(...q); return q.map(v => v / l); };
  const slerp = (a, b, t) => { let d = a.reduce((s, v, i) => s + v * b[i], 0); if (d < 0) { b = b.map(v => -v); d = -d; } if (d > .9995) { const q = a.map((v, i) => v + (b[i] - v) * t), l = Math.hypot(...q); return q.map(v => v / l); } const o = Math.acos(d), s = Math.sin(o); return a.map((v, i) => (Math.sin((1 - t) * o) * v + Math.sin(t * o) * b[i]) / s); };

  return class {
    constructor(host, { onmeasure, onpick, onview } = {}) {
      this.host = host; this.cb = { onmeasure, onpick, onview }; host.innerHTML = '<canvas tabindex="0"></canvas><svg aria-hidden="true"></svg><div class="mlb"></div>'; [this.cv, this.svg, this.tag] = host.children;
      const g = this.gl = this.cv.getContext('webgl2', { antialias: true, alpha: true, premultipliedAlpha: true, stencil: true, depth: true }); if (!g) throw 'webgl';
      this.boot(); this.cv.addEventListener('webglcontextlost', e => { e.preventDefault(); this.dead = true; }); this.cv.addEventListener('webglcontextrestored', () => { this.dead = false; this.boot(); if (this.m) this.upload(); this.draw(); });
      this.q = [0, 0, 0, 1]; this.t = [0, 0, 0]; this.s = 1; this.cut = null; this.pts = []; this.hover = null; this.measuring = false; /** место под панелями: сверху, справа, снизу, слева */ this.pad = [64, 60, 104, 60];
      this.ro = new ResizeObserver(() => { const w = this.w; this.size(); if (this.m && !w) this.fit(false); this.draw(); }); this.ro.observe(host); this.size(); this.input();
    }
    boot() {
      const g = this.gl, sh = (k, s) => { const o = g.createShader(k); g.shaderSource(o, s); g.compileShader(o); if (!g.getShaderParameter(o, g.COMPILE_STATUS)) throw g.getShaderInfoLog(o); return o; };
      const p = this.pr = g.createProgram(); g.attachShader(p, sh(g.VERTEX_SHADER, VS)); g.attachShader(p, sh(g.FRAGMENT_SHADER, FS)); g.linkProgram(p); if (!g.getProgramParameter(p, g.LINK_STATUS)) throw g.getProgramInfoLog(p);
      this.u = Object.fromEntries(['R', 'T', 'S', 'bias', 'cut', 'mode', 'ink', 'px'].map(k => [k, g.getUniformLocation(p, k)]));
    }
    size() { const r = this.host.getBoundingClientRect(), k = Math.min(2, devicePixelRatio || 1); this.w = r.width; this.h = r.height; this.k = k; this.cv.width = Math.max(1, Math.round(r.width * k)); this.cv.height = Math.max(1, Math.round(r.height * k)); }
    load(buf) {
      const n = new DataView(buf).getUint32(0, true), h = JSON.parse(new TextDecoder().decode(new Uint8Array(buf, 4, n))); let o = 4 + n; const take = (T, k) => { const a = new T(buf, o, k); o += a.byteLength; return a; };
      const m = this.m = { ...h, pos: take(Float32Array, h.v * 3), nrm: take(Int16Array, h.v * 4), col: take(Uint8Array, h.v * 4), idx: take(Uint32Array, h.i), edg: take(Float32Array, h.e * 3) };
      const lo = [Infinity, Infinity, Infinity], hi = [-Infinity, -Infinity, -Infinity]; for (let i = 0; i < m.pos.length; i += 3) for (let k = 0; k < 3; k++) { const v = m.pos[i + k]; if (v < lo[k]) lo[k] = v; if (v > hi[k]) hi[k] = v; }
      m.lo = lo; m.hi = hi; m.mid = lo.map((v, i) => (v + hi[i]) / 2); m.rad = Math.hypot(...sub(hi, lo)) / 2 || 1; m.clear = false; for (let i = 3; i < m.col.length; i += 4) if (m.col[i] < 253) { m.clear = true; break; }
      // Для сечения каждая деталь закрашивается своим цветом.
      m.pc = m.parts.map(p => { const v = m.idx[p[1]] * 4; return p[2] ? [m.col[v] / 255, m.col[v + 1] / 255, m.col[v + 2] / 255] : [.7, .7, .7]; });
      // Верх модели: ось, на которую смотрит вверх вид из самого файла. Если он наклонён как попало, верхом считается Z.
      const c = h.cam, up = c?.length >= 9 ? [c[3], c[4], c[5]] : null; m.up = up && up[1] > .6 && up[1] > up[2] ? 1 : 2; this.upload();
      this.first = up ? quat([norm([-c[0], -c[1], -c[2]]), norm(up), norm([-c[6], -c[7], -c[8]])]) : this.std('iso'); this.q = this.first; this.cut = null; this.pts = []; this.fit(false);
    }
    upload() {
      const g = this.gl, m = this.m, buf = (a, k = g.ARRAY_BUFFER) => { const b = g.createBuffer(); g.bindBuffer(k, b); g.bufferData(k, a, g.STATIC_DRAW); this.bufs.push(b); return b; }; for (const b of this.bufs || []) g.deleteBuffer(b); this.bufs = []; if (this.va) for (const v of [this.va, this.ve, this.vq, this.vs]) g.deleteVertexArray(v);
      this.va = g.createVertexArray(); g.bindVertexArray(this.va); buf(m.pos); g.enableVertexAttribArray(0); g.vertexAttribPointer(0, 3, g.FLOAT, false, 0, 0); buf(m.nrm); g.enableVertexAttribArray(1); g.vertexAttribPointer(1, 3, g.SHORT, true, 8, 0); buf(m.col); g.enableVertexAttribArray(2); g.vertexAttribPointer(2, 4, g.UNSIGNED_BYTE, true, 0, 0); buf(m.idx, g.ELEMENT_ARRAY_BUFFER);
      this.ve = g.createVertexArray(); g.bindVertexArray(this.ve); buf(m.edg); g.enableVertexAttribArray(0); g.vertexAttribPointer(0, 3, g.FLOAT, false, 0, 0);
      this.vq = g.createVertexArray(); g.bindVertexArray(this.vq); this.qb = buf(new Float32Array(12)); g.enableVertexAttribArray(0); g.vertexAttribPointer(0, 3, g.FLOAT, false, 0, 0);
      this.vs = g.createVertexArray(); g.bindVertexArray(this.vs); this.sb = buf(new Float32Array(6)); g.enableVertexAttribArray(0); g.vertexAttribPointer(0, 3, g.FLOAT, false, 0, 0); g.bindVertexArray(null); if (this.cut) this.trace();
    }
    /** Главный вид спереди, вид сверху, вид слева и изометрия с учётом того, какая ось смотрит вверх. */
    std(k) {
      const z = (this.m?.up ?? 2) === 2, s = Math.SQRT1_2, iso = 1 / Math.sqrt(6), d = 1 / Math.sqrt(3);
      return quat(z ? { front: [[1, 0, 0], [0, 0, 1], [0, -1, 0]], top: [[1, 0, 0], [0, 1, 0], [0, 0, 1]], left: [[0, -1, 0], [0, 0, 1], [-1, 0, 0]], iso: [[s, s, 0], [-iso, iso, 2 * iso], [d, -d, d]] }[k]
        : { front: [[1, 0, 0], [0, 1, 0], [0, 0, 1]], top: [[1, 0, 0], [0, 0, -1], [0, 1, 0]], left: [[0, 0, 1], [0, 1, 0], [-1, 0, 0]], iso: [[s, 0, -s], [-iso, 2 * iso, -iso], [d, d, d]] }[k]);
    }
    /** Масштаб и центр, при которых модель занимает окно под этим углом. */
    frame(q) {
      const R = rows(q), { m } = this; let x0 = 1e30, x1 = -1e30, y0 = 1e30, y1 = -1e30, c = m.mid; const P = m.pos, st = 3 * Math.max(1, Math.floor(P.length / 3 / 60000)); for (let i = 0; i < P.length; i += st) { const a = P[i] - c[0], b = P[i + 1] - c[1], d = P[i + 2] - c[2], x = R[0][0] * a + R[0][1] * b + R[0][2] * d, y = R[1][0] * a + R[1][1] * b + R[1][2] * d; x0 = Math.min(x0, x); x1 = Math.max(x1, x); y0 = Math.min(y0, y); y1 = Math.max(y1, y); }
      const [top, right, low, left] = this.pad, W = Math.max(60, this.w - left - right), H = Math.max(60, this.h - top - low), s = Math.min(W / (x1 - x0 || 1), H / (y1 - y0 || 1)), dx = (x0 + x1) / 2 + (right - left) / 2 / s, dy = (y0 + y1) / 2 + (top - low) / 2 / s; return { s, t: add(add(c, R[0], dx), R[1], dy) };
    }
    fly(q, f, smooth = true) {
      cancelAnimationFrame(this.an); if (!smooth || matchMedia('(prefers-reduced-motion: reduce)').matches) { this.q = q; this.t = f.t; this.s = f.s; this.draw(); return; }
      const a = { q: this.q, t: this.t, s: this.s }, t0 = performance.now(), step = n => { const x = Math.min(1, (n - t0) / 420), e = 1 - (1 - x) ** 3; this.q = slerp(a.q, q, e); this.t = a.t.map((v, i) => v + (f.t[i] - v) * e); this.s = a.s * (f.s / a.s) ** e; this.draw(); if (x < 1) this.an = requestAnimationFrame(step); }; this.an = requestAnimationFrame(step);
    }
    view(k) { this.at = k; const q = this.std(k); this.fly(q, this.frame(q)); this.cb.onview?.(k); }
    fit(smooth = true) { if (this.w) this.fly(this.q, this.frame(this.q), smooth); }
    /** Сечение: ось 0..2, доля от края модели 0..1 и сторона, которую убираем. */
    section(c) { const o = this.cut; this.cut = c; if (!c) this.seg = null; else if (!o || o.axis !== c.axis || o.pos !== c.pos) this.trace(); this.draw(); }
    /** Контур среза: отрезки, по которым плоскость пересекает треугольники. К ним притягивается и линейка. */
    trace() {
      const c = this.cut, m = this.m, { lo, hi, pos: P, idx: I } = m, a = c.axis, w = lo[a] + (hi[a] - lo[a]) * c.pos, o = [];
      for (let i = 0; i < I.length; i += 3) { const v = [I[i] * 3, I[i + 1] * 3, I[i + 2] * 3], d = v.map(k => P[k + a] - w); if (d[0] >= 0 === d[1] >= 0 && d[1] >= 0 === d[2] >= 0) continue; for (let k = 0; k < 3; k++) { const n = (k + 1) % 3; if (d[k] >= 0 !== d[n] >= 0) { const u = d[k] / (d[k] - d[n]), x = v[k], y = v[n]; for (let q = 0; q < 3; q++) o.push(q === a ? w : P[x + q] + (P[y + q] - P[x + q]) * u); } } }
      this.seg = new Float32Array(o); const g = this.gl; g.bindVertexArray(this.vs); g.bindBuffer(g.ARRAY_BUFFER, this.sb); g.bufferData(g.ARRAY_BUFFER, this.seg, g.DYNAMIC_DRAW); g.bindVertexArray(null);
    }
    plane() { const c = this.cut; if (!c) return [0, 0, 0, 1]; const { lo, hi } = this.m, p = lo[c.axis] + (hi[c.axis] - lo[c.axis]) * c.pos, n = [0, 0, 0], s = c.flip ? -1 : 1; n[c.axis] = s; return [...n, p * s]; }
    draw() { if (!this.rq) this.rq = requestAnimationFrame(() => { this.rq = 0; this.paint(); }); }
    paint() {
      const g = this.gl, m = this.m, u = this.u; if (!m || this.dead || !this.w) return; const R = rows(this.q), D = m.rad * 2 + Math.hypot(...sub(this.t, m.mid)), cut = this.plane();
      g.viewport(0, 0, this.cv.width, this.cv.height); g.clearColor(0, 0, 0, 0); g.stencilMask(255); g.depthMask(true); g.colorMask(true, true, true, true); g.clear(g.COLOR_BUFFER_BIT | g.DEPTH_BUFFER_BIT | g.STENCIL_BUFFER_BIT);
      g.useProgram(this.pr); g.uniformMatrix3fv(u.R, true, R.flat()); g.uniform3fv(u.T, this.t); g.uniform4f(u.S, 2 * this.s / this.w, 2 * this.s / this.h, 1 / D, 0); g.uniform4fv(u.cut, this.cut ? cut : [0, 0, 0, 1]); g.uniform1f(u.bias, 0); g.uniform1f(u.px, this.k);
      g.enable(g.DEPTH_TEST); g.depthFunc(g.LEQUAL); g.disable(g.BLEND); g.disable(g.CULL_FACE); g.disable(g.STENCIL_TEST);
      if (this.cut) {
        // Место среза закрывается: считаются входы и выходы луча через стенки, и где они не сходятся, там материал.
        const c = this.cut, a = c.axis, p = cut[3] * cut[a], [i, j] = [(a + 1) % 3, (a + 2) % 3], e = m.rad * .02, q = [[0, 0], [1, 0], [0, 1], [1, 1]].flatMap(([x, y]) => { const v = [0, 0, 0]; v[a] = p; v[i] = x ? m.hi[i] + e : m.lo[i] - e; v[j] = y ? m.hi[j] + e : m.lo[j] - e; return v; });
        g.bindBuffer(g.ARRAY_BUFFER, this.qb); g.bufferSubData(g.ARRAY_BUFFER, 0, new Float32Array(q)); g.enable(g.STENCIL_TEST);
        const each = m.parts.length <= 300 ? m.parts.map((p, k) => [p[1], p[2], m.pc[k], k]) : [[0, m.i, [.72, .74, .78], 0]];
        for (const [first, count, col, k] of each) {
          if (!count) continue; g.clear(g.STENCIL_BUFFER_BIT); g.bindVertexArray(this.va); g.uniform1i(u.mode, 1); g.colorMask(false, false, false, false); g.depthMask(false); g.disable(g.DEPTH_TEST); g.stencilFunc(g.ALWAYS, 0, 255); g.stencilOpSeparate(g.FRONT, g.KEEP, g.KEEP, g.DECR_WRAP); g.stencilOpSeparate(g.BACK, g.KEEP, g.KEEP, g.INCR_WRAP); g.drawElements(g.TRIANGLES, count, g.UNSIGNED_INT, first * 4);
          g.colorMask(true, true, true, true); g.depthMask(true); g.enable(g.DEPTH_TEST); g.stencilFunc(g.NOTEQUAL, 0, 255); g.stencilOp(g.KEEP, g.KEEP, g.KEEP); g.uniform1i(u.mode, 3); g.uniform4f(u.ink, ...col, k % 2 ? -1 : 1); g.bindVertexArray(this.vq); g.drawArrays(g.TRIANGLE_STRIP, 0, 4);
        }
        g.disable(g.STENCIL_TEST);
      }
      g.bindVertexArray(this.va); g.uniform1i(u.mode, 0); g.enable(g.POLYGON_OFFSET_FILL); g.polygonOffset(1, 1); g.drawElements(g.TRIANGLES, m.i, g.UNSIGNED_INT, 0); g.disable(g.POLYGON_OFFSET_FILL);
      if (m.e) { g.bindVertexArray(this.ve); g.uniform1i(u.mode, 1); g.uniform4f(u.ink, .06, .065, .075, 1); g.uniform1f(u.bias, 2e-5); g.enable(g.BLEND); g.blendFunc(g.ONE, g.ONE_MINUS_SRC_ALPHA); g.drawArrays(g.LINES, 0, m.e); g.uniform1f(u.bias, 0); }
      if (this.seg?.length) { g.bindVertexArray(this.vs); g.uniform1i(u.mode, 1); g.uniform4fv(u.cut, [0, 0, 0, 1]); g.uniform4f(u.ink, .03, .035, .045, 1); g.uniform1f(u.bias, 6e-5); g.drawArrays(g.LINES, 0, this.seg.length / 3); g.uniform1f(u.bias, 0); g.uniform4fv(u.cut, cut); }
      if (m.clear) { g.enable(g.BLEND); g.blendFunc(g.ONE, g.ONE_MINUS_SRC_ALPHA); g.depthMask(false); g.bindVertexArray(this.va); g.uniform1i(u.mode, 2); g.drawElements(g.TRIANGLES, m.i, g.UNSIGNED_INT, 0); g.depthMask(true); }
      g.bindVertexArray(null); this.marks(R);
    }
    /** Точка модели на экране; третье число больше у того, что ближе к зрителю. */
    screen(p, R = rows(this.q)) { const v = sub(p, this.t); return [this.w / 2 + dot(R[0], v) * this.s, this.h / 2 - dot(R[1], v) * this.s, dot(R[2], v)]; }
    marks(R) {
      const P = this.pts.map(p => this.screen(p, R)), h = this.measuring && this.hover ? this.screen(this.hover.p, R) : null; let s = ''; const live = P.length === 1 && h ? [P[0], h] : P, d = p => `<circle cx="${p[0]}" cy="${p[1]}" r="4.500"/>`;
      if (live.length === 2) s += `<path class="u" d="M${live[0][0]} ${live[0][1]}L${live[1][0]} ${live[1][1]}"/><path d="M${live[0][0]} ${live[0][1]}L${live[1][0]} ${live[1][1]}"/>`; s += P.map(d).join('');
      if (h) s += this.hover.k === 'free' ? `<circle class="h" cx="${h[0]}" cy="${h[1]}" r="3.500"/>` : `<rect class="h" x="${h[0] - 6}" y="${h[1] - 6}" width="12" height="12" ${this.hover.k === 'edge' ? 'rx="6"' : ''}/>`; this.svg.innerHTML = s;
      const a = this.pts[0], b = this.pts[1] || (h && a ? this.hover.p : null); if (a && b) { const v = sub(b, a).map(x => Math.abs(x) * this.m.unit); this.cb.onmeasure?.(this.tag, Math.hypot(...v), v, !!this.pts[1]); const x = (live[0][0] + live[1][0]) / 2, y = (live[0][1] + live[1][1]) / 2; this.tag.style.cssText = `display:block;transform:translate(${Math.max(90, Math.min(this.w - 90, x))}px,${Math.max(80, Math.min(this.h - 130, y))}px) translate(-50%,-130%)`; } else this.tag.style.display = 'none';
    }
    /** Ближайшая к зрителю точка поверхности под курсором, с учётом сечения. */
    ray(x, y) {
      const m = this.m, R = rows(this.q), o = add(add(this.t, R[0], (x - this.w / 2) / this.s), R[1], (this.h / 2 - y) / this.s), P = m.pos, I = m.idx, X = R[0], Y = R[1], Z = R[2], ox = dot(X, o), oy = dot(Y, o), oz = dot(Z, o), cut = this.cut && this.plane(), cz = cut ? dot(cut, Z) : 0, cd = cut ? cut[3] - dot(cut, o) : 0; let best = -Infinity, back = false;
      for (let i = 0; i < I.length; i += 3) {
        const a = I[i] * 3, b = I[i + 1] * 3, c = I[i + 2] * 3, ax = X[0] * P[a] + X[1] * P[a + 1] + X[2] * P[a + 2] - ox, bx = X[0] * P[b] + X[1] * P[b + 1] + X[2] * P[b + 2] - ox, cx = X[0] * P[c] + X[1] * P[c + 1] + X[2] * P[c + 2] - ox; if (ax > 0 && bx > 0 && cx > 0 || ax < 0 && bx < 0 && cx < 0) continue;
        const ay = Y[0] * P[a] + Y[1] * P[a + 1] + Y[2] * P[a + 2] - oy, by = Y[0] * P[b] + Y[1] * P[b + 1] + Y[2] * P[b + 2] - oy, cy = Y[0] * P[c] + Y[1] * P[c + 1] + Y[2] * P[c + 2] - oy, u = bx * cy - cx * by, v = cx * ay - ax * cy, w = ax * by - bx * ay; if (!(u >= 0 && v >= 0 && w >= 0 || u <= 0 && v <= 0 && w <= 0)) continue; const s = u + v + w; if (!s) continue;
        const z = (u * (Z[0] * P[a] + Z[1] * P[a + 1] + Z[2] * P[a + 2]) + v * (Z[0] * P[b] + Z[1] * P[b + 1] + Z[2] * P[b + 2]) + w * (Z[0] * P[c] + Z[1] * P[c + 1] + Z[2] * P[c + 2])) / s - oz; if (z <= best || cut && cz * z > cd + 1e-6 * m.rad) continue; best = z; back = s < 0;
      }
      if (best === -Infinity) return null;
      // Первой видна внутренняя стенка: значит, луч вошёл через срез, и точка лежит на нём.
      if (back && cut && Math.abs(cz) > 1e-6) { const z = cd / cz; if (z > best) best = z; } return { p: add(o, Z, best), z: best + oz - dot(Z, this.t) };
    }
    /** Привязка: сначала вершины, потом рёбра, иначе точка на поверхности. */
    snap(x, y) {
      const hit = this.ray(x, y), m = this.m, R = rows(this.q), tol = m.rad * .004 + 2 / this.s, cut = this.cut && this.plane(), W = this.w / 2, H = this.h / 2, s = this.s, T = this.t, seen = p => { if (cut && dot(cut, p) > cut[3] + 1e-6 * m.rad) return false; const q = this.screen(p, R), r = this.ray(q[0], q[1]); return !r || r.z <= q[2] + tol; };
      const near = [], lines = []; let E = m.edg; const sx = i => W + (R[0][0] * (E[i] - T[0]) + R[0][1] * (E[i + 1] - T[1]) + R[0][2] * (E[i + 2] - T[2])) * s, sy = i => H - (R[1][0] * (E[i] - T[0]) + R[1][1] * (E[i + 1] - T[1]) + R[1][2] * (E[i + 2] - T[2])) * s;
      for (E of this.seg?.length ? [m.edg, this.seg] : [m.edg]) for (let i = 0; i < E.length; i += 6) { const ax = sx(i) - x, ay = sy(i) - y, bx = sx(i + 3) - x, by = sy(i + 3) - y, da = Math.hypot(ax, ay), db = Math.hypot(bx, by); if (da < 11) near.push([da, i, E]); if (db < 11) near.push([db, i + 3, E]); const dx = bx - ax, dy = by - ay, l = dx * dx + dy * dy, k = l ? Math.max(0, Math.min(1, -(ax * dx + ay * dy) / l)) : 0, d = Math.hypot(ax + dx * k, ay + dy * k); if (d < 7) lines.push([d, i, k, E]); }
      const at = (i, E) => [E[i], E[i + 1], E[i + 2]], z = p => dot(R[2], sub(p, T)); const pick = (l, f) => { l.sort((a, b) => a[0] - b[0]); const done = new Set(); for (const e of l) { const p = f(e), k = p.map(v => v.toFixed(5)).join(); if (done.has(k)) continue; done.add(k); if (done.size > 6) break; if ((!hit || z(p) >= hit.z - m.rad * .35) && seen(p)) return p; } };
      // На гладкой дуге концы отрезков стоят часто: такая вершина не лучше любой точки ребра.
      const v = pick(near, e => at(e[1], e[2])); if (v) return { p: v, k: 'node' }; const e = pick(lines, ([, i, k, E]) => { const a = at(i, E), b = at(i + 3, E); return add(a, sub(b, a), k); }); if (e) return { p: e, k: 'edge' }; return hit && { p: hit.p, k: 'free' };
    }
    /** Картинка того, что сейчас на экране, с прозрачным фоном. */
    shot() { this.paint(); return this.cv.toDataURL('image/png'); }
    measure(on) { this.measuring = on; this.hover = null; if (!on) this.pts = []; this.cv.style.cursor = on ? 'crosshair' : ''; this.draw(); }
    input() {
      const c = this.cv; let d = null, moved = 0; const at = e => { const r = c.getBoundingClientRect(); return [e.clientX - r.left, e.clientY - r.top]; }, touch = new Map();
      c.onpointerdown = e => { c.focus({ preventScroll: true }); cancelAnimationFrame(this.an); touch.set(e.pointerId, at(e)); c.setPointerCapture(e.pointerId); moved = 0; d = { x: at(e), pan: e.button === 1 || e.button === 2 || e.shiftKey }; if (e.button === 1) e.preventDefault(); };
      c.onpointermove = e => {
        const p = at(e); if (!d) { if (this.measuring && !this.hq) this.hq = requestAnimationFrame(() => { this.hq = 0; this.hover = this.snap(...p); this.draw(); }); return; } const R = rows(this.q);
        if (touch.size === 2) { const old = [...touch.values()], a = Math.hypot(old[0][0] - old[1][0], old[0][1] - old[1][1]), m0 = [(old[0][0] + old[1][0]) / 2, (old[0][1] + old[1][1]) / 2]; touch.set(e.pointerId, p); const n = [...touch.values()], b = Math.hypot(n[0][0] - n[1][0], n[0][1] - n[1][1]), m1 = [(n[0][0] + n[1][0]) / 2, (n[0][1] + n[1][1]) / 2]; this.shift(m1[0] - m0[0], m1[1] - m0[1], R); if (a > 1) this.zoom(b / a, ...m1); moved = 99; return; }
        const dx = p[0] - d.x[0], dy = p[1] - d.x[1]; moved += Math.abs(dx) + Math.abs(dy); if (moved < 4) return; d.x = p; this.hover = null; if (d.pan) this.shift(dx, dy, R); else { this.turn(dx, dy); if (this.at) { this.at = null; this.cb.onview?.(null); } }
      };
      c.onpointerup = c.onpointercancel = e => { touch.delete(e.pointerId); const was = d; d = null; if (!was || moved >= 4 || e.type === 'pointercancel' || !this.measuring || e.button) return; const h = this.snap(...at(e)); if (!h) return; if (this.pts.length === 2) this.pts = []; this.pts.push(h.p); this.hover = h; this.draw(); };
      c.onpointerleave = () => { if (this.hover) { this.hover = null; this.draw(); } }; c.oncontextmenu = e => e.preventDefault(); c.ondblclick = () => { if (!this.measuring) this.fit(); };
      c.addEventListener('wheel', e => { e.preventDefault(); cancelAnimationFrame(this.an); const k = e.deltaMode ? 30 : 1; this.zoom(Math.exp(-Math.max(-240, Math.min(240, e.deltaY * k)) * (e.ctrlKey ? .01 : .0016)), ...at(e)); }, { passive: false });
      c.onkeydown = e => { const a = { ArrowLeft: [-24, 0], ArrowRight: [24, 0], ArrowUp: [0, -24], ArrowDown: [0, 24] }[e.key]; if (a) { e.preventDefault(); e.stopPropagation(); this.turn(...a); } };
    }
    /** Поворот вокруг середины модели: она остаётся на месте экрана. */
    turn(dx, dy) { const k = Math.PI / Math.min(700, Math.max(320, this.h)), v = this.screen(this.m.mid), q = qmul(axisq([1, 0, 0], dy * k), qmul(axisq([0, 1, 0], dx * k), this.q)), l = Math.hypot(...q); this.q = q.map(x => x / l); const R = rows(this.q); this.t = add(add(this.m.mid, R[0], -(v[0] - this.w / 2) / this.s), R[1], (v[1] - this.h / 2) / this.s); this.draw(); }
    shift(dx, dy, R) { this.t = add(add(this.t, R[0], -dx / this.s), R[1], dy / this.s); this.draw(); }
    zoom(k, x, y) { const f = this.frame(this.q).s, n = Math.max(f / 6, Math.min(f * 4000, this.s * k)), R = rows(this.q), a = (x - this.w / 2) * (1 / this.s - 1 / n), b = (this.h / 2 - y) * (1 / this.s - 1 / n); this.t = add(add(this.t, R[0], a), R[1], b); this.s = n; this.draw(); }
    close() { cancelAnimationFrame(this.an); cancelAnimationFrame(this.rq); this.ro.disconnect(); this.gl.getExtension('WEBGL_lose_context')?.loseContext(); this.dead = true; this.m = null; this.host.innerHTML = ''; }
  };
})();
