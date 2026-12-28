//! Модель PRC (ISO 14739-1) из 3D PDF: сетка, детали, сборка, цвета. Точная геометрия не читается, для показа хватает сетки.
//! Числа записаны таблицей частых значений, редкие показатели степени получают свободные коды дерева по порядку.
use crate::solid::{Model, Part};
use std::collections::HashMap;
use std::io::Read;
use std::sync::OnceLock;

type R<T> = Result<T, String>;
/// Показатели степени двойки: старшие биты числа, длина кода, код.
const E: &[(u16, u8, u32)] = &[
    (852, 18, 0xf787), (853, 18, 0xd1d4), (854, 19, 0x77f9f), (855, 18, 0x3b8fb), (856, 19, 0x1ef1a), (857, 21, 0x1d4315), (858, 16, 0x3de2), (872, 21, 0x1d431d),
    (875, 16, 0x3de0), (876, 18, 0x3a95e), (877, 21, 0x1d431f), (880, 20, 0x34749), (881, 20, 0x3474d), (911, 21, 0x1d432f), (915, 21, 0x1d4332), (916, 18, 0xd1d5),
    (917, 18, 0x3bfda), (918, 15, 0x7528), (919, 15, 0x7529), (920, 18, 0x3a95f), (921, 17, 0x1d434), (922, 19, 0x750cd), (923, 18, 0x3a867), (924, 19, 0x771fd),
    (925, 15, 0x7764), (926, 20, 0xee3f9), (927, 18, 0x3bfdb), (928, 16, 0xeff7), (929, 18, 0xd1d6), (932, 18, 0x3b8fa), (933, 17, 0x1d435), (934, 17, 0x1dfe4),
    (935, 19, 0x750d8), (936, 18, 0x3a95b), (937, 19, 0x77f9e), (938, 19, 0x750d9), (939, 18, 0xd1d7), (940, 18, 0x3b8ff), (941, 17, 0x1dc7c), (942, 19, 0x750da),
    (943, 17, 0x7bc2), (944, 18, 0x3bfca), (945, 19, 0x1a3a5), (946, 17, 0x1d4ac), (947, 18, 0x3a86e), (948, 17, 0x1d438), (949, 18, 0x3bfcb), (950, 19, 0x1a3a7),
    (951, 17, 0x1d4ae), (952, 18, 0x3bfce), (953, 18, 0xf78c), (954, 17, 0x1dfec), (955, 17, 0x1d439), (956, 17, 0x68e8), (957, 18, 0xf786), (958, 15, 0x771e),
    (959, 17, 0x1dfe6), (960, 15, 0x77f8), (961, 14, 0x3bb3), (962, 14, 0x3b8e), (963, 14, 0x3a82), (964, 14, 0x3b96), (965, 13, 0x68f), (966, 12, 0x3d4),
    (967, 13, 0x1dca), (968, 12, 0x346), (969, 12, 0xee7), (970, 12, 0xeea), (971, 11, 0x1ed), (972, 12, 0x3df), (973, 11, 0x1a2), (974, 11, 0x56f),
    (975, 11, 0xb9), (976, 13, 0x7b2), (977, 13, 0x1dd8), (978, 13, 0x15ba), (979, 12, 0xee6), (980, 13, 0x15b8), (981, 14, 0xf79), (982, 14, 0x3a81),
    (983, 14, 0xd1c), (984, 15, 0x7765), (985, 14, 0xf54), (986, 13, 0x15b9), (987, 13, 0x7ab), (988, 15, 0x7500), (989, 15, 0x1eaa), (990, 15, 0x7501),
    (991, 15, 0x1eab), (992, 14, 0x3b97), (993, 15, 0x752a), (994, 15, 0x77fa), (995, 14, 0x3a93), (996, 13, 0x1dc6), (997, 13, 0x7bd), (998, 13, 0x1dff),
    (999, 12, 0xefe), (1000, 12, 0xeed), (1001, 11, 0xb8), (1002, 12, 0x3d8), (1003, 11, 0x1eb), (1004, 13, 0x1d4b), (1005, 13, 0x7b3), (1006, 10, 0x5d),
    (1007, 12, 0xeeb), (1008, 11, 0x1ee), (1009, 10, 0x5f), (1010, 10, 0x2b6), (1011, 9, 0x1de), (1012, 8, 0xe8), (1013, 8, 0xae), (1014, 7, 0x1b),
    (1015, 7, 0x76), (1016, 7, 0xa), (1017, 6, 0x8), (1018, 6, 0xe), (1019, 6, 0x4), (1020, 6, 0xc), (1021, 5, 0x3), (1022, 4, 0x8),
    (1023, 5, 0x13), (1024, 5, 0x1b), (1025, 5, 0x17), (1026, 5, 0x12), (1027, 5, 0x19), (1028, 5, 0x1a), (1029, 5, 0x18), (1030, 5, 0x1c),
    (1031, 5, 0x14), (1032, 5, 0x5), (1033, 8, 0x16), (1034, 12, 0xee2), (1035, 12, 0xee4), (1036, 8, 0xac), (1037, 13, 0x15bb), (1042, 17, 0x1dc7e),
    (1089, 15, 0x1a3b), (2045, 21, 0x68e90), (2046, 21, 0x68e91), (2047, 21, 0x68e98),
];
/// Частые числа целиком.
const V: &[(u64, u8, u32)] = &[
    (0x0, 2, 0x1), (0x3e35798ee2308c3a, 10, 0xf4), (0x3e45798ee2308c3a, 11, 0x77c), (0x3e8ad7f29abcaf4a, 8, 0xaf), (0x3ec0c6f7a0b5ed8e, 9, 0x1d2), (0x3f454c985f06f694, 10, 0xd0), (0x3f4a36e2eb1c432d, 6, 0x9), (0x3f50624dd2f1a9fc, 4, 0xf),
    (0x3f60624dd2f1a9fc, 5, 0x16), (0x3fbe69ad42c3c9ee, 11, 0x751), (0x3fe0000000000000, 11, 0x777), (0x3feffffff8000002, 9, 0x1d6), (0x3ff0000000000000, 4, 0x0), (0x401921fb54442d18, 9, 0x15a), (0x4035ee1480000000, 11, 0x774), (0x404ca5dc1a63c1f8, 9, 0x1d3),
    (0x405bb32fe0000000, 11, 0x77e), (0x405c332fe0000000, 10, 0x5e), (0x4066800000000000, 9, 0x1d7), (0x4076800000000000, 9, 0x1d5), (0x408f400000000000, 11, 0x77d), (0x409233ffffffffff, 10, 0xd2), (0x4092340000000000, 8, 0x3c), (0x4092340000000001, 11, 0x753),
    (0x4092abffffffffff, 10, 0xd3), (0x4092ac0000000000, 8, 0x35), (0x4092ac0000000001, 11, 0x770), (0x40c81c8000000000, 7, 0x1f), (0x41cdcd64ff800000, 6, 0x2a),
];
#[derive(Clone, Copy)]
enum Code { None, Exp(u16), Val(f64) }
/// Дерево кодов таблицей на 2^22 входов было бы большим, поэтому короткие коды ищутся по длине.
struct Tree { map: HashMap<(u8, u32), Code>, quick: Vec<(u8, Code)> }
fn tree() -> &'static Tree {
    static T: OnceLock<Tree> = OnceLock::new();
    T.get_or_init(|| {
        let mut map: HashMap<(u8, u32), Code> = E.iter().map(|e| ((e.1, e.2), Code::Exp(e.0))).chain(V.iter().map(|v| ((v.1, v.2), Code::Val(f64::from_bits(v.0))))).collect();
        let (mut free, mut stack) = (vec![], vec![(0u8, 0u32)]);
        while let Some((n, c)) = stack.pop() { if map.contains_key(&(n, c)) { continue } if n == 22 { free.push(c) } else { stack.push((n + 1, c * 2 + 1)); stack.push((n + 1, c * 2)) } }
        let rare = (0u16..2047).filter(|e| !E.iter().any(|x| x.0 == *e));
        for (e, c) in rare.zip(free) { map.insert((22, c), Code::Exp(e)); }
        let mut quick = vec![(0u8, Code::None); 1 << 13];
        for ((n, c), v) in &map { if *n <= 13 { let s = 13 - n; for k in (c << s)..((c + 1) << s) { quick[k as usize] = (*n, *v) } } }
        Tree { map, quick }
    })
}

struct Bits<'a> { d: &'a [u8], p: usize }
impl Bits<'_> {
    fn left(&self) -> usize { (self.d.len() * 8).saturating_sub(self.p) }
    fn peek(&self, n: usize) -> u32 { let (a, mut v) = (self.p >> 3, 0u64); for k in 0..5 { v = v << 8 | *self.d.get(a + k).unwrap_or(&0) as u64 } (v >> (40 - (self.p & 7) - n)) as u32 & ((1u64 << n) - 1) as u32 }
    fn bits(&mut self, n: usize) -> R<u32> { if self.left() < n { return Err("prc end".into()) } let v = self.peek(n); self.p += n; Ok(v) }
    fn bit(&mut self) -> R<bool> { Ok(self.bits(1)? == 1) }
    fn byte(&mut self) -> R<u8> { Ok(self.bits(8)? as u8) }
    fn uint(&mut self) -> R<u32> { let (mut r, mut k) = (0u32, 0); while self.bit()? { let b = self.bits(8)?; if k < 32 { r |= b << k } k += 8; if k > 64 { return Err("prc int".into()) } } Ok(r) }
    fn int(&mut self) -> R<i32> { let (mut r, mut k, mut last) = (0u32, 0, 0); while self.bit()? { last = self.bits(8)?; if k < 32 { r |= last << k } k += 8; if k > 64 { return Err("prc int".into()) } } if last & 0x80 != 0 && k < 32 { r |= u32::MAX << k } Ok(r as i32) }
    /// Число записей: каждая занимает хотя бы бит, поэтому испорченный файл не потребует лишней памяти.
    fn count(&mut self) -> R<usize> { let n = self.uint()? as usize; if n > self.left() { Err("prc count".into()) } else { Ok(n) } }
    fn text(&mut self) -> R<Option<String>> { if !self.bit()? { return Ok(None) } let n = self.count()?; let mut v = Vec::with_capacity(n.min(4096)); for _ in 0..n { v.push(self.byte()?) } Ok(Some(String::from_utf8_lossy(&v).into_owned())) }
    fn real(&mut self) -> R<f64> {
        let t = tree(); let (mut n, mut c) = t.quick[self.peek(13) as usize];
        if n == 0 { for k in 14..=22u8 { if let Some(v) = t.map.get(&(k, self.peek(k as usize))) { (n, c) = (k, *v); break } } }
        if n == 0 { return Err("prc number".into()) } self.bits(n as usize)?;
        let e = match c { Code::Val(0.0) => return Ok(0.0), Code::Val(v) => return Ok(if self.bit()? { -v } else { v }), Code::Exp(e) => e, Code::None => return Err("prc number".into()) };
        let neg = self.bit()? as u64; let mut by = [0u8; 8]; let mut hi = (neg << 15 | (e as u64) << 4) as u16;
        if self.bit()? {
            hi |= self.bits(4)? as u16; by[6] = hi as u8; let mut k = 5usize;
            loop {
                if self.bit()? { by[k] = self.byte()? } else {
                    match self.bits(3)? as usize { 0 => { let v = by[k + 1]; by[..=k].fill(v); break } 6 => { let (v, z) = (by[k + 1], self.byte()?); by[..=k].fill(v); by[0] = z; break } q => by[k] = *by.get(k + q).ok_or("prc number")? }
                }
                if k == 0 { break } k -= 1;
            }
        }
        by[6] = hi as u8; by[7] = (hi >> 8) as u8; Ok(f64::from_le_bytes(by))
    }
    fn v3(&mut self) -> R<[f64; 3]> { Ok([self.real()?, self.real()?, self.real()?]) }
    fn reals(&mut self) -> R<Vec<f64>> { let n = self.count()?; let mut v = Vec::with_capacity(n); for _ in 0..n { v.push(self.real()?) } Ok(v) }
    fn uints(&mut self) -> R<Vec<u32>> { let n = self.count()?; let mut v = Vec::with_capacity(n); for _ in 0..n { v.push(self.uint()?) } Ok(v) }
    fn id(&mut self) -> R<[u32; 4]> { Ok([self.uint()?, self.uint()?, self.uint()?, self.uint()?]) }
}

type M4 = [f64; 16]; // по столбцам
const ONE: M4 = [1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0];
fn mul(a: &M4, b: &M4) -> M4 { std::array::from_fn(|k| (0..4).map(|j| a[j * 4 + k % 4] * b[k / 4 * 4 + j]).sum()) }

struct Reader<'a> { b: Bits<'a>, name: String, style: u32, /** новые версии дописывают к узлам одно число */ extra: bool }
impl<'a> Reader<'a> {
    fn new(d: &'a [u8], extra: bool) -> Self { Reader { b: Bits { d, p: 0 }, name: String::new(), style: 0, extra } }
    /// Имя и признаки сущности.
    fn base(&mut self, refer: bool) -> R<()> {
        let b = &mut self.b;
        for _ in 0..b.count()? {
            if b.uint()? != 201 { return Err("prc attribute".into()) } if b.bit()? { b.uint()?; } else { b.text()?; }
            for _ in 0..b.count()? { if b.bit()? { b.uint()?; } else { b.text()?; } match b.uint()? { 1 | 3 => { b.int()?; } 2 => { b.real()?; } 4 => { b.text()?; } _ => return Err("prc attribute".into()) } }
        }
        if !b.bit()? { self.name = b.text()?.unwrap_or_default() } if refer { b.uint()?; b.uint()?; b.uint()?; } Ok(())
    }
    /// То же с видом: возвращает номер стиля плюс один.
    fn look(&mut self) -> R<u32> {
        self.base(true)?; let b = &mut self.b; if !b.bit()? { b.uint()?; self.style = b.uint()?; b.byte()?; b.byte()?; }
        if self.extra && b.int()? == 1 { b.uint()?; b.uint()?; } Ok(self.style)
    }
    fn user(&mut self) -> R<()> { let n = self.b.count()?; self.b.p += n; Ok(()) }
    fn placed(&mut self) -> R<M4> {
        let b = &mut self.b;
        match b.uint()? {
            207 => { let mut m = ONE; for v in &mut m { *v = b.real()? } Ok(m) }
            206 => {
                let k = b.byte()?; let mut m = ONE; let o = if k & 1 != 0 { b.v3()? } else { [0.0; 3] };
                if k & 0x22 != 0 { let (x, y) = (b.v3()?, b.v3()?); let z = if k & 0x20 != 0 { b.v3()? } else { let s = if k & 4 != 0 { -1.0 } else { 1.0 }; [s * (x[1] * y[2] - x[2] * y[1]), s * (x[2] * y[0] - x[0] * y[2]), s * (x[0] * y[1] - x[1] * y[0])] }; for n in 0..3 { m[n] = x[n]; m[4 + n] = y[n]; m[8 + n] = z[n] } } else if k & 4 != 0 { m[10] = -1.0 }
                let s = if k & 0x10 != 0 { b.v3()? } else if k & 8 != 0 { [b.real()?; 3] } else { [1.0; 3] }; for c in 0..3 { for n in 0..3 { m[c * 4 + n] *= s[c] } }
                if k & 0x40 != 0 { for _ in 0..4 { b.real()?; } } m[12..15].copy_from_slice(&o); Ok(m)
            }
            _ => Err("prc transform".into()),
        }
    }
    fn markups(&mut self) -> R<()> { for _ in 0..4 { if self.b.uint()? != 0 { return Err("prc markup".into()) } } Ok(()) }
    /// Тело детали. Рабочие плоскости, оси и точки служебные: они пропускаются.
    fn item(&mut self, out: &mut Vec<Item>, depth: usize) -> R<()> {
        if depth > 40 { return Err("prc depth".into()) }
        let kind = self.b.uint()?; let style = self.look()?; let name = self.name.clone(); self.b.uint()?; let tess = self.b.uint()?; let b = &mut self.b;
        match kind {
            232 => { if b.bit()? { b.uint()?; b.uint()?; } b.bit()?; out.push(Item { name, style, tess }) }
            233 | 235 => if b.bit()? { b.uint()?; b.uint()?; },
            234 => { if b.bit()? { b.v3()?; } b.v3()?; }
            236 => for _ in 0..b.count()? { b.v3()?; },
            237 => { b.bit()?; out.push(Item { name, style, tess }) }
            238 => {}
            239 => for _ in 0..b.count()? { self.item(out, depth + 1)? },
            240 => { self.placed()?; }
            _ => return Err("prc item".into()),
        }
        self.user()
    }
}
#[derive(Clone)]
struct Item { name: String, style: u32, tess: u32 }
#[derive(Default)]
struct Occ { name: String, style: u32, part: u32, proto: Option<([u32; 4], u32)>, ext: Option<([u32; 4], u32)>, sons: Vec<u32>, at: Option<M4> }
/// Сетка одной детали: треугольники с номерами точек и нормалей, стиль у каждой грани, рёбра.
#[derive(Default)]
struct Tess { pts: Vec<f64>, nrm: Vec<f64>, tri: Vec<([u32; 3], [u32; 3], u32)>, edges: Vec<(u32, u32)> }
#[derive(Default)]
struct File { id: [u32; 4], colors: Vec<[u8; 4]>, parts: Vec<Vec<Item>>, occ: Vec<Occ>, tess: Vec<Option<Tess>> }

const NONE: u32 = u32::MAX;
fn tess3d(r: &mut Reader) -> R<Tess> {
    let b = &mut r.b; b.bit()?; let pts = b.reals()?; b.bit()?; b.bit()?; let calc = b.bit()?; if calc { b.byte()?; b.real()?; }
    let nrm = b.reals()?; let wire = b.uints()?; let ix = b.uints()?; let mut t = Tess { pts, nrm, ..Default::default() }; let mut seen = std::collections::HashSet::new();
    for _ in 0..b.count()? {
        if b.uint()? != 174 { return Err("prc face".into()) }
        let look = b.uints()?; let ws = b.uint()? as usize; let sizes = b.uints()?; let flags = b.uint()?; let mut at = b.uint()? as usize; let data = b.uints()?; let layers = b.uint()? as usize;
        let style = look.first().copied().unwrap_or(0); let mut d = data.into_iter(); let mut uses = 0usize;
        let mut next = |n: usize| -> R<&[u32]> { let s = ix.get(at..at + n).ok_or("prc index")?; at += n; Ok(s) };
        // Биты: обычные, с одной нормалью, с координатами рисунка, то и другое вместе.
        for (bit, single, tex) in [(1u32, false, 0usize), (5, true, 0), (9, false, 1), (13, true, 1)] {
            for shape in 0..3u32 {
                if flags & (1 << (bit + shape)) == 0 { continue } let n = d.next().ok_or("prc sizes")? as usize; if n > ix.len() { return Err("prc sizes".into()) }
                let tw = if tex == 1 { layers.max(1) } else { 0 };
                for _ in 0..n {
                    let (len, one) = if shape == 0 { (3, single) } else { let q = d.next().ok_or("prc sizes")?; ((q & 0x3fff_ffff) as usize, single && q & 0x4000_0000 != 0) }; if len > ix.len() { return Err("prc sizes".into()) }
                    let mut c: Vec<(u32, u32)> = Vec::with_capacity(len); let mut nv = NONE; uses += len;
                    if one && !calc { nv = next(1)?[0] }
                    for _ in 0..len { if !one && !calc { nv = next(1)?[0] } if tw > 0 { next(tw)?; } c.push((next(1)?[0], nv)) }
                    let mut put = |a: usize, b: usize, k: usize| { let (a, b, c) = (c[a], c[b], c[k]); if a.0 != b.0 && b.0 != c.0 && a.0 != c.0 { t.tri.push(([a.0 / 3, b.0 / 3, c.0 / 3], [a.1, b.1, c.1].map(|v| if v == NONE { v } else { v / 3 }), style)) } };
                    match shape { 1 => for k in 2..len { put(0, k - 1, k) }, _ => for k in 2..len { if k % 2 == 0 { put(k - 2, k - 1, k) } else { put(k - 1, k - 2, k) } } }
                }
            }
        }
        let mut w = ws; for s in sizes { let n = (s & 0x3fff) as usize; if let Some(l) = wire.get(w..w + n) { if s & 0x4000 == 0 { for q in l.windows(2) { let (a, z) = (q[0] / 3, q[1] / 3); if a != z && seen.insert((a.min(z), a.max(z))) { t.edges.push((a, z)) } } } } w += n }
        if b.bit()? { let n = if b.bit()? { 4 } else { 3 }; b.bit()?; b.bit()?; for k in 0..uses { if k == 0 || !b.bit()? { for _ in 0..n { b.byte()?; } } } }
        if !look.is_empty() { b.uint()?; }
    }
    b.reals()?; let (np, nn) = ((t.pts.len() / 3) as u32, (t.nrm.len() / 3) as u32); t.tri.retain(|q| q.0.iter().all(|p| *p < np)); for q in &mut t.tri { for n in &mut q.1 { if *n >= nn { *n = NONE } } } t.edges.retain(|e| e.0 < np && e.1 < np); Ok(t)
}

fn inflate(d: &[u8], at: u32) -> R<Vec<u8>> { let mut v = vec![]; flate2::read::ZlibDecoder::new(d.get(at as usize..).ok_or("prc offset")?).take(1 << 30).read_to_end(&mut v).map_err(|e| e.to_string())?; Ok(v) }
/// Описание добавок новых версий; возвращает, есть ли добавка у узлов с видом (201 у прочих читается и так).
fn schema(b: &mut Bits) -> R<(bool, bool)> { let mut r = (false, false); for _ in 0..b.count()? { let t = b.uint()?; let v = b.uints()?; let new = v.windows(2).any(|w| w[0] == 20 && w[1] > 8137); if t == 2 { r.0 = new } if t == 303 { r.1 = new } } Ok(r) }

fn globals(d: &[u8]) -> R<(bool, Vec<[u8; 4]>)> {
    let mut r = Reader::new(d, false); let extra = schema(&mut r.b)?.0; r.extra = extra;
    let styles = (|| {
        if r.b.uint()? != 303 { return Err("prc globals".to_string()) } r.base(false)?; for _ in 0..r.b.count()? { r.b.id()?; } r.b.real()?; r.b.real()?; r.b.text()?;
        for _ in 0..r.b.count()? { r.b.text()?; r.b.uint()?; for _ in 0..r.b.count()? { r.b.uint()?; r.b.byte()?; } }
        let n = r.b.count()?; let mut rgb = Vec::with_capacity(n); for _ in 0..n { rgb.push(r.b.v3()?) }
        for _ in 0..r.b.count()? { r.b.uint()?; r.base(false)?; r.b.int()?; r.b.uint()?; r.b.uint()?; r.b.uint()?; }
        if r.b.count()? != 0 { return Err("prc texture".into()) }
        let mut mats = vec![]; for _ in 0..r.b.count()? { if r.b.uint()? != 702 { return Err("prc material".into()) } r.base(true)?; r.b.uint()?; let c = r.b.uint()?; r.b.uint()?; r.b.uint()?; r.b.real()?; r.b.real()?; let a = r.b.real()?; r.b.real()?; r.b.real()?; mats.push((c, a)) }
        for _ in 0..r.b.count()? { r.b.uint()?; r.base(true)?; r.b.reals()?; r.b.real()?; r.b.bit()?; }
        let pick = |c: u32, a: f64| { let c = (c.max(1) as usize - 1) / 3; let v = rgb.get(c).copied().unwrap_or([0.7; 3]); [v[0], v[1], v[2], a].map(|x| (x.clamp(0.0, 1.0) * 255.0).round() as u8) };
        let mut out = vec![]; for _ in 0..r.b.count()? { r.b.uint()?; r.base(true)?; let b = &mut r.b; b.real()?; b.bit()?; b.uint()?; let m = b.bit()?; let c = b.uint()?; let a = if b.bit()? { b.byte()? as f64 / 255.0 } else { 1.0 }; for _ in 0..3 { if b.bit()? { b.byte()?; } } out.push(if m { let q = mats.get((c as usize).wrapping_sub(1)).copied().unwrap_or((0, 1.0)); pick(q.0, q.1) } else { pick(c, a) }) }
        Ok(out)
    })().unwrap_or_default(); // без цветов модель всё равно видна
    Ok((extra, styles))
}

pub fn read(d: &[u8]) -> R<Model> {
    let u = |p: usize| d.get(p..p + 4).map(|b| u32::from_le_bytes(b.try_into().unwrap())).ok_or("prc header".to_string());
    if !d.starts_with(b"PRC") { return Err("prc header".into()) } let n = u(43)? as usize; if n > 100_000 { return Err("prc header".into()) }
    let (mut p, mut files, mut warn) = (47, Vec::with_capacity(n), vec![]);
    for _ in 0..n {
        let id = [u(p)?, u(p + 4)?, u(p + 8)?, u(p + 12)?]; let k = u(p + 20)? as usize; if k < 6 || k > 64 { return Err("prc header".into()) } let off: Vec<u32> = (0..k).map(|j| u(p + 24 + 4 * j)).collect::<R<_>>()?; p += 24 + 4 * k;
        let mut f = File { id, ..Default::default() }; let g = inflate(d, off[1])?; let (extra, colors) = globals(&g)?; f.colors = colors;
        let t = inflate(d, off[2])?; let mut r = Reader::new(&t, extra);
        // Незнакомая разметка может встретиться после тел: что прочитано до неё, остаётся.
        let mut want = usize::MAX;
        if let Err(e) = (|| -> R<()> {
            if r.b.uint()? != 304 { return Err("prc tree".into()) } r.base(false)?;
            for _ in 0..r.b.count()? { if r.b.uint()? != 311 { return Err("prc part".into()) } r.look()?; r.b.v3()?; r.b.v3()?; let mut items = vec![]; let res = (|| { for _ in 0..r.b.count()? { r.item(&mut items, 0)? } Ok::<_, String>(()) })(); f.parts.push(items); res?; r.markups()?; if r.b.uint()? != 0 { return Err("prc view".into()) } r.user()?; }
            want = r.b.count()?;
            for _ in 0..want {
                if r.b.uint()? != 310 { return Err("prc product".into()) } let style = r.look()?; let mut o = Occ { name: r.name.clone(), style, ..Default::default() }; let b = &mut r.b; o.part = b.uint()?;
                for k in 0..2 { let x = b.uint()?; if x > 0 { let q = Some((if b.bit()? { id } else { b.id()? }, x - 1)); if k == 0 { o.proto = q } else { o.ext = q } } } o.sons = b.uints()?;
                b.byte()?; b.bit()?; b.real()?; b.byte()?; b.int()?; if b.bit()? { o.at = Some(r.placed()?) } f.occ.push(o);
                if r.b.uint()? != 0 { return Err("prc entity".into()) } r.markups()?; if r.b.uint()? != 0 { return Err("prc view".into()) } if r.b.bit()? || r.b.uint()? != 0 || r.b.uint()? != 0 { return Err("prc filter".into()) } r.user()?;
            }
            Ok(())
        })() { if f.occ.len() < want { warn.push("prc parts".into()); warn.push(e) } }
        let s = inflate(d, off[3])?; let mut r = Reader::new(&s, extra);
        if let Err(e) = (|| -> R<()> { if r.b.uint()? != 305 { return Err("prc mesh".into()) } r.base(false)?; for _ in 0..r.b.count()? { match r.b.uint()? { 172 => { let t = tess3d(&mut r)?; f.tess.push(Some(t)) } 175 => { let b = &mut r.b; b.bit()?; b.reals()?; b.uints()?; if b.bit()? { return Err("prc wire".into()) } f.tess.push(None) } 173 => return Err("packed".into()), k => return Err(format!("prc mesh {k}")) } } Ok(()) })() { if e == "packed" { return Err(e) } warn.push(e) }
        files.push(f);
    }
    let unit = (|| -> R<f64> { let m = inflate(d, u(p)?)?; let mut r = Reader::new(&m, false); schema(&mut r.b)?; if r.b.uint()? != 301 { return Err("".into()) } r.base(false)?; r.b.bit()?; r.b.real() })().ok().filter(|v| v.is_finite() && *v > 1e-9 && *v < 1e9).unwrap_or(1.0);
    build(&files, unit, warn)
}

fn build(files: &[File], unit: f64, warn: Vec<String>) -> R<Model> {
    let by: HashMap<[u32; 4], usize> = files.iter().enumerate().map(|(k, f)| (f.id, k)).collect(); let find = |r: &([u32; 4], u32)| by.get(&r.0).map(|f| (*f, r.1 as usize)).filter(|(f, o)| *o < files[*f].occ.len());
    let mut child = std::collections::HashSet::new(); for (k, f) in files.iter().enumerate() { for o in &f.occ { child.extend(o.sons.iter().map(|s| (k, *s as usize))); child.extend(o.proto.iter().chain(o.ext.iter()).filter_map(find)); } }
    let mut m = Model { unit, warn, ..Default::default() }; let (mut verts, mut left) = (HashMap::new(), 200_000usize);
    struct Walk { f: usize, o: usize, at: M4, style: Option<(usize, u32)>, name: String, depth: usize }
    let mut stack: Vec<Walk> = vec![]; for (k, f) in files.iter().enumerate() { for o in (0..f.occ.len()).rev() { if !child.contains(&(k, o)) { stack.push(Walk { f: k, o, at: ONE, style: None, name: String::new(), depth: 0 }) } } } stack.reverse();
    // Дерево не прочиталось: детали показываются на своих местах.
    let mut jobs: Vec<(usize, usize, M4, Option<(usize, u32)>, String)> = vec![];
    if stack.is_empty() { for (k, f) in files.iter().enumerate() { for q in 0..f.parts.len() { jobs.push((k, q, ONE, None, String::new())) } } }
    while let Some(w) = stack.pop() {
        if left == 0 { m.warn.push("too many".into()); break } left -= 1; let o = &files[w.f].occ[w.o]; let at = o.at.map_or(w.at, |l| mul(&w.at, &l)); let style = if o.style > 0 { Some((w.f, o.style)) } else { w.style }; let name = if o.name.is_empty() { w.name.clone() } else { o.name.clone() };
        if o.part > 0 && (o.part as usize) <= files[w.f].parts.len() { jobs.push((w.f, o.part as usize - 1, at, style, name.clone())) }
        else if o.sons.is_empty() || o.proto.is_some() { if let Some((f, q)) = o.proto.iter().chain(o.ext.iter()).filter_map(find).next() { if w.depth < 200 && o.sons.is_empty() { let keep = o.at.is_some(); let src = &files[f].occ[q]; if keep && src.at.is_some() { // место прообраза заменяется местом вставки
                    if src.part > 0 && (src.part as usize) <= files[f].parts.len() { jobs.push((f, src.part as usize - 1, at, style, name.clone())) } for s in &src.sons { if (*s as usize) < files[f].occ.len() { stack.push(Walk { f, o: *s as usize, at, style, name: name.clone(), depth: w.depth + 1 }) } } } else { stack.push(Walk { f, o: q, at, style, name: name.clone(), depth: w.depth + 1 }) } } } }
        if w.depth < 200 { for s in o.sons.iter().rev() { if (*s as usize) < files[w.f].occ.len() { stack.push(Walk { f: w.f, o: *s as usize, at, style, name: String::new(), depth: w.depth + 1 }) } } }
    }
    for (fi, part, at, style, name) in jobs {
        let f = &files[fi];
        for it in &f.parts[part] {
            let Some(Some(t)) = f.tess.get((it.tess as usize).wrapping_sub(1)) else { m.lost += 1; continue }; if m.idx.len() + t.tri.len() * 3 > 60_000_000 { return Err("big".into()) }
            let (first, efirst) = (m.idx.len(), m.edges.len()); verts.clear(); let base = if it.style > 0 { Some((fi, it.style)) } else { style };
            let color = |s: Option<(usize, u32)>| s.and_then(|(f, s)| files[f].colors.get(s as usize - 1).copied()).unwrap_or([178, 182, 190, 255]); let whole = color(base);
            let point = |p: u32| -> [f32; 3] { let q = &t.pts[p as usize * 3..]; std::array::from_fn(|n| (at[n] * q[0] + at[4 + n] * q[1] + at[8 + n] * q[2] + at[12 + n]) as f32) };
            for (p, n, s) in &t.tri {
                let c = if *s > 0 { color(Some((fi, *s))) } else { whole }; let flat = m.idx.len() as u32; let w = p.map(point);
                let face = { let (a, b) = ([w[1][0] - w[0][0], w[1][1] - w[0][1], w[1][2] - w[0][2]], [w[2][0] - w[0][0], w[2][1] - w[0][1], w[2][2] - w[0][2]]); [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]] };
                for k in 0..3 {
                    let key = (p[k], n[k], c, if n[k] == NONE { flat } else { 0 });
                    let v = *verts.entry(key).or_insert_with(|| {
                        let q = if n[k] == NONE { face } else { let q = &t.nrm[n[k] as usize * 3..]; std::array::from_fn(|r| (at[r] * q[0] + at[4 + r] * q[1] + at[8 + r] * q[2]) as f32) }; let l = (q[0] * q[0] + q[1] * q[1] + q[2] * q[2]).sqrt().max(1e-30);
                        m.pos.extend(w[k]); m.nrm.extend(q.map(|v| (v / l * 32767.0).round() as i16)); m.nrm.push(0); m.col.extend(c); (m.pos.len() / 3 - 1) as u32
                    });
                    m.idx.push(v)
                }
            }
            for (a, z) in &t.edges { m.edges.extend(point(*a)); m.edges.extend(point(*z)) }
            m.parts.push(Part { name: if it.name.is_empty() || f.parts[part].len() == 1 && !name.is_empty() { name.clone() } else if name.is_empty() { it.name.clone() } else { format!("{name}: {}", it.name) }, first: first as u32, count: (m.idx.len() - first) as u32, efirst: (efirst / 3) as u32, ecount: ((m.edges.len() - efirst) / 3) as u32 });
        }
    }
    if m.idx.is_empty() { return Err(if m.lost > 0 { "exact".into() } else { m.warn.first().cloned().unwrap_or("empty".into()) }) } Ok(m)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn numbers() {
        // Дерево кодов полное: любая последовательность битов что-то означает.
        let s: f64 = E.iter().map(|e| 0.5f64.powi(e.1 as i32)).chain(V.iter().map(|v| 0.5f64.powi(v.1 as i32))).sum::<f64>(); let rare = (0u16..2047).filter(|e| !E.iter().any(|x| x.0 == *e)).count();
        assert_eq!(((1.0 - s) * 4194304.0) as usize, rare);
        assert_eq!(Bits { d: &[0b0100_0000], p: 0 }.real().unwrap(), 0.0); assert_eq!(Bits { d: &[0b0000_1000], p: 0 }.real().unwrap(), -1.0);
    }
    /// Папка с намеренно испорченными моделями: ни падений, ни зависаний.
    #[test]
    fn broken() { let Some(d) = std::env::var_os("PRC_DIR") else { return }; let (mut ok, mut bad) = (0, 0); for f in std::fs::read_dir(d).unwrap() { let b = std::fs::read(f.unwrap().path()).unwrap(); let t = std::time::Instant::now(); if read(&b).is_ok() { ok += 1 } else { bad += 1 } assert!(t.elapsed().as_secs() < 5) } eprintln!("read {ok}, refused {bad}") }
}
