//! Строки текста: разбивка на слова, перенос, табуляция, выключка. Общее для презентаций и Word.
use crate::paint::*;
use std::rc::Rc;

#[derive(Clone, Debug, PartialEq)]
pub struct St { pub font: String, pub size: f64, pub b: bool, pub i: bool, pub u: u8, pub strike: bool, pub ink: Ink, /** подъём над строкой в пунктах */ pub rise: f64, pub caps: bool, pub small: bool, pub sp: f64, pub wide: f64, pub back: Option<u32>, pub link: Option<Rc<str>>, pub uink: Option<Ink> }
impl Default for St { fn default() -> Self { St { font: "Calibri".into(), size: 11.0, b: false, i: false, u: 0, strike: false, ink: ink(0), rise: 0.0, caps: false, small: false, sp: 0.0, wide: 1.0, back: None, link: None, uink: None } } }
pub enum In { T(Rc<St>, String), Tab(Rc<St>), Br(Rc<St>), /** рисунок или формула: номер, ширина, верх и низ от базовой линии */ Obj(Rc<St>, usize, f64, f64, f64) }
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum K { Word, Space, Tab, Br, Obj(usize) }
#[derive(Clone)]
pub struct Atom { pub st: Rc<St>, pub f: usize, pub size: f64, pub k: K, pub s: String, pub w: f64, pub asc: f64, pub desc: f64, pub gap: f64, /** между этим куском и следующим переносить нельзя */ pub glue: bool }
#[derive(Clone, Copy, Debug)]
pub struct Stop { pub x: f64, /** 0 слева, 1 по центру, 2 справа, 3 по запятой */ pub k: u8, pub lead: char }
pub struct Piece { pub x: f64, pub w: f64, pub a: Atom, pub lead: char }
pub struct Line { pub v: Vec<Piece>, pub w: f64, pub asc: f64, pub desc: f64, pub gap: f64, /** строка закончилась концом абзаца или принудительным переносом */ pub hard: bool, pub last: bool }

fn cjk(c: char) -> bool { matches!(c as u32, 0x3000..=0x30ff | 0x3400..=0x9fff | 0xac00..=0xd7af | 0xf900..=0xfaff | 0xff00..=0xff60) }
pub fn atoms(v: &[In]) -> Vec<Atom> {
    let mut out: Vec<Atom> = vec![];
    for i in v { match i {
        In::T(st, s) => {
            let mut parts: Vec<(f64, String)> = vec![]; if st.small && !st.caps { for c in s.chars() { let lo = c.is_lowercase(); let z = if lo { 0.8 } else { 1.0 }; let u: String = c.to_uppercase().collect(); match parts.last_mut() { Some(p) if p.0 == z || c == ' ' => p.1 += &u, _ => parts.push((z, u)) } } } else { parts.push((1.0, if st.caps { s.to_uppercase() } else { s.clone() })) }
            for (z, s) in parts { for (f, s) in split(&st.font, st.b, st.i, &s) { let size = st.size * z; let fc = get(f);
                let mk = |k: K, s: String, glue: bool| { let w = width(f, &s, size) * st.wide + st.sp * s.chars().count() as f64; Atom { st: st.clone(), f, size, k, s, w, asc: fc.asc * size + st.rise, desc: fc.desc * size - st.rise, gap: fc.gap * size, glue } };
                let mut w = String::new(); let ch: Vec<char> = s.chars().collect();
                for (j, &c) in ch.iter().enumerate() {
                    if c == ' ' || c == '\u{2003}' || c == '\u{2002}' { if !w.is_empty() { out.push(mk(K::Word, std::mem::take(&mut w), false)) } if let Some(l) = out.last_mut() { l.glue = false } match out.last_mut() { Some(l) if l.k == K::Space && Rc::ptr_eq(&l.st, st) => { l.s.push(c); l.w = width(f, &l.s, size) * st.wide + st.sp * l.s.chars().count() as f64 } _ => out.push(mk(K::Space, c.into(), false)) } continue }
                    if c == '\u{200b}' || c == '\u{ad}' { if !w.is_empty() { out.push(mk(K::Word, std::mem::take(&mut w), false)) } continue }
                    if c == '\u{feff}' || c == '\u{200e}' || c == '\u{200f}' || (c < ' ') { continue }
                    if cjk(c) && !w.is_empty() { out.push(mk(K::Word, std::mem::take(&mut w), false)) }
                    w.push(c); let next = ch.get(j + 1).copied(); let brk = cjk(c) || matches!(c, '-' | '\u{2010}' | '–' | '—') && next.is_some_and(|n| n != ' ') && !w.chars().all(|c| matches!(c, '-' | '–')) && !(c == '-' && next.is_some_and(|n| n.is_ascii_digit())); if brk { out.push(mk(K::Word, std::mem::take(&mut w), false)) }
                }
                if !w.is_empty() { out.push(mk(K::Word, w, true)) } } }
        }
        In::Tab(st) | In::Br(st) => { let f = font(&st.font, st.b, st.i); let fc = get(f); if let Some(l) = out.last_mut() { l.glue = false } out.push(Atom { st: st.clone(), f, size: st.size, k: if matches!(i, In::Tab(_)) { K::Tab } else { K::Br }, s: String::new(), w: 0.0, asc: fc.asc * st.size, desc: fc.desc * st.size, gap: fc.gap * st.size, glue: false }) }
        In::Obj(st, id, w, a, d) => { out.push(Atom { st: st.clone(), f: 0, size: st.size, k: K::Obj(*id), s: String::new(), w: *w, asc: *a, desc: *d, gap: 0.0, glue: false }) }
    } }
    out
}
/// Выдаёт строку за строкой: ширина каждой известна только вызывающему (её меняют обтекание и отступы).
pub struct Flow { pub give: f64, a: Vec<Atom>, at: usize, /** остаток слова, разрезанного по буквам */ rest: Option<Atom> }
impl Flow {
    pub fn new(a: Vec<Atom>) -> Flow { Flow { give: 0.0, a, at: 0, rest: None } }
    /// Ширина ближайшего слова.
    pub fn head(&self) -> f64 { if let Some(r) = &self.rest { return r.w } let mut w = 0.0; for a in self.a[self.at.min(self.a.len())..].iter().skip_while(|a| a.k == K::Space || a.w == 0.0 && a.k != K::Br) { if matches!(a.k, K::Space | K::Br | K::Tab) { break } w += a.w; if !a.glue { break } } w }
    pub fn done(&self) -> bool { self.at >= self.a.len() && self.rest.is_none() }
    pub fn mark(&self) -> (usize, Option<Atom>) { (self.at, self.rest.clone()) }
    pub fn back(&mut self, m: (usize, Option<Atom>)) { self.at = m.0; self.rest = m.1 }
    /// `off` — где начинается строка относительно левого края абзаца: от него считаются позиции табуляции.
    pub fn next(&mut self, avail: f64, off: f64, stops: &[Stop], every: f64) -> Line {
        let mut v: Vec<Piece> = vec![]; let mut x = 0.0; let mut hard = false; let a = |k: usize, rest: &Option<Atom>, at: usize, all: &Vec<Atom>| -> Option<Atom> { if k == at { if let Some(r) = rest { return Some(r.clone()) } } let k = if rest.is_some() { k - 1 } else { k }; all.get(k).cloned() };
        // Позиции: rest занимает место перед at.
        let start = self.at; let shift = self.rest.is_some() as usize; let mut k = start; let total = self.a.len() + shift;
        while k < total {
            let Some(cur) = a(k, &self.rest, start, &self.a) else { break };
            match cur.k {
                K::Br => { v.push(Piece { x, w: 0.0, a: cur, lead: ' ' }); k += 1; hard = true; break }
                K::Space => { let w = cur.w; v.push(Piece { x, w, a: cur, lead: ' ' }); x += w; k += 1 }
                K::Tab => {
                    let pos = off + x; let mut seg = 0.0; let mut dec = None; let mut j = k + 1; while let Some(n) = a(j, &self.rest, start, &self.a) { if matches!(n.k, K::Tab | K::Br) { break } if dec.is_none() { if let Some(c) = n.s.find([',', '.']) { dec = Some(seg + width(n.f, &n.s[..c], n.size)) } } seg += n.w; j += 1 }
                    let st = stops.iter().find(|s| s.x > pos + 0.01).copied().unwrap_or_else(|| Stop { x: ((pos / every + 1e-6).floor() + 1.0) * every, k: 0, lead: ' ' }); let to = match st.k { 1 => st.x - seg / 2.0, 2 => st.x - seg, 3 => st.x - dec.unwrap_or(seg), _ => st.x } - off;
                    // Справа выровненный хвост встаёт даже за правым отступом, обычная табуляция переносится.
                    if to > avail + 0.05 && st.k == 0 && !v.is_empty() && st.x - off > avail && stops.iter().all(|s| s.x != st.x) { hard = false; break } let to = to.max(x); v.push(Piece { x, w: to - x, a: cur, lead: st.lead }); x = to; k += 1
                }
                _ => {
                    let mut w = 0.0; let mut j = k; loop { let Some(n) = a(j, &self.rest, start, &self.a) else { break }; w += n.w; j += 1; if !n.glue || a(j, &self.rest, start, &self.a).is_none_or(|n| !matches!(n.k, K::Word)) { break } }
                    let free = v.iter().any(|p| !matches!(p.a.k, K::Space)); let right = v.iter().rev().find(|p| p.a.k == K::Tab).is_some_and(|p| p.lead != ' ' ) && x + w < avail + 60.0;
                    // Word сжимает пробелы выровненной строки, если это портит её меньше, чем растяжка без последнего слова.
                    let sq: f64 = if self.give > 0.0 && x + w > avail { let sp: f64 = v.iter().filter(|p| p.a.k == K::Space).map(|p| p.w).sum(); let tail: f64 = v.iter().rev().take_while(|p| p.a.k == K::Space).map(|p| p.w).sum(); let over = (x + w - avail) / sp.max(0.1); let loose = (avail - x + tail) / (sp - tail).max(0.1); if over < loose * 0.5 { sp * self.give } else { 0.0 } } else { 0.0 }; if x + w > avail + 0.05 + sq && !right { if free { break }
                        // Слово длиннее строки режется по буквам.
                        let cur = a(k, &self.rest, start, &self.a).unwrap(); if cur.k == K::Word && cur.s.chars().count() > 1 && x + cur.w > avail { let mut n = 0; let mut acc = 0.0; for c in cur.s.chars() { let cw = width(cur.f, c.encode_utf8(&mut [0; 4]), cur.size) * cur.st.wide + cur.st.sp; if n > 0 && x + acc + cw > avail { break } acc += cw; n += 1 }
                            let cut = cur.s.char_indices().nth(n).map_or(cur.s.len(), |c| c.0); if cut < cur.s.len() { let (l, r) = cur.s.split_at(cut); let mut one = cur.clone(); one.s = l.into(); one.w = acc; let mut two = cur.clone(); two.s = r.into(); two.w = cur.w - acc; v.push(Piece { x, w: acc, a: one, lead: ' ' }); let used = k + 1 - if shift == 1 { 1 } else { 0 }; self.at = used; self.rest = Some(two); return finish(v, false, false) } }
                    }
                    while k < j { let n = a(k, &self.rest, start, &self.a).unwrap(); let w = n.w; v.push(Piece { x, w, a: n, lead: ' ' }); x += w; k += 1 }
                }
            }
        }
        if k == start && k < total { if let Some(n) = a(k, &self.rest, start, &self.a) { let w = n.w; v.push(Piece { x, w, a: n, lead: ' ' }); k += 1 } }
        self.at = k - shift.min(k - start); self.rest = if k == start { self.rest.take() } else { None }; let last = self.done(); finish(v, hard || last, last)
    }
}
fn finish(v: Vec<Piece>, hard: bool, last: bool) -> Line {
    let mut l = Line { w: 0.0, asc: 0.0, desc: 0.0, gap: 0.0, hard, last, v }; for p in &l.v { if p.a.k != K::Space { l.w = p.x + p.w } } let any = l.v.iter().any(|p| matches!(p.a.k, K::Word | K::Obj(_)));
    for p in &l.v { if any && p.a.k == K::Br { continue } l.asc = l.asc.max(p.a.asc); l.desc = l.desc.max(p.a.desc); l.gap = l.gap.max(p.a.gap) } l
}
impl Line {
    /// Растягивает пробелы так, чтобы строка заняла всю ширину.
    pub fn justify(&mut self, avail: f64) {
        let from = self.v.iter().rposition(|p| p.a.k == K::Tab).map_or(0, |k| k + 1); let end = self.v.iter().rposition(|p| p.a.k != K::Space && p.a.k != K::Br).map_or(0, |k| k + 1); if end <= from { return } let n: usize = self.v[from..end].iter().filter(|p| p.a.k == K::Space).map(|p| p.a.s.chars().count()).sum(); let free = avail - self.w; if n == 0 || free == 0.0 { return } let d = free / n as f64; let mut s = 0.0;
        for (k, p) in self.v.iter_mut().enumerate() { if k < from { continue } p.x += s; if k < end && p.a.k == K::Space { let c = p.a.s.chars().count() as f64; p.w += d * c; s += d * c } } self.w = avail
    }
    pub fn draw(&self, c: &mut Canvas, x: f64, y: f64, obj: &mut dyn FnMut(&mut Canvas, usize, f64, f64)) {
        for p in &self.v { if let Some(b) = p.a.st.back { if p.w > 0.0 { c.fill(&Path::rect(x + p.x, y - self.asc.min(p.a.size * 1.1), p.w, self.asc.min(p.a.size * 1.1) + self.desc.min(p.a.size * 0.35)), &Fill::Solid(ink(b)), false) } } }
        let end = self.v.iter().rposition(|p| !matches!(p.a.k, K::Space | K::Br)).map_or(0, |k| k + 1); let mut marks: Vec<(f64, f64, f64, f64, Ink, u8)> = vec![];
        let mut k = 0; while k < self.v.len() { let p = &self.v[k]; let st = &p.a.st;
            // Соседние слова одного стиля уходят одной строкой: файл меньше, а поиск видит целые фразы.
            if matches!(p.a.k, K::Word | K::Space) { let mut j = k + 1; let mut s = p.a.s.clone(); let mut w = p.a.w; let tight = |q: &Piece| (q.w - q.a.w).abs() < 0.005; if tight(p) { while j < self.v.len() { let q = &self.v[j]; if !matches!(q.a.k, K::Word | K::Space) || q.a.f != p.a.f || q.a.size != p.a.size || !Rc::ptr_eq(&q.a.st, st) || !tight(q) { break } s += &q.a.s; w += q.a.w; j += 1 } } c.text(p.a.f, p.a.size, x + p.x, y - st.rise, &s, st.ink, st.sp, st.wide); let _ = w; k = j } else { if let K::Obj(id) = p.a.k { obj(c, id, x + p.x, y) } k += 1 } }
        for (k, p) in self.v.iter().enumerate() { let st = &p.a.st; if p.a.k == K::Tab && p.lead != ' ' && p.w > 4.0 { let f = p.a.f; let ch = p.lead.to_string(); let w = width(f, &ch, p.a.size).max(1.0); let n = ((p.w - 2.0) / w).floor() as usize; if n > 0 { let x1 = x + p.x + p.w - 1.0 - n as f64 * w; c.text(f, p.a.size, x1, y, &ch.repeat(n), st.ink, 0.0, 1.0) } }
            if k >= end && p.a.k != K::Tab { continue } if (st.u > 0 || st.strike) && p.w > 0.0 { let (a, b) = (x + p.x, x + p.x + p.w); match marks.last_mut() { Some(l) if (l.1 - a).abs() < 0.3 && l.4 == st.uink.unwrap_or(st.ink) && l.2 == st.rise && l.5 == st.u | (st.strike as u8) << 4 => { l.1 = b; l.3 = l.3.max(p.a.size) } _ => marks.push((a, b, st.rise, p.a.size, st.uink.unwrap_or(st.ink), st.u | (st.strike as u8) << 4)) } }
            if let Some(l) = &st.link { if p.w > 0.0 { let to = match l.strip_prefix('#') { Some(s) => To::Name(s.into()), None => To::Url(l.to_string()) }; c.link([x + p.x, y - p.a.asc, x + p.x + p.w, y + p.a.desc], to) } } }
        for (a, b, r, s, i, u) in marks { let t = (s * 0.055).max(0.45); if u & 15 > 0 { c.fill(&Path::rect(a, y - r + s * 0.1, b - a, t), &Fill::Solid(i), false); if u & 15 == 2 { c.fill(&Path::rect(a, y - r + s * 0.1 + t * 2.0, b - a, t), &Fill::Solid(i), false) } } if u & 16 != 0 { c.fill(&Path::rect(a, y - r - s * 0.27, b - a, t), &Fill::Solid(i), false) } }
    }
}
