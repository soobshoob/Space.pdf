//! Обои рабочего стола для стеклянного фона: по одной маленькой размытой картинке на монитор.
//! Размытие 30 точек на экране шириной 1920, рецепт Space.desk; тон и плотность накладывает интерфейс.
use base64::Engine as _;
use image::{imageops, Rgb, RgbImage};
use serde_json::{json, Value};
use std::path::{Path, PathBuf};
use std::sync::Mutex;

const W: u32 = 256;
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Fit { Center, Tile, Stretch, Contain, Cover, Span }
struct Mon { rect: [i32; 4], file: Option<PathBuf> }
struct Desk { mons: Vec<Mon>, fit: Fit, back: [u8; 3] }

/// `known` — ключ того, что у интерфейса уже есть: если обои не менялись, картинка не собирается заново.
pub fn get(known: &str) -> Result<Value, String> {
    static LAST: Mutex<Option<(String, Value)>> = Mutex::new(None);
    let d = desk().ok_or("no wallpaper")?;
    let key = d.mons.iter().map(|m| { let t = m.file.as_ref().and_then(|f| std::fs::metadata(f).ok()).map(|x| (x.len(), x.modified().ok().and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).map_or(0, |t| t.as_secs()))); format!("{:?}{:?}{t:?}", m.rect, m.file) }).collect::<String>() + &format!("{:?}{:?}", d.fit, d.back);
    let key = format!("{:x}", key.bytes().fold(0xcbf29ce484222325u64, |h, b| (h ^ b as u64).wrapping_mul(0x100000001b3)));
    if key == known { return Ok(json!({ "same": true })) }
    let mut last = LAST.lock().unwrap_or_else(|e| e.into_inner());
    if let Some((k, v)) = &*last { if *k == key { return Ok(v.clone()) } }
    let all = d.mons.iter().fold([i32::MAX, i32::MAX, i32::MIN, i32::MIN], |a, m| [a[0].min(m.rect[0]), a[1].min(m.rect[1]), a[2].max(m.rect[2]), a[3].max(m.rect[3])]);
    let mut seen: Vec<(PathBuf, Option<(RgbImage, f32)>)> = vec![];
    let mut mons = vec![];
    for m in &d.mons {
        let img = m.file.as_ref().and_then(|f| { if !seen.iter().any(|s| s.0 == *f) { seen.push((f.clone(), read(f))) } seen.iter().find(|s| s.0 == *f).and_then(|s| s.1.as_ref()) });
        let p = place(img, m.rect, all, d.fit, d.back);
        let mut b = std::io::Cursor::new(vec![]); imageops::blur(&p, 4.0).write_to(&mut b, image::ImageFormat::Png).map_err(|e| e.to_string())?;
        mons.push(json!({ "r": m.rect, "u": format!("data:image/png;base64,{}", base64::engine::general_purpose::STANDARD.encode(b.into_inner())) }));
    }
    let v = json!({ "key": key, "mons": mons }); *last = Some((key, v.clone())); Ok(v)
}

/// Картинка, уменьшенная сразу после чтения, и во сколько раз она уменьшена.
fn read(f: &Path) -> Option<(RgbImage, f32)> {
    let i = image::ImageReader::open(f).ok()?.with_guessed_format().ok()?.decode().ok()?;
    let k = (i.width().max(i.height()) as f32 / 1024.0).max(1.0);
    Some((if k > 1.0 { i.thumbnail_exact(((i.width() as f32 / k) as u32).max(1), ((i.height() as f32 / k) as u32).max(1)) } else { i }.to_rgb8(), k))
}

/// Обои на мониторе так, как их кладёт Windows.
fn place(img: Option<&(RgbImage, f32)>, r: [i32; 4], all: [i32; 4], fit: Fit, back: [u8; 3]) -> RgbImage {
    let (mw, mh) = ((r[2] - r[0]).max(1) as f32, (r[3] - r[1]).max(1) as f32); let z = mw / W as f32; let h = ((mh / z).round() as u32).clamp(16, 1024);
    let Some((i, k)) = img else { return RgbImage::from_pixel(W, h, Rgb(back)) };
    let (iw, ih) = (i.width() as f32 * k, i.height() as f32 * k); // размер в точках экрана
    let (bx, by, bw, bh) = if fit == Fit::Span { ((all[0] - r[0]) as f32, (all[1] - r[1]) as f32, (all[2] - all[0]) as f32, (all[3] - all[1]) as f32) } else { (0.0, 0.0, mw, mh) };
    let (sx, sy) = match fit { Fit::Center | Fit::Tile => (1.0, 1.0), Fit::Stretch => (bw / iw, bh / ih), Fit::Contain => { let s = (bw / iw).min(bh / ih); (s, s) } _ => { let s = (bw / iw).max(bh / ih); (s, s) } };
    let (ox, oy) = if fit == Fit::Tile { (0.0, 0.0) } else { (bx + (bw - iw * sx) / 2.0, by + (bh - ih * sy) / 2.0) };
    // Четыре пробы на точку: дальше картинка всё равно размывается.
    RgbImage::from_fn(W, h, |x, y| {
        let mut c = [0u32; 3];
        for (dx, dy) in [(0.25, 0.25), (0.75, 0.25), (0.25, 0.75), (0.75, 0.75)] {
            let (mut u, mut v) = (((x as f32 + dx) * z - ox) / sx, ((y as f32 + dy) * z - oy) / sy);
            if fit == Fit::Tile { u = u.rem_euclid(iw); v = v.rem_euclid(ih) }
            let p = if u < 0.0 || v < 0.0 || u >= iw || v >= ih { back } else { i.get_pixel(((u / k) as u32).min(i.width() - 1), ((v / k) as u32).min(i.height() - 1)).0 };
            for n in 0..3 { c[n] += p[n] as u32 }
        }
        Rgb(c.map(|v| (v / 4) as u8))
    })
}

#[cfg(not(windows))]
fn desk() -> Option<Desk> { let f = std::env::var_os("SPACE_WALL")?; Some(Desk { mons: vec![Mon { rect: [0, 0, 1920, 1080], file: Some(f.into()) }], fit: Fit::Cover, back: [0; 3] }) }

#[cfg(windows)]
fn desk() -> Option<Desk> {
    // Отдельный поток: режим COM у рабочих потоков окна не наш.
    std::thread::spawn(|| unsafe {
        use windows::Win32::{System::Com::{CoCreateInstance, CoInitializeEx, CoTaskMemFree, CoUninitialize, CLSCTX_ALL, COINIT_MULTITHREADED}, UI::Shell::{DesktopWallpaper, IDesktopWallpaper}};
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        let r = (|| {
            let w: IDesktopWallpaper = CoCreateInstance(&DesktopWallpaper, None, CLSCTX_ALL).ok()?;
            let text = |p: windows::core::PWSTR| { let s = p.to_string().unwrap_or_default(); CoTaskMemFree(Some(p.0 as *const _)); s };
            // Копия, которую Windows держит для показа: выручает, если исходный файл удалён или в незнакомом формате (HEIC, AVIF).
            let copy = std::env::var_os("APPDATA").map(|a| PathBuf::from(a).join("Microsoft/Windows/Themes/TranscodedWallpaper")).filter(|p| p.is_file());
            let back = w.GetBackgroundColor().map(|c| [c.0 as u8, (c.0 >> 8) as u8, (c.0 >> 16) as u8]).unwrap_or([0; 3]);
            let fit = match w.GetPosition().map(|p| p.0).unwrap_or(4) { 0 => Fit::Center, 1 => Fit::Tile, 2 => Fit::Stretch, 3 => Fit::Contain, 5 => Fit::Span, _ => Fit::Cover };
            let mut mons = vec![];
            for i in 0..w.GetMonitorDevicePathCount().ok()? {
                let Ok(id) = w.GetMonitorDevicePathAt(i) else { continue }; let rect = w.GetMonitorRECT(windows::core::PCWSTR(id.0)); let file = w.GetWallpaper(windows::core::PCWSTR(id.0)).map(text).unwrap_or_default(); text(id);
                let Ok(r) = rect else { continue }; if r.right <= r.left || r.bottom <= r.top { continue }
                let known = |p: &Path| image::ImageReader::open(p).ok().and_then(|r| r.with_guessed_format().ok()).is_some_and(|r| r.into_dimensions().is_ok());
                let file = if file.is_empty() { None } else { Some(PathBuf::from(file)).filter(|p| known(p)).or(copy.clone()) };
                mons.push(Mon { rect: [r.left, r.top, r.right, r.bottom], file });
            }
            (!mons.is_empty()).then_some(Desk { mons, fit, back })
        })();
        CoUninitialize(); r
    }).join().ok().flatten()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn fits() {
        let i = (RgbImage::from_fn(200, 100, |x, _| if x < 100 { Rgb([255, 0, 0]) } else { Rgb([0, 0, 255]) }), 1.0); let r = [0, 0, 400, 400];
        let at = |f, x, y| place(Some(&i), r, [0, 0, 800, 400], f, [0, 255, 0]).get_pixel(x, y).0;
        assert_eq!(at(Fit::Contain, 10, 5), [0, 255, 0]); assert_eq!(at(Fit::Contain, 10, 128), [255, 0, 0]);
        assert_eq!(at(Fit::Cover, 10, 5), [255, 0, 0]); assert_eq!(at(Fit::Stretch, 250, 5), [0, 0, 255]);
        assert_eq!(at(Fit::Center, 10, 128), [0, 255, 0]); assert_eq!(at(Fit::Tile, 80, 200), [0, 0, 255]);
        assert_eq!(at(Fit::Span, 250, 128), [255, 0, 0]); assert_eq!(place(None, r, r, Fit::Cover, [1, 2, 3]).get_pixel(0, 0).0, [1, 2, 3]);
    }
}
