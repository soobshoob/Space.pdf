//! Старые векторные картинки Windows (EMF и WMF): переводятся в обычные контуры, поэтому не мутнеют при увеличении.
use crate::paint::*;
use std::collections::HashMap;

pub enum Op { Fill(Path, Ink, bool), Stroke(Path, Stroke), Text { x: f64, y: f64, s: String, font: String, size: f64, b: bool, i: bool, c: u32, ang: f64, align: u32, w: f64 }, Image(Vec<u8>, M), Save, Restore, Clip(Path, bool) }
pub struct Pic { pub w: f64, pub h: f64, pub ops: Vec<Op> }
pub fn is(d: &[u8]) -> bool { d.len() > 44 && (d[..4] == [1, 0, 0, 0] && &d[40..44] == b" EMF" || d[..4] == [0xd7, 0xcd, 0xc6, 0x9a] || d[..4] == [1, 0, 9, 0]) }

#[derive(Clone)]
enum Obj { Pen(Option<(f64, u32, Vec<f64>)>), Brush(Option<u32>), Font { h: f64, b: bool, i: bool, ang: f64, name: String }, None }
#[derive(Clone)]
struct Dc { w: M, org: (f64, f64), ext: (f64, f64), vorg: (f64, f64), vext: (f64, f64), pen: Option<(f64, u32, Vec<f64>)>, brush: Option<u32>, font: (f64, bool, bool, f64, String), color: u32, align: u32, even: bool, pos: (f64, f64), mode: u32 }
impl Dc {
    fn new() -> Dc { Dc { w: ID, org: (0.0, 0.0), ext: (1.0, 1.0), vorg: (0.0, 0.0), vext: (1.0, 1.0), pen: Some((0.0, 0, vec![])), brush: Some(0xffffff), font: (12.0, false, false, 0.0, "Arial".into()), color: 0, align: 0, even: true, pos: (0.0, 0.0), mode: 1 } }
    fn m(&self) -> M { let (sx, sy) = if self.mode == 1 { (1.0, 1.0) } else { (self.vext.0 / nz(self.ext.0), self.vext.1 / nz(self.ext.1)) }; mul(&self.w, &[sx, 0.0, 0.0, sy, self.vorg.0 - self.org.0 * sx, self.vorg.1 - self.org.1 * sy]) }
}
fn nz(v: f64) -> f64 { if v == 0.0 { 1.0 } else { v } }
fn swap(c: u32) -> u32 { (c & 255) << 16 | (c & 0xff00) | (c >> 16 & 255) }
fn stock(id: u32) -> Obj { match id & 0xff { 0 => Obj::Brush(Some(0xffffff)), 1 => Obj::Brush(Some(0xc0c0c0)), 2 => Obj::Brush(Some(0x808080)), 3 => Obj::Brush(Some(0x404040)), 4 => Obj::Brush(Some(0)), 5 => Obj::Brush(None), 6 => Obj::Pen(Some((0.0, 0xffffff, vec![]))), 7 => Obj::Pen(Some((0.0, 0, vec![]))), 8 => Obj::Pen(None), _ => Obj::None } }
fn dash(k: u32) -> Vec<f64> { match k & 15 { 1 => vec![6.0, 3.0], 2 => vec![1.0, 2.0], 3 => vec![6.0, 2.0, 1.0, 2.0], 4 => vec![6.0, 2.0, 1.0, 2.0, 1.0, 2.0], _ => vec![] } }
/// Растр внутри метафайла получает заголовок BMP и дальше читается как обычная картинка.
fn dib(head: &[u8], bits: &[u8]) -> Option<Vec<u8>> { let mut o = b"BM".to_vec(); let off = 14 + head.len() as u32; o.extend((off + bits.len() as u32).to_le_bytes()); o.extend([0; 4]); o.extend(off.to_le_bytes()); o.extend(head); o.extend(bits); let im = image::load_from_memory_with_format(&o, image::ImageFormat::Bmp).ok()?; let mut v = vec![]; im.write_to(&mut std::io::Cursor::new(&mut v), image::ImageFormat::Png).ok()?; Some(v) }

pub fn read(d: &[u8]) -> Option<Pic> { if d[..4] == [1, 0, 0, 0] { emf(d) } else { wmf(d) } }
fn emf(d: &[u8]) -> Option<Pic> {
    let u = |p: usize| d.get(p..p + 4).map(|b| u32::from_le_bytes(b.try_into().unwrap())); let i = |p: usize| u(p).map(|v| v as i32 as f64); let f = |p: usize| u(p).map(|v| f32::from_bits(v) as f64);
    let fr = [i(24)?, i(28)?, i(32)?, i(36)?]; let (dx, dy, mx, my) = (i(72)?, i(76)?, i(80)?, i(84)?); let (kx, ky) = (dx / nz(mx) / 100.0, dy / nz(my) / 100.0); let (w, h) = ((fr[2] - fr[0]) * kx, (fr[3] - fr[1]) * ky); if w <= 0.0 || h <= 0.0 { return None } let base: M = [1.0, 0.0, 0.0, 1.0, -fr[0] * kx, -fr[1] * ky];
    let mut ops = vec![]; let mut dc = Dc::new(); let mut st: Vec<Dc> = vec![]; let mut objs: HashMap<u32, Obj> = HashMap::new(); let mut path: Option<Path> = None; let mut done = Path::default(); let mut p = 0; let mut depth = 0i32; let mut plus = false;
    fn pts(d: &[u8], p: usize, n: usize, short: bool) -> Vec<(f64, f64)> { (0..n).filter_map(|k| if short { let b = d.get(p + k * 4..p + k * 4 + 4)?; Some((i16::from_le_bytes([b[0], b[1]]) as f64, i16::from_le_bytes([b[2], b[3]]) as f64)) } else { let b = d.get(p + k * 8..p + k * 8 + 8)?; Some((i32::from_le_bytes(b[..4].try_into().unwrap()) as f64, i32::from_le_bytes(b[4..].try_into().unwrap()) as f64)) }).collect() }
    let show = |dc: &Dc, ops: &mut Vec<Op>, pa: Path, fill: bool, line: bool| { let k = dc.m(); if fill { if let Some(c) = dc.brush { ops.push(Op::Fill(pa.clone(), ink(c), dc.even)) } } if line { if let Some((w, c, ds)) = &dc.pen { let s = (k[0] * k[3] - k[1] * k[2]).abs().sqrt(); ops.push(Op::Stroke(pa, Stroke { ink: ink(*c), w: (w * s).max(0.75), dash: ds.clone(), cap: 0, join: 0 })) } } };
    while let (Some(t), Some(len)) = (u(p), u(p + 4)) {
        if len < 8 || p + len as usize > d.len() { break } let q = p + 8; let k = mul(&dc.m(), &base); let tr = |v: (f64, f64)| at(&k, v.0, v.1);
        match t {
            2 | 3 | 4 | 5 | 6 | 85..=89 => { let short = t >= 85; let n = u(q + 16)? as usize; if n < 1_000_000 { let v = pts(d, q + 20, n, short); let kind = if short { t - 83 } else { t }; let mut pa = Path::default(); let to = kind == 5 || kind == 6;
                if to { let s = tr(dc.pos); pa.m(s.0, s.1) }
                match kind { 2 | 5 => { let mut it = v.iter(); if !to { if let Some(a) = it.next() { let a = tr(*a); pa.m(a.0, a.1) } } let r: Vec<_> = it.map(|x| tr(*x)).collect(); for c in r.chunks_exact(3) { pa.c(c[0].0, c[0].1, c[1].0, c[1].1, c[2].0, c[2].1) } } _ => for (j, x) in v.iter().enumerate() { let x = tr(*x); if j == 0 && !to { pa.m(x.0, x.1) } else { pa.l(x.0, x.1) } } }
                if kind == 3 { pa.z() } if to { if let Some(l) = v.last() { dc.pos = *l } }
                if let Some(o) = &mut path { if to && !o.0.is_empty() { o.0.extend(pa.0.into_iter().skip(1)) } else { o.0.extend(pa.0) } } else { show(&dc, &mut ops, pa, kind == 3, true) } } }
            7 | 8 | 90 | 91 => { let short = t >= 90; let np = u(q + 16)? as usize; let total = u(q + 20)? as usize; if np < 200_000 && total < 2_000_000 { let v = pts(d, q + 24 + np * 4, total, short); let mut a = 0; let mut pa = Path::default(); let poly = t == 8 || t == 91; for j in 0..np { let c = u(q + 24 + j * 4)? as usize; for (z, x) in v.get(a..(a + c).min(v.len())).unwrap_or(&[]).iter().enumerate() { let x = tr(*x); if z == 0 { pa.m(x.0, x.1) } else { pa.l(x.0, x.1) } } if poly { pa.z() } a += c } if let Some(o) = &mut path { o.0.extend(pa.0) } else { show(&dc, &mut ops, pa, poly, true) } } }
            9 => { dc.ext = (i(q)?, i(q + 4)?) } 10 => dc.org = (i(q)?, i(q + 4)?), 11 => dc.vext = (i(q)?, i(q + 4)?), 12 => dc.vorg = (i(q)?, i(q + 4)?),
            17 => { dc.mode = u(q)?; if dc.mode != 1 && dc.mode != 7 && dc.mode != 8 { let s = match dc.mode { 2 => 254.0, 3 => 2540.0, 4 => 100.0, 5 => 1000.0, _ => 1440.0 }; dc.ext = (s, s); dc.vext = (dx / nz(mx) * 25.4, -dy / nz(my) * 25.4) } }
            19 => dc.even = u(q)? != 2, 22 => dc.align = u(q)?, 24 => dc.color = swap(u(q)?),
            27 => { let v = (i(q)?, i(q + 4)?); dc.pos = v; if let Some(o) = &mut path { let v = tr(v); o.m(v.0, v.1) } } 54 => { let v = (i(q)?, i(q + 4)?); let (a, b) = (tr(dc.pos), tr(v)); if let Some(o) = &mut path { if o.0.is_empty() { o.m(a.0, a.1) } o.l(b.0, b.1) } else { show(&dc, &mut ops, Path::line(a.0, a.1, b.0, b.1), false, true) } dc.pos = v }
            33 => { st.push(dc.clone()); ops.push(Op::Save); depth += 1 } 34 => { let mut n = i(q)?; if n > 0.0 { n = n - st.len() as f64 - 1.0 } for _ in 0..(-n) as usize { if let Some(x) = st.pop() { dc = x; if depth > 0 { ops.push(Op::Restore); depth -= 1 } } } }
            35 => dc.w = [f(q)?, f(q + 4)?, f(q + 8)?, f(q + 12)?, f(q + 16)?, f(q + 20)?], 36 => { let m = [f(q)?, f(q + 4)?, f(q + 8)?, f(q + 12)?, f(q + 16)?, f(q + 20)?]; match u(q + 24)? { 1 => dc.w = ID, 2 => dc.w = mul(&m, &dc.w), 3 => dc.w = mul(&dc.w, &m), _ => dc.w = m } }
            37 => { let id = u(q)?; let o = if id & 0x8000_0000 != 0 { stock(id) } else { objs.get(&id).cloned().unwrap_or(Obj::None) }; match o { Obj::Pen(x) => dc.pen = x, Obj::Brush(x) => dc.brush = x, Obj::Font { h, b, i, ang, name } => dc.font = (h, b, i, ang, name), Obj::None => {} } }
            38 => { let s = u(q + 4)?; objs.insert(u(q)?, Obj::Pen((s & 15 != 5).then(|| (i(q + 8).unwrap_or(0.0), swap(u(q + 16).unwrap_or(0)), dash(s))))); }
            39 => { let s = u(q + 4)?; objs.insert(u(q)?, Obj::Brush((s != 1).then(|| swap(u(q + 8).unwrap_or(0))))); } 40 => { objs.remove(&u(q)?); }
            95 => { let s = u(q + 20)?; objs.insert(u(q)?, Obj::Pen((s & 15 != 5).then(|| (u(q + 24).unwrap_or(0) as f64, swap(u(q + 32).unwrap_or(0)), dash(s))))); }
            82 => { let l = q + 4; let nm = d.get(l + 28..l + 92)?; let name = String::from_utf16_lossy(&nm.chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).take_while(|c| *c != 0).collect::<Vec<_>>()); objs.insert(u(q)?, Obj::Font { h: i(l)?, b: i(l + 16)? >= 600.0, i: d[l + 20] != 0, ang: i(l + 8)? / 10.0, name }); }
            42 | 43 | 44 => { let b = [i(q)?, i(q + 4)?, i(q + 8)?, i(q + 12)?]; let pa = if t == 42 { let mut e = Path::default(); let (rx, ry) = ((b[2] - b[0]) / 2.0, (b[3] - b[1]) / 2.0); e.m(b[2], b[1] + ry); e.arc(rx, ry, 0.0, 360.0); e.z(); e } else { Path::rect(b[0], b[1], b[2] - b[0], b[3] - b[1]) }.map(&k); if let Some(o) = &mut path { o.0.extend(pa.0) } else { show(&dc, &mut ops, pa, true, true) } }
            59 => path = Some(Path::default()), 60 => done = path.take().unwrap_or_default(), 61 => { if let Some(o) = &mut path { o.z() } } 62 => { let x = std::mem::take(&mut done); show(&dc, &mut ops, x, true, false) } 63 => { let x = std::mem::take(&mut done); show(&dc, &mut ops, x, true, true) } 64 => { let x = std::mem::take(&mut done); show(&dc, &mut ops, x, false, true) } 67 => { let x = std::mem::take(&mut done); if !x.0.is_empty() { ops.push(Op::Clip(x, dc.even)) } } 68 => path = None,
            30 => { let b = [i(q)?, i(q + 4)?, i(q + 8)?, i(q + 12)?]; ops.push(Op::Clip(Path::rect(b[0], b[1], b[2] - b[0], b[3] - b[1]).map(&k), false)) }
            83 | 84 => { let r = q + 28; let (x, y, n, off) = (i(r)?, i(r + 4)?, u(r + 8)? as usize, u(r + 12)? as usize); let dxo = u(r + 32)? as usize; if n > 0 && n < 100_000 { let s: String = if t == 84 { d.get(p + off..p + off + n * 2).map(|b| String::from_utf16_lossy(&b.chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).collect::<Vec<_>>())).unwrap_or_default() } else { d.get(p + off..p + off + n).map(|b| b.iter().map(|c| *c as char).collect()).unwrap_or_default() };
                let (x, y) = if dc.align & 1 != 0 { dc.pos } else { (x, y) }; let a = tr((x, y)); let sc = k[3].hypot(k[2]); let sx = k[0].hypot(k[1]); let wd: f64 = if dxo > 0 { (0..n).filter_map(|j| i(p + dxo + j * 4)).sum::<f64>() * sx } else { 0.0 }; let (fh, b, it, ang, nm) = dc.font.clone(); if u(r + 16)? & 0x10 == 0 { ops.push(Op::Text { x: a.0, y: a.1, s, font: nm, size: fh.abs() * sc * if fh > 0.0 { 0.82 } else { 1.0 }, b, i: it, c: dc.color, ang, align: dc.align, w: wd }) } } }
            81 => { let (xd, yd) = (i(q + 16)?, i(q + 20)?); let (oh, ch, ob, cb) = (u(q + 40)? as usize, u(q + 44)? as usize, u(q + 48)? as usize, u(q + 52)? as usize); let (cw, chh) = (i(q + 64)?, i(q + 68)?); if let (Some(a), Some(b)) = (d.get(p + oh..p + oh + ch), d.get(p + ob..p + ob + cb)) { if let Some(im) = dib(a, b) { ops.push(Op::Image(im, mul(&[cw, 0.0, 0.0, chh, xd, yd], &k))) } } }
            76 | 77 | 114 => { let (xd, yd, cw, chh) = (i(q + 16)?, i(q + 20)?, i(q + 24)?, i(q + 28)?); let o = q + if t == 114 { 76 } else { 76 }; if let (Some(oh), Some(ch), Some(ob), Some(cb)) = (u(o), u(o + 4), u(o + 8), u(o + 12)) { if ch > 0 && cb > 0 { if let (Some(a), Some(b)) = (d.get(p + oh as usize..p + (oh + ch) as usize), d.get(p + ob as usize..p + (ob + cb) as usize)) { if let Some(im) = dib(a, b) { ops.push(Op::Image(im, mul(&[cw, 0.0, 0.0, chh, xd, yd], &k))) } } } } }
            70 => { if d.get(q + 4..q + 8) == Some(b"EMF+") { plus = true } }
            14 => break, _ => {}
        }
        p += len as usize;
    }
    for _ in 0..depth { ops.push(Op::Restore) } let _ = plus; Some(Pic { w, h, ops })
}
fn wmf(d: &[u8]) -> Option<Pic> {
    let s = |p: usize| d.get(p..p + 2).map(|b| i16::from_le_bytes([b[0], b[1]]) as f64); let us = |p: usize| d.get(p..p + 2).map(|b| u16::from_le_bytes([b[0], b[1]]) as usize); let u = |p: usize| d.get(p..p + 4).map(|b| u32::from_le_bytes(b.try_into().unwrap()));
    let placed = d[..4] == [0xd7, 0xcd, 0xc6, 0x9a]; let mut dc = Dc::new(); dc.mode = 8; let (w, h); let mut p; let mut size = None;
    if placed { let b = [s(6)?, s(8)?, s(10)?, s(12)?]; let inch = s(14)?.max(1.0); size = Some((((b[2] - b[0]).abs() / inch * 96.0).max(1.0), ((b[3] - b[1]).abs() / inch * 96.0).max(1.0))); dc.org = (b[0], b[1]); dc.ext = (b[2] - b[0], b[3] - b[1]); p = 22 + 18 } else { p = 18 }
    // Размер неподписанного файла берётся из окна, заданного внутри.
    if size.is_none() { let mut q = p; while let Some(len) = u(q) { let f = us(q + 4)?; if f == 0x020c { size = Some((s(q + 8)?.abs(), s(q + 6)?.abs())); break } if len < 3 || f == 0 { break } q += len as usize * 2 } } (w, h) = size?; if w <= 0.0 || h <= 0.0 { return None } dc.vext = (w, h);
    let mut ops = vec![]; let mut objs: Vec<Option<Obj>> = vec![]; let mut st = vec![];
    let show = |dc: &Dc, ops: &mut Vec<Op>, pa: Path, fill: bool, line: bool| { let k = dc.m(); if fill { if let Some(c) = dc.brush { ops.push(Op::Fill(pa.clone(), ink(c), dc.even)) } } if line { if let Some((w, c, ds)) = &dc.pen { ops.push(Op::Stroke(pa, Stroke { ink: ink(*c), w: (w * k[0].abs()).max(0.75), dash: ds.clone(), cap: 0, join: 0 })) } } };
    while let Some(len) = u(p) { let len = len as usize * 2; let f = us(p + 4)?; if len < 6 || p + len > d.len() || f == 0 { break } let q = p + 6; let k = dc.m(); let tr = |x: f64, y: f64| at(&k, x, y);
        let mut add = |o: Obj| match objs.iter().position(|x| x.is_none()) { Some(j) => objs[j] = Some(o), None => objs.push(Some(o)) };
        match f {
            0x020b => dc.org = (s(q + 2)?, s(q)?), 0x020c => dc.ext = (s(q + 2)?, s(q)?), 0x0106 => dc.even = s(q)? != 2.0, 0x0209 => dc.color = swap(u(q)?), 0x012e => dc.align = us(q)? as u32, 0x001e => st.push(dc.clone()), 0x0127 => if let Some(x) = st.pop() { dc = x },
            0x02fa => { let t = us(q)?; add(Obj::Pen((t & 15 != 5).then(|| (s(q + 2).unwrap_or(0.0), swap(u(q + 6).unwrap_or(0)), dash(t as u32))))) } 0x02fc => { let t = us(q)?; add(Obj::Brush((t != 1).then(|| swap(u(q + 2).unwrap_or(0))))) }
            0x02fb => { let name: String = d.get(q + 18..p + len)?.iter().take_while(|c| **c != 0).map(|c| *c as char).collect(); add(Obj::Font { h: s(q)?, b: s(q + 8)? >= 600.0, i: d[q + 10] != 0, ang: s(q + 4)? / 10.0, name }) } 0x00f7 | 0x01f9 | 0x0142 | 0x06ff => add(Obj::None),
            0x012d => if let Some(Some(o)) = objs.get(us(q)?) { match o.clone() { Obj::Pen(x) => dc.pen = x, Obj::Brush(x) => dc.brush = x, Obj::Font { h, b, i, ang, name } => dc.font = (h, b, i, ang, name), Obj::None => {} } }, 0x01f0 => { let j = us(q)?; if j < objs.len() { objs[j] = None } }
            0x0214 => dc.pos = (s(q + 2)?, s(q)?), 0x0213 => { let v = (s(q + 2)?, s(q)?); let (a, b) = (tr(dc.pos.0, dc.pos.1), tr(v.0, v.1)); show(&dc, &mut ops, Path::line(a.0, a.1, b.0, b.1), false, true); dc.pos = v }
            0x0324 | 0x0325 => { let n = us(q)?; let mut pa = Path::default(); for j in 0..n { let v = tr(s(q + 2 + j * 4)?, s(q + 4 + j * 4)?); if j == 0 { pa.m(v.0, v.1) } else { pa.l(v.0, v.1) } } if f == 0x0324 { pa.z() } show(&dc, &mut ops, pa, f == 0x0324, true) }
            0x0538 => { let n = us(q)?; let mut c = q + 2 + n * 2; let mut pa = Path::default(); for j in 0..n { for z in 0..us(q + 2 + j * 2)? { let v = tr(s(c)?, s(c + 2)?); if z == 0 { pa.m(v.0, v.1) } else { pa.l(v.0, v.1) } c += 4 } pa.z() } show(&dc, &mut ops, pa, true, true) }
            0x041b | 0x0418 => { let b = [s(q + 6)?, s(q + 4)?, s(q + 2)?, s(q)?]; let pa = if f == 0x0418 { let mut e = Path::default(); let (rx, ry) = ((b[2] - b[0]) / 2.0, (b[3] - b[1]) / 2.0); e.m(b[2], b[1] + ry); e.arc(rx, ry, 0.0, 360.0); e.z(); e } else { Path::rect(b[0], b[1], b[2] - b[0], b[3] - b[1]) }; show(&dc, &mut ops, pa.map(&k), true, true) }
            0x0a32 | 0x0521 => { let (x, y, n, off) = if f == 0x0a32 { (s(q + 2)?, s(q)?, us(q + 4)?, if us(q + 6)? & 6 != 0 { 16 } else { 8 }) } else { let n = us(q)?; let e = q + 2 + (n + 1) / 2 * 2; (s(e + 2)?, s(e)?, n, 2) }; let t: String = d.get(q + off..q + off + n)?.iter().map(|c| *c as char).collect(); let a = tr(x, y); let (fh, b, i, ang, nm) = dc.font.clone(); ops.push(Op::Text { x: a.0, y: a.1, s: t, font: nm, size: fh.abs() * k[3].abs() * if fh > 0.0 { 0.82 } else { 1.0 }, b, i, c: dc.color, ang, align: dc.align, w: 0.0 }) }
            0x0f43 | 0x0b41 | 0x0940 => { let o = if f == 0x0f43 { 6 } else if f == 0x0b41 { 4 } else { 4 }; let e = if f == 0x0f43 { q + 14 } else { q + 12 }; let hh = q + o + 16 - if f == 0x0f43 { 0 } else { 0 }; if let Some(sz) = u(hh) { if sz == 40 { let bpp = us(hh + 14)?; let used = u(hh + 32)? as usize; let pal = if bpp <= 8 { if used > 0 { used } else { 1 << bpp } } else { 0 }; let hl = 40 + pal * 4; if let (Some(a), Some(b)) = (d.get(hh..hh + hl), d.get(hh + hl..p + len)) { if let Some(im) = dib(a, b) { let (ch, cw, yd, xd) = (s(e)?, s(e + 2)?, s(e + 4)?, s(e + 6)?); ops.push(Op::Image(im, mul(&[cw, 0.0, 0.0, ch, xd, yd], &k))) } } } } }
            _ => {} }
        p += len }
    Some(Pic { w, h, ops })
}
pub fn draw(c: &mut Canvas, p: &Pic) {
    c.save(); c.clip(&Path::rect(0.0, 0.0, p.w, p.h), false);
    for o in &p.ops { match o {
        Op::Fill(a, i, e) => c.fill(a, &Fill::Solid(*i), *e), Op::Stroke(a, s) => c.stroke(a, s), Op::Save => c.save(), Op::Restore => c.restore(), Op::Clip(a, e) => c.clip(a, *e),
        Op::Image(d, m) => if let Some(id) = c.picture(d) { c.save(); c.matrix(m); c.draw(id, [0.0, 0.0, 1.0, 1.0]); c.restore() },
        Op::Text { x, y, s, font, size, b, i, c: col, ang, align, w } => { let v = split(font, *b, *i, s); let own: f64 = v.iter().map(|q| width(q.0, &q.1, *size)).sum(); let real = if *w > 0.0 { *w } else { own }; let k = if own > 0.0 && *w > 0.0 { (*w / own).clamp(0.6, 1.6) } else { 1.0 }; c.save(); c.matrix(&mul(&[1.0, 0.0, 0.0, 1.0, -x, -y], &mul(&turn(-ang, 0.0, 0.0), &[1.0, 0.0, 0.0, 1.0, *x, *y])));
            let mut px = match align & 6 { 6 => x - real / 2.0, 2 => x - real, _ => *x }; let f = get(v.first().map_or(0, |q| q.0)); let py = match align & 24 { 24 => *y, 8 => y - f.desc * size, _ => y + f.asc * size }; for (f, t) in v { c.text(f, *size, px, py, &t, ink(*col), 0.0, k); px += width(f, &t, *size) * k } c.restore() } } }
    c.restore()
}
