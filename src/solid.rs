//! 3D-модели внутри PDF. Сама модель лежит в аннотации страницы, PDFium её не отдаёт, поэтому файл читается ещё раз отдельно.
use lopdf::{Dictionary, Document, Object};
use serde_json::{json, Value};

#[derive(Default)]
pub struct Part { pub name: String, pub first: u32, pub count: u32, pub efirst: u32, pub ecount: u32 }
/// Модель, готовая к показу: всё уже стоит на своих местах.
#[derive(Default)]
pub struct Model { pub pos: Vec<f32>, pub nrm: Vec<i16>, pub col: Vec<u8>, pub idx: Vec<u32>, pub edges: Vec<f32>, pub parts: Vec<Part>, /** миллиметров в единице */ pub unit: f64, /** тел без сетки */ pub lost: usize, pub warn: Vec<String> }

fn dict<'a>(d: &'a Document, o: &'a Object) -> Option<&'a Dictionary> { match d.dereference(o).ok()?.1 { Object::Dictionary(v) => Some(v), Object::Stream(s) => Some(&s.dict), _ => None } }
fn list<'a>(d: &'a Document, o: Option<&'a Object>) -> Vec<&'a Object> { o.and_then(|o| d.dereference(o).ok()).and_then(|o| o.1.as_array().ok()).map(|v| v.iter().collect()).unwrap_or_default() }
fn name(o: Option<&Object>) -> &[u8] { o.and_then(|o| o.as_name().ok()).unwrap_or(b"") }

/// Аннотации с моделью на странице, в порядке PDF.
fn find(d: &Document, index: usize) -> Vec<&Object> {
    let Some(page) = d.page_iter().nth(index).and_then(|p| d.get_dictionary(p).ok()) else { return vec![] };
    list(d, page.get(b"Annots").ok()).into_iter().filter(|a| dict(d, a).is_some_and(|a| name(a.get(b"Subtype").ok()) == b"3D" || name(a.get(b"Subtype").ok()) == b"RichMedia")).collect()
}

/// Модель и её описание одним куском: длина описания, описание, затем массивы подряд.
pub fn load(path: &str, password: &str, index: usize, nth: usize) -> Result<Vec<u8>, String> {
    let raw = std::fs::read(path).map_err(|e| e.to_string())?;
    let d = if password.is_empty() { Document::load_mem(&raw) } else { Document::load_mem_with_password(&raw, password) }.map_err(|e| e.to_string())?;
    let a = find(&d, index); let a = dict(&d, a.get(nth).ok_or("no model")?).ok_or("no model")?;
    let (data, view) = if name(a.get(b"Subtype").ok()) == b"3D" { (a.get(b"3DD").ok().and_then(|o| d.dereference(o).ok()).map(|o| o.1), a.get(b"3DV").ok()) } else { (rich(&d, a), None) };
    // Ссылка на модель другой аннотации.
    let data = match data { Some(Object::Dictionary(r)) => r.get(b"3DD").ok().and_then(|o| d.dereference(o).ok()).map(|o| o.1), o => o };
    let Some(Object::Stream(s)) = data else { return Err("no model".into()) };
    let body = s.decompressed_content().unwrap_or_else(|_| s.content.clone());
    let m = if body.starts_with(b"PRC") { crate::prc::read(&body)? } else if body.starts_with(b"U3D\0") { return Err("u3d".into()) } else { return Err("kind".into()) };
    let view = view.and_then(|v| dict(&d, v)).or_else(|| list(&d, s.dict.get(b"VA").ok()).first().and_then(|v| dict(&d, v)));
    let num = |o: &Object| o.as_float().map(|v| v as f64).or_else(|_| o.as_i64().map(|v| v as f64)).ok();
    let cam: Vec<f64> = view.map(|v| list(&d, v.get(b"C2W").ok()).into_iter().filter_map(num).collect()).unwrap_or_default();
    Ok(pack(&m, json!({ "cam": cam })))
}
/// RichMedia: модель лежит среди вложенных файлов.
fn rich<'a>(d: &'a Document, a: &'a Dictionary) -> Option<&'a Object> {
    let c = dict(d, a.get(b"RichMediaContent").ok()?)?; let names = dict(d, c.get(b"Assets").ok()?)?;
    list(d, names.get(b"Names").ok()).into_iter().skip(1).step_by(2).filter_map(|f| { let e = dict(d, dict(d, f)?.get(b"EF").ok()?)?; Some(d.dereference(e.get(b"F").ok()?).ok()?.1) }).find(|o| matches!(o, Object::Stream(s) if { let b = s.decompressed_content().unwrap_or_else(|_| s.content.clone()); b.starts_with(b"PRC") || b.starts_with(b"U3D\0") }))
}

fn pack(m: &Model, mut head: Value) -> Vec<u8> {
    head["unit"] = json!(m.unit); head["lost"] = json!(m.lost); head["warn"] = json!(m.warn); head["v"] = json!(m.pos.len() / 3); head["i"] = json!(m.idx.len()); head["e"] = json!(m.edges.len() / 3);
    head["parts"] = m.parts.iter().map(|p| json!([p.name, p.first, p.count, p.efirst, p.ecount])).collect();
    let mut h = head.to_string().into_bytes(); while h.len() % 4 != 0 { h.push(b' ') }
    let mut o = Vec::with_capacity(4 + h.len() + m.pos.len() * 4 + m.nrm.len() * 2 + m.col.len() + m.idx.len() * 4 + m.edges.len() * 4);
    o.extend((h.len() as u32).to_le_bytes()); o.extend(h); for v in &m.pos { o.extend(v.to_le_bytes()) } for v in &m.nrm { o.extend(v.to_le_bytes()) } o.extend(&m.col); for v in &m.idx { o.extend(v.to_le_bytes()) } for v in &m.edges { o.extend(v.to_le_bytes()) } o
}
