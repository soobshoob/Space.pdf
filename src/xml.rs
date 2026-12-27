//! Дерево XML и чтение частей файла Office.
use quick_xml::{events::Event, Reader};
use std::collections::HashMap;
use std::io::Read;

/// Узел без пространства имён в имени; `ns` хранит приставку, чтобы отличать `m:r` от `w:r`.
#[derive(Clone, Default, Debug)]
pub struct Node { pub ns: String, pub name: String, pub attrs: Vec<(String, String)>, pub kids: Vec<Node>, pub text: String }
static NIL: Node = Node { ns: String::new(), name: String::new(), attrs: vec![], kids: vec![], text: String::new() };
impl Node {
    pub fn at(&self, k: &str) -> Option<&str> { self.attrs.iter().find(|a| a.0 == k).map(|a| a.1.as_str()) }
    pub fn num(&self, k: &str) -> Option<f64> { self.at(k)?.trim_end_matches('%').parse::<f64>().ok().filter(|v| v.is_finite()).map(|v| v.clamp(-1e10, 1e10)) }
    pub fn get(&self, k: &str) -> Option<&Node> { self.kids.iter().find(|n| n.name == k) }
    /// Путь из имён через косую черту; если чего-то нет, пустой узел.
    pub fn go(&self, path: &str) -> &Node { let mut n = self; for k in path.split('/') { match n.get(k) { Some(x) => n = x, None => return &NIL } } n }
    pub fn has(&self, path: &str) -> bool { !self.go(path).name.is_empty() }
    pub fn all<'a>(&'a self, k: &'a str) -> impl Iterator<Item = &'a Node> + 'a { self.kids.iter().filter(move |n| n.name == k) }
    pub fn val(&self) -> Option<&str> { self.at("val") }
    /// Переключатель вроде `<w:b/>`: есть и не выключен.
    pub fn flag(&self, k: &str) -> Option<bool> { self.get(k).map(|n| !matches!(n.val(), Some("0") | Some("false") | Some("off") | Some("none"))) }
    pub fn on(&self, k: &str) -> bool { matches!(self.at(k), Some("1") | Some("true") | Some("on")) }
    pub fn find(&self, k: &str) -> Option<&Node> { for n in &self.kids { if n.name == k { return Some(n) } if let Some(x) = n.find(k) { return Some(x) } } None }
    pub fn every<'a>(&'a self, k: &str, out: &mut Vec<&'a Node>) { for n in &self.kids { if n.name == k { out.push(n) } n.every(k, out) } }
    pub fn full(&self) -> String { let mut s = self.text.clone(); for k in &self.kids { s += &k.full() } s }
}
fn entity(n: &str) -> String {
    match n { "amp" => "&".into(), "lt" => "<".into(), "gt" => ">".into(), "quot" => "\"".into(), "apos" => "'".into(),
        _ => n.strip_prefix('#').and_then(|d| if let Some(h) = d.strip_prefix(['x', 'X']) { u32::from_str_radix(h, 16).ok() } else { d.parse().ok() }).and_then(char::from_u32).map(String::from).unwrap_or_default() }
}
/// Разбирает XML в дерево. Из пар «новый вид / запасной вид» сразу берётся тот, который программа умеет рисовать.
pub fn parse(xml: &str) -> Result<Node, String> {
    let mut r = Reader::from_str(xml); let mut st = vec![Node::default()];
    let open = |e: &quick_xml::events::BytesStart| { let q = e.name(); let q: &str = q.as_ref(); let (ns, name) = q.split_once(':').unwrap_or(("", q));
        Node { ns: ns.into(), name: name.into(), attrs: e.attributes().with_checks(false).flatten().filter(|a| !a.key.as_ref().starts_with("xmlns")).map(|a| { let k: &str = a.key.as_ref(); let k = if k == "r:id" { "rid" } else { k.split_once(':').map_or(k, |p| p.1) }; (k.to_string(), a.unescape_value().map(|v| v.into_owned()).unwrap_or_default()) }).collect(), kids: vec![], text: String::new() } };
    fn close(st: &mut Vec<Node>) { if st.len() < 2 { return } let n = st.pop().unwrap(); let up = st.last_mut().unwrap();
        if n.name == "AlternateContent" { let know = ["wps", "wpg", "wpc", "a14", "p14", "wp14", "w14", "a16", "v2", "p15", "x14"]; let mut n = n;
            let k = n.kids.iter().position(|c| c.name == "Choice" && c.at("Requires").unwrap_or("").split(' ').all(|r| know.contains(&r)) && c.find("contentPart").is_none() && c.find("oleObj").is_none()).or(n.kids.iter().position(|c| c.name == "Fallback")); if let Some(k) = k { up.kids.extend(std::mem::take(&mut n.kids[k].kids)) } }
        else { up.kids.push(n) } }
    loop { match r.read_event().map_err(|e| e.to_string())? {
        Event::Start(e) => { if st.len() > 400 { return Err("format".into()) } st.push(open(&e)) }
        Event::Empty(e) => { st.push(open(&e)); close(&mut st) }
        Event::End(_) => close(&mut st),
        Event::Text(t) => { let t: &str = &t; let n = st.last_mut().unwrap(); if matches!(n.name.as_str(), "t" | "tableStyleId" | "delText" | "instrText" | "v" | "f" | "posOffset" | "align" | "pctWidth" | "pctHeight" | "sizeRelH") { n.text.push_str(t) } }
        Event::CData(t) => { let t: &str = &t; st.last_mut().unwrap().text.push_str(t) }
        Event::GeneralRef(t) => { let n: &str = &t; let s = entity(n); st.last_mut().unwrap().text.push_str(&s) }
        Event::Eof => break, _ => {} } }
    while st.len() > 1 { close(&mut st) }
    st.pop().unwrap().kids.into_iter().next().ok_or_else(|| "format".into())
}

#[derive(Clone)]
pub struct Rel { pub to: String, pub kind: String, pub ext: bool }
pub struct Pack { z: zip::ZipArchive<std::io::Cursor<Vec<u8>>> }
impl Pack {
    pub fn new(data: Vec<u8>) -> Result<Pack, String> { zip::ZipArchive::new(std::io::Cursor::new(data)).map(|z| Pack { z }).map_err(|_| "format".into()) }
    pub fn bytes(&mut self, n: &str) -> Option<Vec<u8>> {
        let n = n.trim_start_matches('/'); let k = match self.z.index_for_name(n) { Some(k) => k, None => { let l = n.to_lowercase(); (0..self.z.len()).find(|&i| self.z.name_for_index(i).is_some_and(|x| x.to_lowercase() == l))? } };
        let f = self.z.by_index(k).ok()?; let mut v = vec![]; f.take(400_000_000).read_to_end(&mut v).ok()?; Some(v) }
    pub fn node(&mut self, n: &str) -> Option<Node> { let b = self.bytes(n)?; let s = if b.starts_with(&[0xff, 0xfe]) { String::from_utf16_lossy(&b[2..].chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).collect::<Vec<_>>()) } else { String::from_utf8_lossy(&b).trim_start_matches('\u{feff}').to_string() }; parse(&s).ok() }
    pub fn rels(&mut self, part: &str) -> HashMap<String, Rel> {
        let (dir, file) = part.rsplit_once('/').unwrap_or(("", part)); let Some(x) = self.node(&format!("{dir}/_rels/{file}.rels")) else { return HashMap::new() };
        x.kids.iter().filter_map(|r| { let ext = r.at("TargetMode") == Some("External"); let t = r.at("Target")?; Some((r.at("Id")?.to_string(), Rel { to: if ext { t.into() } else { join(dir, t) }, kind: r.at("Type")?.rsplit('/').next()?.into(), ext })) }).collect()
    }
}
fn join(dir: &str, t: &str) -> String {
    if let Some(a) = t.strip_prefix('/') { return a.into(); }
    let mut p: Vec<&str> = dir.split('/').filter(|s| !s.is_empty()).collect();
    for s in t.split('/') { match s { ".." => { p.pop(); } "." | "" => {} s => p.push(s) } } p.join("/")
}
