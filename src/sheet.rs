//! Просмотр таблиц: книга Excel превращается в PDF, где страница точно равна занятым клеткам листа.
//! Дальше её показывает тот же просмотрщик, что и обычные документы.
use quick_xml::{events::{BytesStart, Event}, Reader};
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::io::{Read, Write};

type R<T> = Result<T, String>;
const ROWS: u32 = 300; // длинный лист режется на страницы: они стоят вплотную, поэтому на полотне это одна таблица
const HEAD_H: f64 = 15.0;
const MAX_COL: u32 = 400;

#[derive(Clone, Default, PartialEq)]
struct Font { name: String, size: f64, b: bool, i: bool, u: bool, s: bool, c: Option<u32> }
#[derive(Clone, Default)]
struct Border { side: [Option<(f64, u32, bool)>; 4] } // лево, право, верх, низ: толщина, цвет, пунктир
#[derive(Clone, Default)]
struct Style { font: usize, fill: Option<u32>, border: usize, fmt: String, h: String, v: String, wrap: bool, indent: f64, rot: i32 }
#[derive(Default)]
struct Styles { fonts: Vec<Font>, borders: Vec<Border>, xfs: Vec<Style> }
#[derive(Clone)]
enum Val { None, Num(f64), Text(String), Bool(bool), Err(String) }
struct Cell { v: Val, s: usize }
struct Pic { from: (u32, f64, u32, f64), to: Option<(u32, f64, u32, f64)>, ext: (f64, f64), data: Vec<u8> }
#[derive(Default)]
struct Sheet { name: String, cells: BTreeMap<(u32, u32), Cell>, cols: Vec<(u32, u32, f64, bool, usize)>, heights: HashMap<u32, f64>, hidden: HashSet<u32>, def_h: f64, def_w: f64, merges: Vec<(u32, u32, u32, u32)>, pics: Vec<Pic>, grid: bool }

fn at(e: &BytesStart, k: &str) -> Option<String> { e.attributes().with_checks(false).flatten().find(|a| a.key.local_name().as_ref() == k).and_then(|a| a.unescape_value().ok().map(|v| v.into_owned())) }
fn num(e: &BytesStart, k: &str) -> Option<f64> { at(e, k)?.parse().ok() }
fn on(e: &BytesStart, k: &str) -> bool { matches!(at(e, k).as_deref(), Some("1") | Some("true")) }

/// Обходит XML: пустой элемент приходит как открытие и сразу закрытие.
fn walk(xml: &str, mut f: impl FnMut(Ev)) -> R<()> {
    let mut r = Reader::from_str(xml);
    loop {
        match r.read_event().map_err(|e| e.to_string())? {
            Event::Start(e) => f(Ev::Open(&e)),
            Event::Empty(e) => { f(Ev::Open(&e)); f(Ev::Close(e.local_name().as_ref())) }
            Event::End(e) => f(Ev::Close(e.local_name().as_ref())),
            Event::Text(t) => { f(Ev::Text(&t)) }
            Event::CData(t) => { f(Ev::Text(&t)) }
            Event::GeneralRef(t) => { let n = t.to_string(); f(Ev::Text(&entity(&n))) }
            Event::Eof => return Ok(()),
            _ => {}
        }
    }
}
enum Ev<'a> { Open(&'a BytesStart<'a>), Close(&'a str), Text(&'a str) }
fn entity(n: &str) -> String {
    match n { "amp" => "&".into(), "lt" => "<".into(), "gt" => ">".into(), "quot" => "\"".into(), "apos" => "'".into(),
        _ => n.strip_prefix('#').and_then(|d| if let Some(h) = d.strip_prefix(['x', 'X']) { u32::from_str_radix(h, 16).ok() } else { d.parse().ok() }).and_then(char::from_u32).map(String::from).unwrap_or_default() }
}

struct Zip(zip::ZipArchive<std::io::Cursor<Vec<u8>>>);
impl Zip {
    fn bytes(&mut self, n: &str) -> Option<Vec<u8>> { let mut f = self.0.by_name(n.trim_start_matches('/')).ok()?; let mut v = vec![]; f.read_to_end(&mut v).ok()?; Some(v) }
    fn text(&mut self, n: &str) -> Option<String> { self.bytes(n).map(|b| String::from_utf8_lossy(&b).into_owned()) }
    fn rels(&mut self, part: &str) -> HashMap<String, String> {
        let (dir, file) = part.rsplit_once('/').unwrap_or(("", part));
        let mut m = HashMap::new();
        if let Some(x) = self.text(&format!("{dir}/_rels/{file}.rels")) {
            let _ = walk(&x, |e| if let Ev::Open(e) = e { if let (Some(i), Some(t)) = (at(e, "Id"), at(e, "Target")) { m.insert(i, join(dir, &t)); } });
        }
        m
    }
}
fn join(dir: &str, t: &str) -> String {
    if let Some(a) = t.strip_prefix('/') { return a.into(); }
    let mut p: Vec<&str> = dir.split('/').filter(|s| !s.is_empty()).collect();
    for s in t.split('/') { match s { ".." => { p.pop(); } "." | "" => {} s => p.push(s) } }
    p.join("/")
}

const INDEXED: [u32; 64] = [0, 0xffffff, 0xff0000, 0x00ff00, 0x0000ff, 0xffff00, 0xff00ff, 0x00ffff, 0, 0xffffff, 0xff0000, 0x00ff00, 0x0000ff, 0xffff00, 0xff00ff, 0x00ffff, 0x800000, 0x008000, 0x000080, 0x808000, 0x800080, 0x008080, 0xc0c0c0, 0x808080, 0x9999ff, 0x993366, 0xffffcc, 0xccffff, 0x660066, 0xff8080, 0x0066cc, 0xccccff, 0x000080, 0xff00ff, 0xffff00, 0x00ffff, 0x800080, 0x800000, 0x008080, 0x0000ff, 0x00ccff, 0xccffff, 0xccffcc, 0xffff99, 0x99ccff, 0xff99cc, 0xcc99ff, 0xffcc99, 0x3366ff, 0x33cccc, 0x99cc00, 0xffcc00, 0xff9900, 0xff6600, 0x666699, 0x969696, 0x003366, 0x339966, 0x003300, 0x333300, 0x993300, 0x993366, 0x333399, 0x333333];
fn color(e: &BytesStart, theme: &[u32]) -> Option<u32> {
    let base = if let Some(c) = at(e, "rgb") { u32::from_str_radix(&c[c.len().saturating_sub(6)..], 16).ok()? }
        else if let Some(t) = num(e, "theme") { *theme.get(match t as usize { 0 => 1, 1 => 0, 2 => 3, 3 => 2, n => n })? }
        else { let i = num(e, "indexed")? as usize; if i >= 64 { return None } INDEXED[i] };
    let t = num(e, "tint").unwrap_or(0.0);
    if t == 0.0 { return Some(base) }
    // Оттенок темы меняет светлоту, как в самом Excel.
    let c = [16, 8, 0].map(|s| (base >> s & 255) as f64 / 255.0);
    let (hi, lo) = (c.iter().cloned().fold(0.0, f64::max), c.iter().cloned().fold(1.0, f64::min));
    let l = (hi + lo) / 2.0; let l2 = if t < 0.0 { l * (1.0 + t) } else { l * (1.0 - t) + t };
    let q = |l: f64, v: f64| { let s = if hi == lo { 0.0 } else if l0(hi, lo) > 0.5 { (hi - lo) / (2.0 - hi - lo) } else { (hi - lo) / (hi + lo) }; let r = if l < 0.5 { l * s } else { (1.0 - l) * s }; if hi == lo { l } else { l - r + (v - lo) / (hi - lo) * 2.0 * r } };
    Some(c.iter().fold(0, |a, v| a << 8 | (q(l2, *v).clamp(0.0, 1.0) * 255.0).round() as u32))
}
fn l0(a: f64, b: f64) -> f64 { (a + b) / 2.0 }

fn builtin(id: u32) -> &'static str {
    match id { 1 => "0", 2 => "0.00", 3 => "#,##0", 4 => "#,##0.00", 5..=8 | 37 | 38 => "#,##0", 39 | 40 | 43 | 44 => "#,##0.00", 41 | 42 => "#,##0", 9 => "0%", 10 => "0.00%", 11 => "0.00E+00", 12 | 13 => "0.##", 14 => "dd.mm.yyyy", 15 => "d-mmm-yy", 16 => "d-mmm", 17 => "mmm-yy", 18 => "h:mm AM/PM", 19 => "h:mm:ss AM/PM", 20 => "hh:mm", 21 => "hh:mm:ss", 22 => "dd.mm.yyyy hh:mm", 45 => "mm:ss", 46 => "[h]:mm:ss", 47 => "mm:ss.0", 48 => "0.0E+0", 49 => "@", _ => "General" }
}
fn styles(xml: &str, theme: &[u32]) -> Styles {
    let mut st = Styles::default(); let mut fmts: HashMap<u32, String> = HashMap::new(); let mut fills: Vec<Option<u32>> = vec![]; let (mut sect, mut side, mut pat) = (String::new(), 9usize, String::new());
    let _ = walk(xml, |ev| match ev {
        Ev::Open(e) => { let n = e.local_name().as_ref().to_string();
            match (sect.as_str(), n.as_str()) {
                (_, "fonts" | "fills" | "borders" | "cellXfs" | "cellStyleXfs" | "dxfs" | "numFmts") => sect = n,
                ("numFmts", "numFmt") => { fmts.insert(num(e, "numFmtId").unwrap_or(0.0) as u32, at(e, "formatCode").unwrap_or_default()); }
                ("fonts", "font") => st.fonts.push(Font { name: "Calibri".into(), size: 11.0, ..Default::default() }),
                ("fonts", k) => if let Some(f) = st.fonts.last_mut() { let yes = !matches!(at(e, "val").as_deref(), Some("0") | Some("false") | Some("none"));
                    match k { "name" => f.name = at(e, "val").unwrap_or_default(), "sz" => f.size = num(e, "val").unwrap_or(11.0), "b" => f.b = yes, "i" => f.i = yes, "u" => f.u = yes, "strike" => f.s = yes, "color" => f.c = color(e, theme), _ => {} } },
                ("fills", "fill") => { fills.push(None); pat.clear() }
                ("fills", "patternFill") => pat = at(e, "patternType").unwrap_or_default(),
                ("fills", "fgColor") => if pat != "none" && !pat.is_empty() { if let Some(l) = fills.last_mut() { *l = color(e, theme) } },
                ("fills", "stop") => pat = "stop".into(),
                ("fills", "color") => if let Some(l) = fills.last_mut() { if l.is_none() { *l = color(e, theme) } },
                ("borders", "border") => st.borders.push(Border::default()),
                ("borders", "left" | "start" | "right" | "end" | "top" | "bottom" | "diagonal") => { side = match n.as_str() { "left" | "start" => 0, "right" | "end" => 1, "top" => 2, "bottom" => 3, _ => 9 };
                    if let (Some(s), Some(b)) = (at(e, "style"), st.borders.last_mut()) { if side < 4 && s != "none" { b.side[side] = Some((match s.as_str() { "thick" => 2.0, "medium" | "mediumDashed" | "mediumDashDot" | "double" => 1.4, "hair" => 0.3, _ => 0.7 }, 0, s.contains("ash") || s.contains("ott") || s == "hair")) } } }
                ("borders", "color") => if let (Some(b), Some(c)) = (st.borders.last_mut(), color(e, theme)) { if side < 4 { if let Some(x) = &mut b.side[side] { x.1 = c } } },
                ("cellXfs", "xf") => { let id = num(e, "numFmtId").unwrap_or(0.0) as u32;
                    st.xfs.push(Style { font: num(e, "fontId").unwrap_or(0.0) as usize, fill: fills.get(num(e, "fillId").unwrap_or(0.0) as usize).copied().flatten(), border: num(e, "borderId").unwrap_or(0.0) as usize, fmt: fmts.get(&id).cloned().unwrap_or_else(|| builtin(id).into()), ..Default::default() }) }
                ("cellXfs", "alignment") => if let Some(x) = st.xfs.last_mut() { x.h = at(e, "horizontal").unwrap_or_default(); x.v = at(e, "vertical").unwrap_or_default(); x.wrap = on(e, "wrapText"); x.indent = num(e, "indent").unwrap_or(0.0); x.rot = num(e, "textRotation").unwrap_or(0.0) as i32 },
                _ => {} } }
        _ => {}
    });
    if st.fonts.is_empty() { st.fonts.push(Font { name: "Calibri".into(), size: 11.0, ..Default::default() }) }
    if st.borders.is_empty() { st.borders.push(Border::default()) }
    if st.xfs.is_empty() { st.xfs.push(Style { fmt: "General".into(), ..Default::default() }) }
    st
}

fn cell_ref(s: &str) -> Option<(u32, u32)> {
    let (mut c, mut r) = (0u32, 0u32);
    for b in s.bytes() { match b { b'A'..=b'Z' => c = c.checked_mul(26)? + (b - b'A' + 1) as u32, b'a'..=b'z' => c = c.checked_mul(26)? + (b - b'a' + 1) as u32, b'0'..=b'9' => r = r.checked_mul(10)? + (b - b'0') as u32, b'$' => {} _ => return None } }
    if c == 0 || r == 0 { None } else { Some((r, c)) }
}
fn letters(mut c: u32) -> String { let mut s = String::new(); while c > 0 { s.insert(0, (b'A' + ((c - 1) % 26) as u8) as char); c = (c - 1) / 26 } s }

fn read_sheet(z: &mut Zip, part: &str, name: String, strings: &[String]) -> R<Sheet> {
    let mut s = Sheet { name, def_h: 15.0, def_w: 0.0, grid: true, ..Default::default() };
    let xml = z.text(part).ok_or("sheet")?;
    let (mut row, mut col, mut cur, mut txt, mut take, mut kind, mut style, mut drawing) = (0u32, 0u32, (0u32, 0u32), String::new(), false, String::new(), 0usize, None);
    let mut val: Option<String> = None;
    walk(&xml, |ev| match ev {
        Ev::Open(e) => match e.local_name().as_ref() {
            "sheetView" => if matches!(at(e, "showGridLines").as_deref(), Some("0") | Some("false")) { s.grid = false },
            "sheetFormatPr" => { s.def_h = num(e, "defaultRowHeight").unwrap_or(15.0); s.def_w = num(e, "defaultColWidth").unwrap_or(0.0) }
            "col" => s.cols.push((num(e, "min").unwrap_or(1.0) as u32, num(e, "max").unwrap_or(1.0) as u32, num(e, "width").unwrap_or(0.0), on(e, "hidden"), num(e, "style").unwrap_or(0.0) as usize)),
            "row" => { row = num(e, "r").map_or(row + 1, |v| v as u32); col = 0; if let Some(h) = num(e, "ht") { s.heights.insert(row, h); } if on(e, "hidden") { s.hidden.insert(row); } }
            "c" => { cur = at(e, "r").and_then(|r| cell_ref(&r)).unwrap_or((row, col + 1)); col = cur.1; kind = at(e, "t").unwrap_or_default(); style = num(e, "s").unwrap_or(0.0) as usize; val = None; txt.clear() }
            "v" | "t" => { take = true; txt.clear() }
            "mergeCell" => if let Some(r) = at(e, "ref") { if let Some((a, b)) = r.split_once(':') { if let (Some(a), Some(b)) = (cell_ref(a), cell_ref(b)) { s.merges.push((a.0, a.1, b.0, b.1)) } } },
            "drawing" => drawing = at(e, "id"),
            _ => {}
        },
        Ev::Text(t) => if take { txt.push_str(t) },
        Ev::Close(n) => match n {
            "v" | "t" => { take = false; val.get_or_insert_with(String::new).push_str(&txt) }
            "c" => {
                let v = match (val.take(), kind.as_str()) { (None, _) => Val::None, (Some(x), "s") => Val::Text(x.trim().parse::<usize>().ok().and_then(|i| strings.get(i).cloned()).unwrap_or_default()), (Some(x), "str" | "inlineStr") => Val::Text(x), (Some(x), "b") => Val::Bool(x.trim() == "1"), (Some(x), "e") => Val::Err(x), (Some(x), "d") => Val::Text(x), (Some(x), _) => x.trim().parse().map(Val::Num).unwrap_or(Val::Text(x)) };
                if cur.1 <= MAX_COL { s.cells.insert(cur, Cell { v, s: style }); }
            }
            _ => {}
        },
    })?;
    if let Some(p) = drawing.and_then(|d| z.rels(part).remove(&d)) { s.pics = pictures(z, &p) }
    Ok(s)
}

fn pictures(z: &mut Zip, part: &str) -> Vec<Pic> {
    let (Some(xml), rels) = (z.text(part), z.rels(part)) else { return vec![] };
    let mut got: Vec<((u32, f64, u32, f64), Option<(u32, f64, u32, f64)>, (f64, f64), String)> = vec![];
    let (mut a, mut b, mut ext, mut id, mut who, mut txt, mut has_b) = ([0f64; 4], [0f64; 4], (0.0, 0.0), String::new(), 0, String::new(), false);
    let _ = walk(&xml, |ev| match ev {
        Ev::Open(e) => match e.local_name().as_ref() { "twoCellAnchor" | "oneCellAnchor" | "absoluteAnchor" => { a = [0.0; 4]; b = [0.0; 4]; ext = (0.0, 0.0); id.clear(); has_b = false } "from" => who = 1, "to" => { who = 2; has_b = true } "ext" => if let (Some(x), Some(y)) = (num(e, "cx"), num(e, "cy")) { ext = (x / 12700.0, y / 12700.0) }, "blip" => id = at(e, "embed").unwrap_or_default(), _ => {} },
        Ev::Text(t) => txt = t.trim().into(),
        Ev::Close(n) => { let k = match n { "col" => 0, "colOff" => 1, "row" => 2, "rowOff" => 3, _ => 9 };
            if k < 4 { let v = txt.parse::<f64>().unwrap_or(0.0); let v = if k % 2 == 1 { v / 12700.0 } else { v + 1.0 }; if who == 1 { a[k] = v } else { b[k] = v } }
            if n.ends_with("Anchor") && !id.is_empty() { let f = |q: [f64; 4]| (q[0] as u32, q[1], q[2] as u32, q[3]); got.push((f(a), has_b.then(|| f(b)), ext, id.clone())) } }
    });
    got.into_iter().filter_map(|(from, to, ext, id)| Some(Pic { from, to, ext, data: z.bytes(rels.get(&id)?)? })).take(200).collect()
}

/* ---------- числа и даты ---------- */
fn civil(serial: f64, d1904: bool) -> (i64, u32, u32, u32) {
    let days = serial.floor() as i64 + if d1904 { 1462 } else { 0 };
    let days = if days < 60 { days + 1 } else { days };
    let z = days - 25569 + 719468; let era = z.div_euclid(146097); let doe = z.rem_euclid(146097); let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365; let doy = doe - (365 * yoe + yoe / 4 - yoe / 100); let mp = (5 * doy + 2) / 153;
    let (d, m) = ((doy - (153 * mp + 2) / 5 + 1) as u32, if mp < 10 { mp + 3 } else { mp - 9 } as u32);
    (yoe + era * 400 + (m <= 2) as i64, m, d, (z + 2).rem_euclid(7) as u32)
}
fn general(v: f64) -> String {
    if v == 0.0 { return "0".into() }
    if v.abs() >= 1e11 || v.abs() < 1e-9 { let s = format!("{:.5E}", v); let (m, e) = s.split_once('E').unwrap(); let e: i32 = e.parse().unwrap_or(0); return format!("{}E{}{:02}", crate::dec(m.trim_end_matches('0').trim_end_matches('.').into()), if e < 0 { '-' } else { '+' }, e.abs()) }
    let int = (v.abs().log10().floor() as i32 + 1).max(1); let s = format!("{:.*}", (10 - int).max(0) as usize, v); if s.contains('.') { crate::dec(s.trim_end_matches('0').trim_end_matches('.').into()) } else { s }
}
fn group(s: &str) -> String { let mut o = String::new(); for (i, c) in s.chars().enumerate() { if i > 0 && (s.len() - i) % 3 == 0 { o.push(if crate::en() { ',' } else { '\u{a0}' }) } o.push(c) } o }
/// Делит формат на части и убирает служебное: цвета, условия, пробелы под скобку.
fn format_value(v: f64, code: &str, d1904: bool) -> String {
    let mut parts = vec![String::new()]; let (mut q, mut esc) = (false, false);
    for c in code.chars() { if esc { esc = false } else if c == '\\' { esc = true } else if c == '"' { q = !q } else if c == ';' && !q { parts.push(String::new()); continue } parts.last_mut().unwrap().push(c) }
    let pick = if v > 0.0 || parts.len() == 1 { 0 } else if v < 0.0 { 1.min(parts.len() - 1) } else if parts.len() > 2 { 2 } else { 0 };
    let sect = &parts[pick]; let own_sign = pick == 1; if sect.trim().is_empty() { return if parts.len() > 1 { String::new() } else { general(v) } }
    #[derive(Debug)] enum T { Lit(String), Ch(char), Elapsed(char) }
    let mut tok = vec![]; let mut it = sect.chars().peekable();
    while let Some(c) = it.next() { match c {
        '"' => { let mut s = String::new(); for c in it.by_ref() { if c == '"' { break } s.push(c) } tok.push(T::Lit(s)) }
        '\\' => if let Some(c) = it.next() { tok.push(T::Lit(c.into())) },
        '_' => { it.next(); tok.push(T::Lit(" ".into())) } '*' => { it.next(); }
        '[' => { let mut s = String::new(); for c in it.by_ref() { if c == ']' { break } s.push(c) } let l = s.to_lowercase(); if let Some(r) = s.strip_prefix('$') { let cur = r.split('-').next().unwrap_or(""); if !cur.is_empty() { tok.push(T::Lit(cur.into())) } } else if !l.is_empty() && l.chars().all(|c| "hms".contains(c)) { tok.push(T::Elapsed(l.chars().next().unwrap())) } }
        c => tok.push(T::Ch(c)) } }
    let plain: String = tok.iter().filter_map(|t| if let T::Ch(c) = t { Some(c.to_ascii_lowercase()) } else { None }).collect();
    if plain.contains("general") { let lit: String = tok.iter().filter_map(|t| if let T::Lit(s) = t { Some(s.as_str()) } else { None }).collect(); return format!("{}{lit}", general(if own_sign { v.abs() } else { v })) }
    let el = tok.iter().any(|t| matches!(t, T::Elapsed(_)));
    if el || plain.chars().any(|c| "ydhs".contains(c)) || (plain.contains('m') && !plain.contains(['0', '#'])) {
        let ap = plain.contains("am/pm") || plain.contains("a/p"); let sec = (v.rem_euclid(1.0) * 86400.0).round(); let (day, sec) = if sec >= 86400.0 { (v.floor() + 1.0, 0.0) } else { (v.floor(), sec) };
        let (y, mo, d, wd) = civil(day, d1904); let (h, mi, s) = ((sec / 3600.0) as u32, (sec / 60.0) as u32 % 60, sec as u32 % 60);
        const MO: [&str; 12] = ["січ", "лют", "бер", "кві", "тра", "чер", "лип", "сер", "вер", "жов", "лис", "гру"]; const WD: [&str; 7] = ["пн", "вт", "ср", "чт", "пт", "сб", "нд"];
        const MOE: [&str; 12] = ["January", "February", "March", "April", "May", "June", "July", "August", "September", "October", "November", "December"]; const WDE: [&str; 7] = ["Monday", "Tuesday", "Wednesday", "Thursday", "Friday", "Saturday", "Sunday"];
        let word = |uk: &str, en: &str, n: usize| if !crate::en() { uk.to_string() } else if n > 3 { en.to_string() } else { en[..3].to_string() };
        let mut o = String::new(); let mut i = 0; let mut last = ' ';
        while i < tok.len() { match &tok[i] {
            T::Lit(s) => { o.push_str(s); i += 1 }
            T::Elapsed(c) => { let t = (v * 86400.0).round() as i64; o.push_str(&match c { 'h' => t / 3600, 'm' => t / 60, _ => t }.to_string()); last = *c; i += 1 }
            T::Ch(c) => { let c = c.to_ascii_lowercase(); let mut n = 0; while i + n < tok.len() && matches!(&tok[i + n], T::Ch(x) if x.to_ascii_lowercase() == c) { n += 1 }
                let next_s = tok[i + n..].iter().find_map(|t| if let T::Ch(x) = t { let x = x.to_ascii_lowercase(); if "ymdhs".contains(x) { Some(x) } else { None } } else { None }) == Some('s');
                match c { 'y' => o.push_str(&if n > 2 { format!("{y:04}") } else { format!("{:02}", y % 100) }), 'd' => { if n > 2 { o.push_str(&word(WD[wd as usize % 7], WDE[wd as usize % 7], n)) } else { o.push_str(&format!("{d:0w$}", w = n)) } last = 'd' }
                    'h' => { let h = if ap { (h + 11) % 12 + 1 } else { h }; o.push_str(&format!("{h:0w$}", w = n.min(2))); last = 'h' } 's' => { o.push_str(&format!("{s:0w$}", w = n.min(2))); last = 's' }
                    'm' if last == 'h' || next_s => { o.push_str(&format!("{mi:0w$}", w = n.min(2))); last = 'x' }
                    'm' => { o.push_str(&if n > 2 { word(MO[mo as usize - 1], MOE[mo as usize - 1], n) } else { format!("{mo:0w$}", w = n) }); last = 'm' }
                    'a' => { o.push_str(if h < 12 { "AM" } else { "PM" }); let rest = &plain; n = if rest.contains("am/pm") { 5 } else { 3 } } '@' => {} c => for _ in 0..n { o.push(c) } }
                i += n } } }
        return o;
    }
    let pct = plain.matches('%').count() as i32; let mut x = v.abs() * 100f64.powi(pct); let ph: String = plain.chars().filter(|c| "0#?.,e".contains(*c)).collect();
    if !ph.contains(['0', '#', '?']) { return tok.iter().map(|t| match t { T::Lit(s) => s.clone(), T::Ch('@') => general(v), T::Ch(c) => c.to_string(), _ => String::new() }).collect() }
    let exp = ph.contains('e'); let mant = ph.split('e').next().unwrap_or(""); let (ip, fp) = mant.split_once('.').unwrap_or((mant, ""));
    if !exp { let tail = mant.len() - mant.trim_end_matches(',').len(); x /= 1000f64.powi(tail as i32) }
    let (mx, mn) = (fp.chars().filter(|c| "0#?".contains(*c)).count(), fp.chars().filter(|c| *c == '0').count()); let sep = ip.trim_end_matches(',').contains(',');
    let body = if exp { let e = if x == 0.0 { 0 } else { x.log10().floor() as i32 }; format!("{:.*}E{}{:02}", mx, x / 10f64.powi(e), if e < 0 { '-' } else { '+' }, e.abs()) } else {
        let s = format!("{:.*}", mx, (x * 10f64.powi(mx as i32)).round() / 10f64.powi(mx as i32)); let (a, b) = s.split_once('.').unwrap_or((&s, "")); let need = ip.matches('0').count(); let mut a = a.to_string(); if need == 0 && a == "0" && mx > 0 { a.clear() } while a.len() < need { a.insert(0, '0') }
        let mut b = b.to_string(); while b.len() > mn && b.ends_with('0') { b.pop(); } format!("{}{}{}", if sep { group(&a) } else { a }, if b.is_empty() { "" } else if crate::en() { "." } else { "," }, b) };
    let mut o = String::new(); if v < 0.0 && !own_sign { o.push('-') } let mut put = false;
    for t in &tok { match t { T::Lit(s) => o.push_str(s), T::Ch(c) if "0#?.,".contains(*c) || (exp && "eE+-".contains(*c)) => if !put { put = true; o.push_str(&body) }, T::Ch(c) => o.push(*c), _ => {} } }
    o.trim().to_string()
}

/* ---------- шрифты и запись PDF ---------- */
pub struct Face { pub data: Vec<u8>, pub upm: f64, used: BTreeMap<u16, (char, f64)>, lean: bool }
impl Face {
    fn new(data: Vec<u8>, lean: bool) -> Option<Face> { let upm = ttf_parser::Face::parse(&data, 0).ok()?.units_per_em() as f64; Some(Face { data, upm, used: BTreeMap::new(), lean }) }
}
/// Набор шрифтов документа: сначала тот, что назван в файле и стоит в системе, потом совместимый из программы.
pub struct Fonts { pub list: Vec<Face>, by: HashMap<(String, bool, bool), usize>, adv: HashMap<(usize, char), Option<(u16, f64)>> }
impl Fonts {
    pub fn new() -> Self { Fonts { list: vec![], by: HashMap::new(), adv: HashMap::new() } }
    pub fn get(&mut self, name: &str, b: bool, i: bool) -> usize {
        let key = (name.to_lowercase(), b, i); if let Some(k) = self.by.get(&key) { return *k }
        let n = key.0.as_str(); let sfx = match (b, i) { (false, false) => 0, (true, false) => 1, (false, true) => 2, _ => 3 };
        let file = match n { "calibri" | "calibri light" => ["calibri", "calibrib", "calibrii", "calibriz"][sfx], "cambria" => ["cambria.ttc", "cambriab", "cambriai", "cambriaz"][sfx], "times new roman" => ["times", "timesbd", "timesi", "timesbi"][sfx], "segoe ui" => ["segoeui", "segoeuib", "segoeuii", "segoeuiz"][sfx], "tahoma" => ["tahoma", "tahomabd", "tahoma", "tahomabd"][sfx], "verdana" => ["verdana", "verdanab", "verdanai", "verdanaz"][sfx], "consolas" => ["consola", "consolab", "consolai", "consolaz"][sfx], "courier new" => ["cour", "courbd", "couri", "courbi"][sfx], "georgia" => ["georgia", "georgiab", "georgiai", "georgiaz"][sfx], "trebuchet ms" => ["trebuc", "trebucbd", "trebucit", "trebucbi"][sfx], "century gothic" => ["GOTHIC", "GOTHICB", "GOTHICI", "GOTHICBI"][sfx], "aptos" | "aptos narrow" => ["aptos-narrow", "aptos-narrow-bold", "aptos-narrow-italic", "aptos-narrow-bold-italic"][sfx], _ => ["arial", "arialbd", "ariali", "arialbi"][sfx] };
        let win = std::env::var("WINDIR").ok().and_then(|w| std::fs::read(format!("{w}\\Fonts\\{file}.ttf")).ok()).and_then(|d| Face::new(d, false));
        let own = || { let fam = if ["times", "cambria", "georgia", "serif", "garamond"].iter().any(|k| n.contains(k)) && !n.contains("sans") { "serif" } else if n.contains("cour") || n.contains("consol") || n.contains("mono") { "mono" } else { "sans" }; let (d, lean) = crate::engine::font_file(fam, b, i); Face::new(d.to_vec(), lean).unwrap() };
        self.list.push(win.unwrap_or_else(own)); let k = self.list.len() - 1; self.by.insert(key, k); k
    }
    fn glyph(&mut self, f: usize, c: char) -> Option<(u16, f64)> {
        let list = &self.list; *self.adv.entry((f, c)).or_insert_with(|| { let t = ttf_parser::Face::parse(&list[f].data, 0).ok()?; let g = t.glyph_index(c)?; Some((g.0, t.glyph_hor_advance(g).unwrap_or(0) as f64 / list[f].upm)) })
    }
    pub fn width(&mut self, f: usize, s: &str, size: f64) -> f64 { s.chars().map(|c| self.glyph(f, c).map_or(0.5, |g| g.1)).sum::<f64>() * size }
    pub fn hex(&mut self, f: usize, s: &str) -> String { let mut o = String::with_capacity(s.len() * 4 + 2); o.push('<'); for c in s.chars() { let g = self.glyph(f, c).unwrap_or((0, 0.5)); self.list[f].used.entry(g.0).or_insert((c, g.1)); o.push_str(&format!("{:04X}", g.0)) } o.push('>'); o }
}
pub struct Pdf { objs: Vec<Vec<u8>> }
/// Размер, число цветов и метка Adobe из заголовка JPEG.
fn jpeg(d: &[u8]) -> Option<(u32, u32, u8, bool)> { if !d.starts_with(&[0xff, 0xd8]) { return None } let (mut i, mut adobe) = (2, false); while i + 9 < d.len() { if d[i] != 0xff { i += 1; continue } let m = d[i + 1]; if m == 0xff || m == 0 || (0xd0..=0xd9).contains(&m) { i += if m == 0xff { 1 } else { 2 }; continue } let n = (d[i + 2] as usize) << 8 | d[i + 3] as usize; if m == 0xee && d[i + 4..].starts_with(b"Adobe") { adobe = true } if matches!(m, 0xc0..=0xc2) { let g = |k: usize| (d[i + k] as u32) << 8 | d[i + k + 1] as u32; let c = d[i + 9]; return (d[i + 4] == 8 && matches!(c, 1 | 3 | 4) && g(5) > 0 && g(7) > 0).then(|| (g(7), g(5), c, adobe)) } if m == 0xda { return None } i += 2 + n } None }
impl Pdf {
    pub fn new() -> Self { Pdf { objs: vec![] } }
    pub fn add(&mut self, b: impl Into<Vec<u8>>) -> usize { self.objs.push(b.into()); self.objs.len() }
    pub fn len(&self) -> usize { self.objs.len() }
    pub fn set(&mut self, id: usize, b: String) { self.objs[id - 1] = b.into_bytes() }
    pub fn stream(&mut self, dict: &str, data: &[u8]) -> usize {
        let mut z = flate2::write::ZlibEncoder::new(vec![], flate2::Compression::fast()); z.write_all(data).unwrap(); let z = z.finish().unwrap();
        let mut o = format!("<<{dict}/Filter/FlateDecode/Length {}>>stream\n", z.len()).into_bytes(); o.extend(z); o.extend(b"\nendstream"); self.add(o)
    }
    pub fn font(&mut self, f: &Face) -> usize {
        let t = ttf_parser::Face::parse(&f.data, 0).unwrap(); let k = 1000.0 / f.upm; let bb = t.global_bounding_box();
        let file = self.stream(&format!("/Length1 {}", f.data.len()), &f.data);
        let desc = self.add(format!("<</Type/FontDescriptor/FontName/SpaceFont/Flags 4/FontBBox[{} {} {} {}]/ItalicAngle 0/Ascent {}/Descent {}/CapHeight 700/StemV 80/FontFile2 {file} 0 R>>", bb.x_min as f64 * k, bb.y_min as f64 * k, bb.x_max as f64 * k, bb.y_max as f64 * k, t.ascender() as f64 * k, t.descender() as f64 * k));
        let w: String = f.used.iter().map(|(g, (_, a))| format!("{g}[{:.0}]", a * 1000.0)).collect();
        let cid = self.add(format!("<</Type/Font/Subtype/CIDFontType2/BaseFont/SpaceFont/CIDSystemInfo<</Registry(Adobe)/Ordering(Identity)/Supplement 0>>/FontDescriptor {desc} 0 R/CIDToGIDMap/Identity/DW 500/W[{w}]>>"));
        let mut m = String::from("/CIDInit /ProcSet findresource begin 12 dict begin begincmap /CMapName /X def /CMapType 2 def 1 begincodespacerange <0000> <FFFF> endcodespacerange\n");
        for ch in f.used.iter().collect::<Vec<_>>().chunks(100) { m += &format!("{} beginbfchar\n", ch.len()); for (g, (c, _)) in ch { let mut b = [0; 2]; m += &format!("<{g:04X}> <{}>\n", c.encode_utf16(&mut b).iter().map(|u| format!("{u:04X}")).collect::<String>()) } m += "endbfchar\n" }
        m += "endcmap end end"; let tu = self.stream("", m.as_bytes());
        self.add(format!("<</Type/Font/Subtype/Type0/BaseFont/SpaceFont/Encoding/Identity-H/DescendantFonts[{cid} 0 R]/ToUnicode {tu} 0 R>>"))
    }
    pub fn image(&mut self, data: &[u8]) -> Option<usize> {
        // JPEG идёт в PDF как есть: без распаковки и без потерь.
        if let Some((w, h, n, adobe)) = jpeg(data) { let mut b = format!("<</Type/XObject/Subtype/Image/Width {w}/Height {h}/ColorSpace/{}/BitsPerComponent 8{}/Filter/DCTDecode/Length {}>>stream\n", match n { 1 => "DeviceGray", 4 => "DeviceCMYK", _ => "DeviceRGB" }, if n == 4 && adobe { "/Decode[1 0 1 0 1 0 1 0]" } else { "" }, data.len()).into_bytes(); b.extend(data); b.extend(b"\nendstream"); return Some(self.add(b)) }
        let im = image::load_from_memory(data).ok()?; let im = if im.width().max(im.height()) > 2400 { im.thumbnail(2400, 2400) } else { im }; let (w, h) = (im.width(), im.height());
        let px = im.to_rgba8(); let mask = if px.pixels().any(|p| p[3] < 255) { let a: Vec<u8> = px.pixels().map(|p| p[3]).collect(); let m = self.stream(&format!("/Type/XObject/Subtype/Image/Width {w}/Height {h}/ColorSpace/DeviceGray/BitsPerComponent 8"), &a); format!("/SMask {m} 0 R") } else { String::new() };
        let rgb: Vec<u8> = px.pixels().flat_map(|p| [p[0], p[1], p[2]]).collect(); Some(self.stream(&format!("/Type/XObject/Subtype/Image/Width {w}/Height {h}/ColorSpace/DeviceRGB/BitsPerComponent 8{mask}"), &rgb))
    }
    pub fn finish(self, root: usize) -> Vec<u8> {
        let mut o = b"%PDF-1.7\n%\xe2\xe3\xcf\xd3\n".to_vec(); let mut pos = vec![];
        for (i, b) in self.objs.iter().enumerate() { pos.push(o.len()); o.extend(format!("{} 0 obj\n", i + 1).bytes()); o.extend(b); o.extend(b"\nendobj\n") }
        let x = o.len(); o.extend(format!("xref\n0 {}\n0000000000 65535 f \n", pos.len() + 1).bytes()); for p in &pos { o.extend(format!("{p:010} 00000 n \n").bytes()) }
        o.extend(format!("trailer\n<</Size {}/Root {root} 0 R>>\nstartxref\n{x}\n%%EOF", pos.len() + 1).bytes()); o
    }
}
fn rgb(c: u32) -> String { format!("{:.3} {:.3} {:.3}", (c >> 16 & 255) as f64 / 255.0, (c >> 8 & 255) as f64 / 255.0, (c & 255) as f64 / 255.0) }

/* ---------- лист на страницу ---------- */
fn wrap(fonts: &mut Fonts, f: usize, s: &str, size: f64, w: f64) -> Vec<String> {
    let mut out = vec![];
    for para in s.split('\n') { let mut line = String::new();
        for word in para.split_inclusive(' ') { if !line.is_empty() && fonts.width(f, &format!("{line}{}", word.trim_end()), size) > w { out.push(std::mem::take(&mut line)) }
            if fonts.width(f, word.trim_end(), size) > w { for c in word.chars() { if !line.is_empty() && fonts.width(f, &format!("{line}{c}"), size) > w { out.push(std::mem::take(&mut line)) } line.push(c) } } else { line.push_str(word) } }
        out.push(line) }
    out
}
fn draw(pdf: &mut Pdf, fonts: &mut Fonts, st: &Styles, s: &Sheet, d1904: bool, pages: &mut Vec<(String, f64, f64, Vec<(String, usize)>)>, marks: &mut Vec<(String, usize)>) {
    let style = |i: usize| st.xfs.get(i).unwrap_or(&st.xfs[0]);
    // Занятая область: клетки со значением, а также закрашенные и с границами.
    let used = |c: &Cell| !matches!(&c.v, Val::None) && !matches!(&c.v, Val::Text(t) if t.is_empty()) || { let x = style(c.s); x.fill.is_some_and(|f| f != 0xffffff) || st.borders.get(x.border).is_some_and(|b| b.side.iter().any(|s| s.is_some())) };
    let mut b: Option<(u32, u32, u32, u32)> = None; let mut grow = |r: u32, c: u32| b = Some(b.map_or((r, c, r, c), |q: (u32, u32, u32, u32)| (q.0.min(r), q.1.min(c), q.2.max(r), q.3.max(c))));
    for ((r, c), x) in &s.cells { if used(x) { grow(*r, *c) } }
    for p in &s.pics { grow(p.from.2, p.from.0); if let Some(t) = p.to { grow(t.2.min(p.from.2 + 400), t.0.min(MAX_COL)) } }
    let Some((r0, c0, mut r1, mut c1)) = b else { return };
    for m in &s.merges { if m.0 >= r0 && m.0 <= r1 && m.1 >= c0 && m.1 <= c1 && s.cells.get(&(m.0, m.1)).is_some_and(|c| used(c)) { r1 = r1.max(m.2.min(m.0 + 500)); c1 = c1.max(m.3.min(MAX_COL)) } }
    let px = |w: f64| ((256.0 * w + (128.0f64 / 7.0).trunc()) / 256.0 * 7.0).trunc() * 0.75;
    let colw = |c: u32| s.cols.iter().find(|k| c >= k.0 && c <= k.1).map_or(if s.def_w > 0.0 { px(s.def_w) } else { 48.0 }, |k| if k.3 { 0.0 } else { px(k.2) });
    // Картинка без второго края занимает столько клеток, сколько нужно по её размеру.
    for p in s.pics.iter().filter(|p| p.to.is_none()) { let (mut c, mut w) = (p.from.0, -p.from.1); while c < MAX_COL && { w += colw(c); w < p.ext.0 } { c += 1 } c1 = c1.max(c); let (mut r, mut h) = (p.from.2, -p.from.3); while r < p.from.2 + 400 && { h += s.heights.get(&r).copied().unwrap_or(s.def_h); h < p.ext.1 } { r += 1 } r1 = r1.max(r) }
    let num_w = (r1.to_string().len() as f64 * 5.0 + 10.0).max(22.0);
    let mut xs = vec![num_w]; for c in c0..=c1 { xs.push(xs.last().unwrap() + colw(c)) } let width = xs.last().unwrap() + 0.5; let x = |c: u32| xs[(c - c0) as usize];
    let mut merged: HashMap<(u32, u32), (u32, u32)> = HashMap::new(); let mut under = HashSet::new();
    for m in &s.merges { if m.0 < r0 || m.1 < c0 || m.0 > r1 || m.1 > c1 { continue } merged.insert((m.0, m.1), (m.2.min(r1), m.3.min(c1))); for r in m.0..=m.2.min(r1) { for c in m.1..=m.3.min(c1) { if (r, c) != (m.0, m.1) { under.insert((r, c)); } } } }
    // Высота строки, если в файле её нет: по самому крупному шрифту и переносам.
    let text = |c: &Cell| match &c.v { Val::None => String::new(), Val::Text(t) | Val::Err(t) => t.replace("\r\n", "\n"), Val::Bool(b) => if *b { "TRUE".into() } else { "FALSE".into() }, Val::Num(n) => format_value(*n, &style(c.s).fmt, d1904) };
    let mut ys = vec![0.0f64];
    for r in r0..=r1 { let h = if s.hidden.contains(&r) { 0.0 } else if let Some(h) = s.heights.get(&r) { *h } else { let mut h = s.def_h; for (k, c) in s.cells.range((r, c0)..=(r, c1)) { let q = style(c.s); let f = &st.fonts[q.font.min(st.fonts.len() - 1)]; let mut n = 1; if (q.wrap || matches!(&c.v, Val::Text(t) if t.contains('\n'))) && !merged.contains_key(k) { let id = fonts.get(&f.name, f.b, f.i); n = wrap(fonts, id, &text(c), f.size, (colw(k.1) - 5.0).max(4.0)).len().min(60) } if !matches!(c.v, Val::None) { h = h.max(n as f64 * f.size * 1.28 + 1.0) } } h }; ys.push(ys.last().unwrap() + h) }
    marks.push((s.name.clone(), pages.len()));
    let hf = fonts.get("Segoe UI", false, false);
    let mut top = r0;
    while top <= r1 {
        let end = (top + ROWS - 1).min(r1); let first = top == r0; let off = if first { HEAD_H } else { 0.0 }; let y0 = ys[(top - r0) as usize]; let height = ys[(end + 1 - r0) as usize] - y0 + off + if end == r1 { 0.5 } else { 0.0 };
        let y = |r: u32| height - off - (ys[(r - r0) as usize] - y0); let mut o = String::new(); let mut res: Vec<(String, usize)> = vec![];
        o += "1 1 1 rg\n"; o += &format!("0 0 {width:.2} {height:.2} re f\n");
        // заголовки столбцов и строк
        o += "0.953 0.957 0.965 rg\n"; if first { o += &format!("0 {:.2} {width:.2} {HEAD_H} re f\n", height - HEAD_H) } o += &format!("0 0 {num_w:.2} {height:.2} re f\n");
        let cells: Vec<(&(u32, u32), &Cell)> = s.cells.range((top.saturating_sub(500).max(r0), 0)..=(end, u32::MAX)).filter(|(k, _)| k.1 >= c0 && k.1 <= c1 && (k.0 >= top || merged.contains_key(k))).collect();
        let rect = |k: &(u32, u32)| { let (r2, c2) = merged.get(k).copied().unwrap_or(*k); let r2 = r2.min(end); let ra = k.0.max(top); if r2 < top { return None } Some((x(k.1), y(r2 + 1), xs[(c2 - c0 + 1) as usize], y(ra))) };
        if s.grid { o += "0.85 0.86 0.88 RG 0.4 w\n"; for r in top..=end + 1 { let yy = y(r); o += &format!("0 {yy:.2} m {width:.2} {yy:.2} l\n") } for (i, v) in xs.iter().enumerate() { if i == 0 || xs[i] != xs[i - 1] { o += &format!("{v:.2} 0 m {v:.2} {height:.2} l\n") } } o += "S\n" }
        for (k, c) in &cells { if under.contains(*k) { continue } let q = style(c.s); let Some(b) = rect(k) else { continue }; if q.fill.is_some() || merged.contains_key(*k) { o += &format!("{} rg {:.2} {:.2} {:.2} {:.2} re f\n", rgb(q.fill.unwrap_or(0xffffff)), b.0, b.1, b.2 - b.0, b.3 - b.1); if merged.contains_key(*k) && s.grid && q.fill.is_none() { o += &format!("0.85 0.86 0.88 RG 0.4 w {:.2} {:.2} {:.2} {:.2} re S\n", b.0, b.1, b.2 - b.0, b.3 - b.1) } } }
        for (k, c) in &cells { let q = style(c.s); let Some(bd) = st.borders.get(q.border) else { continue }; if k.0 < top { continue } let (xa, xb, yt, yb) = (x(k.1), xs[(k.1 - c0 + 1) as usize], y(k.0), y(k.0 + 1));
            for (i, sd) in bd.side.iter().enumerate() { if let Some((w, col, dash)) = sd { let (a, b, c, d) = match i { 0 => (xa, yb, xa, yt), 1 => (xb, yb, xb, yt), 2 => (xa, yt, xb, yt), _ => (xa, yb, xb, yb) }; o += &format!("{} RG {w} w {} d {a:.2} {b:.2} m {c:.2} {d:.2} l S\n", rgb(*col), if *dash { "[2 1.5] 0" } else { "[] 0" }) } } }
        o += "[] 0 d\n";
        let mut say = |o: &mut String, fonts: &mut Fonts, res: &mut Vec<(String, usize)>, f: usize, size: f64, col: u32, tx: f64, ty: f64, t: &str, rot: f64| { let n = format!("F{f}"); if !res.iter().any(|r| r.0 == n) { res.push((n.clone(), usize::MAX)) } let (c, sn) = (rot.cos(), rot.sin()); let k = if fonts.list[f].lean { 0.21 } else { 0.0 }; o.push_str(&format!("BT {} rg /{n} {size:.2} Tf {c:.4} {sn:.4} {:.4} {:.4} {tx:.2} {ty:.2} Tm {} Tj ET\n", rgb(col), -sn + k * c, c + k * sn, fonts.hex(f, t))) };
        if first { for c in c0..=c1 { let (a, b) = (x(c), xs[(c - c0 + 1) as usize]); if b - a < 4.0 { continue } let l = letters(c); let w = fonts.width(hf, &l, 8.0); say(&mut o, fonts, &mut res, hf, 8.0, 0x6b7078, (a + b - w) / 2.0, height - HEAD_H + 4.6, &l, 0.0) } }
        for r in top..=end { let (a, b) = (y(r + 1), y(r)); if b - a < 6.0 { continue } let l = r.to_string(); let w = fonts.width(hf, &l, 8.0); say(&mut o, fonts, &mut res, hf, 8.0, 0x6b7078, num_w - 5.0 - w, (a + b) / 2.0 - 2.8, &l, 0.0) }
        for (k, c) in &cells {
            if under.contains(*k) { continue } let t = text(c); if t.is_empty() { continue } let q = style(c.s); let f = st.fonts[q.font.min(st.fonts.len() - 1)].clone(); let id = fonts.get(&f.name, f.b, f.i); let Some(b) = rect(k) else { continue }; if b.2 - b.0 < 1.0 || b.3 - b.1 < 1.0 { continue }
            let numeric = matches!(c.v, Val::Num(_)); let mut col = f.c.unwrap_or(0); if col == 0xffffff && q.fill.is_none() { col = 0 }
            let align = match q.h.as_str() { "left" | "fill" | "justify" | "distributed" => 0, "right" => 2, "center" | "centerContinuous" => 1, _ => if numeric { 2 } else if matches!(c.v, Val::Bool(_) | Val::Err(_)) { 1 } else { 0 } };
            let ind = 2.2 + q.indent * 6.5; let inner = (b.2 - b.0 - 2.2 - ind).max(2.0);
            let lines: Vec<String> = if q.wrap && !numeric { wrap(fonts, id, &t, f.size, inner) } else if merged.contains_key(*k) || t.contains('\n') { t.split('\n').map(String::from).collect() } else { vec![t.replace('\n', " ")] };
            let lh = f.size * 1.25; let total = lh * lines.len() as f64; let (mut cx0, mut cx1) = (b.0, b.2); let widest = lines.iter().map(|l| fonts.width(id, l, f.size)).fold(0.0, f64::max);
            // Длинный текст, как в Excel, продолжается на пустые соседние клетки.
            if !q.wrap && !numeric && widest > inner && !merged.contains_key(*k) { let free = |c: u32| s.cells.get(&(k.0, c)).is_none_or(|q| matches!(q.v, Val::None)) && !under.contains(&(k.0, c)); if align != 2 { let mut n = k.1 + 1; while n <= c1 && cx1 - b.0 < widest + 6.0 && free(n) { cx1 = xs[(n - c0 + 1) as usize]; n += 1 } } if align != 0 { let mut n = k.1; while n > c0 && b.2 - cx0 < widest + 6.0 && free(n - 1) { n -= 1; cx0 = x(n) } } }
            // Обычное число Excel округляет под ширину клетки, решётки остаются для заданных форматов.
            let fit = if let (true, Val::Num(v), "General") = (widest > b.2 - b.0 - 4.0, &c.v, q.fmt.as_str()) { (0..9).rev().map(|d| { let t = format!("{v:.d$}"); if t.contains('.') { crate::dec(t.trim_end_matches('0').trim_end_matches('.').into()) } else { t } }).chain((0..5).rev().map(|d| { let e = v.abs().log10().floor() as i32; crate::dec(format!("{:.d$}E{}{:02}", v / 10f64.powi(e), if e < 0 { '-' } else { '+' }, e.abs())) })).find(|t| fonts.width(id, t, f.size) <= b.2 - b.0 - 4.0) } else { None };
            let lines = if let Some(t) = fit { vec![t] } else if numeric && widest > b.2 - b.0 { let one = fonts.width(id, "#", f.size).max(1.0); vec!["#".repeat(((b.2 - b.0 - 2.0) / one).max(1.0) as usize)] } else { lines };
            o += &format!("q {:.2} {:.2} {:.2} {:.2} re W n\n", cx0, b.1, cx1 - cx0, b.3 - b.1);
            if q.rot != 0 { let deg = if q.rot == 255 { 90.0 } else if q.rot > 90 { 90.0 - q.rot as f64 } else { q.rot as f64 }; let a = deg.to_radians(); let line = lines.join(" "); let w = fonts.width(id, &line, f.size); let (mx, my) = ((b.0 + b.2) / 2.0, (b.1 + b.3) / 2.0); let (dx, dy) = (-w / 2.0, -f.size * 0.36); say(&mut o, fonts, &mut res, id, f.size, col, mx + dx * a.cos() - dy * a.sin(), my + dx * a.sin() + dy * a.cos(), &line, a) }
            else { let base = match q.v.as_str() { "top" => b.3 - 1.0, "center" | "justify" | "distributed" => (b.1 + b.3 + total) / 2.0, _ => b.1 + total + 0.6 };
                for (i, l) in lines.iter().enumerate() { let l = l.trim_end(); if l.is_empty() { continue } let w = fonts.width(id, l, f.size); let tx = match align { 0 => b.0 + ind, 1 => (b.0 + b.2 - w) / 2.0, _ => b.2 - ind - w }; let ty = base - lh * i as f64 - f.size * 0.98; if ty > b.3 + lh || ty < b.1 - lh { continue } say(&mut o, fonts, &mut res, id, f.size, col, tx, ty, l, 0.0);
                    if f.u { o += &format!("{} RG 0.6 w {tx:.2} {:.2} m {:.2} {:.2} l S\n", rgb(col), ty - f.size * 0.1, tx + w, ty - f.size * 0.1) } if f.s { o += &format!("{} RG 0.6 w {tx:.2} {:.2} m {:.2} {:.2} l S\n", rgb(col), ty + f.size * 0.28, tx + w, ty + f.size * 0.28) } } }
            o += "Q\n"
        }
        for p in &s.pics { let px = |c: u32, d: f64| x(c.clamp(c0, c1)) + d; let py = |r: u32, d: f64| ys[(r.clamp(r0, r1) - r0) as usize] + d; let (a, t) = (px(p.from.0, p.from.1), py(p.from.2, p.from.3)); let (w, h) = p.to.map_or(p.ext, |q| (px(q.0, q.1) - a, py(q.2, q.3) - t)); if t + h < y0 || t > ys[(end + 1 - r0) as usize] || w <= 0.0 || h <= 0.0 { continue } if let Some(i) = pdf.image(&p.data) { let n = format!("I{i}"); o += &format!("q {w:.2} 0 0 {h:.2} {a:.2} {:.2} cm /{n} Do Q\n", height - off - (t - y0) - h); res.push((n, i)) } }
        pages.push((o, width, height, res)); top = end + 1;
    }
}

pub fn to_pdf(data: Vec<u8>, ext: &str) -> R<Vec<u8>> {
    let mut d1904 = false;
    let (st, sheets) = if ext == "csv" || ext == "tsv" { (styles("<x/>", &[]), vec![csv(&data, ext)]) } else {
        let mut z = Zip(zip::ZipArchive::new(std::io::Cursor::new(data)).map_err(|_| "format")?);
        let book = "xl/workbook.xml"; let wb = z.text(book).ok_or("format")?; let rels = z.rels(book); let mut list = vec![];
        walk(&wb, |e| if let Ev::Open(e) = e { match e.local_name().as_ref() { "workbookPr" => d1904 = on(e, "date1904"), "sheet" => if at(e, "state").is_none_or(|s| s == "visible") { list.push((at(e, "name").unwrap_or_default(), at(e, "id").unwrap_or_default())) }, _ => {} } })?;
        let mut theme = vec![0u32, 0xffffff, 0x44546a, 0xe7e6e6, 0x4472c4, 0xed7d31, 0xa5a5a5, 0xffc000, 0x5b9bd5, 0x70ad47];
        if let Some(x) = z.text("xl/theme/theme1.xml") { let mut got = vec![]; let mut inside = false; let _ = walk(&x, |e| match e { Ev::Open(e) => match e.local_name().as_ref() { "clrScheme" => inside = true, "srgbClr" if inside => got.push(at(e, "val").and_then(|v| u32::from_str_radix(&v, 16).ok()).unwrap_or(0)), "sysClr" if inside => got.push(at(e, "lastClr").and_then(|v| u32::from_str_radix(&v, 16).ok()).unwrap_or(0)), _ => {} }, Ev::Close("clrScheme") => inside = false, _ => {} }); if got.len() >= 10 { theme = got } }
        let mut strings = vec![]; if let Some(x) = z.text("xl/sharedStrings.xml") { let (mut cur, mut take, mut ph) = (String::new(), false, false); walk(&x, |e| match e { Ev::Open(e) => match e.local_name().as_ref() { "si" => cur.clear(), "t" => take = !ph, "rPh" => ph = true, _ => {} }, Ev::Text(t) => if take { cur.push_str(t) }, Ev::Close(n) => match n { "si" => strings.push(std::mem::take(&mut cur)), "t" => take = false, "rPh" => ph = false, _ => {} } })? }
        let st = styles(&z.text("xl/styles.xml").unwrap_or_else(|| "<x/>".into()), &theme); let mut out = vec![];
        for (n, id) in list { if let Some(p) = rels.get(&id) { if p.contains("worksheets") { out.push(read_sheet(&mut z, p, n, &strings)?) } } }
        (st, out)
    };
    let (mut pdf, mut fonts, mut pages, mut marks) = (Pdf::new(), Fonts::new(), vec![], vec![]);
    for s in &sheets { draw(&mut pdf, &mut fonts, &st, s, d1904, &mut pages, &mut marks) }
    if pages.is_empty() { return Err("emptySheet".into()) }
    let used: BTreeSet<usize> = pages.iter().flat_map(|p| p.3.iter().filter(|r| r.1 == usize::MAX).filter_map(|r| r.0[1..].parse().ok())).collect();
    let ids: HashMap<usize, usize> = used.iter().map(|k| (*k, pdf.font(&fonts.list[*k]))).collect();
    let tree = pdf.objs.len() + pages.len() * 2 + 1; let mut kids = vec![];
    for (o, w, h, res) in &pages { let c = pdf.stream("", o.as_bytes()); let f: String = res.iter().filter(|r| r.1 == usize::MAX).map(|r| format!("/{} {} 0 R", r.0, ids[&r.0[1..].parse::<usize>().unwrap()])).collect(); let x: String = res.iter().filter(|r| r.1 != usize::MAX).map(|r| format!("/{} {} 0 R", r.0, r.1)).collect(); kids.push(pdf.add(format!("<</Type/Page/Parent {tree} 0 R/MediaBox[0 0 {w:.2} {h:.2}]/Contents {c} 0 R/Resources<</Font<<{f}>>/XObject<<{x}>>>>>>"))) }
    pdf.add(format!("<</Type/Pages/Count {}/Kids[{}]>>", kids.len(), kids.iter().map(|k| format!("{k} 0 R ")).collect::<String>()));
    let ol = pdf.objs.len() + 1; let n = marks.len();
    pdf.add(format!("<</Type/Outlines/First {} 0 R/Last {} 0 R/Count {n}>>", ol + 1, ol + n));
    for (i, (name, p)) in marks.iter().enumerate() { let t: String = "\u{feff}".encode_utf16().chain(name.encode_utf16()).map(|u| format!("{u:04X}")).collect(); pdf.add(format!("<</Title<{t}>/Parent {ol} 0 R/Dest[{} 0 R/Fit]{}{}>>", kids[*p], if i > 0 { format!("/Prev {} 0 R", ol + i) } else { String::new() }, if i + 1 < n { format!("/Next {} 0 R", ol + i + 2) } else { String::new() })); }
    let root = pdf.add(format!("<</Type/Catalog/Pages {tree} 0 R/Outlines {ol} 0 R>>"));
    Ok(pdf.finish(root))
}

fn csv(data: &[u8], ext: &str) -> Sheet {
    let text = if data.starts_with(&[0xff, 0xfe]) { String::from_utf16_lossy(&data[2..].chunks_exact(2).map(|b| u16::from_le_bytes([b[0], b[1]])).collect::<Vec<_>>()) } else { match std::str::from_utf8(data) { Ok(s) => s.trim_start_matches('\u{feff}').into(), Err(_) => data.iter().map(|b| cp1251(*b)).collect() } };
    let line = text.lines().next().unwrap_or(""); let sep = if ext == "tsv" { '\t' } else { [';', ',', '\t'].into_iter().max_by_key(|c| line.matches(*c).count()).unwrap() };
    let mut s = Sheet { name: "CSV".into(), def_h: 15.0, grid: true, ..Default::default() }; let (mut r, mut c, mut q, mut cur) = (1u32, 1u32, false, String::new()); let mut wide: BTreeMap<u32, usize> = BTreeMap::new(); let mut it = text.chars().peekable();
    let mut put = |r: u32, c: u32, v: String| { if v.is_empty() || c > MAX_COL { return } let w = wide.entry(c).or_insert(4); *w = (*w).max(v.chars().count().min(60)); let n = v.trim().replace(',', "."); let v = if !(crate::en() && v.contains(',')) && !n.is_empty() && n.len() < 16 && !(n.starts_with('0') && n.len() > 1 && !n.starts_with("0.")) && n.chars().all(|c| c.is_ascii_digit() || ".-".contains(c)) { n.parse().map(Val::Num).unwrap_or(Val::Text(v)) } else { Val::Text(v) }; s.cells.insert((r, c), Cell { v, s: 0 }); };
    while let Some(ch) = it.next() { if q { if ch == '"' { if it.peek() == Some(&'"') { cur.push('"'); it.next(); } else { q = false } } else { cur.push(ch) } } else if ch == '"' { q = true } else if ch == sep { put(r, c, std::mem::take(&mut cur)); c += 1 } else if ch == '\n' { put(r, c, std::mem::take(&mut cur)); r += 1; c = 1 } else if ch != '\r' { cur.push(ch) } }
    put(r, c, cur); s.cols = wide.into_iter().map(|(c, w)| (c, c, w as f64 * 1.1 + 2.0, false, 0)).collect(); s
}
fn cp1251(b: u8) -> char { match b { 0..=0x7f => b as char, 0xa8 => 'Ё', 0xb8 => 'ё', 0xaa => 'Є', 0xba => 'є', 0xaf => 'Ї', 0xbf => 'ї', 0xb2 => 'І', 0xb3 => 'і', 0xa5 => 'Ґ', 0xb4 => 'ґ', 0xb9 => '№', 0xa0 => '\u{a0}', 0xab => '«', 0xbb => '»', 0x93 | 0x94 => '"', 0x92 => '’', 0x96 => '–', 0x97 => '—', 0xc0..=0xff => char::from_u32(0x410 + (b - 0xc0) as u32).unwrap(), _ => '?' } }

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn formats() {
        for (v, f, want) in [(1234.5, "#,##0.00", "1\u{a0}234,50"), (0.256, "0.0%", "25,6%"), (45000.0, "dd.mm.yyyy", "15.03.2023"), (45000.75, "dd.mm.yyyy hh:mm", "15.03.2023 18:00"), (-5.0, "0;(0)", "(5)"), (1500.0, "#,##0\" €\"", "1\u{a0}500 €"), (0.5, "[h]:mm", "12:00"), (12345678.0, "0.00E+00", "1.23E+07"), (3.0, "General", "3"), (0.1 + 0.2, "General", "0,3"), (1.0, "yyyy-mm-dd", "1900-01-01"), (0.5, "#.##", ",5"), (7.0, "000", "007"), (-3.5, "0.0", "-3,5"), (99.0, "[$€-407] 0", "€ 99")] { assert_eq!(format_value(v, f, false), want, "{v} {f}") }
        assert_eq!(format_value(45000.0, "ddd, d mmm yyyy", false), "ср, 15 бер 2023");
        crate::EN.store(true, std::sync::atomic::Ordering::Relaxed);
        let got: Vec<String> = [(1234.5, "#,##0.00"), (0.256, "0.0%"), (0.1 + 0.2, "General"), (45000.0, "ddd, d mmm yyyy"), (45000.0, "dddd, d mmmm yyyy"), (45000.0, "dd.mm.yyyy")].iter().map(|(v, f)| format_value(*v, f, false)).collect();
        crate::EN.store(false, std::sync::atomic::Ordering::Relaxed);
        assert_eq!(got, ["1,234.50", "25.6%", "0.3", "Wed, 15 Mar 2023", "Wednesday, 15 March 2023", "15.03.2023"]);
    }
}
