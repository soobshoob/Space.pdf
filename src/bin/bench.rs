//! Замер ядра: bench файл.pdf
use serde_json::json;
use std::time::Instant;
fn main() {
    let path = std::env::args().nth(1).expect("bench файл.pdf");
    let t = Instant::now();
    let v = pdfcore::call("open", &json!({ "path": path })).unwrap();
    let n = v["sizes"].as_array().unwrap().len();
    println!("open {} pages: {:.1} ms", n, t.elapsed().as_secs_f64() * 1e3);
    let (w, h) = (v["sizes"][0][0].as_f64().unwrap(), v["sizes"][0][1].as_f64().unwrap());
    let shot = |i: usize, s: f64| { let t = Instant::now(); let b = pdfcore::tile(&format!("id=1&i={i}&s={s}&w={}&h={}&p=white", (w * s) as i32, (h * s) as i32)).unwrap(); (t.elapsed().as_secs_f64() * 1e3, b.len()) };
    println!("first page: {:.1} ms", shot(0, 1.6).0);
    let mut ts: Vec<f64> = (0..40).map(|k| shot(k * (n - 1) / 40, 1.6).0).collect();
    ts.sort_by(f64::total_cmp);
    println!("40 pages across the file: median {:.1} ms, worst {:.1} ms", ts[20], ts[39]);
    let t = Instant::now();
    let all: Vec<usize> = (0..n).collect();
    let r = pdfcore::call("find", &json!({ "id": 1, "q": "torque", "pages": all })).unwrap();
    println!("search all pages: {:.0} ms, {} hits", t.elapsed().as_secs_f64() * 1e3, r.as_array().unwrap().len());
    let out = std::env::temp_dir().join("bench-out.pdf");
    let t = Instant::now();
    let pages: Vec<_> = (0..n).map(|i| json!({ "doc": 1, "index": i })).collect();
    pdfcore::call("save", &json!({ "id": 1, "path": out.to_string_lossy(), "pages": pages })).unwrap();
    println!("save: {:.0} ms", t.elapsed().as_secs_f64() * 1e3);
}
