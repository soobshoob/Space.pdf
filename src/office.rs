//! Просмотр Word, Excel и презентаций. Экспорт сюда не заходит: его целиком делает docx.rs. Всё современное рисуется само: таблицы (sheet.rs), Word (word.rs),
//! презентации (pptx.rs). Microsoft Office или LibreOffice нужны только для старых форматов и для кнопки «Точный вид». Готовый вид лежит в кэше.
use std::path::{Path, PathBuf};
use std::time::Duration;

pub const WORD: &[&str] = &["docx", "docm", "doc", "dotx", "rtf", "odt"];
pub const SHEET: &[&str] = &["xlsx", "xlsm", "xltx", "xls", "xlsb", "ods", "csv", "tsv"];
pub const SLIDES: &[&str] = &["pptx", "pptm", "ppsx", "ppt", "pps", "odp"];

/// Форматы, которые программа показывает без Office.
pub const OWN: &[&str] = &["docx", "docm", "dotx", "pptx", "pptm", "ppsx"];

pub fn ext(p: &Path) -> String { p.extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default() }
/// Вид документа: word, sheet, slides или ничего, если это не файл Office.
pub fn kind(p: &Path) -> Option<&'static str> {
    let e = ext(p); let has = |l: &[&str]| l.contains(&e.as_str());
    if has(WORD) { Some("word") } else if has(SHEET) { Some("sheet") } else if has(SLIDES) { Some("slides") } else { None }
}

pub fn cache() -> PathBuf { std::env::var_os("LOCALAPPDATA").map(PathBuf::from).unwrap_or_else(std::env::temp_dir).join(std::env::var("SPACE_VIEW").as_deref().unwrap_or("Space-pdf-view")) }
/// Имя в кэше зависит от пути, размера и времени изменения: исправленный файл готовится заново.
fn slot(p: &Path, to: &str, own: bool) -> Result<PathBuf, String> {
    let m = std::fs::metadata(p).map_err(|e| e.to_string())?;
    let t = m.modified().ok().and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).map_or(0, |d| d.as_nanos());
    let mut h: u64 = 0xcbf29ce484222325;
    for b in format!("{}|{}|{t}|{}|{}", p.display(), m.len(), if crate::en() { "en" } else { "uk" }, if own { concat!("own", env!("CARGO_PKG_VERSION")) } else if kind(p) == Some("sheet") { "sheet2" } else { "office1" }).bytes() { h = (h ^ b as u64).wrapping_mul(0x100000001b3) }
    let dir = cache(); std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    Ok(dir.join(format!("{h:016x}.{to}")))
}
/// Убирает из кэша то, что не открывали месяц.
pub fn tidy() {
    let old = Duration::from_secs(30 * 86400);
    for e in std::fs::read_dir(cache()).into_iter().flatten().flatten() { if e.metadata().ok().and_then(|m| m.accessed().or(m.modified()).ok()).and_then(|t| t.elapsed().ok()).is_some_and(|a| a > old) { let _ = std::fs::remove_file(e.path()); } }
}

/// Готовит PDF для просмотра. Возвращает его путь и то, нарисован ли он самой программой. `exact` просит вид от Office.
pub fn view(p: &Path, job: u64, exact: bool) -> Result<(PathBuf, bool), String> { let r = ready(p, job, exact); crate::progress::done(job); r }
fn ready(p: &Path, job: u64, exact: bool) -> Result<(PathBuf, bool), String> {
    let done = |f: &Path| f.metadata().is_ok_and(|m| m.len() > 100);
    if !exact && OWN.contains(&ext(p).as_str()) {
        let out = slot(p, "pdf", true)?; if done(&out) { return Ok((out, true)) }
        match own(p, job) { Ok(b) => { let part = out.with_extension(format!("{}.{job}.part", std::process::id())); std::fs::write(&part, b).map_err(|e| e.to_string())?; std::fs::rename(&part, &out).map_err(|e| e.to_string())?; return Ok((out, true)) } Err(e) if e == "cancel" => return Err(e), Err(e) => log(&format!("own {}: {e}", ext(p))) }
    }
    let out = slot(p, "pdf", false)?;
    if done(&out) { return Ok((out, false)) }
    let part = out.with_extension(format!("{}.part.pdf", std::process::id()));
    if kind(p) == Some("sheet") {
        let e = ext(p);
        let src = if ["xlsx", "xlsm", "xltx", "csv", "tsv"].contains(&e.as_str()) { p.to_path_buf() } else { let x = slot(p, "xlsx", false)?; if !x.exists() { convert(p, &x, "xlsx", job)? } x };
        // Книгу, открытую сейчас в Excel, можно читать: Excel запрещает только запись.
        let data = std::fs::read(&src).map_err(|e| e.to_string())?;
        std::fs::write(&part, crate::sheet::to_pdf(data, &ext(&src))?).map_err(|e| e.to_string())?;
    } else { convert(p, &part, "pdf", job)? }
    std::fs::rename(&part, &out).map_err(|e| e.to_string())?;
    Ok((out, false))
}
/// Свой показ. Если разметка файла окажется неожиданной и показ сорвётся, программа не падает, а просит Office.
fn own(p: &Path, job: u64) -> Result<Vec<u8>, String> {
    let data = std::fs::read(p).map_err(|e| e.to_string())?; let slides = kind(p) == Some("slides"); let t = std::time::Instant::now();
    let mut step = |k: usize, n: usize| crate::progress::set(job, "convert", k, n);
    // Отдельный поток с большим стеком: таблицы и группы фигур бывают вложены глубоко.
    let r = std::thread::scope(|s| std::thread::Builder::new().stack_size(64 << 20).spawn_scoped(s, || if slides { crate::pptx::to_pdf(data, &mut step) } else { crate::word::to_pdf(data, &mut step) }).map_err(|e| e.to_string())?.join().unwrap_or_else(|_| Err("own".into())))?;
    log(&format!("own {}: {} ms, {} KB", ext(p), t.elapsed().as_millis(), r.len() / 1024)); Ok(r)
}

/// Преобразование чужими руками: сначала Microsoft Office, потом LibreOffice.
fn convert(src: &Path, out: &Path, to: &'static str, job: u64) -> Result<(), String> {
    let ok = || out.metadata().is_ok_and(|m| m.len() > 100);
    #[cfg(windows)]
    let first = match com::run(src, out, to, job) { Ok(()) if ok() => return Ok(()), Ok(()) => "office".to_string(), Err(e) => e };
    #[cfg(not(windows))]
    let first = "noOffice".to_string();
    if crate::progress::stopped(job) { return Err("cancel".into()) }
    let _ = std::fs::remove_file(out); let _one = LOCK.lock().unwrap_or_else(|e| e.into_inner()); crate::progress::set(job, "convert", 0, 0);
    match libre(src, out, to) { Ok(()) if ok() => Ok(()), _ => Err(first) }
}
static LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());
/// Сколько заняла каждая стадия: по этим строкам видно, что именно тормозит.
fn log(line: &str) { use std::io::Write; let p = cache().join("log.txt"); if p.metadata().is_ok_and(|m| m.len() > 200_000) { let _ = std::fs::remove_file(&p); } if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(p) { let _ = writeln!(f, "{line}"); } }

fn libre(src: &Path, out: &Path, to: &str) -> Result<(), String> {
    let exe = if cfg!(windows) { ["ProgramFiles", "ProgramFiles(x86)"].iter().filter_map(std::env::var_os).map(|d| PathBuf::from(d).join("LibreOffice/program/soffice.com")).find(|p| p.exists()).ok_or("noOffice")? } else { PathBuf::from("soffice") };
    let tmp = std::env::temp_dir().join(format!("space-pdf-{}", std::process::id())); std::fs::create_dir_all(&tmp).map_err(|e| e.to_string())?;
    let home = tmp.join("profile"); let url = format!("file:///{}", home.display().to_string().replace('\\', "/").trim_start_matches('/'));
    let mut c = std::process::Command::new(exe);
    c.arg(format!("-env:UserInstallation={url}")).args(["--headless", "--norestore"]);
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
    use windows::Win32::Foundation::CloseHandle;
    use windows::Win32::System::Diagnostics::ToolHelp::*;
    use windows::Win32::System::Threading::{OpenProcess, TerminateProcess, PROCESS_TERMINATE};
    use std::collections::HashMap;
    use std::sync::{atomic::{AtomicU32, Ordering}, mpsc, Arc, Mutex};
    use std::time::Instant;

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
                let t = Instant::now();
                // Занятый Office отвечает отказом сразу: ему нужно немного времени, а не новая попытка человека.
                loop { match self.0.Invoke(id, &GUID::zeroed(), 0x0409, kind, &d, Some(&mut r), Some(&mut ex), None) { Err(e) if matches!(e.code().0 as u32, 0x8001_0001 | 0x8001_010A) && t.elapsed() < Duration::from_secs(30) => std::thread::sleep(Duration::from_millis(80)), x => break x } }.map_err(|e| format!("{name}: {} {e}", (*ex.bstrDescription).to_string()))?;
                Ok(r)
            }
        }
        fn set(&self, k: &str, v: VARIANT) { let _ = self.call(k, DISPATCH_PROPERTYPUT, &[v]); }
        fn get(&self, k: &str) -> Result<Obj, String> { IDispatch::try_from(&self.call(k, DISPATCH_PROPERTYGET, &[])?).map(Obj).map_err(|e| e.to_string()) }
        fn make(&self, k: &str, a: &[VARIANT]) -> Result<Obj, String> { IDispatch::try_from(&self.call(k, DISPATCH_METHOD, a)?).map(Obj).map_err(|e| e.to_string()) }
        fn run(&self, k: &str, a: &[VARIANT]) -> Result<(), String> { self.call(k, DISPATCH_METHOD, a).map(|_| ()) }
    }

    /// Работа для Office. Стадию видит и окно программы, и тот, кто ждёт с часами в руках.
    struct Task { src: PathBuf, out: PathBuf, to: &'static str, job: u64, stage: Arc<Mutex<(&'static str, Instant)>>, back: mpsc::Sender<Result<(), String>> }
    struct Desk { tx: mpsc::Sender<Task>, pid: Arc<AtomicU32> }
    static DESKS: Mutex<Option<HashMap<&'static str, Desk>>> = Mutex::new(None);

    /// У Word, Excel и PowerPoint своя очередь: зависший файл одной программы не держит остальные.
    pub fn run(src: &Path, out: &Path, to: &'static str, job: u64) -> Result<(), String> {
        let kind = kind(src).ok_or("format")?; let abs = |p: &Path| std::path::absolute(p).map_err(|e| e.to_string());
        let stage = Arc::new(Mutex::new(("queue", Instant::now()))); let (back, rx) = mpsc::channel(); let t0 = Instant::now();
        let mut task = Task { src: abs(src)?, out: abs(out)?, to, job, stage: stage.clone(), back }; crate::progress::set(job, "queue", 0, 0);
        let pid = { let mut g = DESKS.lock().unwrap_or_else(|e| e.into_inner()); let m = g.get_or_insert_with(HashMap::new);
            loop { let d = m.entry(kind).or_insert_with(|| hire(kind)); match d.tx.send(task) { Ok(()) => break d.pid.clone(), Err(e) => { task = e.0; m.remove(kind); } } } };
        let name = src.file_name().unwrap_or_default().to_string_lossy().into_owned();
        loop {
            match rx.recv_timeout(Duration::from_millis(120)) {
                Ok(r) => { log(&format!("{kind} {name}: {} ms {}", t0.elapsed().as_millis(), r.as_ref().err().map_or("ok", |e| e.as_str()))); return r }
                Err(mpsc::RecvTimeoutError::Disconnected) => return Err("office".into()),
                Err(_) => {
                    let (s, since) = *stage.lock().unwrap_or_else(|e| e.into_inner()); let stop = crate::progress::stopped(job);
                    // Запуск и открытие дольше 45 секунд означают невидимый вопрос на экране Office: ждать дальше бесполезно.
                    let limit = match s { "queue" => 120, "convert" => 240, _ => 45 };
                    if stop && s == "queue" { return Err("cancel".into()) }
                    if stop || since.elapsed() > Duration::from_secs(limit) {
                        log(&format!("{kind} {name}: {} at stage {s}", if stop { "cancelled" } else { "hung" }));
                        if s != "queue" { let p = pid.swap(0, Ordering::SeqCst); if p != 0 { kill(p) } if let Some(m) = DESKS.lock().unwrap_or_else(|e| e.into_inner()).as_mut() { m.remove(kind); } }
                        return Err(if stop { "cancel" } else { "timeout" }.into());
                    }
                }
            }
        }
    }
    /// Работник одной программы. Office остаётся запущенным три минуты после последнего файла: следующий открывается без запуска.
    fn hire(kind: &'static str) -> Desk {
        let (tx, rx) = mpsc::channel::<Task>(); let pid = Arc::new(AtomicU32::new(0)); let mine = pid.clone();
        std::thread::spawn(move || { unsafe { let _ = CoInitializeEx(None, COINIT_MULTITHREADED); }
            let mut app: Option<Obj> = None;
            loop {
                match rx.recv_timeout(Duration::from_secs(180)) {
                    Ok(t) => {
                        if crate::progress::stopped(t.job) { let _ = t.back.send(Err("cancel".into())); continue }
                        let set = |s: &'static str| { let old = std::mem::replace(&mut *t.stage.lock().unwrap_or_else(|e| e.into_inner()), (s, Instant::now())); log(&format!("  {kind} {}: {} ms", old.0, old.1.elapsed().as_millis())); crate::progress::set(t.job, s, 0, 0); };
                        let mut r = Err("office".to_string());
                        for again in 0..2 { // человек мог закрыть Office сам: тогда запускаем заново
                            if app.is_none() { set("start"); match start(kind, &mine) { Ok(a) => app = Some(a), Err(e) => { r = Err(e); break } } }
                            r = work(kind, app.as_ref().unwrap(), &t, &set);
                            if r.as_ref().is_err_and(|e| e.contains("0x800706BA") || e.contains("0x800706BE") || e.contains("0x80010108")) && again == 0 { app = None; mine.store(0, Ordering::SeqCst); continue } break
                        }
                        set("done"); if t.back.send(r).is_err() || mine.load(Ordering::SeqCst) == 0 && app.is_none() { }
                    }
                    Err(mpsc::RecvTimeoutError::Timeout) => { if let Some(a) = app.take() { leave(kind, &a); mine.store(0, Ordering::SeqCst); } }
                    Err(_) => { if let Some(a) = app.take() { leave(kind, &a) } break }
                }
            }
            unsafe { CoUninitialize() }
        });
        Desk { tx, pid }
    }
    fn exe(kind: &str) -> (&'static str, &'static str) { match kind { "word" => ("Word.Application", "winword.exe"), "sheet" => ("Excel.Application", "excel.exe"), _ => ("PowerPoint.Application", "powerpnt.exe") } }
    fn pids(name: &str) -> Vec<u32> { unsafe {
        let Ok(s) = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) else { return vec![] }; let mut e = PROCESSENTRY32W { dwSize: std::mem::size_of::<PROCESSENTRY32W>() as u32, ..Default::default() }; let mut out = vec![];
        let mut ok = Process32FirstW(s, &mut e).is_ok(); while ok { let n = String::from_utf16_lossy(&e.szExeFile); if n.trim_end_matches('\0').eq_ignore_ascii_case(name) { out.push(e.th32ProcessID) } ok = Process32NextW(s, &mut e).is_ok() } let _ = CloseHandle(s); out } }
    fn kill(pid: u32) { unsafe { if let Ok(h) = OpenProcess(PROCESS_TERMINATE, false, pid) { let _ = TerminateProcess(h, 1); let _ = CloseHandle(h); } } }
    /// Запускает программу и запоминает номер процесса, но только если этот процесс появился сейчас: чужое окно закрывать нельзя.
    fn start(kind: &str, pid: &AtomicU32) -> Result<Obj, String> {
        let (prog, file) = exe(kind); let was = pids(file); let app = Obj::new(prog)?;
        if let Some(p) = pids(file).into_iter().find(|p| !was.contains(p)) { pid.store(p, Ordering::SeqCst) }
        if kind != "slides" { app.set("Visible", flag(false)) }
        Ok(app)
    }
    fn count(app: &Obj, list: &str) -> i32 { app.get(list).and_then(|l| l.call("Count", DISPATCH_PROPERTYGET, &[])).ok().and_then(|v| i32::try_from(&v).ok()).unwrap_or(1) }
    /// Прощание. Если человек тем временем открыл в этом же экземпляре свой документ, программа остаётся ему, со всеми предупреждениями.
    fn leave(kind: &str, app: &Obj) {
        let list = match kind { "word" => "Documents", "sheet" => "Workbooks", _ => "Presentations" };
        if count(app, list) == 0 && (kind != "slides" || count(app, "Windows") == 0) { let _ = app.run("Quit", &[]); return }
        if kind != "slides" { app.set("Visible", flag(true)) }
    }
    /// Вопросы и перерисовка выключены только на время самой работы.
    fn hush(kind: &str, app: &Obj, on: bool) { match kind { "word" => app.set("DisplayAlerts", n(if on { 0 } else { -1 })), "sheet" => app.set("DisplayAlerts", flag(!on)), _ => return } app.set("ScreenUpdating", flag(!on)) }
    fn work(kind: &str, app: &Obj, t: &Task, set: &dyn Fn(&'static str)) -> Result<(), String> {
        let was = app.call("AutomationSecurity", DISPATCH_PROPERTYGET, &[]).unwrap_or_else(|_| n(1)); app.set("AutomationSecurity", n(3)); hush(kind, app, true); set("open"); let (src, out) = (s(&t.src), s(&t.out));
        let r = (|| match kind {
            // без вопросов о преобразовании, только чтение, не в список недавних; лишний пароль Word пропускает
            "word" => { let d = app.get("Documents")?.make("Open", &[src, flag(false), flag(true), flag(false), VARIANT::from(BSTR::from("-"))])?; set("convert");
                let r = d.run("ExportAsFixedFormat", &[out, n(17), flag(false), n(0), n(0), n(1), n(1), n(0), flag(false), flag(false), n(1)]); let _ = d.run("Close", &[n(0)]); r }
            "sheet" => { let d = app.get("Workbooks")?.make("Open", &[src, n(0), flag(true)])?; set("convert"); let r = d.run("SaveAs", &[out, n(51)]); let _ = d.run("Close", &[flag(false)]); r }
            _ => { let d = app.get("Presentations")?.make("Open", &[src, n(-1), n(0), n(0)])?; set("convert");
                // Экранное качество картинок в разы быстрее печатного; если этот способ не сработал, обычное сохранение.
                let r = d.run("ExportAsFixedFormat", &[out.clone(), n(2), n(1)]).or_else(|_| d.run("SaveAs", &[out, n(32), n(0)])); let _ = d.run("Close", &[]); r }
        })();
        app.set("AutomationSecurity", was); hush(kind, app, false); r
    }
}
