//! Общий вход в ядро: им пользуются и окно программы, и тестовый сервер.
pub mod engine;
mod pdfium;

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
    let pages = |v: &Value| serde_json::from_value::<Vec<PageRef>>(v.clone()).map_err(|e| e.to_string());
    match cmd {
        "open" => core()?.open(path, a["password"].as_str(), a["raw"].as_bool().unwrap_or(false)),
        "close" => { core()?.close(id); Ok(Value::Null) }
        "page" => core()?.page_info(id, index),
        "text" => core()?.text(id, index, a["rot"].as_i64().unwrap_or(0) as i32),
        "find" => {
            let list: Vec<i32> = serde_json::from_value(a["pages"].clone()).map_err(|e| e.to_string())?;
            core()?.find(id, a["q"].as_str().unwrap_or(""), &list)
        }
        "outline" => core()?.outline(id),
        "line" => core()?.line(id, index, a["x"].as_f64().unwrap_or(0.0), a["y"].as_f64().unwrap_or(0.0)),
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
        "temp" => Ok(json!(std::env::temp_dir().join(format!("print-{}.pdf", std::process::id())).to_string_lossy())),
        _ => Err(format!("unknown command {cmd}")),
    }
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
