//! Просмотр Word, Excel и презентаций. Таблицы рисуются сами (sheet.rs), страницы Word и слайды готовит
//! установленный Microsoft Office или LibreOffice: так вид совпадает с настоящим. Готовый вид лежит в кэше.
use std::path::{Path, PathBuf};
use std::time::Duration;

pub const WORD: &[&str] = &["docx", "docm", "doc", "dotx", "rtf", "odt"];
pub const SHEET: &[&str] = &["xlsx", "xlsm", "xltx", "xls", "xlsb", "ods", "csv", "tsv"];
pub const SLIDES: &[&str] = &["pptx", "pptm", "ppsx", "ppt", "pps", "odp"];

pub fn ext(p: &Path) -> String { p.extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default() }
/// Вид документа: word, sheet, slides или ничего, если это не файл Office.
pub fn kind(p: &Path) -> Option<&'static str> {
    let e = ext(p); let has = |l: &[&str]| l.contains(&e.as_str());
    if has(WORD) { Some("word") } else if has(SHEET) { Some("sheet") } else if has(SLIDES) { Some("slides") } else { None }
}

fn cache() -> PathBuf { std::env::var_os("LOCALAPPDATA").map(PathBuf::from).unwrap_or_else(std::env::temp_dir).join("Space-pdf-view") }
/// Имя в кэше зависит от пути, размера и времени изменения: исправленный файл готовится заново.
fn slot(p: &Path, to: &str) -> Result<PathBuf, String> {
    let m = std::fs::metadata(p).map_err(|e| e.to_string())?;
    let t = m.modified().ok().and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).map_or(0, |d| d.as_nanos());
    let mut h: u64 = 0xcbf29ce484222325;
    for b in format!("{}|{}|{t}|{}", p.display(), m.len(), env!("CARGO_PKG_VERSION"))
        .bytes() { h = (h ^ b as u64).wrapping_mul(0x100000001b3) }
    let dir = cache(); std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    Ok(dir.join(format!("{h:016x}.{to}")))
}
/// Убирает из кэша то, что не открывали месяц.
pub fn tidy() {
    let old = Duration::from_secs(30 * 86400);
    for e in std::fs::read_dir(cache()).into_iter().flatten().flatten() { if e.metadata().ok().and_then(|m| m.accessed().or(m.modified()).ok()).and_then(|t| t.elapsed().ok()).is_some_and(|a| a > old) { let _ = std::fs::remove_file(e.path()); } }
}

/// Готовит PDF для просмотра и возвращает его путь.
pub fn view(p: &Path) -> Result<PathBuf, String> {
    let out = slot(p, "pdf")?;
    if out.metadata().is_ok_and(|m| m.len() > 100) { return Ok(out) }
    let part = out.with_extension(format!("{}.part.pdf", std::process::id()));
    if kind(p) == Some("sheet") {
        let e = ext(p);
        let src = if ["xlsx", "xlsm", "xltx", "csv", "tsv"].contains(&e.as_str()) { p.to_path_buf() } else { let x = slot(p, "xlsx")?; if !x.exists() { convert(p, &x, "xlsx")? } x };
        // Книгу, открытую сейчас в Excel, можно читать: Excel запрещает только запись.
        let data = std::fs::read(&src).map_err(|e| e.to_string())?;
        std::fs::write(&part, crate::sheet::to_pdf(data, &ext(&src))?).map_err(|e| e.to_string())?;
    } else { convert(p, &part, "pdf")? }
    std::fs::rename(&part, &out).map_err(|e| e.to_string())?;
    Ok(out)
}

/// Преобразование чужими руками: сначала Microsoft Office, потом LibreOffice.
pub fn convert(src: &Path, out: &Path, to: &str) -> Result<(), String> {
    let _one = LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let ok = || out.metadata().is_ok_and(|m| m.len() > 100);
    #[cfg(windows)]
    let first = match com::run(src, out, to) { Ok(()) if ok() => return Ok(()), Ok(()) => "office".to_string(), Err(e) => e };
    #[cfg(not(windows))]
    let first = "noOffice".to_string();
    let _ = std::fs::remove_file(out);
    match libre(src, out, to) { Ok(()) if ok() => Ok(()), _ => Err(first) }
}
static LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());

fn libre(src: &Path, out: &Path, to: &str) -> Result<(), String> {
    let exe = if cfg!(windows) { ["ProgramFiles", "ProgramFiles(x86)"].iter().filter_map(std::env::var_os).map(|d| PathBuf::from(d).join("LibreOffice/program/soffice.com")).find(|p| p.exists()).ok_or("noOffice")? } else { PathBuf::from("soffice") };
    let tmp = std::env::temp_dir().join(format!("space-pdf-{}", std::process::id())); std::fs::create_dir_all(&tmp).map_err(|e| e.to_string())?;
    let home = tmp.join("profile"); let url = format!("file:///{}", home.display().to_string().replace('\\', "/").trim_start_matches('/'));
    let mut c = std::process::Command::new(exe);
    c.arg(format!("-env:UserInstallation={url}")).args(["--headless", "--norestore"]);
    if ext(src) == "pdf" { c.arg("--infilter=writer_pdf_import"); }
    c.args(["--convert-to", to, "--outdir"]).arg(&tmp).arg(src).stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null());
    #[cfg(windows)]
    { use std::os::windows::process::CommandExt; c.creation_flags(0x0800_0000); }
    let mut ch = c.spawn().map_err(|_| "noOffice")?;
    let t = std::time::Instant::now();
    while ch.try_wait().map_err(|e| e.to_string())?.is_none() { if t.elapsed() > Duration::from_secs(180) { let _ = ch.kill(); return Err("timeout".into()) } std::thread::sleep(Duration::from_millis(50)) }
    let made = tmp.join(src.file_stem().unwrap_or_default()).with_extension(to);
    let made = if made.exists() { made } else { tmp.join(format!("{}.{to}", src.file_stem().unwrap_or_default().to_string_lossy())) };
    std::fs::copy(&made, out).map_err(|_| "convert")?; let _ = std::fs::remove_file(made); Ok(())
}

/// Microsoft Office через COM. Программа открывается невидимой, файл только для чтения, макросы запрещены.
#[cfg(windows)]
mod com {
    use super::*;
    use windows::core::{BSTR, GUID, HSTRING, PCWSTR};
    use windows::Win32::System::Com::*;
    use windows::Win32::System::Ole::DISPID_PROPERTYPUT;
    use windows::Win32::System::Variant::*;

    struct Obj(IDispatch);
    fn flag(b: bool) -> VARIANT { VARIANT::from(b) }
    fn n(v: i32) -> VARIANT { VARIANT::from(v) }
    fn s(v: &Path) -> VARIANT { VARIANT::from(BSTR::from(v.display().to_string().trim_start_matches("\\\\?\\"))) }
    impl Obj {
        fn new(prog: &str) -> Result<Obj, String> { unsafe { let id = CLSIDFromProgID(&HSTRING::from(prog)).map_err(|_| "noOffice")?; CoCreateInstance(&id, None, CLSCTX_LOCAL_SERVER).map(Obj).map_err(|_| "noOffice".into()) } }
        // Имена спрашиваются по-английски: с украинской локалью Windows Excel без языкового пакета отвечает ошибкой.
        fn call(&self, name: &str, kind: DISPATCH_FLAGS, args: &[VARIANT]) -> Result<VARIANT, String> {
            unsafe {
                let w = HSTRING::from(name); let mut id = 0; let p = PCWSTR(w.as_ptr());
                self.0.GetIDsOfNames(&GUID::zeroed(), &p, 1, 0x0409, &mut id).map_err(|e| format!("{name}: {e}"))?;
                let mut a: Vec<VARIANT> = args.iter().rev().cloned().collect(); let mut put = DISPID_PROPERTYPUT;
                let mut d = DISPPARAMS { rgvarg: a.as_mut_ptr(), cArgs: a.len() as u32, ..Default::default() };
                if kind == DISPATCH_PROPERTYPUT { d.cNamedArgs = 1; d.rgdispidNamedArgs = &mut put; }
                let mut r = VARIANT::default(); let mut ex = EXCEPINFO::default();
                self.0.Invoke(id, &GUID::zeroed(), 0x0409, kind, &d, Some(&mut r), Some(&mut ex), None).map_err(|e| format!("{name}: {} {e}", (*ex.bstrDescription).to_string()))?;
                Ok(r)
            }
        }
        fn set(&self, k: &str, v: VARIANT) { let _ = self.call(k, DISPATCH_PROPERTYPUT, &[v]); }
        fn get(&self, k: &str) -> Result<Obj, String> { IDispatch::try_from(&self.call(k, DISPATCH_PROPERTYGET, &[])?).map(Obj).map_err(|e| e.to_string()) }
        fn make(&self, k: &str, a: &[VARIANT]) -> Result<Obj, String> { IDispatch::try_from(&self.call(k, DISPATCH_METHOD, a)?).map(Obj).map_err(|e| e.to_string()) }
        fn run(&self, k: &str, a: &[VARIANT]) -> Result<(), String> { self.call(k, DISPATCH_METHOD, a).map(|_| ()) }
    }

    pub fn run(src: &Path, out: &Path, to: &str) -> Result<(), String> {
        let (src, out, to) = (std::path::absolute(src).map_err(|e| e.to_string())?, std::path::absolute(out).map_err(|e| e.to_string())?, to.to_string());
        let (tx, rx) = std::sync::mpsc::channel();
        // Office может задать вопрос и ждать ответа, поэтому работа идёт в своём потоке и не дольше трёх минут.
        std::thread::spawn(move || { let r = unsafe { let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED); let r = work(&src, &out, &to); CoUninitialize(); r }; let _ = tx.send(r); });
        rx.recv_timeout(Duration::from_secs(180)).unwrap_or_else(|_| Err("timeout".into()))
    }
    fn work(src: &Path, out: &Path, to: &str) -> Result<(), String> {
        match if ext(src) == "pdf" { Some("word") } else { kind(src) } {
            Some("word") => {
                let app = Obj::new("Word.Application")?;
                app.set("Visible", flag(false)); app.set("DisplayAlerts", n(0)); app.set("AutomationSecurity", n(3));
                let r = (|| { // без вопросов о преобразовании, только чтение, не в список недавних; лишний пароль Word пропускает
                    let mut a = vec![s(src), flag(false), flag(true), flag(false)]; if ext(src) != "pdf" { a.push(VARIANT::from(BSTR::from("-"))) }
                    let d = app.get("Documents")?.make("Open", &a)?;
                    let r = if to == "pdf" { d.run("ExportAsFixedFormat", &[s(out), n(17), flag(false), n(0), n(0), n(1), n(1), n(0), flag(true), flag(true), n(1)]) } else { d.run("SaveAs2", &[s(out), n(16)]) };
                    let _ = d.run("Close", &[n(0)]); r })();
                let _ = app.run("Quit", &[n(0)]); r
            }
            Some("sheet") => {
                let app = Obj::new("Excel.Application")?; app.set("Visible", flag(false)); app.set("DisplayAlerts", flag(false)); app.set("AutomationSecurity", n(3));
                let r = (|| { let d = app.get("Workbooks")?.make("Open", &[s(src), n(0), flag(true)])?; let r = d.run("SaveAs", &[s(out), n(51)]); let _ = d.run("Close", &[flag(false)]); r })();
                let _ = app.run("Quit", &[]); r
            }
            Some("slides") => {
                // PowerPoint живёт в одном экземпляре: если он уже открыт у человека, закрывать его нельзя.
                let app = Obj::new("PowerPoint.Application")?; let was = app.call("AutomationSecurity", DISPATCH_PROPERTYGET, &[]).unwrap_or_else(|_| n(1)); app.set("AutomationSecurity", n(3)); let all = app.get("Presentations")?;
                let r = (|| { let d = all.make("Open", &[s(src), n(-1), n(0), n(0)])?; let r = d.run("SaveAs", &[s(out), n(32), n(0)]); let _ = d.run("Close", &[]); r })();
                let left = all.call("Count", DISPATCH_PROPERTYGET, &[]).ok().and_then(|v| i32::try_from(&v).ok()).unwrap_or(1);
                app.set("AutomationSecurity", was); if left == 0 { let _ = app.run("Quit", &[]); } r
            }
            _ => Err("format".into()),
        }
    }
}
