//! Общий вход в ядро: им пользуются и окно программы, и тестовый сервер.
pub mod chart;
pub mod docx;
pub mod emf;
pub mod paint;
pub mod xml;
pub mod engine;
pub mod math;
pub mod office;
pub mod pptx;
pub mod progress;
pub mod shapes;
pub mod sheet;
pub mod text;
pub mod prc;
pub mod solid;
pub mod wall;
pub mod word;
mod pdfium;
pub mod update;

/// Язык интерфейса. От него зависят названия месяцев и дробный знак на страницах, которые программа рисует сама.
static EN: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
pub fn en() -> bool { EN.load(std::sync::atomic::Ordering::Relaxed) }
/// Число, записанное с точкой, со знаком дробной части нужного языка.
pub fn dec(s: String) -> String { if en() { s } else { s.replace('.', ",") } }

use engine::{Engine, PageRef, Tile};
use serde_json::{json, Value};
use std::path::PathBuf;
use std::sync::{Mutex, OnceLock};

static CORE: OnceLock<Result<Mutex<Engine>, String>> = OnceLock::new();

fn library() -> PathBuf {
    let name = if cfg!(windows) { "pdfium.dll" } else { "libpdfium.so" };
    let near = std::env::current_exe().ok().and_then(|p| p.parent().map(|d| d.join(name)));
    match near { Some(p) if p.exists() => p, _ => PathBuf::from(if cfg!(windows) { "lib/win" } else { "lib/linux" }).join(name) }
}

fn core() -> Result<std::sync::MutexGuard<'static, Engine>, String> {
    let c = CORE.get_or_init(|| Engine::new(&library()).map(Mutex::new)).as_ref().map_err(Clone::clone)?;
    Ok(c.lock().unwrap_or_else(|e| e.into_inner()))
}

pub fn call(cmd: &str, a: &Value) -> Result<Value, String> {
    let id = a["id"].as_u64().unwrap_or(0) as u32;
    let index = a["index"].as_i64().unwrap_or(0) as i32;
    let path = a["path"].as_str().unwrap_or("");
    let job = a["job"].as_u64().unwrap_or(0);
    let pages = |v: &Value| serde_json::from_value::<Vec<PageRef>>(v.clone()).map_err(|e| e.to_string());
    match cmd {
        "open" => {
            if let Some(l) = a["lang"].as_str() { EN.store(l == "en", std::sync::atomic::Ordering::Relaxed) }
            let src = PathBuf::from(path);
            if !src.exists() { return Err("missing".into()) }
            // Файл Office сначала превращается в страницы; ядро в это время свободно и рисует открытый документ.
            let Some(kind) = office::kind(&src) else { return core()?.open(path, a["password"].as_str(), a["raw"].as_bool().unwrap_or(false)) };
            let (ready, own) = office::view(&src, job, a["exact"].as_bool().unwrap_or(false))?;
            let mut r = core()?.open(&ready.display().to_string(), None, true)?;
            r["path"] = json!(path); r["name"] = json!(src.file_name().map(|n| n.to_string_lossy().into_owned())); r["view"] = json!(kind); r["own"] = json!(own);
            // Листы книги: на какой странице начинается каждый и как он называется.
            if kind == "sheet" { let o = core()?.outline(r["id"].as_u64().unwrap_or(0) as u32)?; r["tops"] = Value::Object(o.as_array().into_iter().flatten().filter_map(|x| Some((x["page"].as_i64()?.to_string(), x["t"].clone()))).collect()); }
            Ok(r)
        }
        "close" => { core()?.close(id); Ok(Value::Null) }
        "page" => core()?.page_info(id, index),
        "text" => core()?.text(id, index, a["rot"].as_i64().unwrap_or(0) as i32),
        "find" => {
            let list: Vec<i32> = serde_json::from_value(a["pages"].clone()).map_err(|e| e.to_string())?;
            core()?.find(id, a["q"].as_str().unwrap_or(""), &list)
        }
        "outline" => core()?.outline(id),
        "solids" => core()?.solids(id, index),
        "fit" => { let b = serde_json::from_value(a["b"].clone()).map_err(|e| e.to_string())?; core()?.fit(id, index, &b) }
        "block" => core()?.block(id, index, a["x"].as_f64().unwrap_or(0.0), a["y"].as_f64().unwrap_or(0.0)),
        "pic" => core()?.pic(id, index, a["only"].as_i64().unwrap_or(-1) as i32),
        // Картинка, вставленная в программу, записывается в файл как есть.
        "write" => {
            use base64::Engine as _;
            let data = a["data"].as_str().and_then(|d| d.split_once(',')).map_or("", |p| p.1);
            let raw = base64::engine::general_purpose::STANDARD.decode(data).map_err(|_| "image")?;
            if !["png", "jpg", "jpeg"].contains(&PathBuf::from(path).extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default().as_str()) { return Err("image".into()); }
            std::fs::write(path, raw).map_err(|e| e.to_string())?;
            Ok(Value::Null)
        }
        "images" => core()?.images(id, index, path, a["only"].as_i64().map(|k| k as i32)),
        "save" => core()?.save(id, path, &pages(&a["pages"])?),
        "png" => core()?.png(path, pages(&json!([a["page"]]))?.remove(0)),
        // Другой формат: документ с правками собирается во временный PDF, а дальше страницу за страницей читает ядро.
        // Замок ядра берётся на одну страницу, поэтому открытый документ всё это время рисуется и листается.
        "export" => {
            let tmp = std::env::temp_dir().join(format!("space-export-{}-{job}.pdf", std::process::id())); let t = tmp.display().to_string();
            core()?.save(id, &t, &pages(&a["pages"])?)?;
            let r = (|| {
                let mut src = Export::new(&t)?; let mut step = |d: usize, n: usize| progress::set(job, "page", d, n);
                let data = if a["to"].as_str() == Some("txt") { plain_text(&mut src, &mut step)?.into_bytes() } else { docx::build(&mut src, &mut step)? };
                progress::set(job, "write", 1, 1); std::fs::write(path, data).map_err(|e| if e.raw_os_error() == Some(32) || e.kind() == std::io::ErrorKind::PermissionDenied { "busy".to_string() } else { e.to_string() })
            })();
            let _ = std::fs::remove_file(&tmp); progress::done(job); r.map(|_| Value::Null)
        }
        "progress" => Ok(progress::get(job)),
        // Тестовый документ для знакомства с программой.
        "sample" => {
            let (name, b): (_, &[u8]) = if a["lang"].as_str() == Some("en") { ("Test document.pdf", include_bytes!("../samples/tour-en.pdf")) } else { ("Тестовий документ.pdf", include_bytes!("../samples/tour-uk.pdf")) };
            let p = office::cache().join("tour"); std::fs::create_dir_all(&p).map_err(|e| e.to_string())?; let p = p.join(name);
            if std::fs::read(&p).map_or(true, |x| x != b) { std::fs::write(&p, b).map_err(|e| e.to_string())?; }
            Ok(json!(p.display().to_string()))
        }
        "wall" => wall::get(a["key"].as_str().unwrap_or("")),
        "cancel" => { progress::cancel(job); Ok(Value::Null) }
        "temp" => Ok(json!(std::env::temp_dir().join(format!("print-{}.pdf", std::process::id())).to_string_lossy())),
        _ => Err(format!("unknown command {cmd}")),
    }
}

/// Временный документ для экспорта; закрывается сам, даже если работа прервалась.
struct Export { id: u32, n: usize }
impl Export { fn new(path: &str) -> Result<Self, String> { let r = core()?.open(path, None, true)?; Ok(Export { id: r["id"].as_u64().unwrap_or(0) as u32, n: r["sizes"].as_array().map_or(0, |v| v.len()) }) } }
impl Drop for Export { fn drop(&mut self) { if let Ok(mut c) = core() { c.close(self.id) } } }
impl docx::Source for Export {
    fn count(&mut self) -> usize { self.n }
    fn raw(&mut self, i: usize) -> Result<docx::Raw, String> { core()?.raw(self.id, i as i32) }
    fn crop(&mut self, i: usize, r: docx::R4) -> Result<Vec<u8>, String> { core()?.crop(self.id, i as i32, r) }
    fn same(&mut self, i: usize, r: docx::R4, jpeg: &[u8]) -> bool { core().is_ok_and(|mut c| c.same(self.id, i as i32, r, jpeg)) }
}

/// Весь текст документа; страницы разделены пустой строкой. Начало файла помечено, чтобы Блокнот верно узнал UTF-8.
fn plain_text(src: &mut Export, step: &mut dyn FnMut(usize, usize) -> bool) -> Result<String, String> {
    let mut out = String::from("\u{feff}");
    for i in 0..src.n {
        if !step(i, src.n) { return Err("cancel".into()) }
        let t = core()?.text(src.id, i as i32, 0)?;
        out.extend(t.as_array().into_iter().flatten().step_by(5).filter_map(|c| char::from_u32(c.as_f64()? as u32)).filter(|c| !matches!(c, '\0' | '\u{2}' | '\u{fffe}')));
        out.push_str("\r\n\r\n");
    }
    if out.trim_matches(['\u{feff}', '\r', '\n', ' ']).is_empty() { return Err("emptyText".into()) } Ok(out)
}

/// Плитка по строке запроса `id=1&i=0&r=0&s=1.5&x=0&y=0&w=800&h=600&p=white`
pub fn tile(query: &str) -> Result<Vec<u8>, String> {
    let plain = |p: &str| -> Result<String, String> {
        let (b, mut out, mut i) = (p.as_bytes(), vec![], 0);
        while i < b.len() {
            let hex = if b[i] == b'%' { b.get(i + 1..i + 3).and_then(|h| u8::from_str_radix(std::str::from_utf8(h).ok()?, 16).ok()) } else { None };
            match hex { Some(v) => { out.push(v); i += 3 } None => { out.push(b[i]); i += 1 } }
        }
        String::from_utf8(out).map_err(|_| "text".to_string())
    };
    // m3=описание: 3D-модель страницы; ядро тем временем свободно
    if let Some(p) = query.strip_prefix("m3=") {
        let q: Value = serde_json::from_str(&plain(p)?).map_err(|e| e.to_string())?;
        return solid::load(q["path"].as_str().unwrap_or(""), q["password"].as_str().unwrap_or(""), q["i"].as_u64().unwrap_or(0) as usize, q["n"].as_u64().unwrap_or(0) as usize);
    }
    // ed=описание: исправленная строка шрифтом документа
    if let Some(p) = query.strip_prefix("ed=") {
        let q: Value = serde_json::from_str(&plain(p)?).map_err(|e| e.to_string())?;
        let a: engine::Annot = serde_json::from_value(q["a"].clone()).map_err(|e| e.to_string())?;
        let n = |k: usize| q["r"][k].as_f64().unwrap_or(0.0);
        return core()?.line_tile(q["id"].as_u64().unwrap_or(0) as u32, q["i"].as_i64().unwrap_or(0) as i32, &a, [n(0), n(1), n(2), n(3)], q["s"].as_f64().unwrap_or(1.0).clamp(0.1, 12.0), q["p"].as_str().unwrap_or(""));
    }
    // img=путь: файл картинки, которую вставляют в документ
    if let Some(p) = query.strip_prefix("img=") {
        let path = PathBuf::from(plain(p)?);
        let ext = path.extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default();
        if !["png", "jpg", "jpeg", "webp", "bmp", "gif"].contains(&ext.as_str()) { return Err("image".into()); }
        return std::fs::read(path).map_err(|e| e.to_string());
    }
    let (mut id, mut t) = (0, Tile { index: 0, rot: 0, scale: 1.0, x: 0, y: 0, w: 1, h: 1, paper: String::new() });
    for (k, v) in query.split('&').filter_map(|p| p.split_once('=')) {
        let n = v.parse::<f64>().unwrap_or(0.0);
        match k {
            "id" => id = n as u32,
            "i" => t.index = n as i32,
            "r" => t.rot = (n as i32).rem_euclid(4),
            "s" => t.scale = n.clamp(0.01, 50.0),
            "x" => t.x = n as i32,
            "y" => t.y = n as i32,
            "w" => t.w = n as i32,
            "h" => t.h = n as i32,
            "p" => t.paper = v.into(),
            _ => {}
        }
    }
    core()?.tile(id, &t)
}
