#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
use serde_json::{json, Value};
use std::sync::Mutex;
use tauri::{http, DragDropEvent, Emitter, Manager, WebviewUrl, WebviewWindow, WebviewWindowBuilder, WindowEvent};
use tauri_plugin_dialog::DialogExt;
#[cfg(windows)]
mod badge;

/// Файл из командной строки открывается сразу, не дожидаясь окна.
struct Startup(Mutex<Option<std::thread::JoinHandle<Value>>>);

fn open_early(path: String) -> Value {
    match pdfcore::call("open", &json!({ "path": path })) { Ok(v) => v, Err(e) => json!({ "error": e, "path": path }) }
}

#[tauri::command]
async fn call(win: WebviewWindow, cmd: String, args: Value) -> Result<Value, String> {
    tauri::async_runtime::spawn_blocking(move || std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| native(&win, &cmd, &args))).unwrap_or_else(|_| Err("panic".into()))).await.map_err(|e| e.to_string())?
}

fn native(win: &WebviewWindow, cmd: &str, a: &Value) -> Result<Value, String> {
    let ok = |r: tauri::Result<()>| r.map(|_| Value::Null).map_err(|e| e.to_string());
    let text = |k: &str| a[k].as_str().unwrap_or("").to_string();
    match cmd {
        "startup" => {
            let early = win.state::<Startup>().0.lock().unwrap().take();
            Ok(early.and_then(|h| h.join().ok()).unwrap_or(Value::Null))
        }
        "ready" => { ok(win.show())?; ok(win.set_focus()) }
        "drag" => ok(win.start_dragging()),
        "min" => ok(win.minimize()),
        "place" => win.inner_position().map(|p| json!([p.x, p.y])).map_err(|e| e.to_string()),
        "max" => ok(if win.is_maximized().unwrap_or(false) { win.unmaximize() } else { win.maximize() }),
        "full" => ok(win.set_fullscreen(a["on"].as_bool().unwrap_or(!win.is_fullscreen().unwrap_or(false)))),
        "title" => ok(win.set_title(&text("text"))),
        "quit" => ok(win.destroy()),
        "pick" => {
            let f = win.dialog().file().set_parent(win);
            let f = if a["kind"].as_str() == Some("image") { f.add_filter("PNG, JPEG", &["png", "jpg", "jpeg", "webp", "bmp"]) } else if a["kind"].as_str() == Some("pdf") { f.add_filter("PDF", &["pdf"]) } else {
                let office: Vec<&str> = pdfcore::office::WORD.iter().chain(pdfcore::office::SHEET).chain(pdfcore::office::SLIDES).copied().collect();
                let all: Vec<&str> = std::iter::once("pdf").chain(office.iter().copied()).collect();
                f.add_filter("PDF, Word, Excel, PowerPoint", &all).add_filter("PDF", &["pdf"]).add_filter("Word", pdfcore::office::WORD).add_filter("Excel", pdfcore::office::SHEET).add_filter("PowerPoint", pdfcore::office::SLIDES)
            };
            let list = if a["many"].as_bool() == Some(true) { f.blocking_pick_files().unwrap_or_default() } else { f.blocking_pick_file().into_iter().collect() };
            Ok(json!(list.into_iter().map(|p| p.to_string()).collect::<Vec<_>>()))
        }
        "target" => {
            let ext = ["png", "jpg", "docx", "txt"].into_iter().find(|e| a["ext"].as_str() == Some(e)).unwrap_or("pdf");
            let f = win.dialog().file().set_parent(win).add_filter(ext.to_uppercase(), &[ext]).set_file_name(text("name"));
            Ok(json!(f.blocking_save_file().map(|p| p.to_string())))
        }
        // Показать готовый файл: открыть его или выделить в Проводнике.
        "show" => {
            let p = std::path::PathBuf::from(text("path")); let ext = p.extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default();
            if !p.is_file() || !["docx", "txt", "pdf", "png"].contains(&ext.as_str()) { return Err("missing".into()) }
            if a["folder"].as_bool() == Some(true) { #[cfg(windows)] { use std::os::windows::process::CommandExt; std::process::Command::new("explorer.exe").raw_arg(format!("/select,\"{}\"", p.display())).spawn().map_err(|e| e.to_string())?; } return Ok(Value::Null) }
            open::that_detached(p).map(|_| Value::Null).map_err(|e| e.to_string())
        }
        // Программа для PDF: Windows разрешает выбрать её только самому человеку, поэтому здесь готовится запись о программе и открывается нужная страница параметров.
        "default" if is_dev(&win.app_handle().config().identifier) => Err("dev".into()),
        "default" => {
            #[cfg(windows)] { if a["ask"].as_bool() == Some(true) { deflt::offer()?; } return Ok(json!(deflt::is())); }
            #[cfg(not(windows))] Ok(json!(false))
        }
        // Обновление: «apply» запускает установщик, окно закрывается следом.
        "update" => { let r = pdfcore::update::run(&text("op"))?; if a["op"].as_str() == Some("apply") { ok(win.destroy())?; } Ok(r) }
        "icon" => { #[cfg(windows)] badge::set(win.hwnd().map_err(|e| e.to_string())?.0 as isize, a["mono"].as_bool() == Some(true)); Ok(Value::Null) }
        "url" => {
            let u = text("url");
            if !["http://", "https://", "mailto:"].iter().any(|s| u.starts_with(s)) { return Err("url".into()); }
            open::that_detached(u).map(|_| Value::Null).map_err(|e| e.to_string())
        }
        _ => pdfcore::call(cmd, a),
    }
}

#[cfg(windows)]
mod deflt {
    use windows::{core::{w, HSTRING, PCWSTR}, Win32::{System::{Com::{CoCreateInstance, CoInitializeEx, CoTaskMemFree, CoUninitialize, CLSCTX_ALL, COINIT_APARTMENTTHREADED}, Registry::{RegSetKeyValueW, HKEY_CURRENT_USER, REG_SZ}}, UI::Shell::{ApplicationAssociationRegistration, IApplicationAssociationRegistration, SHChangeNotify, AL_EFFECTIVE, AT_FILEEXTENSION, SHCNE_ASSOCCHANGED, SHCNF_IDLIST}}};
    /// Те же записи, что делает установщик. Нужны копии без установки и после переноса папки.
    pub fn offer() -> Result<(), String> {
        let exe = std::env::current_exe().map_err(|e| e.to_string())?; let run = format!("\"{}\" \"%1\"", exe.display()); let icon = format!("{},0", exe.display()); let file = format!("{},-32513", exe.display());
        for (key, name, value) in [
            ("Software\\Classes\\PDFEditorApp.pdf", "", "PDF"), ("Software\\Classes\\PDFEditorApp.pdf\\DefaultIcon", "", file.as_str()),
            // Имя и значок в списке «чем открыть»: без них Windows может показать имя файла.
            ("Software\\Classes\\PDFEditorApp.pdf\\Application", "ApplicationName", "Space.pdf"), ("Software\\Classes\\PDFEditorApp.pdf\\Application", "ApplicationIcon", icon.as_str()), ("Software\\PDFEditorApp\\Capabilities", "ApplicationIcon", icon.as_str()),
            ("Software\\Classes\\Applications\\space-pdf.exe", "FriendlyAppName", "Space.pdf"), ("Software\\Classes\\Applications\\space-pdf.exe\\shell\\open\\command", "", run.as_str()), ("Software\\Classes\\Applications\\space-pdf.exe\\SupportedTypes", ".pdf", ""),
             ("Software\\Classes\\PDFEditorApp.pdf\\shell\\open\\command", "", run.as_str()), ("Software\\Classes\\.pdf\\OpenWithProgids", "PDFEditorApp.pdf", ""),
            ("Software\\PDFEditorApp\\Capabilities", "ApplicationName", "Space.pdf"), ("Software\\PDFEditorApp\\Capabilities", "ApplicationDescription", "Space.pdf"), ("Software\\PDFEditorApp\\Capabilities\\FileAssociations", ".pdf", "PDFEditorApp.pdf"),
            ("Software\\RegisteredApplications", "PDFEditorApp", "Software\\PDFEditorApp\\Capabilities"),
        ] {
            let v: Vec<u16> = value.encode_utf16().chain([0]).collect();
            unsafe { RegSetKeyValueW(HKEY_CURRENT_USER, &HSTRING::from(key), &HSTRING::from(name), REG_SZ.0, Some(v.as_ptr() as _), (v.len() * 2) as u32) }.ok().map_err(|e| e.to_string())?;
        }
        unsafe { SHChangeNotify(SHCNE_ASSOCCHANGED, SHCNF_IDLIST, None, None) }
        // Windows 11 открывает сразу страницу Space.pdf, Windows 10 общий список программ по умолчанию.
        open::that_detached("ms-settings:defaultapps?registeredAppUser=PDFEditorApp").map_err(|e| e.to_string())
    }
    pub fn is() -> bool {
        std::thread::spawn(|| unsafe {
            let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
            let r = (|| { let q: IApplicationAssociationRegistration = CoCreateInstance(&ApplicationAssociationRegistration, None, CLSCTX_ALL).ok()?; let p = q.QueryCurrentDefault(w!(".pdf"), AT_FILEEXTENSION, AL_EFFECTIVE).ok()?; let s = PCWSTR(p.0).to_string().ok(); CoTaskMemFree(Some(p.0 as _)); s })();
            CoUninitialize(); r.as_deref() == Some("PDFEditorApp.pdf")
        }).join().unwrap_or(false)
    }
}

/// Папка данных окна (библиотека, настройки) названа по идентификатору программы. Данные прежних версий переезжают при первом запуске;
/// если старая программа ещё открыта и папку не отпускает, окно в этот раз работает прямо с ней.
fn data_dir(id: &str) -> Option<std::path::PathBuf> {
    let base = std::path::PathBuf::from(std::env::var_os("LOCALAPPDATA")?);
    home(&base, id)
}
fn home(base: &std::path::Path, id: &str) -> Option<std::path::PathBuf> {
    let new = base.join(id);
    if new.join("EBWebView").exists() { return None; }
    let old = std::fs::read_dir(base).ok()?.flatten().map(|e| e.path()).find(|p| {
        let n = p.file_name().and_then(|n| n.to_str()).unwrap_or("");
        n.starts_with("ua.") && n.ends_with(".pdfeditor") && p.join("EBWebView").is_dir()
    })?;
    let _ = std::fs::remove_dir(&new); // удалится только пустая
    match std::fs::rename(&old, &new) { Ok(()) => None, Err(_) => Some(old) }
}

/// Сборка для проб «Space.pdf Dev»: своё имя, своя папка данных, в реестр не пишет.
fn is_dev(id: &str) -> bool { id.ends_with(".dev") }

fn main() {
    let ctx = tauri::generate_context!();
    let dev = is_dev(&ctx.config().identifier);
    if dev { std::env::set_var("SPACE_VIEW", "Space-pdf-dev-view"); }
    let early = std::env::args().skip(1).find(|a| !a.starts_with('-')).map(|p| std::thread::spawn(move || open_early(p)));
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .manage(Startup(Mutex::new(early)))
        .register_asynchronous_uri_scheme_protocol("pdf", |_, req, responder| {
            tauri::async_runtime::spawn_blocking(move || {
                // Запрос обязан получить ответ, даже если ядро упало на странице: иначе очередь плиток в окне встанет навсегда.
                let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| pdfcore::tile(req.uri().query().unwrap_or("")))).unwrap_or_else(|_| Err("panic".into()));
                let (code, body) = match r { Ok(b) => (200, b), Err(e) => (404, e.into_bytes()) };
                responder.respond(http::Response::builder().status(code).header("Content-Type", if req.uri().query().is_some_and(|q| q.starts_with("m3=")) { "application/octet-stream" } else { "image/bmp" }).header("Cache-Control", "no-store").header("Access-Control-Allow-Origin", "*").body(body).unwrap());
            });
        })
        .invoke_handler(tauri::generate_handler![call])
        .setup(move |app| {
            let mut win = WebviewWindowBuilder::new(app, "main", WebviewUrl::App("index.html".into()));
            if dev { win = win.initialization_script("window.SPACE_DEV = true"); } else if let Some(d) = data_dir(&app.config().identifier) { win = win.data_directory(d); }
            let win = win
                .title(if dev { "Space.pdf Dev" } else { "Space.pdf" })
                .inner_size(1280.0, 860.0)
                .min_inner_size(520.0, 420.0)
                .decorations(false)
                .shadow(true)
                .visible(false)
                // без этого WebView2 не отдаёт странице щипок на тачпаде; само увеличение делает интерфейс
                .zoom_hotkeys_enabled(true)
                .build()?;
            #[cfg(windows)] if !dev { std::thread::spawn(pdfcore::update::clean); }
            // Список шрифтов готовится заранее, чтобы первый документ Word открылся сразу.
            std::thread::spawn(pdfcore::paint::warm);
            // Даже если интерфейс не ответит, окно не останется невидимым.
            std::thread::spawn(|| { std::thread::sleep(std::time::Duration::from_secs(20)); pdfcore::office::tidy(); });
            std::thread::spawn(move || { std::thread::sleep(std::time::Duration::from_secs(3)); if !win.is_visible().unwrap_or(true) { let _ = win.show(); } });
            Ok(())
        })
        .on_window_event(|win, e| match e {
            WindowEvent::CloseRequested { api, .. } => { api.prevent_close(); let _ = win.emit("app", json!({ "close": true })); }
            // Стекло привязано к месту самой страницы на экране. Moved сообщает угол окна вместе с невидимой рамкой Windows, а она шире на 8 точек (больше при увеличенном масштабе).
            WindowEvent::Moved(_) | WindowEvent::Resized(_) => if let Ok(p) = win.inner_position() { let _ = win.emit("app", json!({ "moved": [p.x, p.y] })); },
            WindowEvent::DragDrop(DragDropEvent::Drop { paths, position }) => { let _ = win.emit("app", json!({ "drop": paths, "x": position.x, "y": position.y })); }
            _ => {}
        })
        .run(ctx)
        .expect("не удалось запустить окно");
}

#[cfg(test)]
mod tests {
    #[test]
    fn data_moves_once() {
        let b = std::env::temp_dir().join(format!("home-{}", std::process::id())); let _ = std::fs::remove_dir_all(&b);
        std::fs::create_dir_all(b.join("ua.x.pdfeditor/EBWebView")).unwrap(); std::fs::write(b.join("ua.x.pdfeditor/EBWebView/f"), "1").unwrap();
        assert!(super::home(&b, "new.id").is_none()); assert_eq!(std::fs::read(b.join("new.id/EBWebView/f")).unwrap(), b"1"); assert!(!b.join("ua.x.pdfeditor").exists());
        std::fs::create_dir_all(b.join("ua.x.pdfeditor/EBWebView")).unwrap(); assert!(super::home(&b, "new.id").is_none()); assert!(b.join("ua.x.pdfeditor").exists());
        std::fs::remove_dir_all(&b).unwrap();
    }
}
