//! Холст, который пишет PDF: текст, линии, заливки, картинки, ссылки. Координаты в пунктах, начало слева сверху.
use std::collections::{BTreeMap, HashMap};
use std::fmt::Write as _;
use std::path::PathBuf;
use std::sync::{Mutex, OnceLock};

pub type M = [f64; 6];
pub const ID: M = [1.0, 0.0, 0.0, 1.0, 0.0, 0.0];
/// Сначала `a`, потом `b`.
pub fn mul(a: &M, b: &M) -> M { [a[0] * b[0] + a[1] * b[2], a[0] * b[1] + a[1] * b[3], a[2] * b[0] + a[3] * b[2], a[2] * b[1] + a[3] * b[3], a[4] * b[0] + a[5] * b[2] + b[4], a[4] * b[1] + a[5] * b[3] + b[5]] }
pub fn at(m: &M, x: f64, y: f64) -> (f64, f64) { (x * m[0] + y * m[2] + m[4], x * m[1] + y * m[3] + m[5]) }
pub fn turn(deg: f64, cx: f64, cy: f64) -> M { let (s, c) = deg.to_radians().sin_cos(); [c, s, -s, c, cx - cx * c + cy * s, cy - cx * s - cy * c] }

/* ---------- шрифты ---------- */
pub struct Face { pub t: ttf_parser::Face<'static>, raw: &'static [u8], pub upm: f64, /** наклон и утолщение, если нужного начертания нет */ pub lean: bool, pub fat: bool, pub asc: f64, pub desc: f64, pub gap: f64, cff: bool, sym: bool, single: bool }
struct Entry { path: PathBuf, idx: u32, weight: u16, ital: bool }
type Index = HashMap<String, Vec<Entry>>;

fn dirs() -> Vec<PathBuf> {
    let mut v = vec![]; let env = |k: &str| std::env::var_os(k).map(PathBuf::from);
    if let Some(w) = env("WINDIR") { v.push(w.join("Fonts")) }
    if let Some(l) = env("LOCALAPPDATA") { v.push(l.join("Microsoft/Windows/Fonts")); v.push(l.join("Microsoft/FontCache/4/CloudFonts")) }
    if !cfg!(windows) { v.push("/usr/share/fonts".into()); v.push("/usr/share/texmf/fonts/opentype/public".into()) } v
}
fn scan(d: &std::path::Path, out: &mut Vec<PathBuf>, deep: u32) { for e in std::fs::read_dir(d).into_iter().flatten().flatten() { let p = e.path(); if p.is_dir() { if deep < 5 { scan(&p, out, deep + 1) } } else if p.extension().is_some_and(|e| { let e = e.to_string_lossy().to_lowercase(); e == "ttf" || e == "ttc" || e == "otf" }) { out.push(p) } } }
/// Имена всех шрифтов системы. Читаются только заголовки файлов, один раз за запуск.
fn index() -> &'static Index {
    static I: OnceLock<Index> = OnceLock::new();
    I.get_or_init(|| {
        let mut files = vec![]; for d in dirs() { scan(&d, &mut files, 0) }
        let n = std::thread::available_parallelism().map_or(2, |n| n.get()).min(8); let parts: Vec<Vec<PathBuf>> = (0..n).map(|k| files.iter().skip(k).step_by(n).cloned().collect()).collect();
        let done: Vec<_> = parts.into_iter().map(|v| std::thread::spawn(move || { let mut out: Vec<(String, Entry)> = vec![];
            for p in v { let Ok(f) = std::fs::File::open(&p) else { continue }; let Ok(m) = (unsafe { memmap2::Mmap::map(&f) }) else { continue };
                for idx in 0..ttf_parser::fonts_in_collection(&m).unwrap_or(1).min(16) { let Ok(t) = ttf_parser::Face::parse(&m, idx) else { continue };
                    if t.is_variable() && t.tables().glyf.is_none() { continue }
                    let mut names: Vec<String> = vec![]; for n in t.names() { if matches!(n.name_id, 1 | 4 | 16) { if let Some(s) = n.to_string() { let s = s.to_lowercase(); if !names.contains(&s) { names.push(s) } } } }
                    let (w, i) = (t.weight().to_number(), t.is_italic() || t.is_oblique()); for s in names { out.push((s, Entry { path: p.clone(), idx, weight: w, ital: i })) } } } out })).collect();
        let mut m: Index = HashMap::new(); for h in done { for (k, e) in h.join().unwrap_or_default() { m.entry(k).or_default().push(e) } } m
    })
}
/// Прогревает указатель шрифтов в фоне, чтобы первый документ его не ждал.
pub fn warm() { index(); }

struct Store { faces: Vec<&'static Face>, by: HashMap<(String, bool, bool), usize>, adv: HashMap<(usize, char), Option<(u16, f64)>>, back: HashMap<char, Option<usize>> }
static STORE: Mutex<Option<Store>> = Mutex::new(None);
fn store<T>(f: impl FnOnce(&mut Store) -> T) -> T { let mut g = STORE.lock().unwrap_or_else(|e| e.into_inner()); f(g.get_or_insert_with(|| Store { faces: vec![], by: HashMap::new(), adv: HashMap::new(), back: HashMap::new() })) }

fn face(raw: &'static [u8], idx: u32, lean: bool, fat: bool, sym: bool) -> Option<Face> {
    let t = ttf_parser::Face::parse(raw, idx).ok()?; let upm = t.units_per_em() as f64; let h = t.tables().hhea; let (ha, hd, hg) = (h.ascender as f64, -h.descender as f64, h.line_gap as f64);
    // Высота строки как у Office: рабочие границы Windows, а добавочный просвет берётся из hhea.
    let (mut a, mut d, mut g) = (ha, hd, hg.max(0.0));
    if let Some(o) = t.tables().os2 { let (wa, wd) = (o.windows_ascender() as f64, -(o.windows_descender() as f64)); let typo = t.raw_face().table(ttf_parser::Tag::from_bytes(b"OS/2")).and_then(|b| b.get(62..64)).is_some_and(|b| b[0] & 0 == 0 && b[1] & 0x80 != 0);
        if typo { a = o.typographic_ascender() as f64; d = -(o.typographic_descender() as f64); g = (o.typographic_line_gap() as f64).max(0.0) } else if wa + wd > 0.0 { a = wa; d = wd; g = (hg - ((wa + wd) - (ha + hd))).max(0.0) } }
    let cff = t.tables().glyf.is_none(); let single = !raw.starts_with(b"ttcf"); Some(Face { upm, asc: a / upm, desc: d / upm, gap: g / upm, lean, fat, cff, sym, single, raw, t })
}
fn load(e: &Entry, b: bool, i: bool, sym: bool) -> Option<Face> { let f = std::fs::File::open(&e.path).ok()?; let m: &'static memmap2::Mmap = Box::leak(Box::new(unsafe { memmap2::Mmap::map(&f) }.ok()?)); face(&m[..], e.idx, i && !e.ital, b && e.weight < 600, sym) }
fn twin(n: &str) -> &'static [&'static str] {
    match n { "calibri" | "calibri light" => &["carlito"], "cambria" => &["caladea"], "aptos" | "aptos display" | "aptos narrow" => &["calibri", "carlito"], "arial" | "helvetica" | "helvetica neue" | "arial unicode ms" => &["arial", "liberation sans"], "times new roman" | "times" => &["times new roman", "liberation serif"], "courier new" | "courier" => &["courier new", "liberation mono"], "arial narrow" => &["liberation sans narrow", "arial"], "cambria math" => &["latin modern math", "dejavu math tex gyre", "noto sans math"], "segoe ui" => &["open sans", "noto sans"], _ => &[] }
}
/// Шрифт по имени из документа. Если его нет, берётся близкий по ширине букв, в крайнем случае вшитый в программу.
pub fn font(name: &str, b: bool, i: bool) -> usize {
    let key = (name.trim().to_lowercase(), b, i);
    if let Some(k) = store(|s| s.by.get(&key).copied()) { return k }
    let ix = index(); let sym = ["symbol", "wingdings", "webdings", "wingdings 2", "wingdings 3"].contains(&key.0.as_str());
    let pick = |n: &str| -> Option<Face> { let v = ix.get(n)?; let want = if b { 700i32 } else if n.contains("light") { 300 } else { 400 }; let e = v.iter().min_by_key(|e| (e.weight as i32 - want).abs() + if e.ital != i { 1000 } else { 0 })?; load(e, b, i, sym) };
    let own = || { let n = key.0.as_str(); let fam = if ["times", "cambria", "georgia", "serif", "garamond", "roman", "book"].iter().any(|k| n.contains(k)) && !n.contains("sans") { "serif" } else if n.contains("cour") || n.contains("consol") || n.contains("mono") { "mono" } else { "sans" }; let (d, lean) = crate::engine::font_file(fam, b, i); face(d, 0, lean, false, false).unwrap() };
    let mut f = pick(&key.0).or_else(|| twin(&key.0).iter().find_map(|n| pick(n))).or_else(|| key.0.split(',').next().filter(|n| *n != key.0).and_then(pick)).or_else(|| if key.0.contains("cour") || sym { None } else { pick("arial").filter(|_| !["times", "serif", "roman", "georgia", "garamond"].iter().any(|k| key.0.contains(k))) }).unwrap_or_else(own);
    // Границы Cambria Math рассчитаны на огромные скобки; для строк текста Word берёт обычную Cambria.
    if key.0 == "cambria math" { (f.asc, f.desc, f.gap) = (0.950, 0.222, 0.0) }
    store(|s| { s.faces.push(Box::leak(Box::new(f))); let k = s.faces.len() - 1; s.by.insert(key, k); k })
}
/// Файл шрифта системы для правки PDF: то же имя и начертание, буква в нём есть. Сборники и шрифты с запретом на вставку не берутся.
pub fn system(name: &str, b: bool, i: bool, c: char) -> Option<&'static [u8]> {
    static KEYS: OnceLock<HashMap<String, String>> = OnceLock::new(); static HAVE: Mutex<Option<HashMap<(String, bool, bool), Option<&'static Face>>>> = Mutex::new(None);
    let tight = |s: &str| s.chars().filter(|c| c.is_alphanumeric()).collect::<String>().to_lowercase(); let k = tight(name); if k.len() < 3 { return None }
    let f = *HAVE.lock().unwrap_or_else(|e| e.into_inner()).get_or_insert_with(HashMap::new).entry((k.clone(), b, i)).or_insert_with(|| {
        let ix = index(); let keys = KEYS.get_or_init(|| ix.keys().map(|n| (tight(n), n.clone())).collect()); let v = ix.get(keys.get(&k)?)?; let e = v.iter().find(|e| (e.weight >= 600) == b && e.ital == i)?; let f = load(e, b, i, false)?;
        (f.single && !f.cff && f.t.tables().os2.is_none_or(|o| o.permissions() != Some(ttf_parser::Permissions::Restricted))).then(|| &*Box::leak(Box::new(f))) });
    f.filter(|f| f.t.glyph_index(c).is_some_and(|g| g.0 != 0) || c == ' ' || c == '\n').map(|f| f.raw)
}
pub fn get(f: usize) -> &'static Face { store(|s| s.faces[f]) }
fn lookup(f: &Face, c: char) -> Option<u16> {
    if let Some(g) = f.t.glyph_index(c) { if g.0 != 0 { return Some(g.0) } } if !f.sym { return None }
    let u = c as u32; let cm = f.t.tables().cmap?; for t in cm.subtables { for k in [0xf000 | (u & 0xff), u & 0xff, u] { if let Some(g) = t.glyph_index(k) { if g.0 != 0 { return Some(g.0) } } } } None
}
pub fn glyph(f: usize, c: char) -> Option<(u16, f64)> { store(|s| { let fc = s.faces[f]; *s.adv.entry((f, c)).or_insert_with(|| { let g = lookup(fc, c)?; Some((g, fc.t.glyph_hor_advance(ttf_parser::GlyphId(g)).unwrap_or(0) as f64 / fc.upm)) }) }) }
pub fn advance(f: usize, g: u16) -> f64 { let fc = get(f); fc.t.glyph_hor_advance(ttf_parser::GlyphId(g)).unwrap_or(0) as f64 / fc.upm }
/// Шрифт, в котором есть этот знак, если в основном его нет.
fn spare(c: char) -> Option<usize> {
    if let Some(k) = store(|s| s.back.get(&c).copied()) { return k }
    let mut got = None; for n in ["segoe ui symbol", "cambria math", "segoe ui", "arial", "ms gothic", "microsoft yahei", "malgun gothic", "nirmala ui", "dejavu sans", "noto sans math", "noto sans cjk sc", "noto sans symbols2"] { if !index().contains_key(n) { continue } let k = font(n, false, false); if glyph(k, c).is_some() { got = Some(k); break } }
    store(|s| s.back.insert(c, got)); got
}
/// Символ Wingdings или Symbol словами Unicode, если самих шрифтов нет.
fn unsym(name: &str, c: char) -> char {
    let k = (c as u32 & 0xff) as u8; if name == "symbol" { const G: &str = "αβχδεφγηιϕκλμνοπθρστυϖωξψζ"; const U: &str = "ΑΒΧΔΕΦΓΗΙϑΚΛΜΝΟΠΘΡΣΤΥςΩΞΨΖ"; return match k { b'a'..=b'z' => G.chars().nth((k - b'a') as usize).unwrap(), b'A'..=b'Z' => U.chars().nth((k - b'A') as usize).unwrap(), 0xb7 => '•', 0xb0 => '°', 0xb1 => '±', 0xb4 => '×', 0xae => '→', 0xa3 => '≤', 0xb3 => '≥', 0xb9 => '≠', 0xbb => '≈', 0xd7 => '⋅', 0x2d => '−', 0xa5 => '∞', 0xb6 => '∂', 0xe5 => '∑', 0xf2 => '∫', _ => c } }
    match k { 0xa7 => '▪', 0xa8 => '◻', 0x6c => '●', 0x6e => '■', 0x6f => '□', 0x71 => '❑', 0x75 => '◆', 0x76 => '❖', 0xd8 => '➢', 0xe0 | 0xe8 => '→', 0xdf => '←', 0xfc => '✓', 0xfb => '✗', 0xfe => '☑', 0x46 => '☞', 0x4a => '☺', 0x77 => '⬥', 0x9f | 0xb7 => '•', 0xf0 => '⇨', _ => '•' }
}
/// Делит строку на куски, каждый из которых целиком есть в одном шрифте.
pub fn split(name: &str, b: bool, i: bool, s: &str) -> Vec<(usize, String)> {
    let f = font(name, b, i); let low = name.to_lowercase(); let real = get(f).sym; let sym = !real && (low == "symbol" || low.starts_with("wingdings") || low == "webdings"); let mut out: Vec<(usize, String)> = vec![];
    for c in s.chars() { let c = if sym { unsym(&low, c) } else if ('\u{f000}'..='\u{f0ff}').contains(&c) && !real { unsym("symbol", c) } else { c };
        let k = if c == ' ' || c == '\u{a0}' || glyph(f, c).is_some() { f } else { spare(c).unwrap_or(f) }; match out.last_mut() { Some(l) if l.0 == k => l.1.push(c), _ => out.push((k, c.into())) } }
    out
}
pub fn width(f: usize, s: &str, size: f64) -> f64 { let mut w = 0.0; for c in s.chars() { w += match glyph(f, c) { Some(g) => g.1, None if c == '\u{a0}' || c == ' ' => 0.25, None => 0.5 } } w * size }

/* ---------- холст ---------- */
#[derive(Clone, Debug, Default)]
pub struct Path(pub Vec<(u8, [f64; 6])>);
impl Path {
    pub fn m(&mut self, x: f64, y: f64) { self.0.push((0, [x, y, 0.0, 0.0, 0.0, 0.0])) }
    pub fn l(&mut self, x: f64, y: f64) { self.0.push((1, [x, y, 0.0, 0.0, 0.0, 0.0])) }
    pub fn c(&mut self, a: f64, b: f64, c: f64, d: f64, e: f64, f: f64) { self.0.push((2, [a, b, c, d, e, f])) }
    pub fn z(&mut self) { self.0.push((3, [0.0; 6])) }
    pub fn rect(x: f64, y: f64, w: f64, h: f64) -> Path { let mut p = Path::default(); p.m(x, y); p.l(x + w, y); p.l(x + w, y + h); p.l(x, y + h); p.z(); p }
    pub fn line(a: f64, b: f64, c: f64, d: f64) -> Path { let mut p = Path::default(); p.m(a, b); p.l(c, d); p }
    pub fn poly(v: &[(f64, f64)]) -> Path { let mut p = Path::default(); for (k, q) in v.iter().enumerate() { if k == 0 { p.m(q.0, q.1) } else { p.l(q.0, q.1) } } p.z(); p }
    pub fn end(&self) -> (f64, f64) { for s in self.0.iter().rev() { match s.0 { 0 | 1 => return (s.1[0], s.1[1]), 2 => return (s.1[4], s.1[5]), _ => {} } } (0.0, 0.0) }
    /// Дуга эллипса от текущей точки, углы в градусах по часовой стрелке.
    pub fn arc(&mut self, rx: f64, ry: f64, st: f64, sw: f64) {
        let (x, y) = self.end(); let (s, c) = st.to_radians().sin_cos(); let (cx, cy) = (x - rx * c, y - ry * s); let n = (sw.abs() / 90.0).ceil().max(1.0) as usize; let d = (sw / n as f64).to_radians(); let k = 4.0 / 3.0 * (d / 4.0).tan(); let mut a = st.to_radians();
        for _ in 0..n { let (s0, c0) = a.sin_cos(); let (s1, c1) = (a + d).sin_cos(); self.c(cx + rx * (c0 - k * s0), cy + ry * (s0 + k * c0), cx + rx * (c1 + k * s1), cy + ry * (s1 - k * c1), cx + rx * c1, cy + ry * s1); a += d }
    }
    pub fn map(&self, m: &M) -> Path { Path(self.0.iter().map(|(k, v)| { let mut o = *v; for j in 0..3 { let q = at(m, v[j * 2], v[j * 2 + 1]); o[j * 2] = q.0; o[j * 2 + 1] = q.1 } (*k, o) }).collect()) }
    pub fn bounds(&self) -> [f64; 4] { let mut b = [1e9, 1e9, -1e9, -1e9f64]; for (k, v) in &self.0 { let n = match k { 0 | 1 => 1, 2 => 3, _ => 0 }; for j in 0..n { b[0] = b[0].min(v[j * 2]); b[1] = b[1].min(v[j * 2 + 1]); b[2] = b[2].max(v[j * 2]); b[3] = b[3].max(v[j * 2 + 1]) } } b }
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Ink { pub c: u32, pub a: f64 }
pub fn ink(c: u32) -> Ink { Ink { c, a: 1.0 } }
#[derive(Clone, Debug)]
pub enum Fill { None, Solid(Ink), /** угол в градусах или центр для круглого, остановки */ Grad { ang: f64, round: Option<(f64, f64)>, stops: Vec<(f64, Ink)> }, Pic { id: usize, a: f64, tile: Option<(f64, f64)>, crop: [f64; 4] } }
#[derive(Clone, Debug)]
pub struct Stroke { pub ink: Ink, pub w: f64, pub dash: Vec<f64>, pub cap: u8, pub join: u8 }
impl Stroke { pub fn new(c: u32, w: f64) -> Stroke { Stroke { ink: ink(c), w, dash: vec![], cap: 0, join: 0 } } }
#[derive(Clone)]
pub enum To { Url(String), Page(usize, f64), Name(String) }
#[derive(Default)]
struct Page { w: f64, h: f64, x: String, /** то, что лежит под текстом */ low: String, links: Vec<([f64; 4], To)> }
/// Записанный кусок рисунка: его можно поставить в любое место любой страницы.
#[derive(Default)]
pub struct Rec { x: String, links: Vec<([f64; 4], To)> }
impl Rec { pub fn join(&mut self, o: Rec) { self.x += &o.x; self.links.extend(o.links) } pub fn copy(&self) -> Rec { Rec { x: self.x.clone(), links: self.links.clone() } } }

pub struct Canvas { pub pdf: crate::sheet::Pdf, pages: Vec<Page>, ctm: Vec<M>, used: HashMap<usize, BTreeMap<u16, (String, f64)>>, pics: HashMap<u64, Option<usize>>, dim: HashMap<usize, (u32, u32)>, gs: BTreeMap<u32, ()>, shades: Vec<usize>, marks: Vec<(String, usize, u32, f64)>, pub names: HashMap<String, (usize, f64)>, forms: HashMap<u64, Option<(crate::emf::Pic, f64, f64)>>, tag: u32, stash: Vec<Vec<M>> }
fn n(v: f64) -> String { let v = if v.is_finite() { v.clamp(-1e6, 1e6) } else { 0.0 }; let mut s = format!("{v:.3}"); if s.contains('.') { let l = s.trim_end_matches('0').trim_end_matches('.').len(); s.truncate(l) } if s == "-0" { "0".into() } else { s } }
fn rgb(c: u32) -> String { format!("{} {} {}", n((c >> 16 & 255) as f64 / 255.0), n((c >> 8 & 255) as f64 / 255.0), n((c & 255) as f64 / 255.0)) }
fn hash(b: &[u8]) -> u64 { let mut h = 0xcbf29ce484222325u64 ^ b.len() as u64; for c in b.chunks(8) { let mut x = [0; 8]; x[..c.len()].copy_from_slice(c); h = (h ^ u64::from_le_bytes(x)).wrapping_mul(0x100000001b3).rotate_left(23) } h }

impl Canvas {
    pub fn new() -> Canvas { Canvas { pdf: crate::sheet::Pdf::new(), pages: vec![], ctm: vec![ID], used: HashMap::new(), pics: HashMap::new(), dim: HashMap::new(), gs: BTreeMap::new(), shades: vec![], marks: vec![], names: HashMap::new(), forms: HashMap::new(), tag: 0, stash: vec![] } }
    pub fn page(&mut self, w: f64, h: f64) { self.ctm = vec![ID]; self.pages.push(Page { w, h, ..Default::default() }) }
    /// Рисует не на страницу, а в запись; координаты внутри свои.
    pub fn rec<T>(&mut self, f: impl FnOnce(&mut Canvas) -> T) -> (Rec, T) { let ctm = std::mem::replace(&mut self.ctm, vec![ID]); self.pages.push(Page::default()); let r = f(self); let p = self.pages.pop().unwrap(); self.ctm = ctm; (Rec { x: p.x, links: p.links }, r) }
    pub fn begin(&mut self) { let c = std::mem::replace(&mut self.ctm, vec![ID]); self.stash.push(c); self.pages.push(Page::default()) }
    pub fn end(&mut self) -> Rec { let p = self.pages.pop().unwrap(); self.ctm = self.stash.pop().unwrap(); Rec { x: p.low + &p.x, links: p.links } }
    /// Подкладывает под всё, что уже есть на странице.
    pub fn ground(&mut self, r: &Rec) { let p = self.pages.last_mut().unwrap(); p.low = format!("q\n{}Q\n{}", r.x, p.low) }
    pub fn play(&mut self, r: &Rec, dx: f64, dy: f64, under: bool) { let s = if r.x.is_empty() { String::new() } else { format!("q 1 0 0 1 {} {} cm\n{}Q\n", n(dx), n(dy), r.x) }; let m = *self.ctm.last().unwrap(); let p = self.pages.last_mut().unwrap(); if under { p.low += &s } else { p.x += &s } for (q, to) in &r.links { let (a, b) = (at(&m, q[0] + dx, q[1] + dy), at(&m, q[2] + dx, q[3] + dy)); p.links.push(([a.0.min(b.0), a.1.min(b.1), a.0.max(b.0), a.1.max(b.1)], to.clone())) } }
    pub fn count(&self) -> usize { self.pages.len() }
    fn o(&mut self) -> &mut String { &mut self.pages.last_mut().unwrap().x }
    /// Вставка в начало уже нарисованной страницы (фон, подложка).
    pub fn save(&mut self) { self.o().push_str("q\n"); let m = *self.ctm.last().unwrap(); self.ctm.push(m) }
    pub fn restore(&mut self) { self.o().push_str("Q\n"); self.ctm.pop(); }
    pub fn matrix(&mut self, m: &M) { let s = format!("{} {} {} {} {} {} cm\n", fine(m[0]), fine(m[1]), fine(m[2]), fine(m[3]), n(m[4]), n(m[5])); self.o().push_str(&s); let l = self.ctm.last_mut().unwrap(); *l = mul(m, l) }
    fn put(&mut self, p: &Path) { let mut s = String::new(); for (k, v) in &p.0 { let _ = match k { 0 => writeln!(s, "{} {} m", n(v[0]), n(v[1])), 1 => writeln!(s, "{} {} l", n(v[0]), n(v[1])), 2 => writeln!(s, "{} {} {} {} {} {} c", n(v[0]), n(v[1]), n(v[2]), n(v[3]), n(v[4]), n(v[5])), _ => writeln!(s, "h") }; } self.o().push_str(&s) }
    pub fn clip(&mut self, p: &Path, even: bool) { if p.0.is_empty() { self.o().push_str("0 0 0 0 re "); } self.put(p); self.o().push_str(if even { "W* n\n" } else { "W n\n" }) }
    fn alpha(&mut self, a: f64) { let k = (a.clamp(0.0, 1.0) * 1000.0).round() as u32; self.gs.insert(k, ()); let s = format!("/A{k} gs\n"); self.o().push_str(&s) }
    pub fn fill(&mut self, p: &Path, f: &Fill, even: bool) {
        if p.0.is_empty() { return } match f {
            Fill::None => {}
            Fill::Solid(i) => { if i.a <= 0.0 { return } if i.a < 1.0 { self.save(); self.alpha(i.a) } let s = format!("{} rg\n", rgb(i.c)); self.o().push_str(&s); self.put(p); self.o().push_str(if even { "f*\n" } else { "f\n" }); if i.a < 1.0 { self.restore() } }
            Fill::Grad { ang, round, stops } => { let Some(first) = stops.first() else { return }; if stops.len() < 2 { return self.fill(p, &Fill::Solid(first.1), even) } let b = p.bounds(); let (w, h) = (b[2] - b[0], b[3] - b[1]);
                let mut f = String::new(); let mut bounds = String::new(); let mut enc = String::new(); let mut st = stops.clone(); if st[0].0 > 0.0 { st.insert(0, (0.0, st[0].1)) } if st[st.len() - 1].0 < 1.0 { st.push((1.0, st[st.len() - 1].1)) }
                for k in 1..st.len() { let _ = write!(f, "<</FunctionType 2/Domain[0 1]/C0[{}]/C1[{}]/N 1>>", rgb(st[k - 1].1.c), rgb(st[k].1.c)); enc += "0 1 "; if k + 1 < st.len() { let _ = write!(bounds, "{} ", n(st[k].0.clamp(0.0, 1.0))); } }
                let func = format!("<</FunctionType 3/Domain[0 1]/Functions[{f}]/Bounds[{bounds}]/Encode[{enc}]>>");
                let sh = if let Some((cx, cy)) = round { let (x, y) = (b[0] + w * cx, b[1] + h * cy); let r = [(b[0], b[1]), (b[2], b[1]), (b[0], b[3]), (b[2], b[3])].iter().map(|q| (q.0 - x).hypot(q.1 - y)).fold(0.0, f64::max); format!("<</ShadingType 3/ColorSpace/DeviceRGB/Coords[{} {} 0 {} {} {}]/Extend[true true]/Function {func}>>", n(x), n(y), n(x), n(y), n(r)) }
                    else { let (s, c) = ang.to_radians().sin_cos(); let l = (w * c).abs() + (h * s).abs(); let (cx, cy) = ((b[0] + b[2]) / 2.0, (b[1] + b[3]) / 2.0); format!("<</ShadingType 2/ColorSpace/DeviceRGB/Coords[{} {} {} {}]/Extend[true true]/Function {func}>>", n(cx - c * l / 2.0), n(cy - s * l / 2.0), n(cx + c * l / 2.0), n(cy + s * l / 2.0)) };
                let id = self.pdf.add(sh); self.shades.push(id); self.save(); let a = stops.iter().map(|s| s.1.a).sum::<f64>() / stops.len() as f64; if a < 0.995 { self.alpha(a) } self.clip(p, even); let s = format!("/S{id} sh\n"); self.o().push_str(&s); self.restore() }
            Fill::Pic { id, a, tile, crop } => { let b = p.bounds(); self.save(); if *a < 1.0 { self.alpha(*a) } self.clip(p, even); match tile { Some((tw, th)) if *tw > 1.0 && *th > 1.0 => { let mut y = b[1]; let mut k = 0; while y < b[3] && k < 4000 { let mut x = b[0]; while x < b[2] && k < 4000 { self.draw(*id, [x, y, x + tw, y + th]); x += tw; k += 1 } y += th } }
                _ => { let (w, h) = (b[2] - b[0], b[3] - b[1]); let (kw, kh) = ((1.0 - crop[0] - crop[2]).max(0.01), (1.0 - crop[1] - crop[3]).max(0.01)); let (fw, fh) = (w / kw, h / kh); let (x, y) = (b[0] - fw * crop[0], b[1] - fh * crop[1]); self.draw(*id, [x, y, x + fw, y + fh]) } } self.restore() }
        }
    }
    pub fn stroke(&mut self, p: &Path, s: &Stroke) { if p.0.is_empty() || s.ink.a <= 0.0 { return } self.save(); if s.ink.a < 1.0 { self.alpha(s.ink.a) } let d: String = s.dash.iter().map(|v| n(v * s.w.max(0.5)) + " ").collect(); let t = format!("{} RG {} w {} J {} j [{d}] 0 d\n", rgb(s.ink.c), n(s.w), s.cap, s.join); self.o().push_str(&t); self.put(p); self.o().push_str("S\n"); self.restore() }
    /// Строка одним шрифтом; `y` — базовая линия, `sp` — добавка между буквами.
    #[allow(clippy::too_many_arguments)]
    pub fn text(&mut self, f: usize, size: f64, x: f64, y: f64, s: &str, c: Ink, sp: f64, wide: f64) {
        if s.trim().is_empty() || c.a <= 0.0 { return } let fc = get(f); let mut h = String::with_capacity(s.len() * 4); let u = self.used.entry(f).or_default();
        for ch in s.chars() { let g = glyph(f, ch).unwrap_or((0, if ch == ' ' || ch == '\u{a0}' { 0.25 } else { 0.5 })); u.entry(g.0).or_insert_with(|| (ch.to_string(), g.1)); let _ = write!(h, "{:04X}", g.0); }
        self.glyphs(f, fc, size, x, y, &h, c, sp, wide)
    }
    /// Один знак по номеру глифа: нужен формулам для вытянутых скобок.
    pub fn sign(&mut self, f: usize, size: f64, x: f64, y: f64, g: u16, ch: char, c: Ink) { let a = advance(f, g); self.used.entry(f).or_default().entry(g).or_insert_with(|| (ch.to_string(), a)); self.glyphs(f, get(f), size, x, y, &format!("{g:04X}"), c, 0.0, 1.0) }
    #[allow(clippy::too_many_arguments)]
    fn glyphs(&mut self, f: usize, fc: &Face, size: f64, x: f64, y: f64, h: &str, c: Ink, sp: f64, wide: f64) {
        let q = c.a < 1.0 || fc.fat; if q { self.save(); if c.a < 1.0 { self.alpha(c.a) } }
        let mut s = format!("BT {} rg ", rgb(c.c)); if fc.fat { let _ = write!(s, "{} RG {} w 2 Tr ", rgb(c.c), n(size * 0.028)); } if sp != 0.0 { let _ = write!(s, "{} Tc ", n(sp)); }
        let _ = write!(s, "/F{f} {} Tf {} 0 {} -1 {} {} Tm <{h}> Tj", n(size), n(wide), if fc.lean { "0.21" } else { "0" }, n(x), n(y)); if sp != 0.0 { s += " 0 Tc" } s += " ET\n"; self.o().push_str(&s); if q { self.restore() }
    }
    /// Регистрирует картинку. Возвращает номер, который понимают `draw` и заливка.
    pub fn picture(&mut self, data: &[u8]) -> Option<usize> {
        let k = hash(data); if let Some(v) = self.pics.get(&k) { return *v }
        let got = if crate::emf::is(data) { crate::emf::read(data).map(|p| { self.tag += 1; let id = 1_000_000 + self.tag as usize; let (w, h) = (p.w, p.h); self.dim.insert(id, ((w * 10.0) as u32, (h * 10.0) as u32)); self.forms.insert(id as u64, Some((p, w, h))); id }) }
            else if data.iter().take(400).any(|c| *c == b'<') && String::from_utf8_lossy(&data[..data.len().min(400)]).contains("<svg") { None }
            else { let d = image::ImageReader::new(std::io::Cursor::new(data)).with_guessed_format().ok().and_then(|r| r.into_dimensions().ok()); let id = self.pdf.image(data); if let (Some(i), Some(d)) = (id, d) { self.dim.insert(i, d); } id };
        self.pics.insert(k, got); got
    }
    pub fn size(&self, id: usize) -> (f64, f64) { self.dim.get(&id).map_or((1.0, 1.0), |d| (d.0 as f64, d.1 as f64)) }
    pub fn draw(&mut self, id: usize, r: [f64; 4]) {
        if id > 1_000_000 { let Some(Some((p, w, h))) = self.forms.remove(&(id as u64)) else { return }; self.save(); self.matrix(&[(r[2] - r[0]) / w, 0.0, 0.0, (r[3] - r[1]) / h, r[0], r[1]]); crate::emf::draw(self, &p); self.restore(); self.forms.insert(id as u64, Some((p, w, h))); return }
        let s = format!("q {} 0 0 {} {} {} cm /I{id} Do Q\n", n(r[2] - r[0]), n(r[1] - r[3]), n(r[0]), n(r[3])); self.o().push_str(&s)
    }
    pub fn fade(&mut self, a: f64) { self.alpha(a) }
    pub fn link(&mut self, r: [f64; 4], to: To) { let m = *self.ctm.last().unwrap(); let q = [at(&m, r[0], r[1]), at(&m, r[2], r[1]), at(&m, r[0], r[3]), at(&m, r[2], r[3])]; let b = q.iter().fold([1e9, 1e9, -1e9, -1e9f64], |a, p| [a[0].min(p.0), a[1].min(p.1), a[2].max(p.0), a[3].max(p.1)]); self.pages.last_mut().unwrap().links.push((b, to)) }
    pub fn mark(&mut self, title: &str, level: u32, y: f64) { let t: String = title.split_whitespace().collect::<Vec<_>>().join(" "); if !t.is_empty() { let p = self.pages.len() - 1; self.marks.push((t.chars().take(160).collect(), p, level, y)) } }
    /// Дописывает на готовую страницу: колонтитулы узнают число страниц только в конце.
    pub fn on<T>(&mut self, k: usize, f: impl FnOnce(&mut Canvas) -> T) -> T { let last = self.pages.len() - 1; self.pages.swap(k, last); self.ctm = vec![ID]; let r = f(self); let last = self.pages.len() - 1; self.pages.swap(k, last); r }
    pub fn finish(mut self) -> Vec<u8> {
        let tx = |s: &str| format!("<FEFF{}>", s.encode_utf16().map(|u| format!("{u:04X}")).collect::<String>()); let mut fonts = String::new(); let mut used: Vec<_> = std::mem::take(&mut self.used).into_iter().collect(); used.sort_by_key(|u| u.0);
        for (f, u) in used { let id = embed(&mut self.pdf, get(f), &u); let _ = write!(fonts, "/F{f} {id} 0 R"); }
        let gs: String = self.gs.keys().map(|k| format!("/A{k}<</ca {0}/CA {0}>>", n(*k as f64 / 1000.0))).collect(); let sh: String = self.shades.iter().map(|k| format!("/S{k} {k} 0 R")).collect(); let im: String = self.pics.values().flatten().filter(|k| **k < 1_000_000).map(|k| format!("/I{k} {k} 0 R")).collect();
        let res = self.pdf.add(format!("<</Font<<{fonts}>>/ExtGState<<{gs}>>/Shading<<{sh}>>/XObject<<{im}>>>>")); let root = self.pdf.add(""); let tree = self.pdf.add(""); let mut ids: Vec<usize> = vec![]; let hs: Vec<f64> = self.pages.iter().map(|p| p.h).collect();
        let base = self.pdf.len(); let mut need = 0; let mut at = vec![]; for p in &self.pages { at.push(base + need + 2); need += 2 }
        for (k, p) in std::mem::take(&mut self.pages).into_iter().enumerate() { let c = self.pdf.stream("", format!("1 0 0 -1 0 {} cm\n{}{}", n(p.h), p.low, p.x).as_bytes()); let mut a = String::new();
            for (r, to) in p.links { let act = match to { To::Url(u) => format!("/A<</S/URI/URI({})>>", u.replace('\\', "\\\\").replace('(', "\\(").replace(')', "\\)")), To::Page(q, y) if q < at.len() => format!("/Dest[{} 0 R/XYZ null {} null]", at[q], n(hs[q] - y)), To::Name(s) => match self.names.get(&s) { Some((q, y)) if *q < at.len() => format!("/Dest[{} 0 R/XYZ null {} null]", at[*q], n(hs[*q] - y)), _ => continue }, _ => continue }; let _ = write!(a, "<</Type/Annot/Subtype/Link/Border[0 0 0]/Rect[{} {} {} {}]{act}>>", n(r[0]), n(p.h - r[3]), n(r[2]), n(p.h - r[1])); }
            let id = self.pdf.add(format!("<</Type/Page/Parent {tree} 0 R/MediaBox[0 0 {} {}]/Resources {res} 0 R/Contents {c} 0 R{}>>", n(p.w), n(p.h), if a.is_empty() { String::new() } else { format!("/Annots[{a}]") })); debug_assert_eq!(id, at[k]); ids.push(id) }
        // Закладки: каждая знает родителя, соседей и детей.
        let mut out = String::new(); if !self.marks.is_empty() { let m = std::mem::take(&mut self.marks); let top = self.pdf.add(""); let first = self.pdf.len() + 1; let mut par = vec![0usize; m.len()]; let mut st: Vec<usize> = vec![]; for (i, x) in m.iter().enumerate() { while st.last().is_some_and(|j| m[*j].2 >= x.2) { st.pop(); } par[i] = st.last().map_or(0, |j| j + 1); st.push(i) }
            for (i, x) in m.iter().enumerate() { let kids: Vec<usize> = (0..m.len()).filter(|j| par[*j] == i + 1).collect(); let prev = (0..i).rev().find(|j| par[*j] == par[i]); let next = (i + 1..m.len()).find(|j| par[*j] == par[i]); let mut s = format!("<</Title {}/Parent {} 0 R/Dest[{} 0 R/XYZ null {} null]", tx(&x.0), if par[i] == 0 { top } else { first + par[i] - 1 }, ids[x.1], n(hs[x.1] - x.3)); if let Some(p) = prev { let _ = write!(s, "/Prev {} 0 R", first + p); } if let Some(p) = next { let _ = write!(s, "/Next {} 0 R", first + p); } if let (Some(a), Some(z)) = (kids.first(), kids.last()) { let _ = write!(s, "/First {} 0 R/Last {} 0 R/Count {}", first + a, first + z, kids.len()); } self.pdf.add(s + ">>"); }
            let tops: Vec<usize> = (0..m.len()).filter(|j| par[*j] == 0).collect(); self.pdf.set(top, format!("<</Type/Outlines/First {} 0 R/Last {} 0 R/Count {}>>", first + tops[0], first + tops[tops.len() - 1], tops.len())); out = format!("/Outlines {top} 0 R") }
        self.pdf.set(tree, format!("<</Type/Pages/Count {}/Kids[{}]>>", ids.len(), ids.iter().map(|i| format!("{i} 0 R ")).collect::<String>())); self.pdf.set(root, format!("<</Type/Catalog/Pages {tree} 0 R{out}>>")); self.pdf.finish(root)
    }
}
fn fine(v: f64) -> String { let mut s = format!("{:.6}", v); let l = s.trim_end_matches('0').trim_end_matches('.').len(); s.truncate(l); if s == "-0" || s.is_empty() { "0".into() } else { s } }

/// Оставляет в шрифте только нужные знаки: номера глифов прежние, остальные пустые.
fn subset(f: &Face, used: &BTreeMap<u16, (String, f64)>) -> Option<Vec<u8>> {
    let r = f.t.raw_face(); let tab = |t: &[u8; 4]| r.table(ttf_parser::Tag::from_bytes(t)); let (head, loca, glyf) = (tab(b"head")?, tab(b"loca")?, tab(b"glyf")?); let long = head.get(51)? & 1 == 1; let ng = f.t.number_of_glyphs() as usize;
    let off = |i: usize| -> Option<usize> { if long { Some(u32::from_be_bytes(loca.get(i * 4..i * 4 + 4)?.try_into().ok()?) as usize) } else { Some(u16::from_be_bytes(loca.get(i * 2..i * 2 + 2)?.try_into().ok()?) as usize * 2) } };
    let mut need: std::collections::BTreeSet<u16> = used.keys().copied().collect(); need.insert(0); let mut todo: Vec<u16> = need.iter().copied().collect();
    while let Some(g) = todo.pop() { let (a, b) = (off(g as usize)?, off(g as usize + 1)?); let Some(d) = glyf.get(a..b) else { continue }; if d.len() < 10 || i16::from_be_bytes([d[0], d[1]]) >= 0 { continue } let mut p = 10; loop { let fl = u16::from_be_bytes(d.get(p..p + 2)?.try_into().ok()?); let c = u16::from_be_bytes(d.get(p + 2..p + 4)?.try_into().ok()?); if need.insert(c) { todo.push(c) } p += 4 + if fl & 1 != 0 { 4 } else { 2 } + if fl & 8 != 0 { 2 } else if fl & 0x40 != 0 { 4 } else if fl & 0x80 != 0 { 8 } else { 0 }; if fl & 0x20 == 0 { break } } }
    let (mut g2, mut l2) = (vec![], Vec::with_capacity(ng * 4 + 4)); for i in 0..ng { l2.extend((g2.len() as u32).to_be_bytes()); if need.contains(&(i as u16)) { if let (Some(a), Some(b)) = (off(i), off(i + 1)) { if let Some(d) = glyf.get(a..b) { g2.extend(d); while g2.len() % 4 != 0 { g2.push(0) } } } } } l2.extend((g2.len() as u32).to_be_bytes());
    let mut h2 = head.to_vec(); h2[50] = 0; h2[51] = 1; let mut tabs: Vec<([u8; 4], Vec<u8>)> = vec![]; for t in [b"cvt ", b"fpgm"] { if let Some(d) = tab(t) { tabs.push((*t, d.to_vec())) } } tabs.push((*b"glyf", g2)); tabs.push((*b"head", h2)); for t in [b"hhea", b"hmtx"] { tabs.push((*t, tab(t)?.to_vec())) } tabs.push((*b"loca", l2)); tabs.push((*b"maxp", tab(b"maxp")?.to_vec())); if let Some(d) = tab(b"prep") { tabs.push((*b"prep", d.to_vec())) }
    let k = tabs.len() as u16; let e = 15 - k.leading_zeros() as u16; let mut o = vec![0, 1, 0, 0]; for v in [k, 16 << e, e, k * 16 - (16 << e)] { o.extend(v.to_be_bytes()) } let mut p = 12 + 16 * k as u32; for (t, d) in &tabs { o.extend(t); o.extend([0; 4]); o.extend(p.to_be_bytes()); o.extend((d.len() as u32).to_be_bytes()); p += (d.len() as u32 + 3) & !3 } for (_, d) in &tabs { o.extend(d); while o.len() % 4 != 0 { o.push(0) } } Some(o)
}
fn embed(pdf: &mut crate::sheet::Pdf, f: &Face, used: &BTreeMap<u16, (String, f64)>) -> usize {
    let k = 1000.0 / f.upm; let bb = f.t.global_bounding_box();
    let (file, key, sub) = if f.cff { let cff = if f.single { f.raw.to_vec() } else { f.t.raw_face().table(ttf_parser::Tag::from_bytes(b"CFF ")).unwrap_or(&[]).to_vec() }; (pdf.stream(if f.single { "/Subtype/OpenType" } else { "/Subtype/CIDFontType0C" }, &cff), "FontFile3", "CIDFontType0") } else { let d = subset(f, used).unwrap_or_else(|| f.raw.to_vec()); (pdf.stream(&format!("/Length1 {}", d.len()), &d), "FontFile2", "CIDFontType2/CIDToGIDMap/Identity") };
    let name = f.t.names().into_iter().find(|n| n.name_id == 6).and_then(|n| n.to_string()).map(|s| s.chars().filter(|c| c.is_ascii_alphanumeric() || *c == '-').collect::<String>()).filter(|s| !s.is_empty()).unwrap_or("SpaceFont".into()); let name = format!("SPACEP+{name}");
    let desc = pdf.add(format!("<</Type/FontDescriptor/FontName/{name}/Flags 4/FontBBox[{:.0} {:.0} {:.0} {:.0}]/ItalicAngle {}/Ascent {:.0}/Descent {:.0}/CapHeight 700/StemV 80/{key} {file} 0 R>>", bb.x_min as f64 * k, bb.y_min as f64 * k, bb.x_max as f64 * k, bb.y_max as f64 * k, if f.t.is_italic() || f.lean { -12 } else { 0 }, f.asc * 1000.0, -f.desc * 1000.0));
    let w: String = used.iter().map(|(g, (_, a))| format!("{g}[{:.1}]", a * 1000.0)).collect(); let cid = pdf.add(format!("<</Type/Font/Subtype/{sub}/BaseFont/{name}/CIDSystemInfo<</Registry(Adobe)/Ordering(Identity)/Supplement 0>>/FontDescriptor {desc} 0 R/DW 500/W[{w}]>>"));
    let mut m = String::from("/CIDInit /ProcSet findresource begin 12 dict begin begincmap /CMapName /X def /CMapType 2 def 1 begincodespacerange <0000> <FFFF> endcodespacerange\n"); for ch in used.iter().collect::<Vec<_>>().chunks(100) { let _ = writeln!(m, "{} beginbfchar", ch.len()); for (g, (c, _)) in ch { let _ = writeln!(m, "<{g:04X}> <{}>", c.encode_utf16().map(|u| format!("{u:04X}")).collect::<String>()); } m += "endbfchar\n" } m += "endcmap end end";
    let tu = pdf.stream("", m.as_bytes()); pdf.add(format!("<</Type/Font/Subtype/Type0/BaseFont/{name}/Encoding/Identity-H/DescendantFonts[{cid} 0 R]/ToUnicode {tu} 0 R>>"))
}
