//! Тот же интерфейс и то же ядро в обычном браузере: для проверки без окна программы.
use serde_json::{json, Value};
use tiny_http::{Header, Response, Server};
fn main() {
    let s = std::sync::Arc::new(Server::http("127.0.0.1:8899").unwrap());
    let ts: Vec<_> = (0..6).map(|_| { let s = s.clone(); std::thread::spawn(move || while let Ok(mut q) = s.recv() {
        let url = q.url().to_string();
        let (path, query) = url.split_once('?').unwrap_or((&url, ""));
        let (code, kind, body) = if path == "/tile" {
            match pdfcore::tile(query) { Ok(b) => (200, "image/bmp", b), Err(e) => (404, "text/plain", e.into_bytes()) }
        } else if path == "/call" {
            let mut b = String::new();
            std::io::Read::read_to_string(q.as_reader(), &mut b).unwrap();
            let v: Value = serde_json::from_str(&b).unwrap();
            let r = match pdfcore::call(v["cmd"].as_str().unwrap(), &v["args"]) { Ok(v) => json!({ "ok": v }), Err(e) => json!({ "err": e }) };
            (200, "application/json", r.to_string().into_bytes())
        } else {
            let f = format!("ui{}", if path == "/" { "/index.html" } else { path });
            let kind = if f.ends_with("js") { "text/javascript" } else if f.ends_with("css") { "text/css" } else if f.ends_with("svg") { "image/svg+xml" } else if f.ends_with("html") { "text/html; charset=utf-8" } else { "application/octet-stream" };
            match std::fs::read(&f) { Ok(b) => (200, kind, b), Err(_) => (404, "text/plain", vec![]) }
        };
        let _ = q.respond(Response::from_data(body).with_status_code(code).with_header(Header::from_bytes("Content-Type", kind).unwrap()).with_header(Header::from_bytes("Cache-Control", "no-store").unwrap()));
    }) }).collect();
    for t in ts { let _ = t.join(); }
}
