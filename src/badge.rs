//! Значок программы: цветной или чёрно-белый. Чёрно-белый бывает белым и чёрным, его выбирает цвет панели задач.
//! Меняются окно и ярлыки, которые ведут именно на этот exe: рабочий стол, Пуск, закреплённые. Остальные ярлыки не трогаются.
use std::{os::windows::ffi::OsStrExt, path::{Path, PathBuf}, sync::{atomic::{AtomicBool, AtomicIsize, Ordering::SeqCst}, Mutex, Once}};
use windows::{core::{w, Interface, HSTRING, PCWSTR}, Win32::{
    Foundation::{HWND, LPARAM, WPARAM},
    System::{Com::{CoCreateInstance, CoInitializeEx, CoTaskMemFree, CoUninitialize, IPersistFile, CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED, STGM_READWRITE}, LibraryLoader::GetModuleHandleW,
        Registry::{RegCloseKey, RegGetValueW, RegNotifyChangeKeyValue, RegOpenKeyExW, HKEY, HKEY_CURRENT_USER, KEY_NOTIFY, KEY_READ, REG_NOTIFY_CHANGE_LAST_SET, RRF_RT_REG_DWORD}},
    UI::{HiDpi::{GetDpiForWindow, GetSystemMetricsForDpi}, Shell::{FOLDERID_Desktop, FOLDERID_Programs, FOLDERID_RoamingAppData, IShellLinkW, SHChangeNotify, SHGetKnownFolderPath, ShellLink, KF_FLAG_DEFAULT, SHCNE_UPDATEITEM, SHCNF_PATHW},
        WindowsAndMessaging::{DestroyIcon, LoadImageW, SendMessageW, HICON, ICON_BIG, ICON_SMALL, IMAGE_ICON, LR_DEFAULTCOLOR, SM_CXICON, SM_CXSMICON, WM_SETICON}},
}};
/// Номера значков в exe, см. build.rs; цветной ставит туда сборщик Tauri.
const COLOR: i32 = 32512; const WHITE: i32 = 32514; const BLACK: i32 = 32515;
const THEME: PCWSTR = w!("Software\\Microsoft\\Windows\\CurrentVersion\\Themes\\Personalize");
static MONO: AtomicBool = AtomicBool::new(false); static WIN: AtomicIsize = AtomicIsize::new(0); static WATCH: Once = Once::new();
static OLD: Mutex<[isize; 2]> = Mutex::new([0; 2]); static ONE: Mutex<()> = Mutex::new(());

pub fn set(hwnd: isize, mono: bool) {
    WIN.store(hwnd, SeqCst); MONO.store(mono, SeqCst); WATCH.call_once(|| { std::thread::spawn(watch); }); std::thread::spawn(apply);
}
fn light() -> bool {
    let (mut v, mut n) = (0u32, 4u32);
    // Записи нет в старых сборках Windows 10: панель задач там тёмная.
    unsafe { RegGetValueW(HKEY_CURRENT_USER, THEME, w!("SystemUsesLightTheme"), RRF_RT_REG_DWORD, None, Some(&mut v as *mut u32 as _), Some(&mut n)) }.is_ok() && v != 0
}
fn apply() {
    let _one = ONE.lock().unwrap_or_else(|e| e.into_inner());
    let id = if !MONO.load(SeqCst) { COLOR } else if light() { BLACK } else { WHITE };
    unsafe {
        window(HWND(WIN.load(SeqCst) as _), id);
        let com = CoInitializeEx(None, COINIT_APARTMENTTHREADED).is_ok(); let _ = links(id); if com { CoUninitialize() }
    }
}
/// Каждый размер берётся готовым из файла значка, Windows ничего не уменьшает.
unsafe fn window(h: HWND, id: i32) {
    let Ok(m) = GetModuleHandleW(None) else { return }; let dpi = GetDpiForWindow(h).max(96); let mut old = OLD.lock().unwrap_or_else(|e| e.into_inner());
    for (i, (kind, metric)) in [(ICON_BIG, SM_CXICON), (ICON_SMALL, SM_CXSMICON)].into_iter().enumerate() {
        let s = GetSystemMetricsForDpi(metric, dpi);
        if let Ok(ic) = LoadImageW(Some(m.into()), PCWSTR(id as usize as *const u16), IMAGE_ICON, s, s, LR_DEFAULTCOLOR) {
            SendMessageW(h, WM_SETICON, Some(WPARAM(kind as usize)), Some(LPARAM(ic.0 as isize)));
            if old[i] != 0 { let _ = DestroyIcon(HICON(old[i] as _)); } old[i] = ic.0 as isize;
        }
    }
}
unsafe fn folder(id: &windows::core::GUID) -> Option<PathBuf> { let p = SHGetKnownFolderPath(id, KF_FLAG_DEFAULT, None).ok()?; let s = p.to_string().ok(); CoTaskMemFree(Some(p.0 as _)); s.map(PathBuf::from) }
fn find(d: &Path, deep: u8, out: &mut Vec<PathBuf>) {
    for e in std::fs::read_dir(d).into_iter().flatten().flatten() {
        let (p, Ok(t)) = (e.path(), e.file_type()) else { continue };
        if t.is_dir() { if deep > 0 { find(&p, deep - 1, out) } } else if p.extension().is_some_and(|x| x.eq_ignore_ascii_case("lnk")) { out.push(p) }
    }
}
unsafe fn links(id: i32) -> Option<()> {
    let exe = std::env::current_exe().ok()?.to_string_lossy().into_owned(); let mut all = vec![];
    if let Some(d) = folder(&FOLDERID_Desktop) { find(&d, 0, &mut all) }
    if let Some(d) = folder(&FOLDERID_Programs) { find(&d, 2, &mut all) }
    if let Some(d) = folder(&FOLDERID_RoamingAppData) { find(&d.join("Microsoft\\Internet Explorer\\Quick Launch\\User Pinned"), 2, &mut all) }
    for p in all { let _ = link(&p, &exe, if id == COLOR { 0 } else { -id }); }
    Some(())
}
unsafe fn link(p: &Path, exe: &str, want: i32) -> windows::core::Result<()> {
    let l: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER)?; let f: IPersistFile = l.cast()?; let name = HSTRING::from(p.as_os_str());
    f.Load(&name, STGM_READWRITE)?; let text = |b: &[u16]| String::from_utf16_lossy(&b[..b.iter().position(|&c| c == 0).unwrap_or(b.len())]);
    let mut b = [0u16; 1024]; l.GetPath(&mut b, std::ptr::null_mut(), 0)?; if !text(&b).eq_ignore_ascii_case(exe) { return Ok(()) }
    let (mut b, mut now) = ([0u16; 1024], 0); l.GetIconLocation(&mut b, &mut now)?; let at = text(&b);
    // Значок, который человек поставил ярлыку сам, остаётся.
    if !at.is_empty() && !at.eq_ignore_ascii_case(exe) || now == want { return Ok(()) }
    l.SetIconLocation(&HSTRING::from(exe), want)?; f.Save(&name, true)?;
    let z: Vec<u16> = p.as_os_str().encode_wide().chain([0]).collect(); SHChangeNotify(SHCNE_UPDATEITEM, SHCNF_PATHW, Some(z.as_ptr() as _), None); Ok(())
}
/// Ждёт смены темы Windows, чтобы белый значок не остался на светлой панели.
fn watch() {
    unsafe {
        let mut k = HKEY::default(); if RegOpenKeyExW(HKEY_CURRENT_USER, THEME, None, KEY_READ | KEY_NOTIFY, &mut k).is_err() { return } let mut was = light();
        while RegNotifyChangeKeyValue(k, false, REG_NOTIFY_CHANGE_LAST_SET, None, false).is_ok() {
            std::thread::sleep(std::time::Duration::from_millis(200)); let now = light(); if now != was { was = now; if MONO.load(SeqCst) { apply() } }
        }
        let _ = RegCloseKey(k);
    }
}
