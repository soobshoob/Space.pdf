//! PDF в Word без самого Word. Страница разбирается на символы, линии и рисунки, из них собираются абзацы,
//! списки и настоящие таблицы. Формулы и чертежи вставляются картинками, остальное остаётся текстом.
use std::collections::HashMap;
use std::fmt::Write as _;
use std::io::Write as _;

pub type R4 = [f64; 4];
#[derive(Default)]
pub struct Raw { pub w: f64, pub h: f64, pub glyphs: Vec<Glyph>, pub styles: Vec<Style>, pub rules: Vec<Rule>, pub fills: Vec<Fill>, pub shapes: Vec<R4>, pub images: Vec<Image>, pub links: Vec<(R4, String)> }
#[derive(Clone, Debug)]
pub struct Glyph { pub c: char, pub r: R4, pub base: f64, pub size: f64, pub st: u16, pub hidden: bool, pub n: usize, pub turned: bool, pub real: bool, pub pic: usize, pub under: bool }
#[derive(Clone, Debug)]
pub struct Rule { pub r: R4, pub w: f64, pub c: String }
impl Rule {
    pub fn new(a: (f64, f64), b: (f64, f64), w: f64, c: &str) -> Rule { Rule { r: [a.0.min(b.0), a.1.min(b.1), a.0.max(b.0), a.1.max(b.1)], w, c: c.into() } }
    fn flat(&self) -> bool { self.r[2] - self.r[0] >= self.r[3] - self.r[1] }
    fn at(&self) -> f64 { if self.flat() { (self.r[1] + self.r[3]) / 2.0 } else { (self.r[0] + self.r[2]) / 2.0 } }
    fn span(&self) -> (f64, f64) { if self.flat() { (self.r[0], self.r[2]) } else { (self.r[1], self.r[3]) } }
}
#[derive(Clone, Debug)]
pub struct Fill { pub r: R4, pub c: String, pub n: usize, pub solid: bool }
pub struct Image { pub r: R4, pub jpeg: Option<Vec<u8>> }
#[derive(Clone, PartialEq, Debug)]
pub struct Style { pub font: String, pub b: bool, pub i: bool, pub c: String, pub math: bool }
impl Style {
    pub fn new(name: &str, flags: i32, weight: i32, slant: i32, c: String) -> Style {
        let n = name.split_once('+').filter(|p| p.0.len() == 6).map_or(name, |p| p.1); let low = n.to_lowercase();
        let (b, i) = (low.contains("bold") || low.contains("black") || low.contains("heavy") || weight >= 600 || low.ends_with("-bd"), low.contains("italic") || low.contains("oblique") || slant < -3);
        let i = i || low.starts_with("cmmi"); let math = low.contains("math") || ["cmmi", "cmsy", "cmex", "msam", "msbm"].iter().any(|k| low.starts_with(k));
        let mut stem = n.split(['-', ',']).next().unwrap_or(n).to_string();
        for t in ["PSMT", "PS", "MT"] { if stem.len() > t.len() + 2 { if let Some(s) = stem.strip_suffix(t) { stem = s.into(); break } } }
        let key = stem.replace(' ', "").to_lowercase();
        let known = [("timesnewroman", "Times New Roman"), ("times", "Times New Roman"), ("arial", "Arial"), ("helvetica", "Arial"), ("couriernew", "Courier New"), ("courier", "Courier New"), ("segoeui", "Segoe UI"), ("cambriamath", "Cambria Math"), ("arialnarrow", "Arial Narrow"), ("dejavusans", "DejaVu Sans"), ("notosans", "Noto Sans"), ("notoserif", "Noto Serif"), ("opensans", "Open Sans"), ("trebuchet", "Trebuchet MS"), ("comicsans", "Comic Sans MS"), ("symbol", "Symbol"), ("cmr", "Cambria")];
        let font = if let Some(k) = known.iter().find(|k| k.0 == key) { k.1.to_string() } else if math && low.starts_with("cm") { "Cambria Math".into() } else if key.starts_with("cmr") || key.starts_with("cmbx") || key.starts_with("cmti") || key.starts_with("lmroman") || key.starts_with("sfrm") { "Cambria".into() } else {
            // MyriadPro → Myriad Pro
            let ch: Vec<char> = stem.chars().collect(); let mut s = String::new();
            for (k, &c) in ch.iter().enumerate() { if k > 0 && c.is_uppercase() && ch[k - 1].is_lowercase() { s.push(' ') } s.push(c) } s
        };
        let font = if font.is_empty() || font.len() < 3 { if flags & 2 != 0 { "Times New Roman".into() } else { "Arial".into() } } else { font };
        Style { font, b, i, c, math }
    }
}

const NONE: usize = usize::MAX;
fn w(r: &R4) -> f64 { r[2] - r[0] }
fn h(r: &R4) -> f64 { r[3] - r[1] }
fn join(a: &R4, b: &R4) -> R4 { [a[0].min(b[0]), a[1].min(b[1]), a[2].max(b[2]), a[3].max(b[3])] }
fn mid(r: &R4) -> (f64, f64) { ((r[0] + r[2]) / 2.0, (r[1] + r[3]) / 2.0) }
fn holds(r: &R4, p: (f64, f64), m: f64) -> bool { p.0 >= r[0] - m && p.0 <= r[2] + m && p.1 >= r[1] - m && p.1 <= r[3] + m }
fn hits(a: &R4, b: &R4, m: f64) -> bool { a[0] <= b[2] + m && b[0] <= a[2] + m && a[1] <= b[3] + m && b[1] <= a[3] + m }
fn common(a: &R4, b: &R4) -> f64 { (a[2].min(b[2]) - a[0].max(b[0])).max(0.0) * (a[3].min(b[3]) - a[1].max(b[1])).max(0.0) }
fn area(r: &R4) -> f64 { w(r).max(0.0) * h(r).max(0.0) }

/// Что вставляется картинкой: готовый JPEG или кусок страницы, который ещё предстоит нарисовать.
struct Pic { r: R4, jpeg: Option<Vec<u8>>, back: bool }
/// Отрезок строки без больших пробелов.
#[derive(Clone)]
struct Seg { g: Vec<Glyph>, r: R4, base: f64, size: f64 }
impl Seg {
    fn text(&self) -> String { self.g.iter().map(|g| if g.pic != NONE { '\u{fffc}' } else { g.c }).collect() }
    fn has_pic(&self) -> bool { self.g.iter().any(|g| g.pic != NONE) }
    fn bold(&self, st: &[Style]) -> bool { self.g.iter().filter(|g| g.c != ' ').all(|g| g.pic == NONE && st[g.st as usize].b) }
}
#[derive(Clone)]
struct Line { segs: Vec<Seg>, r: R4, base: f64, size: f64 }
enum Item { Seg(Seg), Table(Table), Pic(usize, R4), Rule(Rule) }
impl Item { fn r(&self) -> R4 { match self { Item::Seg(s) => s.r, Item::Table(t) => t.r, Item::Pic(_, r) => *r, Item::Rule(r) => r.r } } }
struct Cell { col: usize, row: usize, cols: usize, rows: usize, r: R4, fill: Option<String>, edge: [Option<(f64, String)>; 4], body: Vec<Block> }
struct Table { r: R4, xs: Vec<f64>, ys: Vec<f64>, cells: Vec<Cell>, plain: bool }
struct Para { lines: Vec<Line>, r: R4, far: f64, left: f64, first: f64, right: f64, align: u8, pitch: f64, bullet: bool, shade: Option<String>, tabs: Vec<(f64, bool)> }
enum Block { Para(Para), Table(Table), Pic(usize, R4), Rule(Rule) }

struct Page { w: f64, h: f64, body: Vec<Item>, pics: Vec<Pic>, styles: Vec<Style>, fills: Vec<Fill>, links: Vec<(R4, String)>, /** правый край текста на листе */ edge: f64 }

fn is_bullet(c: char) -> bool { matches!(c, '•' | '◦' | '▪' | '■' | '●' | '○' | '–' | '‣' | '➢' | '✓' | '\u{f0b7}' | '\u{f0a7}' | '\u{f0d8}' | '\u{f0fc}' | '\u{f02d}' | '\u{2219}' | '\u{25e6}' | '\u{b7}' | '-') }
fn is_number(s: &str) -> bool { let s = s.trim(); let k = s.trim_end_matches(['.', ')']).trim_start_matches('('); s.len() <= 9 && !k.is_empty() && s != k && (k.split('.').all(|p| !p.is_empty() && p.len() < 4 && p.chars().all(|c| c.is_ascii_digit())) || k.chars().count() == 1 && k.chars().all(char::is_alphabetic)) || s.len() >= 3 && s.len() <= 8 && s.contains('.') && s.split('.').all(|p| !p.is_empty() && p.len() < 3 && p.chars().all(|c| c.is_ascii_digit())) }

/// Символы одной области → отрезки строк.
fn segments(mut gs: Vec<Glyph>, bars: &[Rule]) -> Vec<Seg> {
    let mut out: Vec<Seg> = vec![]; let mut cur: Vec<Glyph> = vec![];
    let close = |cur: &mut Vec<Glyph>, out: &mut Vec<Seg>| {
        while cur.last().is_some_and(|g| g.c == ' ' && g.pic == NONE) { cur.pop(); } let lead = cur.iter().take_while(|g| g.c == ' ' && g.pic == NONE).count(); cur.drain(..lead);
        if cur.is_empty() { return }
        // Размер и базовая линия строки берутся по большинству символов.
        let mut v: Vec<(i64, i64)> = cur.iter().filter(|g| g.c != ' ' && g.pic == NONE).map(|g| ((g.size * 10.0).round() as i64, (g.base * 4.0).round() as i64)).collect(); v.sort();
        let (size, base) = if v.is_empty() { (h(&cur[0].r), cur[0].r[3]) } else { let s = v[v.len() * 6 / 10].0; let mut b: Vec<i64> = v.iter().filter(|x| x.0 == s).map(|x| x.1).collect(); b.sort(); (s as f64 / 10.0, b[b.len() / 2] as f64 / 4.0) };
        let r = cur.iter().fold([1e9, 1e9, -1e9, -1e9], |a, g| join(&a, &g.r)); out.push(Seg { g: std::mem::take(cur), r, base, size });
    };
    // Картинка-формула внутри строки занимает место среди символов по своей левой границе.
    let pics: Vec<Glyph> = gs.iter().filter(|g| g.pic != NONE).cloned().collect(); gs.retain(|g| g.pic == NONE);
    for g in gs {
        if let Some(p) = cur.last() {
            let em = p.size.max(g.size).max(1.0); let gap = g.r[0] - p.r[2]; let (lo, hi) = (p.r[2].min(g.r[0]), p.r[2].max(g.r[0]));
            let same = (g.base - p.base).abs() < 0.32 * em || (g.size < 0.82 * em || p.size < 0.82 * em) && (g.base - p.base).abs() < 0.62 * em && g.r[1] < p.r[3] && p.r[1] < g.r[3];
            let wall = bars.iter().any(|b| { let (a, z) = b.span(); let x = b.at(); x > lo - 0.5 && x < hi + 0.5 && gap > 0.5 && a < g.base - em * 0.3 && z > g.base - em * 0.3 });
            let stop = p.c == ' ' && !p.real && gap > em * 0.9;
            if !same || gap > em * 1.15 || stop || gap < -em * 1.6 || wall { close(&mut cur, &mut out) }
        }
        if cur.is_empty() && g.c == ' ' { continue }
        // Некоторые программы не пишут пробелы, а просто сдвигают следующее слово.
        if let Some(p) = cur.last() { let gap = g.r[0] - p.r[2]; if g.c != ' ' && p.c != ' ' && gap > p.size.max(g.size) * 0.17 { let mut s = p.clone(); s.c = ' '; s.r = [p.r[2], p.r[1], g.r[0], p.r[3]]; cur.push(s) } }
        cur.push(g);
    }
    close(&mut cur, &mut out);
    // Знаки, нарисованные отдельно (другим шрифтом или позже остальных), возвращаются на своё место в строке.
    let mut k = 0; out.sort_by(|a, b| a.base.total_cmp(&b.base));
    while k < out.len() { let mut j = k + 1; while j < out.len() {
        let (a, b) = (&out[k], &out[j]); if b.base - a.base > 1.2 { break } let em = a.size.max(b.size); let gap = a.r[0].max(b.r[0]) - a.r[2].min(b.r[2]);
        let wall = gap > 0.5 && bars.iter().any(|q| { let (u, z) = q.span(); let x = q.at(); x > a.r[2].min(b.r[2]) - 0.5 && x < a.r[0].max(b.r[0]) + 0.5 && u < a.base - em * 0.3 && z > a.base - em * 0.3 });
        if gap > em * 0.9 || wall || (b.base - a.base).abs() > em * 0.1 { j += 1; continue }
        let b = out.remove(j); let a = &mut out[k]; a.r = join(&a.r, &b.r); a.size = a.size.max(b.size); a.g.extend(b.g); a.g.retain(|g| g.c != ' ' || g.real); a.g.sort_by(|p, q| p.r[0].total_cmp(&q.r[0]));
        let mut v: Vec<Glyph> = vec![]; for g in a.g.drain(..) { if let Some(p) = v.last() { if g.c == ' ' && p.c == ' ' { continue } if g.c != ' ' && p.c != ' ' && g.r[0] - p.r[2] > em * 0.17 { let mut s = p.clone(); s.c = ' '; s.r = [p.r[2], p.r[1], g.r[0], p.r[3]]; v.push(s) } } v.push(g) } a.g = v; j = k + 1;
    } k += 1 }
    for p in pics {
        let near = out.iter_mut().filter(|s| s.r[1] < p.r[3] && s.r[3] > p.r[1] && s.base > p.r[1] && s.base < p.r[3] + 2.0 && p.r[0] - s.r[2] < s.size * 1.3 && s.r[0] - p.r[2] < s.size * 1.3).max_by(|a, b| common(&a.r, &p.r).total_cmp(&common(&b.r, &p.r)));
        match near { Some(s) => { let k = s.g.iter().position(|g| g.r[0] >= p.r[0]).unwrap_or(s.g.len()); s.r = join(&s.r, &p.r); s.g.insert(k, p) } None => out.push(Seg { r: p.r, base: p.r[3], size: h(&p.r), g: vec![p] }) }
    }
    // Куски одной строки, разрезанные картинкой, склеиваются обратно.
    out.sort_by(|a, b| a.r[0].total_cmp(&b.r[0])); let mut k = 0;
    while k < out.len() { let mut j = k + 1; while j < out.len() { let (a, b) = (&out[k], &out[j]); let gap = b.r[0] - a.r[2]; let em = a.size.min(b.size);
        if (a.has_pic() || b.has_pic()) && gap > -1.0 && gap < em * 1.15 && ((a.base - b.base).abs() < 1.0) { let b = out.remove(j); let a = &mut out[k]; a.r = join(&a.r, &b.r); if gap > em * 0.18 { let mut s = b.g[0].clone(); s.c = ' '; s.pic = NONE; s.size = em; s.base = a.base; s.r = [b.r[0] - gap, b.r[1], b.r[0], b.r[3]]; a.g.push(s) } a.g.extend(b.g); j = k + 1; } else { j += 1 } } k += 1 }
    out
}

/// Сетки таблиц из линий.
fn grids(rules: &[Rule]) -> Vec<(Vec<usize>, Vec<f64>, Vec<f64>)> {
    let n = rules.len(); if !(3..=6000).contains(&n) { return vec![] }
    let mut id: Vec<usize> = (0..n).collect(); fn root(id: &mut [usize], mut a: usize) -> usize { while id[a] != a { id[a] = id[id[a]]; a = id[a] } a }
    let mut ord: Vec<usize> = (0..n).collect(); ord.sort_by(|a, b| rules[*a].r[1].total_cmp(&rules[*b].r[1])); let tall = ord.iter().map(|&i| h(&rules[i].r)).fold(0.0, f64::max);
    for (k, &a) in ord.iter().enumerate() { for &b in &ord[k + 1..] { if rules[b].r[1] > rules[a].r[3] + 2.5 { break } if hits(&rules[a].r, &rules[b].r, 2.2) { let (x, y) = (root(&mut id, a), root(&mut id, b)); id[x] = y } } } let _ = tall;
    let mut m: HashMap<usize, Vec<usize>> = HashMap::new(); for i in 0..n { let r = root(&mut id, i); m.entry(r).or_default().push(i) }
    let uniq = |mut v: Vec<f64>| { v.sort_by(f64::total_cmp); let mut o: Vec<Vec<f64>> = vec![]; for x in v { match o.last_mut() { Some(l) if x - l[l.len() - 1] < 2.6 => l.push(x), _ => o.push(vec![x]) } } o.into_iter().map(|l| l.iter().sum::<f64>() / l.len() as f64).collect::<Vec<f64>>() };
    let mut out: Vec<_> = m.into_values().filter_map(|v| {
        let (mut xs, mut ys) = (vec![], vec![]); let bb = v.iter().fold([1e9, 1e9, -1e9, -1e9], |a, &i| join(&a, &rules[i].r));
        for &i in &v { if rules[i].flat() { ys.push(rules[i].at()) } else { xs.push(rules[i].at()) } }
        let inner = xs.len(); xs.extend([bb[0], bb[2]]); ys.extend([bb[1], bb[3]]); let (xs, ys) = (uniq(xs), uniq(ys));
        (inner >= 1 && xs.len() >= 2 && ys.len() >= 2 && (xs.len() - 1) * (ys.len() - 1) >= 2 && xs.len() < 64 && w(&bb) > 40.0 && h(&bb) > 12.0).then_some((v, xs, ys))
    }).collect();
    out.sort_by(|a, b| a.2[0].total_cmp(&b.2[0])); out
}

fn table(rules: &[Rule], set: &[usize], xs: Vec<f64>, ys: Vec<f64>, gs: &mut Vec<Glyph>, raw: &Page, imgs: &mut Vec<(usize, R4)>) -> Table {
    let (nc, nr) = (xs.len() - 1, ys.len() - 1);
    let edge = |flat: bool, at: f64, a: f64, b: f64| -> Option<(f64, String)> {
        let mut got = 0.0; let mut best: Option<(f64, String)> = None;
        for &i in set { let r = &rules[i]; if r.flat() != flat || (r.at() - at).abs() > 2.6 { continue } let (p, q) = r.span(); let c = q.min(b) - p.max(a); if c > 0.0 { got += c; if best.as_ref().is_none_or(|x| c > 1.0 && r.w > x.0) { best = Some((r.w, r.c.clone())) } } }
        (got > (b - a) * 0.6).then_some(best).flatten()
    };
    let mut id: Vec<usize> = (0..nc * nr).collect(); fn root(id: &[usize], mut a: usize) -> usize { while id[a] != a { a = id[a] } a }
    for r in 0..nr { for c in 0..nc { let k = r * nc + c;
        if c + 1 < nc && edge(false, xs[c + 1], ys[r], ys[r + 1]).is_none() { let (a, b) = (root(&id, k), root(&id, k + 1)); id[a.max(b)] = a.min(b) }
        if r + 1 < nr && edge(true, ys[r + 1], xs[c], xs[c + 1]).is_none() { let (a, b) = (root(&id, k), root(&id, k + nc)); id[a.max(b)] = a.min(b) } } }
    let mut m: std::collections::BTreeMap<usize, Vec<usize>> = Default::default(); for k in 0..nc * nr { m.entry(root(&id, k)).or_default().push(k) }
    let mut boxes = vec![];
    for v in m.into_values() { let (c0, c1) = (v.iter().map(|k| k % nc).min().unwrap(), v.iter().map(|k| k % nc).max().unwrap()); let (r0, r1) = (v.iter().map(|k| k / nc).min().unwrap(), v.iter().map(|k| k / nc).max().unwrap());
        if (c1 - c0 + 1) * (r1 - r0 + 1) == v.len() { boxes.push((c0, r0, c1 - c0 + 1, r1 - r0 + 1)) } else { boxes.extend(v.iter().map(|k| (k % nc, k / nc, 1, 1))) } }
    boxes.sort_by_key(|b| (b.1, b.0));
    let bars: Vec<Rule> = vec![];
    let cells = boxes.into_iter().map(|(c, r, cs, rs)| {
        let b = [xs[c], ys[r], xs[c + cs], ys[r + rs]]; let (inside, rest): (Vec<_>, Vec<_>) = std::mem::take(gs).into_iter().partition(|g| holds(&b, mid(&g.r), 0.0)); *gs = rest;
        let (pin, pout): (Vec<_>, Vec<_>) = std::mem::take(imgs).into_iter().partition(|p| holds(&b, mid(&p.1), 0.0)); *imgs = pout;
        let fill = raw.fills.iter().filter(|f| holds(&f.r, mid(&b), 0.0) && common(&f.r, &b) > area(&b) * 0.6).max_by_key(|f| f.n).map(|f| f.c.clone()).filter(|c| c != "FFFFFF");
        let mut items: Vec<Item> = segments(inside, &bars).into_iter().map(Item::Seg).collect(); items.extend(pin.into_iter().map(|p| Item::Pic(p.0, p.1)));
        let body = flow(items, b[0], b[2], raw, 1);
        Cell { col: c, row: r, cols: cs, rows: rs, fill, edge: [edge(true, b[1], b[0], b[2]), edge(false, b[0], b[1], b[3]), edge(true, b[3], b[0], b[2]), edge(false, b[2], b[1], b[3])], r: b, body }
    }).collect();
    Table { r: [xs[0], ys[0], xs[nc], ys[nr]], xs, ys, cells, plain: false }
}

/// Раскладывает содержимое области сверху вниз; стоящее рядом превращается в столбцы.
fn flow(mut items: Vec<Item>, x0: f64, x1: f64, pg: &Page, deep: u32) -> Vec<Block> {
    if items.is_empty() { return vec![] }
    items.sort_by(|a, b| a.r()[1].total_cmp(&b.r()[1]).then(a.r()[0].total_cmp(&b.r()[0])));
    // Полосы: всё, что пересекается по высоте.
    let trim = |i: &Item| { let r = i.r(); match i { Item::Seg(s) if !s.has_pic() => (s.base - s.size * 0.55, s.base), _ => (r[1], r[3].max(r[1] + 0.5)) } };
    let mut bands: Vec<(f64, f64, Vec<Item>)> = vec![]; items.sort_by(|a, b| trim(a).0.total_cmp(&trim(b).0));
    for it in items { let (a, b) = trim(&it); match bands.last_mut() { Some(l) if a < l.1 - 0.4 => { l.1 = l.1.max(b); l.2.push(it) } _ => bands.push((a, b, vec![it])) } }
    for b in &mut bands { b.2.sort_by(|a, b| a.r()[0].total_cmp(&b.r()[0])) }
    // Просвет сквозь несколько полос подряд — граница столбцов.
    let width = x1 - x0; let mut out: Vec<Block> = vec![]; let mut run: Vec<Line> = vec![]; let mut k = 0;
    let gap_of = |b: &[(f64, f64, Vec<Item>)], from: usize| -> Option<(f64, usize)> {
        if deep > 5 { return None } let mut best = None;
        let first = &b[from]; let mut edge = first.2[0].r()[2]; let mut cand = vec![];
        for i in &first.2[1..] { if i.r()[0] - edge > 9.0 { cand.push((edge, i.r()[0])) } edge = edge.max(i.r()[2]) }
        for (mut a, mut z) in cand {
            let mut to = from; let (mut left, mut right) = (vec![], vec![]);
            while to < b.len() {
                let (mut na, mut nz) = (a, z); for i in &b[to].2 { let r = i.r(); if r[0] < (a + z) / 2.0 { na = na.max(r[2]) } else { nz = nz.min(r[0]) } }
                if nz - na < 9.0 { break } a = na; z = nz; to += 1;
            }
            for x in &b[from..to] { for i in &x.2 { if let Item::Seg(s) = i { if s.r[0] < z - 1.0 { left.push(s) } else { right.push(s) } } } }
            let prose = |v: &[&Seg]| { let r = v.iter().fold([1e9, 1e9, -1e9, -1e9], |a, s| join(&a, &s.r)); v.len() >= 3 && v.iter().map(|s| s.g.len()).sum::<usize>() / v.len() >= 14 && v.iter().filter(|s| w(&s.r) > w(&r) * 0.55).count() * 2 > v.len() };
            let block = b[from..to].iter().any(|x| x.2.iter().any(|i| !matches!(i, Item::Seg(_)) && h(&i.r()) > 24.0)) || left.iter().chain(&right).any(|s| s.has_pic() && h(&s.r) > 40.0);
            let good = if block { (to - from >= 2 || b[from].1 - b[from].0 > 24.0) && (left.len() >= 2 || right.len() >= 2 || left.is_empty() && right.is_empty()) } else { to - from >= 3 && prose(&left) && prose(&right) };
            if good && best.is_none_or(|x: (f64, usize)| to > x.1) { best = Some(((a + z) / 2.0, to)) }
        }
        best
    };
    let rows_of = |b: &[(f64, f64, Vec<Item>)], from: usize| -> Option<(Vec<f64>, usize)> { // таблица без линий: одинаковые просветы
        let ok = |x: &(f64, f64, Vec<Item>)| x.2.len() >= 3 && x.2.iter().all(|i| matches!(i, Item::Seg(_))); if !ok(&b[from]) { return None }
        let mut cuts: Vec<(f64, f64)> = b[from].2.windows(2).map(|p| (p[0].r()[2], p[1].r()[0])).collect(); let mut to = from + 1;
        while to < b.len() && b[to].0 - b[to - 1].1 < 26.0 && b[to].2.iter().all(|i| matches!(i, Item::Seg(_))) && b[to].2.len() * 2 > cuts.len() {
            let next: Vec<(f64, f64)> = cuts.iter().map(|c| { let m = (c.0 + c.1) / 2.0; let mut n = *c; for i in &b[to].2 { let r = i.r(); if r[0] < m && r[2] > m { return (1.0, 0.0) } if mid(&r).0 < m { n.0 = n.0.max(r[2]) } else { n.1 = n.1.min(r[0]) } } n }).collect();
            if next.iter().any(|c| c.1 - c.0 < 3.0) { break } cuts = next; to += 1;
        }
        (to - from >= 3).then(|| (cuts.iter().map(|c| (c.0 + c.1) / 2.0).collect(), to))
    };
    let mut bands: Vec<_> = bands.into_iter().map(Some).collect(); let n = bands.len();
    while k < n {
        let all: Vec<(f64, f64, Vec<Item>)> = bands[k..].iter_mut().map(|b| b.take().unwrap()).collect();
        if all[0].2.len() > 1 {
            if let Some((xs, to)) = rows_of(&all, 0).filter(|_| deep < 4) {
                flush(&mut run, &mut out, x0, x1, pg); let mut xx = vec![x0]; xx.extend(xs); xx.push(x1); let mut ys = vec![]; let mut cells = vec![]; let (mut it, mut rest) = (all.into_iter(), vec![]);
                let rows: Vec<_> = it.by_ref().take(to).collect(); rest.extend(it); let top = |b: &(f64, f64, Vec<Item>)| b.2.iter().map(|i| i.r()[1]).fold(1e9, f64::min); let last = rows[to - 1].2.iter().map(|i| i.r()[3]).fold(0.0, f64::max);
                for (j, b) in rows.iter().enumerate() { ys.push(if j == 0 { top(b) } else { (top(b) + rows[j - 1].1) / 2.0 }) } ys.push(last);
                for (j, b) in rows.into_iter().enumerate() { let mut cols: Vec<Vec<Item>> = (1..xx.len()).map(|_| vec![]).collect(); for i in b.2 { let m = mid(&i.r()).0; let c = xx[1..xx.len() - 1].iter().filter(|x| **x < m).count(); cols[c].push(i) }
                    for (c, v) in cols.into_iter().enumerate() { let r = [xx[c], ys[j], xx[c + 1], ys[j + 1]]; cells.push(Cell { col: c, row: j, cols: 1, rows: 1, r, fill: None, edge: [None, None, None, None], body: flow(v, r[0], r[2], pg, deep + 1) }) } }
                out.push(Block::Table(Table { r: [x0, ys[0], x1, last], xs: xx, ys, cells, plain: true }));
                for (j, b) in rest.into_iter().enumerate() { bands[k + to + j] = Some(b) } k += to; continue;
            }
            if let Some((x, to)) = gap_of(&all, 0) {
                flush(&mut run, &mut out, x0, x1, pg); let (mut a, mut b) = (vec![], vec![]); let mut it = all.into_iter(); let (mut top, mut low) = (1e9f64, 0f64);
                for band in it.by_ref().take(to) { for i in band.2 { let r = i.r(); top = top.min(r[1]); low = low.max(r[3]); if mid(&r).0 < x { a.push(i) } else { b.push(i) } } }
                let cell = |c: usize, r: R4, v: Vec<Item>| Cell { col: c, row: 0, cols: 1, rows: 1, r, fill: None, edge: [None, None, None, None], body: flow(v, r[0], r[2], pg, deep + 1) };
                let right0 = b.iter().map(|i| i.r()[0]).fold(1e9, f64::min) - 0.5; let x = right0.max(x0 + 5.0);
                out.push(Block::Table(Table { r: [x0, top, x1, low], xs: vec![x0, x, x1], ys: vec![top, low], cells: vec![cell(0, [x0, top, x, low], a), cell(1, [x, top, x1, low], b)], plain: true }));
                for (j, b) in it.enumerate() { bands[k + to + j] = Some(b) } k += to; continue;
            }
        }
        let mut it = all.into_iter(); let band = it.next().unwrap(); for (j, b) in it.enumerate() { bands[k + 1 + j] = Some(b) } k += 1;
        let mut segs = vec![]; let mut other = vec![]; let lone = !band.2.iter().any(|i| matches!(i, Item::Seg(_)));
        for i in band.2 { match i { Item::Seg(s) => segs.push(s),
            // Маленькая картинка рядом со строкой стоит в самой строке.
            Item::Pic(p, r) if !lone && h(&r) < 40.0 => segs.push(Seg { r, base: r[3], size: 1.0, g: vec![Glyph { c: '\u{fffc}', r, base: r[3], size: 1.0, st: 0, hidden: false, n: 0, turned: false, real: true, pic: p, under: false }] }), i => other.push(i) } }
        if !segs.is_empty() {
            // Внутри полосы могут оказаться две близкие строки: сначала разделяются по базовой линии.
            segs.sort_by(|a, b| a.base.total_cmp(&b.base)); let mut rows: Vec<Vec<Seg>> = vec![];
            for s in segs { match rows.last_mut() { Some(l) if (s.base - l[0].base).abs() < s.size.min(l[0].size) * 0.45 || l[0].has_pic() && s.base < l[0].r[3] || s.has_pic() && s.r[1] < l[0].base => l.push(s), _ => rows.push(vec![s]) } }
            for mut v in rows { v.sort_by(|a, b| a.r[0].total_cmp(&b.r[0])); let r = v.iter().fold([1e9, 1e9, -1e9, -1e9], |a, s| join(&a, &s.r)); let m = v.iter().max_by_key(|s| s.g.len()).unwrap(); run.push(Line { r, base: m.base, size: m.size, segs: v }) }
        }
        if !other.is_empty() { flush(&mut run, &mut out, x0, x1, pg);
            for i in other { match i { Item::Table(t) => out.push(Block::Table(t)), Item::Pic(p, r) => out.push(Block::Pic(p, r)), Item::Rule(r) => out.push(Block::Rule(r)), _ => {} } } }
    }
    flush(&mut run, &mut out, x0, x1, pg); let _ = width; out
}

/// Строки → абзацы.
fn flush(run: &mut Vec<Line>, out: &mut Vec<Block>, x0: f64, x1: f64, pg: &Page) {
    let mut lines = std::mem::take(run); if lines.is_empty() { return } let (full, x1) = (x1, x1.min(pg.edge.max(x0 + 20.0)));
    let far = lines.iter().map(|l| l.r[2]).fold(0.0, f64::max).min(x1); let near = lines.iter().map(|l| l.r[0]).fold(1e9, f64::min);
    // Строка, растянутая по ширине, может распасться на куски: просвет между словами в ней не табуляция.
    let whole = |l: &Line| l.segs.len() == 1 && l.r[0] < near + 1.5 && l.r[2] > far - 1.5;
    for k in 0..lines.len() { let l = &lines[k]; let em = l.size; if l.segs.len() < 2 || l.r[2] < far - 1.5 || l.segs.windows(2).any(|s| s[1].r[0] - s[0].r[2] > em * 4.0) || !(k > 0 && whole(&lines[k - 1]) || lines.get(k + 1).is_some_and(whole)) { continue }
        let l = &mut lines[k]; let mut v = std::mem::take(&mut l.segs).into_iter(); let mut a = v.next().unwrap(); for b in v { let mut g = a.g.last().unwrap().clone(); g.c = ' '; g.pic = NONE; g.r = [a.r[2], a.r[1], b.r[0], a.r[3]]; a.g.push(g); a.r = join(&a.r, &b.r); a.g.extend(b.g) } l.segs = vec![a]; }
    let marked = |l: &Line| { let t = l.segs[0].text(); let mut c = t.chars(); let a = c.next().unwrap_or(' '); let word = t.split(' ').next().unwrap_or(""); (is_bullet(a) && (l.segs.len() > 1 && t.chars().count() == 1 || t.chars().nth(1) == Some(' '))) || is_number(word) && (l.segs.len() > 1 || t.contains(' ')) };
    let inner = |l: &Line| if l.segs.len() > 1 && marked(l) { l.segs[1].r[0] } else { let s = &l.segs[0]; if marked(l) { s.g.iter().skip_while(|g| g.c != ' ').find(|g| g.c != ' ').map_or(s.r[0], |g| g.r[0]) } else { s.r[0] } };
    let shade = |l: &Line| pg.fills.iter().filter(|f| f.c != "FFFFFF" && holds(&f.r, mid(&l.r), 0.0) && f.r[0] <= l.r[0] + 1.0 && f.r[2] >= l.r[2] - 1.0 && area(&f.r) < pg.w * pg.h * 0.7).max_by_key(|f| f.n).map(|f| f.c.clone());
    let centred = |l: &Line| [x1, full].iter().any(|z| { let (a, b) = (l.r[0] - x0, z - l.r[2]); a > (z - x0) * 0.06 && (a - b).abs() < 4.0 });
    let mut groups: Vec<Vec<Line>> = vec![];
    for (k, l) in lines.iter().enumerate() {
        let new = k == 0 || { let g = groups.last().unwrap(); let p = &lines[k - 1]; let step = l.base - p.base; let em = l.size.max(p.size);
            let usual = if g.len() > 1 { g[1].base - g[0].base } else { lines.get(k + 1).filter(|n| (n.size - l.size).abs() < 0.6).map_or(em * 1.5, |n| (n.base - l.base).max(em)).min(em * 2.3) };
            let word = l.segs[0].g.iter().take_while(|g| g.c != ' ').map(|g| w(&g.r)).sum::<f64>();
            let ends = p.segs.last().unwrap().text(); let full = far - p.r[2] < word + em * 0.6;
            let head = &g[0]; let base_x = if g.len() > 1 { g[1].r[0] } else { inner(head) };
            step > usual * 1.18 + 0.6 || step < em * 0.5 || (l.size - p.size).abs() > 0.7 || l.segs[0].bold(&pg.styles) != p.segs.last().unwrap().bold(&pg.styles) && !full || marked(l) || p.segs.len() > 1 && !marked(p) || l.segs.len() > 1
                || p.r[2] < far && !full && !(centred(l) && centred(p) && !ends.ends_with(['.', ':', '!', '?'])) || shade(l) != shade(p)
                || (l.r[0] - base_x).abs() > 2.5 && !(centred(l) && centred(p)) && !(g.len() == 1 && l.r[0] < head.r[0] && head.r[0] - l.r[0] < 60.0 && !marked(head)) && !(g.len() == 1 && marked(head) && l.r[0] <= inner(head) + 2.5)
                || l.segs[0].has_pic() && l.segs[0].g.len() == 1 || p.segs[0].has_pic() && p.segs[0].g.len() == 1 };
        if new { groups.push(vec![l.clone()]) } else { groups.last_mut().unwrap().push(l.clone()) }
    }
    for g in groups {
        let r = g.iter().fold([1e9, 1e9, -1e9, -1e9], |a, l| join(&a, &l.r)); let n = g.len(); let size = g[0].size; let f = &g[0]; let mk = marked(f);
        let left = if n > 1 { g[1..].iter().map(|l| l.r[0]).fold(1e9, f64::min) } else if mk { inner(f) } else { f.r[0] };
        let spread = |v: &dyn Fn(&Line) -> f64, m: usize| { let x: Vec<f64> = g[..m].iter().map(v).collect(); x.iter().cloned().fold(-1e9, f64::max) - x.iter().cloned().fold(1e9, f64::min) };
        let align = if mk { if n > 2 && spread(&|l| l.r[2], n - 1) < 1.6 { 3 } else { 0 } } else if n > 1 && spread(&|l| mid(&l.r).0, n) < 2.5 && spread(&|l| l.r[0], n) > 4.0 { 1 } else if n > 1 && spread(&|l| l.r[2], n) < 1.5 && spread(&|l| l.r[0], n) > 4.0 { 2 }
            else if n > 1 && spread(&|l| l.r[2], n - 1) < 1.6 && n > 2 { 3 } else if n == 1 && f.segs.len() == 1 && centred(f) { 1 } else if n == 1 && f.segs.len() == 1 && x1 - f.r[2] < 3.0 && f.r[0] - x0 > (x1 - x0) * 0.35 && f.r[0] - near > 12.0 { 2 } else { 0 };
        let pitch = if n > 1 { (g[n - 1].base - f.base) / (n - 1) as f64 } else { size * 1.2 };
        let t0 = f.segs[0].text(); let bullet = mk && t0.chars().next().is_some_and(is_bullet);
        let mut tabs = vec![]; for s in f.segs.iter().skip(if mk { 2 } else { 1 }) { let end = x1 - s.r[2] < 4.0 && s.g.len() < 14; tabs.push((if end { s.r[2] } else { s.r[0] }, end)) }
        let shade = shade(f);
        out.push(Block::Para(Para { left, first: f.r[0], right: r[2], align, pitch, bullet, shade, tabs, r, far, lines: g }));
    }
}

/// Разбор одной страницы.
fn page(raw: Raw) -> Page {
    let Raw { w: pw, h: ph, mut glyphs, styles, rules, mut fills, mut shapes, images, links } = raw;
    let mut pics: Vec<Pic> = vec![]; let full = |r: &R4| area(r) > pw * ph * 0.7;
    // Заплатка поверх строки (правка текста в программе) прячет то, что под ней.
    let cover: Vec<Fill> = fills.iter().filter(|f| f.solid).cloned().collect();
    glyphs.retain(|g| !cover.iter().any(|f| f.n > g.n && holds(&f.r, mid(&g.r), 0.0)) && mid(&g.r).0 > -2.0 && mid(&g.r).0 < pw + 2.0 && mid(&g.r).1 > -2.0 && mid(&g.r).1 < ph + 2.0);
    let scan = images.iter().any(|i| full(&i.r)) && glyphs.iter().filter(|g| g.hidden).count() * 2 > glyphs.len();
    if scan || !glyphs.iter().any(|g| g.c != ' ') && images.iter().any(|i| full(&i.r)) { // скан: страница целиком, картинкой
        pics.push(Pic { r: [0.0, 0.0, pw, ph], jpeg: None, back: false });
        return Page { w: pw, h: ph, body: vec![Item::Pic(0, [0.0, 0.0, pw, ph])], pics, styles, fills: vec![], links, edge: pw };
    }
    glyphs.retain(|g| !g.hidden);
    for g in glyphs.iter().filter(|g| g.turned) { shapes.push(g.r) } glyphs.retain(|g| !g.turned);
    fills.retain(|f| !full(&f.r));
    // Подчёркивание: тонкая линия сразу под буквами.
    let mut rules = rules; 
    rules.retain(|r| { if !r.flat() || w(&r.r) < 2.0 { return true } let hit: Vec<usize> = glyphs.iter().enumerate().filter(|(_, g)| r.at() - g.base > -0.3 && r.at() - g.base < g.size * 0.24 && mid(&g.r).0 > r.r[0] - 0.5 && mid(&g.r).0 < r.r[2] + 0.5).map(|x| x.0).collect();
        let cover: f64 = hit.iter().map(|&k| w(&glyphs[k].r)).sum(); let math = hit.iter().any(|&k| styles.get(glyphs[k].st as usize).is_some_and(|s| s.math)); if cover < w(&r.r) * 0.8 || math { return true } for k in hit { glyphs[k].under = true } false });
    let mut sets = grids(&rules);
    // Рисунки из кривых и заливок: соседние куски склеиваются по грубой сетке.
    let shaded = |f: &Fill, glyphs: &[Glyph]| f.c == "FFFFFF" || glyphs.iter().any(|g| g.c != ' ' && holds(&f.r, mid(&g.r), 0.0));
    let cell_fill = |f: &Fill| sets.iter().any(|(_, xs, ys)| holds(&[xs[0], ys[0], xs[xs.len() - 1], ys[ys.len() - 1]], mid(&f.r), 1.0));
    for f in &fills { if !shaded(f, &glyphs) && !cell_fill(f) { shapes.push(f.r) } }
    let (step, gw, gh) = (4.0, (pw / 4.0).ceil() as usize + 2, (ph / 4.0).ceil() as usize + 2); let mut map = vec![0u32; gw * gh];
    for s in &shapes { let c = |v: f64, m: usize| ((v / step).floor().max(0.0) as usize + 1).min(m - 1); for y in c(s[1], gh)..=c(s[3], gh) { for x in c(s[0], gw)..=c(s[2], gw) { map[y * gw + x] = 1 } } }
    let mut figs: Vec<R4> = vec![]; let mut stack = vec![];
    for k in 0..map.len() { if map[k] != 1 { continue } map[k] = 2; stack.push(k); let mut b = [1e9, 1e9, -1e9, -1e9];
        while let Some(q) = stack.pop() { let (x, y) = (q % gw, q / gw); b = join(&b, &[x as f64, y as f64, x as f64, y as f64]); for dy in -3i32..=3 { for dx in -3i32..=3 { let (nx, ny) = (x as i32 + dx, y as i32 + dy); if nx >= 0 && ny >= 0 && (nx as usize) < gw && (ny as usize) < gh { let j = ny as usize * gw + nx as usize; if map[j] == 1 { map[j] = 2; stack.push(j) } } } } }
        let area = [(b[0] - 1.0) * step - 1.0, (b[1] - 1.0) * step - 1.0, b[2] * step + 1.0, b[3] * step + 1.0];
        let tight = shapes.iter().filter(|s| holds(&area, mid(s), 0.0)).fold([1e9, 1e9, -1e9, -1e9], |a, s| join(&a, s)); if w(&tight).max(h(&tight)) > 3.0 { figs.push(tight) } }
    sets.retain(|(_, xs, ys)| { let b = [xs[0], ys[0], xs[xs.len() - 1], ys[ys.len() - 1]]; let busy: f64 = figs.iter().map(|f| common(f, &b)).sum(); let ink = glyphs.iter().filter(|g| g.c != ' ' && holds(&b, mid(&g.r), 0.0)).count(); busy < area(&b) * 0.45 && ink > 0 });
    let used: std::collections::HashSet<usize> = sets.iter().flat_map(|s| s.0.iter().copied()).collect();
    let loose: Vec<&Rule> = rules.iter().enumerate().filter(|x| !used.contains(&x.0)).map(|x| x.1).collect();
    for f in &mut figs { loop { let old = *f; for r in &loose { if hits(f, &r.r, 3.0) && w(&r.r).max(h(&r.r)) < pw * 0.75 { *f = join(f, &r.r) } } if old == *f { break } } }
    // Подписи осей и выносок стоят вплотную к рисунку и уходят в него вместе.
    let big: Vec<bool> = figs.iter().map(|f| w(f) > 60.0 && h(f) > 40.0).collect();
    if big.iter().any(|b| *b) { let words = segments(glyphs.clone(), &[]);
        for (f, b) in figs.iter_mut().zip(&big) { if !*b { continue } let wide = w(f); for _ in 0..2 { let o = *f; for s in &words { let n = s.g.len(); if w(&s.r) < wide * 0.3 && (n <= 8 || n <= 16 && s.g.iter().filter(|g| g.c.is_ascii_digit()).count() * 2 > n) && hits(&o, &[s.r[0], s.base - s.size * 0.7, s.r[2], s.base], 8.0) || common(&o, &s.r) > area(&s.r) * 0.5 { *f = join(f, &s.r) } } } }
        let main: Vec<R4> = figs.iter().zip(&big).filter(|x| *x.1).map(|x| *x.0).collect(); for f in &mut figs { if let Some(m) = main.iter().find(|m| hits(m, f, 9.0) && area(f) < area(m) * 0.2) { *f = join(f, m) } } }
    for i in images { if full(&i.r) { pics.push(Pic { r: i.r, jpeg: i.jpeg, back: true }); continue }
        let text = glyphs.iter().any(|g| g.c != ' ' && holds(&i.r, mid(&g.r), 0.0)); if text || figs.iter().any(|f| common(f, &i.r) > 0.0) || i.jpeg.is_none() { figs.push(i.r) } else { pics.push(Pic { r: i.r, jpeg: i.jpeg, back: false }) } }
    loop { let mut again = false; let mut k = 0; while k < figs.len() { let mut j = k + 1; while j < figs.len() { if hits(&figs[k], &figs[j], 0.5) { let b = figs.remove(j); figs[k] = join(&figs[k], &b); again = true } else { j += 1 } } k += 1 } if !again { break } }
    figs.retain(|f| !full(f) || !glyphs.iter().any(|g| g.c != ' ' && !holds(f, mid(&g.r), 0.0)));
    for f in &mut figs { *f = [(f[0] - 0.7).max(0.0), (f[1] - 0.7).max(0.0), (f[2] + 0.7).min(pw), (f[3] + 0.7).min(ph)] } figs.retain(|f| w(f) > 1.0 && h(f) > 1.0);
    glyphs.retain(|g| !figs.iter().any(|f| holds(f, mid(&g.r), 0.0)));
    // Формулы: дроби, корни и многоэтажные выражения из математического шрифта становятся картинкой, простые остаются текстом.
    let near: Vec<R4> = glyphs.iter().filter(|g| g.c != ' ' && styles.get(g.st as usize).is_some_and(|s| s.math)).map(|g| [g.r[0], g.base - g.size * 0.75, g.r[2], g.base + g.size * 0.25]).collect(); let mut forms: Vec<(R4, usize)> = vec![];
    for r in near.iter().copied().chain(loose.iter().filter(|r| r.flat() && w(&r.r) < pw * 0.6 && near.iter().any(|m| hits(m, &r.r, 7.0))).map(|r| r.r)) { let mut b = (r, 1usize); let mut k = 0; while k < forms.len() { if hits(&forms[k].0, &b.0, 4.2) { let f = forms.remove(k); b = (join(&b.0, &f.0), b.1 + f.1); k = 0 } else { k += 1 } } forms.push(b) }
    for (f, _) in forms { let inside: Vec<&Glyph> = glyphs.iter().filter(|g| g.c != ' ' && holds(&f, mid(&[g.r[0], g.base - g.size * 0.6, g.r[2], g.base]), 0.6)).collect(); let size = inside.iter().map(|g| g.size).fold(0.0, f64::max); let bar = loose.iter().any(|r| r.flat() && holds(&f, mid(&r.r), 0.5));
        if !(bar || h(&f) > size * 1.75) || inside.is_empty() { continue } let mut f = f; loop { let old = f; for g in glyphs.iter().filter(|g| g.c != ' ') { let b = [g.r[0], g.base - g.size * 0.6, g.r[2], g.base]; if mid(&b).1 > f[1] - 1.0 && mid(&b).1 < f[3] + 1.0 && b[0] < f[2] + g.size * 0.7 && b[2] > f[0] - g.size * 0.7 && !(holds(&f, mid(&b), 0.0)) && (!g.c.is_alphabetic() && !matches!(g.c, ',' | '.' | ';' | ':') || styles[g.st as usize].math) { f = join(&f, &b) } } if old == f { break } }
        let inside: Vec<&Glyph> = glyphs.iter().filter(|g| g.c != ' ' && holds(&f, mid(&[g.r[0], g.base - g.size * 0.6, g.r[2], g.base]), 0.6)).collect(); let ink = inside.iter().fold(f, |a, g| join(&a, &[g.r[0], g.base - g.size * 0.82, g.r[2], g.base + g.size * 0.28])); let r = [ink[0] - 1.0, ink[1] - 1.0, ink[2] + 1.0, ink[3] + 1.0];
        glyphs.retain(|g| !holds(&r, mid(&[g.r[0], g.base - g.size * 0.6, g.r[2], g.base]), 0.0)); pics.push(Pic { r, jpeg: None, back: false }); glyphs.push(Glyph { c: '\u{fffc}', r, base: r[3], size: size.max(6.0), st: 0, hidden: false, n: 0, turned: false, real: true, pic: pics.len() - 1, under: false }) }
    let mut free: Vec<(usize, R4)> = pics.iter().enumerate().filter(|(k, p)| !p.back && !glyphs.iter().any(|g| g.pic == *k)).map(|(k, p)| (k, p.r)).collect();
    for f in &figs { pics.push(Pic { r: *f, jpeg: None, back: false }); free.push((pics.len() - 1, *f)) }
    let mut pg = Page { w: pw, h: ph, body: vec![], pics, styles: if styles.is_empty() { vec![Style { font: "Arial".into(), b: false, i: false, c: "000000".into(), math: false }] } else { styles }, fills, links, edge: pw };
    let mut body: Vec<Item> = vec![];
    for (set, xs, ys) in sets { let t = table(&rules, &set, xs, ys, &mut glyphs, &pg, &mut free); body.push(Item::Table(t)) }
    let walls: Vec<Rule> = loose.iter().filter(|r| !r.flat()).map(|r| (*r).clone()).collect();
    body.extend(segments(glyphs, &walls).into_iter().map(Item::Seg)); body.extend(free.into_iter().map(|p| Item::Pic(p.0, p.1)));
    body.extend(loose.iter().filter(|r| r.flat() && w(&r.r) > 40.0 && !pg.pics.iter().any(|p| !p.back && hits(&p.r, &r.r, 0.0)) && !figs.iter().any(|f| hits(f, &r.r, 0.0))).map(|r| Item::Rule((*r).clone())));
    pg.body = body; pg
}

pub trait Source { fn count(&mut self) -> usize; fn raw(&mut self, i: usize) -> Result<Raw, String>; fn crop(&mut self, i: usize, r: R4) -> Result<Vec<u8>, String>; fn same(&mut self, i: usize, r: R4, jpeg: &[u8]) -> bool; }

fn esc(s: &str) -> String { s.chars().filter(|c| *c >= ' ' && !matches!(c, '\u{fffe}' | '\u{ffff}')).map(|c| match c { '&' => "&amp;".into(), '<' => "&lt;".into(), '>' => "&gt;".into(), '"' => "&quot;".into(), c => c.to_string() }).collect() }
fn tw(v: f64) -> i64 { (v * 20.0).round() as i64 }

struct Out { x: String, media: Vec<(String, Vec<u8>)>, rels: Vec<String>, n: usize, heads: Vec<f64>, body: f64 }
struct Ctx<'a> { pg: &'a Page, ids: HashMap<usize, String> }

impl Out {
    fn rel(&mut self, kind: &str, to: &str, ext: bool) -> String { let id = format!("rId{}", self.rels.len() + 10); self.rels.push(format!(r#"<Relationship Id="{id}" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/{kind}" Target="{}"{}/>"#, esc(to), if ext { r#" TargetMode="External""# } else { "" })); id }
    fn picture(&mut self, cx: &Ctx, k: usize, r: &R4) -> String {
        let Some(id) = cx.ids.get(&k) else { return String::new() }; self.n += 1; let (n, cxs, cys) = (self.n, (w(r) * 12700.0) as i64, (h(r) * 12700.0) as i64);
        let g = format!(r#"<a:graphic xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main"><a:graphicData uri="http://schemas.openxmlformats.org/drawingml/2006/picture"><pic:pic xmlns:pic="http://schemas.openxmlformats.org/drawingml/2006/picture"><pic:nvPicPr><pic:cNvPr id="{n}" name="Picture {n}"/><pic:cNvPicPr/></pic:nvPicPr><pic:blipFill><a:blip r:embed="{id}"/><a:stretch><a:fillRect/></a:stretch></pic:blipFill><pic:spPr><a:xfrm><a:off x="0" y="0"/><a:ext cx="{cxs}" cy="{cys}"/></a:xfrm><a:prstGeom prst="rect"><a:avLst/></a:prstGeom></pic:spPr></pic:pic></a:graphicData></a:graphic>"#);
        if cx.pg.pics[k].back { format!(r#"<w:drawing><wp:anchor distT="0" distB="0" distL="0" distR="0" simplePos="0" relativeHeight="1" behindDoc="1" locked="0" layoutInCell="1" allowOverlap="1"><wp:simplePos x="0" y="0"/><wp:positionH relativeFrom="page"><wp:posOffset>{}</wp:posOffset></wp:positionH><wp:positionV relativeFrom="page"><wp:posOffset>{}</wp:posOffset></wp:positionV><wp:extent cx="{cxs}" cy="{cys}"/><wp:wrapNone/><wp:docPr id="{n}" name="Picture {n}"/>{g}</wp:anchor></w:drawing>"#, (r[0] * 12700.0) as i64, (r[1] * 12700.0) as i64) }
        else { format!(r#"<w:drawing><wp:inline distT="0" distB="0" distL="0" distR="0"><wp:extent cx="{cxs}" cy="{cys}"/><wp:docPr id="{n}" name="Picture {n}"/>{g}</wp:inline></w:drawing>"#) }
    }
    fn rpr(s: &Style, size: f64, under: bool, rise: i32, caps: &str) -> String {
        let f = esc(&s.font); let mut x = format!(r#"<w:rPr><w:rFonts w:ascii="{f}" w:hAnsi="{f}" w:eastAsia="{f}" w:cs="{f}"/>"#);
        if s.b { x += "<w:b/>" } else { x += r#"<w:b w:val="0"/>"# } if s.i { x += "<w:i/>" } let _ = write!(x, r#"<w:color w:val="{}"/>"#, s.c); let z = (size * 2.0).round().max(2.0) as i64; let _ = write!(x, r#"<w:sz w:val="{z}"/><w:szCs w:val="{z}"/>"#);
        if under { x += r#"<w:u w:val="single"/>"# } if rise > 0 { x += r#"<w:vertAlign w:val="superscript"/>"# } else if rise < 0 { x += r#"<w:vertAlign w:val="subscript"/>"# } x + caps + "</w:rPr>"
    }
    fn runs(&mut self, cx: &Ctx, s: &Seg, g: &[Glyph], x: &mut String) {
        let key = |g: &Glyph| { let rise = if g.pic == NONE && g.size < s.size * 0.82 && g.c != ' ' { if g.base < s.base - s.size * 0.12 { 1 } else if g.base > s.base + s.size * 0.05 { -1 } else { 0 } } else { 0 };
            let link = cx.pg.links.iter().position(|l| holds(&l.0, mid(&g.r), 0.5)); (g.st, if rise != 0 { (s.size * 2.0).round() as i64 } else { (g.size * 2.0).round() as i64 }, rise, link, g.under) };
        let mut k = 0; let mut last = None;
        while k < g.len() {
            if g[k].pic != NONE { let d = ((g[k].r[3] - s.base) * 2.0).round() as i64; let p = self.picture(cx, g[k].pic, &g[k].r); let _ = write!(x, r#"<w:r><w:rPr><w:position w:val="{}"/></w:rPr>{p}</w:r>"#, if s.g.len() > 1 { -d } else { 0 }); k += 1; continue }
            let me = if g[k].c == ' ' && !g[k].under { last.unwrap_or_else(|| key(&g[k])) } else { key(&g[k]) }; let mut j = k; while j < g.len() && g[j].pic == NONE && (g[j].c == ' ' && g[j].under == me.4 || key(&g[j]) == me) { j += 1 }
            let t: String = g[k..j].iter().map(|g| match g.c { '\u{a0}' => ' ', '\u{2}' => '-', '\u{fb01}' => 'ﬁ', c => c }).collect::<String>().replace('ﬁ', "fi").replace('ﬂ', "fl").replace('ﬀ', "ff").replace('ﬃ', "ffi").replace('ﬄ', "ffl");
            let st = &cx.pg.styles[me.0 as usize]; let run = format!(r#"<w:r>{}<w:t xml:space="preserve">{}</w:t></w:r>"#, Self::rpr(st, me.1 as f64 / 2.0, me.4, me.2, ""), esc(&t));
            match me.3 { Some(l) => { let id = self.rel("hyperlink", &cx.pg.links[l].1, true); let _ = write!(x, r#"<w:hyperlink r:id="{id}">{run}</w:hyperlink>"#); } None => x.push_str(&run) } last = Some(me); k = j;
        }
    }
    /// Блоки области; `y` — где кончился предыдущий, поэтому отступы сверху повторяют страницу.
    fn blocks(&mut self, cx: &Ctx, v: &[Block], x0: f64, x1: f64, top: f64, mut brk: bool, cell: bool) -> f64 {
        let mut y = top; let mut ended = false;
        for (n, b) in v.iter().enumerate() {
            ended = false; let pb = if std::mem::take(&mut brk) { "<w:pageBreakBefore/>" } else { "" };
            match b {
                Block::Para(p) => {
                    let pic = p.lines.iter().any(|l| l.segs.iter().any(Seg::has_pic)); let (f, z) = (&p.lines[0], &p.lines[p.lines.len() - 1]);
                    let (a, e) = if pic { (p.r[1], p.r[3]) } else { (f.base - p.pitch * 0.8, z.base + p.pitch * 0.2) }; let before = (a - y).max(0.0); y = y.max(a) + (e - a);
                    let text = f.segs.iter().map(Seg::text).collect::<String>(); let bold = f.segs.iter().all(|s| s.bold(&cx.pg.styles));
                    let level = if !cell && !p.bullet && p.lines.len() < 4 && text.chars().filter(|c| c.is_alphabetic()).count() > 2 && !pic { self.heads.iter().position(|h| (h - f.size).abs() < 0.4).filter(|k| *k < 3).or((bold && f.size > self.body * 0.95 && p.lines.len() == 1 && p.tabs.is_empty() && !text.ends_with(['.', ',', ':', ';']) && text.chars().count() < 90 && matches!(v.get(n + 1), Some(Block::Para(q)) if !q.lines[0].segs[0].bold(&cx.pg.styles))).then_some(self.heads.len().min(3))) } else { None };
                    let mut x = String::from("<w:p><w:pPr>"); if let Some(l) = level { let _ = write!(x, r#"<w:pStyle w:val="Heading{}"/>"#, l + 1); } if level.is_some() { x += "<w:keepNext/>" } x += pb;
                    if p.bullet { x += r#"<w:numPr><w:ilvl w:val="0"/><w:numId w:val="1"/></w:numPr>"# }
                    if let Some(c) = &p.shade { let _ = write!(x, r#"<w:shd w:val="clear" w:color="auto" w:fill="{c}"/>"#); }
                    let hang = p.left - p.first; if !p.tabs.is_empty() || hang.abs() > 0.5 && !p.bullet { x += "<w:tabs>"; if hang > 0.5 { let _ = write!(x, r#"<w:tab w:val="left" w:pos="{}"/>"#, tw(p.left - x0)); } for t in &p.tabs { let _ = write!(x, r#"<w:tab w:val="{}" w:pos="{}"/>"#, if t.1 { "right" } else { "left" }, tw(t.0 - x0)); } x += "</w:tabs>" }
                    if pic { let _ = write!(x, r#"<w:spacing w:before="{}" w:after="0"/>"#, tw(before)); } else { let _ = write!(x, r#"<w:spacing w:before="{}" w:after="0" w:line="{}" w:lineRule="exact"/>"#, tw(before), tw(p.pitch).max(20)); }
                    let right = if p.lines.len() < 2 { 0.0 } else if p.far - p.right > (p.far - x0) * 0.08 { (x1 - p.right - 2.0).max(0.0) } else { (x1 - p.far - if p.align == 3 { 0.4 } else { 1.5 }).max(0.0) };
                    match p.align { 1 => { let c = 2.0 * mid(&p.r).0 - x0 - x1; let _ = write!(x, r#"<w:ind w:left="{}" w:right="{}" w:firstLine="0"/><w:jc w:val="center"/>"#, tw(c.max(0.0)), tw((-c).max(0.0))); }
                        2 => { let _ = write!(x, r#"<w:ind w:left="0" w:right="{}" w:firstLine="0"/><w:jc w:val="right"/>"#, tw((x1 - p.right).max(0.0))); }
                        k => { let _ = write!(x, r#"<w:ind w:left="{}" w:right="{}" w:{}="{}"/>"#, tw(p.left - x0), tw(right), if hang > 0.0 { "hanging" } else { "firstLine" }, tw(hang.abs())); if k == 3 { x += r#"<w:jc w:val="both"/>"# } else { x += r#"<w:jc w:val="left"/>"# } } }
                    x += "</w:pPr>";
                    for (li, l) in p.lines.iter().enumerate() { for (si, s) in l.segs.iter().enumerate() {
                        let mut g = &s.g[..]; if li == 0 && si == 0 && p.bullet { let cut = 1 + g[1..].iter().take_while(|g| g.c == ' ').count(); g = &g[cut..] }
                        else if si > 0 && !(p.bullet && si == 1 && li == 0) { x += "<w:r><w:tab/></w:r>" }
                        if li == 0 && si == 0 && !p.bullet && hang > 0.5 && l.segs.len() == 1 { if let Some(k) = g.iter().position(|q| q.c == ' ') { if is_number(&g[..k].iter().map(|g| g.c).collect::<String>()) { self.runs(cx, s, &g[..k], &mut x); x += "<w:r><w:tab/></w:r>"; g = &g[k + 1..] } } }
                        // Перенос в конце строки: мягкий убирается, дефис перед строчной буквой тоже.
                        let next = if si + 1 == l.segs.len() { p.lines.get(li + 1) } else { None };
                        if let Some(nl) = next { let low = nl.segs[0].g[0].c.is_lowercase(); let c = g.last().map_or(' ', |g| g.c); let alpha = g.len() > 2 && g[g.len() - 2].c.is_alphabetic(); if g.len() > 1 && low && alpha && matches!(c, '-' | '\u{2}' | '\u{ad}' | '\u{2010}') { self.runs(cx, s, &g[..g.len() - 1], &mut x) } else { self.runs(cx, s, g, &mut x); if !matches!(c, '-' | '\u{2}' | '\u{2010}') { let q = s.g.last().unwrap(); if q.pic == NONE { let _ = write!(x, r#"<w:r>{}<w:t xml:space="preserve"> </w:t></w:r>"#, Self::rpr(&cx.pg.styles[q.st as usize], s.size, false, 0, "")); } else { x += r#"<w:r><w:t xml:space="preserve"> </w:t></w:r>"# } } } } else { self.runs(cx, s, g, &mut x) }
                    } }
                    self.x += &x; self.x += "</w:p>";
                }
                Block::Pic(k, r) => { let before = (r[1] - y).max(0.0); y = y.max(r[1]) + h(r); let p = self.picture(cx, *k, r); let fit = if w(r) > x1 - x0 + 4.0 || r[0] < x0 { r[0] - x0 } else { (r[0] - x0).max(0.0) }; let _ = write!(self.x, r#"<w:p><w:pPr>{pb}<w:spacing w:before="{}" w:after="0" w:line="240" w:lineRule="auto"/><w:ind w:left="{}" w:right="-400"/></w:pPr><w:r><w:rPr><w:sz w:val="2"/></w:rPr>{p}</w:r></w:p>"#, tw(before), tw(fit)); }
                Block::Rule(r) => { let at = r.at(); let before = (at - 2.0 - y).max(0.0); y = y.max(at - 2.0) + 2.0; let _ = write!(self.x, r#"<w:p><w:pPr>{pb}<w:pBdr><w:bottom w:val="single" w:sz="{}" w:space="0" w:color="{}"/></w:pBdr><w:spacing w:before="{}" w:after="0" w:line="40" w:lineRule="exact"/><w:ind w:left="{}" w:right="{}"/></w:pPr><w:r><w:rPr><w:sz w:val="2"/></w:rPr></w:r></w:p>"#, (r.w * 8.0).round().clamp(2.0, 48.0), r.c, tw(before), tw((r.r[0] - x0).max(0.0)), tw((x1 - r.r[2]).max(0.0))); }
                Block::Table(t) => {
                    // Отступ перед таблицей — пустая строчка нужной высоты: у таблиц Word своего отступа нет.
                    let gap = (t.r[1] - y).max(0.0); if gap > 0.6 || n == 0 && !cell || !pb.is_empty() || matches!(v.get(n.wrapping_sub(1)), Some(Block::Table(_))) { let _ = write!(self.x, r#"<w:p><w:pPr>{pb}<w:spacing w:before="0" w:after="0" w:line="{}" w:lineRule="exact"/></w:pPr><w:r><w:rPr><w:sz w:val="2"/></w:rPr></w:r></w:p>"#, tw(gap).max(20)); }
                    y = y.max(t.r[1]); self.table(cx, t, x0); y += h(&t.r); ended = true;
                }
            }
        }
        if cell && (ended || v.is_empty()) { self.x += r#"<w:p><w:pPr><w:spacing w:before="0" w:after="0" w:line="20" w:lineRule="exact"/></w:pPr><w:r><w:rPr><w:sz w:val="2"/></w:rPr></w:r></w:p>"# }
        y
    }
    fn table(&mut self, cx: &Ctx, t: &Table, x0: f64) {
        let (nc, nr) = (t.xs.len() - 1, t.ys.len() - 1);
        let _ = write!(self.x, r#"<w:tbl><w:tblPr><w:tblW w:w="{}" w:type="dxa"/><w:tblInd w:w="{}" w:type="dxa"/><w:tblLayout w:type="fixed"/><w:tblCellMar><w:left w:w="0" w:type="dxa"/><w:right w:w="0" w:type="dxa"/></w:tblCellMar></w:tblPr><w:tblGrid>"#, tw(w(&t.r)), tw(t.xs[0] - x0));
        for c in 0..nc { let _ = write!(self.x, r#"<w:gridCol w:w="{}"/>"#, tw(t.xs[c + 1]) - tw(t.xs[c])); } self.x += "</w:tblGrid>";
        for r in 0..nr {
            let _ = write!(self.x, r#"<w:tr><w:trPr><w:trHeight w:val="{}" w:hRule="atLeast"/></w:trPr>"#, (tw(t.ys[r + 1] - t.ys[r]) - 4).max(20)); let mut c = 0;
            while c < nc {
                let Some(k) = t.cells.iter().find(|k| k.col <= c && c < k.col + k.cols && k.row <= r && r < k.row + k.rows) else { break };
                let _ = write!(self.x, r#"<w:tc><w:tcPr><w:tcW w:w="{}" w:type="dxa"/>"#, tw(w(&k.r))); if k.cols > 1 { let _ = write!(self.x, r#"<w:gridSpan w:val="{}"/>"#, k.cols); } if k.rows > 1 { self.x += if k.row == r { r#"<w:vMerge w:val="restart"/>"# } else { "<w:vMerge/>" } }
                if !t.plain { self.x += "<w:tcBorders>"; for (e, n) in k.edge.iter().zip(["top", "left", "bottom", "right"]) { match e { Some((w, c)) => { let _ = write!(self.x, r#"<w:{n} w:val="single" w:sz="{}" w:space="0" w:color="{c}"/>"#, (w * 8.0).round().clamp(2.0, 48.0)); } None => { let _ = write!(self.x, r#"<w:{n} w:val="nil"/>"#); } } } self.x += "</w:tcBorders>" }
                if let Some(f) = &k.fill { let _ = write!(self.x, r#"<w:shd w:val="clear" w:color="auto" w:fill="{f}"/>"#); } self.x += "</w:tcPr>";
                self.blocks(cx, if k.row == r { &k.body } else { &[] }, k.r[0], k.r[2], k.r[1], false, true); self.x += "</w:tc>"; c = k.col + k.cols;
            }
            self.x += "</w:tr>";
        }
        self.x += "</w:tbl>";
    }
}

type Key = (i64, i64, String, u8);
/// Одинаковое на большинстве страниц сверху или снизу — колонтитул. Меняться в нём может только номер страницы.
fn repeated(pages: &[Page]) -> Vec<Key> {
    if pages.len() < 3 { return vec![] } let mut m: HashMap<Key, usize> = HashMap::new();
    for (n, p) in pages.iter().enumerate() { let mut seen = std::collections::HashSet::new(); for i in &p.body { for k in keys(i, p, n) { if seen.insert(k.clone()) { *m.entry(k).or_default() += 1 } } } }
    m.into_iter().filter(|x| x.1 * 10 >= pages.len() * 6 && x.1 >= 3).map(|x| x.0).collect()
}
fn keys(i: &Item, p: &Page, n: usize) -> Vec<Key> {
    let r = i.r(); let zone = if r[3] < p.h * 0.13 { 0 } else if r[1] > p.h * 0.88 { 1 } else { return vec![] }; let y = (r[1] / 3.0).round() as i64; let at = |x: f64| (x / 9.0).round() as i64;
    let Item::Seg(s) = i else { return match i { Item::Pic(..) => vec![(y, at(r[0]), "\u{1}".into(), zone)], Item::Rule(_) => vec![(y, at(r[0]), "\u{2}".into(), zone)], _ => vec![] } };
    let t = s.text(); let mut out = vec![(y, at(r[0]), t.clone(), zone), (y, at(r[2]), t.clone(), zone)];
    for (a, b, v) in numbers(&t) { let z = format!("{}\u{3}{}\u{3}{}", &t[..a], v - n as i64, &t[b..]); for x in [r[0], r[2], mid(&r).0] { out.push((y, at(x), z.clone(), zone)) } } out
}
fn numbers(t: &str) -> Vec<(usize, usize, i64)> { let b = t.as_bytes(); let mut o = vec![]; let mut i = 0; while i < b.len() { if b[i].is_ascii_digit() { let a = i; while i < b.len() && b[i].is_ascii_digit() { i += 1 } if i - a < 5 { o.push((a, i, t[a..i].parse().unwrap_or(0))) } } else { i += 1 } } o }
/// Номер страницы в колонтитуле становится полем: Word считает его сам.
fn field(x: &str, num: &str) -> String {
    let mut from = 0; while let Some(k) = x[from..].find("preserve\">") { let a = from + k + 10; let Some(e) = x[a..].find("</w:t></w:r>") else { break }; let t = &x[a..a + e]; from = a + e;
        let Some(q) = numbers(t).into_iter().find(|q| &t[q.0..q.1] == num) else { continue }; let start = x[..a].rfind("<w:r>").unwrap_or(0); let pr = &x[start + 5..x[..a].rfind("<w:t ").unwrap_or(a)]; let run = |s: &str| if s.is_empty() { String::new() } else { format!(r#"<w:r>{pr}<w:t xml:space="preserve">{s}</w:t></w:r>"#) };
        return format!(r#"{}{}<w:r>{pr}<w:fldChar w:fldCharType="begin"/></w:r><w:r>{pr}<w:instrText xml:space="preserve"> PAGE </w:instrText></w:r><w:r>{pr}<w:fldChar w:fldCharType="separate"/></w:r><w:r>{pr}<w:t>{num}</w:t></w:r><w:r>{pr}<w:fldChar w:fldCharType="end"/></w:r>{}{}"#, &x[..start], run(&t[..q.0]), run(&t[q.1..]), &x[a + e + 12..]) }
    x.into()
}

/// Собирает DOCX. `step(готово, всего)` возвращает ложь, если работу отменили.
pub fn build(src: &mut dyn Source, step: &mut dyn FnMut(usize, usize) -> bool) -> Result<Vec<u8>, String> {
    let n = src.count(); let all = n * 2; let mut pages = vec![];
    for i in 0..n { if !step(i, all) { return Err("cancel".into()) } pages.push(page(src.raw(i)?)) }
    let rep = repeated(&pages);
    let mut sizes: HashMap<i64, usize> = HashMap::new(); for p in &pages { for i in &p.body { if let Item::Seg(s) = i { *sizes.entry((s.size * 2.0).round() as i64).or_default() += s.g.len() } } }
    let body = sizes.iter().max_by_key(|x| x.1).map_or(11.0, |x| *x.0 as f64 / 2.0); let mut heads: Vec<f64> = sizes.iter().filter(|x| *x.0 as f64 / 2.0 > body * 1.14 && *x.1 > 2).map(|x| *x.0 as f64 / 2.0).collect(); heads.sort_by(|a, b| b.total_cmp(a)); heads.truncate(3);
    let mut o = Out { x: String::new(), media: vec![], rels: vec![], n: 0, heads, body }; let mut heads_xml: [Option<String>; 2] = [None, None]; let mut number: Option<i64> = None;
    // Поля общие для подряд идущих страниц одного размера.
    let mut frames: Vec<R4> = vec![]; for (n, p) in pages.iter().enumerate() { let b = p.body.iter().filter(|i| !keys(i, p, n).iter().any(|k| rep.contains(k))).fold([1e9, 1e9, -1e9, -1e9], |a, i| join(&a, &i.r())); frames.push(if b[0] > b[2] { [56.0, 56.0, p.w - 56.0, p.h - 56.0] } else { [b[0].max(0.0), b[1].max(0.0), b[2].min(p.w), b[3].min(p.h)] }) }
    let mut a = 0; let same = |i: usize, j: usize, p: &[Page]| (p[i].w - p[j].w).abs() < 1.0 && (p[i].h - p[j].h).abs() < 1.0;
    while a < n {
        let mut z = a; while z + 1 < n && same(a, z + 1, &pages) { z += 1 }
        let f = frames[a..=z].iter().fold([1e9, 1e9, -1e9, -1e9], |x, r| join(&x, r)); let (pw, ph) = (pages[a].w, pages[a].h); let x0 = f[0]; let x1 = (f[2] + 1.5).max(pw - x0).min(pw).max(x0 + 40.0);
        let mut refs = String::new(); let mut top = (f[1] - 2.0).max(0.0); let mut foot = ph; let mut zones = [ph, ph];
        for i in a..=z {
            if !step(n + i, all) { return Err("cancel".into()) }
            let mut pg = std::mem::replace(&mut pages[i], Page { w: pw, h: ph, body: vec![], pics: vec![], styles: vec![], fills: vec![], links: vec![], edge: pw }); pg.edge = f[2]; let items = std::mem::take(&mut pg.body);
            let (mut main, mut edge): (Vec<Item>, [Vec<Item>; 2]) = (vec![], [vec![], vec![]]); for it in items { match keys(&it, &pg, i).into_iter().find(|k| rep.contains(k)) { Some(k) => { if let Some(v) = k.2.split('\u{3}').nth(1).and_then(|v| v.parse::<i64>().ok()) { number = Some(v) } edge[k.3 as usize].push(it) } None => main.push(it) } }
            for (k, e) in edge.iter().enumerate() { for it in e { let r = it.r(); if k == 0 { zones[0] = zones[0].min(r[1]) } else { foot = foot.min(r[1]) } } }
            let mut ids = HashMap::new(); for (k, p) in pg.pics.iter_mut().enumerate() { let data = match p.jpeg.take().filter(|j| src.same(i, p.r, j)) { Some(j) => j, None => { let r = [p.r[0].max(0.0), p.r[1].max(0.0), p.r[2].min(pw), p.r[3].min(ph)]; if w(&r) < 0.5 || h(&r) < 0.5 { continue } p.r = r; src.crop(i, r)? } };
                let ext = if data.starts_with(&[0xFF, 0xD8]) { "jpeg" } else { "png" }; let at = o.media.iter().position(|m| m.1 == data).unwrap_or_else(|| { o.media.push((format!("image{}.{ext}", o.media.len() + 1), data)); o.media.len() - 1 }); let to = format!("media/{}", o.media[at].0); let id = o.rel("image", &to, false); ids.insert(k, id); }
            let cx = Ctx { pg: &pg, ids };
            for (k, e) in edge.into_iter().enumerate() { if e.is_empty() || heads_xml[k].is_some() { continue } let num = i as i64 + number.unwrap_or(1); let keep = std::mem::take(&mut o.x); let y = e.iter().map(|i| i.r()[1]).fold(1e9, f64::min); let b = flow(e, x0, x1, &pg, 5); o.blocks(&cx, &b, x0, x1, y, false, true); let x = std::mem::replace(&mut o.x, keep);
                heads_xml[k] = Some(if number.is_some() { field(&x, &num.to_string()) } else { x }) }
            let back: Vec<(usize, R4)> = pg.pics.iter().enumerate().filter(|p| p.1.back).map(|p| (p.0, p.1.r)).collect(); let b = flow(main, x0, x1, &pg, 0); let mut brk = i > a;
            if !back.is_empty() || b.is_empty() { let pb = if std::mem::take(&mut brk) { "<w:pageBreakBefore/>" } else { "" }; let _ = write!(o.x, r#"<w:p><w:pPr>{pb}<w:spacing w:before="0" w:after="0" w:line="20" w:lineRule="exact"/></w:pPr>"#); for (k, r) in &back { let p = o.picture(&cx, *k, r); let _ = write!(o.x, "<w:r>{p}</w:r>"); } o.x += "</w:p>" }
            o.blocks(&cx, &b, x0, x1, top, brk, false);
        }
        for (k, t) in ["header", "footer"].iter().enumerate() { if heads_xml[k].is_some() { let _ = write!(refs, r#"<w:{t}Reference w:type="default" r:id="rId{}"/>"#, k + 1); } }
        // Снизу оставлен запас: если шрифт подменится, строка не убежит на лишнюю страницу.
        top = top.max(0.0); let low = if foot < ph { ph - foot + 1.0 } else { ((ph - f[3]) * 0.4).clamp(8.0, 40.0).min((ph - f[3]).max(0.0)) };
        let sect = format!(r#"<w:sectPr>{refs}<w:type w:val="nextPage"/><w:pgSz w:w="{}" w:h="{}"{}/><w:pgMar w:top="{}" w:right="{}" w:bottom="{}" w:left="{}" w:header="{}" w:footer="{}" w:gutter="0"/>{}</w:sectPr>"#, tw(pw), tw(ph), if pw > ph { r#" w:orient="landscape""# } else { "" }, tw(top), tw((pw - x1).max(0.0)), tw(low), tw(x0), tw(if zones[0] < ph { zones[0] } else { 20.0 }), tw(if foot < ph { 14.0 } else { 20.0 }), number.filter(|v| *v != 1 && a == 0).map_or(String::new(), |v| format!(r#"<w:pgNumType w:start="{v}"/>"#)));
        if o.x.ends_with("</w:tbl>") && z + 1 == n { o.x += r#"<w:p><w:pPr><w:spacing w:before="0" w:after="0" w:line="20" w:lineRule="exact"/></w:pPr></w:p>"# }
        if z + 1 < n { let _ = write!(o.x, r#"<w:p><w:pPr><w:spacing w:before="0" w:after="0" w:line="20" w:lineRule="exact"/>{sect}</w:pPr></w:p>"#); } else { o.x += &sect } a = z + 1;
    }
    const NS: &str = r#"xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships" xmlns:wp="http://schemas.openxmlformats.org/drawingml/2006/wordprocessingDrawing""#; const H: &str = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>"#;
    let mut z = zip::ZipWriter::new(std::io::Cursor::new(vec![])); let fast = zip::write::SimpleFileOptions::default(); let plain = fast.compression_method(zip::CompressionMethod::Stored);
    let mut put = |name: &str, data: &[u8], o| -> Result<(), String> { z.start_file(name, o).map_err(|e| e.to_string())?; z.write_all(data).map_err(|e| e.to_string()) };
    let mut over = String::new(); let mut rels = String::from(r#"<Relationship Id="rId3" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/styles" Target="styles.xml"/><Relationship Id="rId4" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/numbering" Target="numbering.xml"/><Relationship Id="rId5" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/settings" Target="settings.xml"/>"#); let own = o.rels.concat();
    for (k, t) in ["header", "footer"].iter().enumerate() { if let Some(x) = &heads_xml[k] { let tag = if k == 0 { "hdr" } else { "ftr" }; put(&format!("word/{t}1.xml"), format!("{H}<w:{tag} {NS}>{x}</w:{tag}>").as_bytes(), fast)?; put(&format!("word/_rels/{t}1.xml.rels"), format!(r#"{H}<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">{own}</Relationships>"#).as_bytes(), fast)?;
        let _ = write!(rels, r#"<Relationship Id="rId{}" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/{t}" Target="{t}1.xml"/>"#, k + 1); let _ = write!(over, r#"<Override PartName="/word/{t}1.xml" ContentType="application/vnd.openxmlformats-officedocument.wordprocessingml.{t}+xml"/>"#); } }
    rels += &own;
    put("[Content_Types].xml", format!(r#"{H}<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"><Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/><Default Extension="xml" ContentType="application/xml"/><Default Extension="png" ContentType="image/png"/><Default Extension="jpeg" ContentType="image/jpeg"/><Override PartName="/word/document.xml" ContentType="application/vnd.openxmlformats-officedocument.wordprocessingml.document.main+xml"/><Override PartName="/word/styles.xml" ContentType="application/vnd.openxmlformats-officedocument.wordprocessingml.styles+xml"/><Override PartName="/word/numbering.xml" ContentType="application/vnd.openxmlformats-officedocument.wordprocessingml.numbering+xml"/><Override PartName="/word/settings.xml" ContentType="application/vnd.openxmlformats-officedocument.wordprocessingml.settings+xml"/>{over}</Types>"#).as_bytes(), fast)?;
    put("_rels/.rels", format!(r#"{H}<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument" Target="word/document.xml"/></Relationships>"#).as_bytes(), fast)?;
    put("word/_rels/document.xml.rels", format!(r#"{H}<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">{rels}</Relationships>"#).as_bytes(), fast)?;
    let hs: String = (1..=4).map(|k| format!(r#"<w:style w:type="paragraph" w:styleId="Heading{k}"><w:name w:val="heading {k}"/><w:basedOn w:val="Normal"/><w:next w:val="Normal"/><w:uiPriority w:val="9"/><w:qFormat/><w:pPr><w:outlineLvl w:val="{}"/></w:pPr></w:style>"#, k - 1)).collect();
    put("word/styles.xml", format!(r#"{H}<w:styles {NS}><w:docDefaults><w:rPrDefault><w:rPr><w:sz w:val="{}"/></w:rPr></w:rPrDefault><w:pPrDefault/></w:docDefaults><w:style w:type="paragraph" w:default="1" w:styleId="Normal"><w:name w:val="Normal"/><w:qFormat/></w:style>{hs}</w:styles>"#, (body * 2.0).round()).as_bytes(), fast)?;
    put("word/numbering.xml", format!(r#"{H}<w:numbering {NS}><w:abstractNum w:abstractNumId="0"><w:multiLevelType w:val="hybridMultilevel"/><w:lvl w:ilvl="0"><w:start w:val="1"/><w:numFmt w:val="bullet"/><w:lvlText w:val="•"/><w:lvlJc w:val="left"/><w:pPr><w:ind w:left="360" w:hanging="360"/></w:pPr></w:lvl></w:abstractNum><w:num w:numId="1"><w:abstractNumId w:val="0"/></w:num></w:numbering>"#).as_bytes(), fast)?;
    put("word/settings.xml", format!(r#"{H}<w:settings {NS}><w:defaultTabStop w:val="720"/><w:compat><w:compatSetting w:name="compatibilityMode" w:uri="http://schemas.microsoft.com/office/word" w:val="15"/></w:compat></w:settings>"#).as_bytes(), fast)?;
    put("word/document.xml", format!("{H}<w:document {NS}><w:body>{}</w:body></w:document>", o.x).as_bytes(), fast)?;
    for (name, data) in &o.media { put(&format!("word/media/{name}"), data, plain)? }
    let _ = step(all, all); z.finish().map(|c| c.into_inner()).map_err(|e| e.to_string())
}
