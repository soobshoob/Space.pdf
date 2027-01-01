//! Обновление через GitHub: узнать номер последнего релиза, скачать установщик, сверить сумму, запустить.
//! Установщик всегда один и лежит в своей папке; после обновления новая версия удаляет его при запуске.
use serde_json::{json, Value};

pub const NOW: &str = env!("CARGO_PKG_VERSION");
#[cfg(windows)]
const API: &str = "https://api.github.com/repos/soobshoob/Space.pdf/releases/latest";
/// Те же сведения файлом в самом релизе: у этого адреса нет лимита запросов в час, а у API он общий на весь IP-адрес.
#[cfg(windows)]
const NOTE: &str = "https://github.com/soobshoob/Space.pdf/releases/latest/download/update.json";
#[cfg(any(windows, test))]
const FROM: &str = "https://github.com/soobshoob/Space.pdf/releases/download/";
const FILE: &str = "Space-pdf-Setup.exe";
const LIMIT: u64 = 200 << 20;

fn parts(v: &str) -> Option<[u32; 3]> {
    let mut o = [0; 3]; let mut n = 0;
    for p in v.trim().trim_start_matches('v').split('.') { if n == 3 { return None } o[n] = p.parse().ok()?; n += 1; }
    (n > 1).then_some(o)
}
pub fn newer(a: &str, b: &str) -> bool { matches!((parts(a), parts(b)), (Some(a), Some(b)) if a > b) }

/// Что нужно знать о релизе. Адрес и сумму берём только из ответа GitHub и только для своего репозитория.
#[derive(Clone, Debug, PartialEq)]
pub struct Release { pub version: String, pub url: String, pub sha: String, pub size: u64 }
pub fn read(v: &Value, from: &str) -> Option<Release> {
    let version = v["tag_name"].as_str()?.trim_start_matches('v').to_string(); parts(&version)?;
    let a = v["assets"].as_array()?.iter().find(|a| a["name"].as_str() == Some(FILE))?;
    let url = a["browser_download_url"].as_str()?.to_string(); let sha = a["digest"].as_str()?.strip_prefix("sha256:")?.to_lowercase(); let size = a["size"].as_u64()?;
    (url.starts_with(from) && sha.len() == 64 && size > 0 && size < LIMIT).then_some(Release { version, url, sha, size })
}

#[cfg(not(windows))]
pub fn run(_: &str) -> Result<Value, String> { Ok(json!({ "version": NOW, "newer": false, "installed": false })) }
#[cfg(windows)]
pub use win::{clean, run};

#[cfg(windows)]
mod win {
    use super::*;
    use std::{ffi::c_void, fs::File, io::{Read, Write}, os::windows::fs::OpenOptionsExt, path::{Path, PathBuf}, sync::{atomic::{AtomicU64, Ordering::Relaxed}, Mutex}};
    use windows::{core::{w, HSTRING, PCWSTR}, Win32::{Networking::WinHttp::*, Security::Cryptography::{BCryptCreateHash, BCryptDestroyHash, BCryptFinishHash, BCryptHashData, BCRYPT_HASH_HANDLE, BCRYPT_SHA256_ALG_HANDLE}}};

    static GOT: AtomicU64 = AtomicU64::new(0);
    /// Скачанный и проверенный установщик. Файл держим открытым: до запуска его никто не подменит и не удалит.
    static READY: Mutex<Option<(File, PathBuf)>> = Mutex::new(None);

    struct H(*mut c_void);
    impl Drop for H { fn drop(&mut self) { unsafe { let _ = WinHttpCloseHandle(self.0); } } }
    fn h(p: *mut c_void) -> Result<H, String> { if p.is_null() { Err(windows::core::Error::from_thread().to_string()) } else { Ok(H(p)) } }

    pub fn get(url: &str, limit: u64, mut each: impl FnMut(&[u8]) -> Result<(), String>) -> Result<(), String> {
        let (tls, rest) = match url.strip_prefix("https://") { Some(r) => (true, r), None => (false, url.strip_prefix("http://").ok_or("url")?) };
        let (host, path) = rest.split_once('/').ok_or("url")?; let (host, port) = match host.split_once(':') { Some((a, p)) => (a, p.parse().map_err(|_| "url")?), None => (host, if tls { 443 } else { 80 }) };
        let e = |e: windows::core::Error| e.to_string();
        unsafe {
            let s = h(WinHttpOpen(&HSTRING::from(format!("Space.pdf/{NOW}")), WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY, PCWSTR::null(), PCWSTR::null(), 0))?;
            WinHttpSetTimeouts(s.0, 10_000, 10_000, 15_000, 30_000).map_err(e)?;
            let c = h(WinHttpConnect(s.0, &HSTRING::from(host), port, 0))?;
            let r = h(WinHttpOpenRequest(c.0, w!("GET"), &HSTRING::from(format!("/{path}")), PCWSTR::null(), PCWSTR::null(), std::ptr::null(), if tls { WINHTTP_FLAG_SECURE } else { WINHTTP_OPEN_REQUEST_FLAGS(0) }))?;
            WinHttpSendRequest(r.0, None, None, 0, 0, 0).map_err(e)?; WinHttpReceiveResponse(r.0, std::ptr::null_mut()).map_err(e)?;
            let (mut code, mut len) = (0u32, 4u32);
            WinHttpQueryHeaders(r.0, WINHTTP_QUERY_STATUS_CODE | WINHTTP_QUERY_FLAG_NUMBER, PCWSTR::null(), Some(&mut code as *mut u32 as _), &mut len, std::ptr::null_mut()).map_err(e)?;
            if code != 200 { return Err(format!("HTTP {code}")) }
            let mut buf = vec![0u8; 64 << 10]; let mut all = 0;
            loop {
                let mut n = 0; WinHttpReadData(r.0, buf.as_mut_ptr() as _, buf.len() as u32, &mut n).map_err(e)?;
                if n == 0 { return Ok(()) }
                all += n as u64; if all > limit { return Err("size".into()) } each(&buf[..n as usize])?;
            }
        }
    }
    fn ask(place: &str, from: &str) -> Result<Release, String> {
        let mut b = Vec::new(); get(place, 4 << 20, |p| { b.extend_from_slice(p); Ok(()) })?;
        serde_json::from_slice(&b).ok().and_then(|v| read(&v, from)).ok_or_else(|| "release".into())
    }
    /// Спрашивает адреса по очереди. Если ответа не было совсем, повторяет один раз: сеть могла только что проснуться.
    /// Код ошибки HTTP и непонятное содержимое тоже ответ, тогда сразу следующий адрес.
    fn first_of(places: &[&str], from: &str) -> Result<Release, String> {
        let mut why = String::from("url");
        for p in places {
            for again in [true, false] {
                match ask(p, from) { Ok(r) => return Ok(r), Err(e) => why = e }
                if !again || why.starts_with("HTTP ") || why == "release" || why == "size" { break }
                std::thread::sleep(std::time::Duration::from_secs(1));
            }
        }
        Err(why)
    }
    pub fn latest() -> Result<Release, String> { first_of(&[NOTE, API], FROM) }
    fn sha(f: &mut File) -> Result<String, String> {
        unsafe {
            let mut k = BCRYPT_HASH_HANDLE::default(); BCryptCreateHash(BCRYPT_SHA256_ALG_HANDLE, &mut k, None, None, 0).ok().map_err(|e| e.to_string())?;
            let r = (|| { let mut b = vec![0u8; 256 << 10]; loop { let n = f.read(&mut b).map_err(|e| e.to_string())?; if n == 0 { break } BCryptHashData(k, &b[..n], 0).ok().map_err(|e| e.to_string())?; }
                let mut o = [0u8; 32]; BCryptFinishHash(k, &mut o, 0).ok().map_err(|e| e.to_string())?; Ok(o.iter().map(|b| format!("{b:02x}")).collect()) })();
            let _ = BCryptDestroyHash(k); r
        }
    }
    fn dir() -> Option<PathBuf> { Some(PathBuf::from(std::env::var_os("LOCALAPPDATA")?).join("Space-pdf-update")) }
    /// Ставить поверх можно только программу, поставленную установщиком. Копия из архива и Dev обновляются сами по себе.
    fn installed() -> bool {
        let Some(want) = std::env::var_os("LOCALAPPDATA").map(|p| PathBuf::from(p).join("Programs\\Space-pdf\\space-pdf.exe")) else { return false };
        std::env::current_exe().is_ok_and(|e| e.to_string_lossy().eq_ignore_ascii_case(&want.to_string_lossy()))
    }
    pub fn load(r: &Release, dir: &Path) -> Result<(), String> {
        let mut ready = READY.lock().unwrap(); *ready = None; GOT.store(0, Relaxed); let e = |e: std::io::Error| e.to_string();
        std::fs::create_dir_all(dir).map_err(e)?; let path = dir.join(FILE);
        let done = (|| {
            // Пока файл пишется или ждёт запуска, другое окно не сможет его удалить.
            let mut f = std::fs::OpenOptions::new().write(true).create(true).truncate(true).share_mode(1).open(&path).map_err(e)?;
            get(&r.url, r.size, |b| { f.write_all(b).map_err(e)?; GOT.fetch_add(b.len() as u64 * 100_000 / r.size, Relaxed); Ok(()) })?;
            f.sync_all().map_err(e)?; drop(f);
            let mut f = std::fs::OpenOptions::new().read(true).share_mode(1).open(&path).map_err(e)?;
            if f.metadata().map_err(e)?.len() != r.size || sha(&mut f)? != r.sha { return Err("sum".to_string()) } Ok(f)
        })();
        match done { Ok(f) => { *ready = Some((f, path)); Ok(()) } Err(x) => { let _ = std::fs::remove_file(&path); let _ = std::fs::remove_dir(dir); Err(x) } }
    }
    /// Установщик сам ждёт, пока все окна закроются, ставит версию поверх прежней и открывает программу.
    pub fn apply() -> Result<(), String> {
        let ready = READY.lock().unwrap(); let (_, path) = ready.as_ref().ok_or("ready")?;
        std::process::Command::new(path).args(["/S", "/UPDATE"]).spawn().map(|_| ()).map_err(|e| e.to_string())
    }
    /// Убрать установщик после обновления. Он закрывается чуть позже, чем открывается программа, поэтому попыток несколько.
    pub fn clean() {
        let Some(d) = dir() else { return };
        for s in [2, 5, 20, 60] {
            if !d.exists() { return }
            std::thread::sleep(std::time::Duration::from_secs(s));
            if READY.lock().is_ok_and(|r| r.is_some()) { return }
            let _ = std::fs::remove_file(d.join(FILE)); let _ = std::fs::remove_dir(&d);
        }
    }
    pub fn run(op: &str) -> Result<Value, String> {
        match op {
            "check" => { let r = latest()?; Ok(json!({ "newer": newer(&r.version, NOW), "version": r.version, "installed": installed() })) }
            "load" => { if !installed() { return Err("portable".into()) } let r = latest()?; if !newer(&r.version, NOW) { return Err("old".into()) } load(&r, &dir().ok_or("dir")?)?; Ok(json!({ "version": r.version })) }
            "progress" => Ok(json!((GOT.load(Relaxed) / 1000).min(100))),
            "apply" => apply().map(|_| Value::Null),
            _ => Err("op".into()),
        }
    }

    #[cfg(test)]
    mod tests {
        use super::*;
        /// После обновления установщика на диске не остаётся, а пока файл занят, он цел.
        #[test]
        fn cleans() {
            if std::env::var("SPACE_CLEAN").is_err() { return }
            let d = dir().unwrap(); std::fs::create_dir_all(&d).unwrap(); let f = d.join(FILE); std::fs::write(&f, "x").unwrap();
            let held = std::fs::OpenOptions::new().read(true).share_mode(1).open(&f).unwrap();
            let t = std::thread::spawn(clean); std::thread::sleep(std::time::Duration::from_secs(4)); assert!(f.exists(), "held"); drop(held); t.join().unwrap(); assert!(!d.exists(), "left behind");
        }
        /// Свой сервер: сколько раз спросили каждый адрес и что взяли в итоге.
        #[test]
        fn asks_in_turn() {
            use std::sync::Arc;
            let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap(); let base = format!("http://{}", l.local_addr().unwrap());
            let good = json!({ "tag_name": "v9.9.9", "assets": [{ "name": FILE, "size": 3, "digest": format!("sha256:{}", "a".repeat(64)), "browser_download_url": format!("{base}/x") }] }).to_string();
            let seen = Arc::new(Mutex::new(Vec::<String>::new())); let log = seen.clone();
            std::thread::spawn(move || for mut c in l.incoming().flatten() {
                let mut b = [0u8; 4096]; let n = c.read(&mut b).unwrap_or(0); let q = String::from_utf8_lossy(&b[..n]).split(' ').nth(1).unwrap_or("").to_string(); log.lock().unwrap().push(q.clone());
                let (code, body) = match q.as_str() { "/good" => ("200 OK", good.as_str()), "/odd" => ("200 OK", "<html>"), "/foreign" => ("200 OK", r#"{"tag_name":"v9.9.9","assets":[]}"#), "/busy" => ("403 Forbidden", ""), _ => ("404 Not Found", "") };
                let _ = c.write_all(format!("HTTP/1.1 {code}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}", body.len()).as_bytes());
            });
            let at = |p: &str| format!("{base}{p}"); let run = |l: &[String]| { seen.lock().unwrap().clear(); let t = std::time::Instant::now(); let r = first_of(&l.iter().map(|s| s.as_str()).collect::<Vec<_>>(), &base); (r.map(|r| r.version), seen.lock().unwrap().clone(), t.elapsed().as_millis()) };
            let dead = "http://127.0.0.1:1/x".to_string();
            assert_eq!(run(&[at("/good"), at("/busy")]).1, ["/good"], "the second place is not needed");
            for p in ["/none", "/busy", "/odd", "/foreign"] { let (r, s, _) = run(&[at(p), at("/good")]); assert_eq!((r, s), (Ok("9.9.9".into()), vec![p.to_string(), "/good".into()]), "no second question after an answer") }
            let (r, s, ms) = run(&[dead.clone(), at("/good")]); assert_eq!((r, s), (Ok("9.9.9".into()), vec!["/good".to_string()])); assert!(ms >= 1000, "no answer: once more after a second, {ms} ms");
            assert_eq!(run(&[at("/none"), at("/busy")]).0, Err("HTTP 403".into()));
            let (r, _, ms) = run(&[dead]); assert!(!r.as_ref().unwrap_err().starts_with("HTTP") && !r.unwrap_err().is_empty()); assert!(ms >= 1000);
        }
        /// Настоящий GitHub: найти релиз, скачать установщик, сверить размер и сумму. 403 и 429 от API не ошибка: адрес общий, лимит мог кончиться.
        #[test]
        fn real_github() {
            if std::env::var("SPACE_GITHUB").is_err() { return }
            let (note, api) = (ask(NOTE, FROM), ask(API, FROM)); println!("update.json: {note:?}\nAPI: {api:?}");
            // В релизах до 0.24 файла update.json нет.
            assert!(note.is_ok() || note == Err("HTTP 404".into()), "{note:?}");
            let busy = [Err("HTTP 403".into()), Err("HTTP 429".into())].contains(&api); assert!(api.is_ok() || busy, "{api:?}");
            if let (Ok(a), Ok(b)) = (&note, &api) { assert_eq!(a, b, "the file and the API must agree") }
            if note.is_err() && busy { println!("nothing to download: the API limit is used up"); return }
            let r = latest().unwrap(); let d = std::env::temp_dir().join("space-pdf-real"); load(&r, &d).unwrap();
            println!("{}: {} bytes, sum is right", r.version, std::fs::metadata(d.join(FILE)).unwrap().len()); *READY.lock().unwrap() = None; let _ = std::fs::remove_dir_all(&d);
        }
        /// Настоящая загрузка с местного сервера: SPACE_TEST=http://127.0.0.1:порт
        #[test]
        fn loads() {
            let Ok(base) = std::env::var("SPACE_TEST") else { return };
            let r = ask(&format!("{base}/latest"), &base).unwrap(); let d = std::env::temp_dir().join("upd-test");
            load(&r, &d).unwrap(); assert!(d.join(FILE).exists()); assert!(std::fs::remove_file(d.join(FILE)).is_err(), "held");
            if std::env::var("SPACE_APPLY").is_ok() { apply().unwrap(); return }
            assert_eq!(load(&Release { sha: "0".repeat(64), ..r.clone() }, &d), Err("sum".into())); assert!(!d.exists(), "bad file must go");
            assert!(load(&Release { size: r.size - 1, ..r }, &d).is_err()); assert!(get(&format!("{base}/none"), 9, |_| Ok(())).unwrap_err().contains("404")); assert!(!d.exists());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn versions() {
        for (a, b, w) in [("0.23.0", "0.22.0", true), ("v0.23.1", "0.23.0", true), ("0.9.0", "0.10.0", false), ("1.0", "0.99.9", true), ("0.23.0", "0.23.0", false), ("0.24.0-beta", "0.23.0", false), ("", "0.1.0", false)] { assert_eq!(newer(a, b), w, "{a} {b}") }
        let ok = json!({ "tag_name": "v0.24.0", "assets": [{ "name": FILE, "size": 5, "digest": format!("sha256:{}", "a".repeat(64)), "browser_download_url": format!("{FROM}v0.24.0/{FILE}") }] });
        assert_eq!(read(&ok, FROM).unwrap().version, "0.24.0");
        for (k, v) in [("browser_download_url", json!("https://evil.example/x.exe")), ("digest", Value::Null), ("size", json!(0))] { let mut b = ok.clone(); b["assets"][0][k] = v; assert!(read(&b, FROM).is_none(), "{k}") }
    }
}
