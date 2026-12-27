//! Проверка показа Office без окна: `render файл.pptx куда.pdf`.
fn main() {
    let a: Vec<String> = std::env::args().collect(); let t = std::time::Instant::now(); pdfcore::paint::warm(); let w = t.elapsed();
    for p in a[2..].iter() { let t = std::time::Instant::now(); let d = std::fs::read(p).unwrap(); let r = if p.ends_with(".pptx") { pdfcore::pptx::to_pdf(d, &mut |_, _| true) } else { pdfcore::word::to_pdf(d, &mut |_, _| true) }; let name = std::path::Path::new(p).file_stem().unwrap().to_string_lossy().into_owned(); match r { Ok(v) => { println!("{name}: {} ms, {} KB", t.elapsed().as_millis(), v.len() / 1024); std::fs::write(format!("{}/{name}.pdf", a[1]), v).unwrap() } Err(e) => println!("{name}: {e}") } }
    println!("fonts {} ms", w.as_millis());
}
