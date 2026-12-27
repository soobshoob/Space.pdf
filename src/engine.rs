//! Ядро: документы, отрисовка, текст, пометки, сохранение.
//!
//! PDFium не потокобезопасен, поэтому все вызовы идут под одним замком (см. `lib.rs`).
//! Координаты снаружи: пункты PDF, начало в левом верхнем углу страницы, как она видна на экране.
//! Рабочий документ не меняется: правки хранит интерфейс, а при сохранении они ложатся на свежую копию файла.
use crate::pdfium::*;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::{HashMap, HashSet, VecDeque};
use std::ffi::{c_int, c_ulong, c_void, CString};
use std::path::{Path, PathBuf};
use std::ptr::null_mut;

const KEY: &[u8] = b"PdfAppData\0";
/// Шрифты для добавленного текста. Вторая часть ответа: курсив нужно получить наклоном.
pub fn font_file(font: &str, b: bool, i: bool) -> (&'static [u8], bool) {
    macro_rules! ttf { ($n:literal) => { include_bytes!(concat!("../gen/fonts/", $n, ".ttf")) as &[u8] }; }
    match (font, b, i) {
        ("serif", false, false) => (ttf!("serif-r"), false), ("serif", true, false) => (ttf!("serif-b"), false),
        ("serif", false, true) => (ttf!("serif-i"), false), ("serif", true, true) => (ttf!("serif-bi"), false),
        ("mono", false, _) => (ttf!("mono-r"), i), ("mono", true, _) => (ttf!("mono-b"), i),
        (_, false, false) => (ttf!("sans-r"), false), (_, true, false) => (ttf!("sans-b"), false),
        (_, false, true) => (ttf!("sans-i"), false), (_, true, true) => (ttf!("sans-bi"), false),
    }
}
const HIGHLIGHT: c_int = 9;
const STAMP: c_int = 13;
const TEXT: c_int = 1;
const LINK: c_int = 2;
/// Во сколько раз точнее пункта считаются координаты: PageToDevice возвращает целые.
const K: f64 = 100.0;
const OPEN_PAGES: usize = 48;

struct Doc {
    ptr: P,
    form: P,
    _info: Box<FormInfo>,
    _data: Box<dyn AsRef<[u8]> + Send>,
    path: PathBuf,
    password: Option<String>,
    pages: VecDeque<(i32, P)>,
    /// Текст прочитанных страниц строчными буквами: следующий поиск не разбирает страницы, где слова точно нет.
    words: HashMap<i32, Box<str>>,
    /// Пометки, снятые со страницы при первом открытии: дальше ими управляет интерфейс.
    taken: HashMap<i32, Vec<Value>>,
    /// Рисовать всё как есть: для печати и картинок.
    raw: bool,
    /// Рамки фотографий на странице, в координатах PDF: ночная бумага их не переворачивает.
    photos: HashMap<i32, Vec<[f32; 4]>>,
}
pub struct Engine { f: Pdfium, docs: HashMap<u32, Doc>, next: u32 }
unsafe impl Send for Engine {}

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(tag = "k", rename_all = "lowercase")]
pub enum Annot {
    Hl { c: String, rects: Vec<[f64; 4]>, #[serde(default)] note: String },
    Path { c: String, w: f64, #[serde(default)] dash: bool, ops: Vec<(String, Vec<f64>)> },
    Note { x: f64, y: f64, text: String },
    Text { x: f64, y: f64, size: f64, c: String, text: String, #[serde(default)] font: String, #[serde(default)] b: bool, #[serde(default)] i: bool },
    /// Правка строки, которая уже была в документе: старые объекты убираются, на их место ложится новый текст.
    Edit { objs: Vec<i32>, x: f64, y: f64, size: f64, c: String, text: String, #[serde(default)] font: String, #[serde(default)] b: bool, #[serde(default)] i: bool, #[serde(default)] wd: f64, #[serde(default)] rect: Vec<f64> },
    /// Белая заплатка поверх содержимого страницы: так убирается вырезанная или перенесённая картинка документа.
    Cover { rect: Vec<f64> },
    /// Вставленная картинка: рамка на экране, r четвертей поворота, data в виде data:URL.
    Img { x: f64, y: f64, w: f64, h: f64, #[serde(default)] r: i32, #[serde(default)] data: String },
}
#[derive(Deserialize, Debug)]
pub struct PageRef {
    /// Документ, из которого взята страница; 0 означает пустую страницу.
    pub doc: u32,
    pub index: i32,
    #[serde(default)]
    pub rot: i32,
    /// Страница показывалась на экране, её пометки уже у интерфейса.
    #[serde(default)]
    pub seen: bool,
    #[serde(default)]
    pub annots: Vec<Annot>,
    #[serde(default)]
    pub w: f64,
    #[serde(default)]
    pub h: f64,
}
pub struct Tile { pub index: i32, pub rot: i32, pub scale: f64, pub x: i32, pub y: i32, pub w: i32, pub h: i32, pub paper: String }

struct Mapped(memmap2::Mmap);
impl AsRef<[u8]> for Mapped { fn as_ref(&self) -> &[u8] { &self.0 } }

fn wide(s: &str) -> Vec<u16> { s.encode_utf16().chain([0]).collect() }
fn rgb(c: &str) -> (u32, u32, u32) {
    let v = u32::from_str_radix(c.trim_start_matches('#'), 16).unwrap_or(0);
    (v >> 16 & 255, v >> 8 & 255, v & 255)
}
fn from_wide(b: &[u8]) -> String {
    let u: Vec<u16> = b.chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).take_while(|&c| c != 0).collect();
    String::from_utf16_lossy(&u)
}

/// Перевод координат между экраном и страницей с учётом обрезки и поворота.
struct View<'a> { f: &'a Pdfium, page: P, rot: i32, w: i32, h: i32 }
impl View<'_> {
    fn to_screen(&self, x: f64, y: f64) -> (f64, f64) {
        let (mut a, mut b) = (0, 0);
        unsafe { (self.f.FPDF_PageToDevice)(self.page, 0, 0, self.w, self.h, self.rot, x, y, &mut a, &mut b) };
        (a as f64 / K, b as f64 / K)
    }
    fn to_page(&self, x: f64, y: f64) -> (f64, f64) {
        let (mut a, mut b) = (0.0, 0.0);
        unsafe { (self.f.FPDF_DeviceToPage)(self.page, 0, 0, self.w, self.h, self.rot, (x * K).round() as i32, (y * K).round() as i32, &mut a, &mut b) };
        (a, b)
    }
    fn rect(&self, l: f64, t: f64, r: f64, b: f64) -> [f64; 4] {
        let (p, q) = (self.to_screen(l, t), self.to_screen(r, b));
        [p.0.min(q.0), p.1.min(q.1), p.0.max(q.0), p.1.max(q.1)]
    }
    fn page_rect(&self, r: [f64; 4]) -> RectF {
        let (p, q) = (self.to_page(r[0], r[1]), self.to_page(r[2], r[3]));
        RectF { l: p.0.min(q.0) as f32, t: p.1.max(q.1) as f32, r: p.0.max(q.0) as f32, b: p.1.min(q.1) as f32 }
    }
}

unsafe extern "C" fn write_block(me: *mut FileWrite, data: *const c_void, n: c_ulong) -> c_int {
    use std::io::Write;
    let me = &mut *me;
    let ok = (*me.out).write_all(std::slice::from_raw_parts(data as *const u8, n as usize)).is_ok();
    me.failed |= !ok;
    ok as c_int
}

impl Engine {
    pub fn new(lib: &Path) -> Result<Self, String> {
        let f = Pdfium::load(lib)?;
        let cfg = LibConfig { version: 2, fonts: std::ptr::null(), isolate: null_mut(), slot: 0, platform: null_mut() };
        unsafe { (f.FPDF_InitLibraryWithConfig)(&cfg) };
        Ok(Self { f, docs: HashMap::new(), next: 1 })
    }

    fn load(&self, path: &Path, password: Option<&str>) -> Result<Doc, String> {
        let file = std::fs::File::open(path).map_err(|e| e.to_string())?;
        // Файл не читается целиком: система подгружает только нужные куски.
        let data = Mapped(unsafe { memmap2::Mmap::map(&file) }.map_err(|e| e.to_string())?);
        self.load_data(Box::new(data), path, password)
    }

    fn load_data(&self, data: Box<dyn AsRef<[u8]> + Send>, path: &Path, password: Option<&str>) -> Result<Doc, String> {
        let pw = password.map(|p| CString::new(p).unwrap_or_default());
        let bytes = (*data).as_ref();
        let ptr = unsafe { (self.f.FPDF_LoadMemDocument64)(bytes.as_ptr() as _, bytes.len(), pw.as_ref().map_or(std::ptr::null(), |p| p.as_ptr())) };
        if ptr.is_null() {
            return Err(match unsafe { (self.f.FPDF_GetLastError)() } { 4 => "password".into(), 3 => "format".into(), n => format!("pdfium {n}") });
        }
        let mut info = Box::new(FormInfo { version: 2, rest: [0; 64] });
        let form = unsafe { (self.f.FPDFDOC_InitFormFillEnvironment)(ptr, &mut *info) };
        Ok(Doc { ptr, form, _info: info, _data: data, path: path.into(), password: password.map(Into::into), pages: VecDeque::new(), taken: HashMap::new(), raw: false, photos: HashMap::new(), words: HashMap::new() })
    }

    fn free(&self, mut d: Doc) {
        unsafe {
            for (_, p) in d.pages.drain(..) { (self.f.FPDF_ClosePage)(p) }
            if !d.form.is_null() { (self.f.FPDFDOC_ExitFormFillEnvironment)(d.form) }
            (self.f.FPDF_CloseDocument)(d.ptr);
        }
    }

    pub fn open(&mut self, path: &str, password: Option<&str>, raw: bool) -> Result<Value, String> {
        let mut d = self.load(Path::new(path), password)?;
        let n = unsafe { (self.f.FPDF_GetPageCount)(d.ptr) };
        if n < 1 { self.free(d); return Err("format".into()); }
        let mut sizes = Vec::with_capacity(n as usize);
        for i in 0..n {
            let mut s = SizeF::default();
            unsafe { (self.f.FPDF_GetPageSizeByIndexF)(d.ptr, i, &mut s) };
            if s.w < 1.0 || s.h < 1.0 { s = SizeF { w: 595.0, h: 842.0 } }
            sizes.push([s.w, s.h]);
        }
        d.raw = raw;
        let id = self.next;
        self.next += 1;
        self.docs.insert(id, d);
        let name = Path::new(path).file_name().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
        Ok(json!({ "id": id, "name": name, "path": path, "sizes": sizes }))
    }

    pub fn close(&mut self, id: u32) { if let Some(d) = self.docs.remove(&id) { self.free(d) } }

    /// Открытая страница из небольшого кэша: повторные плитки не разбирают её заново.
    fn page(&mut self, id: u32, index: i32) -> Result<P, String> {
        let f = &self.f;
        let d = self.docs.get_mut(&id).ok_or("closed")?;
        if let Some(i) = d.pages.iter().position(|p| p.0 == index) {
            let e = d.pages.remove(i).unwrap();
            d.pages.push_front(e);
            return Ok(e.1);
        }
        let p = unsafe { (f.FPDF_LoadPage)(d.ptr, index) };
        if p.is_null() { return Err("page".into()); }
        // Свои пометки и выделения рисует интерфейс, поэтому из картинки страницы они убираются.
        if !d.raw {
            if !d.taken.contains_key(&index) {
                let found = { let v = view(f, d.ptr, p, index, 0); unsafe { read_all(f, p, &v) } };
                d.taken.insert(index, found);
            }
            // Страница могла уйти из кэша и загрузиться заново: пометки убираются при каждой загрузке.
            strip(f, p);
        }
        d.pages.push_front((index, p));
        if d.pages.len() > OPEN_PAGES { let (_, old) = d.pages.pop_back().unwrap(); unsafe { (f.FPDF_ClosePage)(old) } }
        Ok(p)
    }

    fn view(&self, doc: P, page: P, index: i32, rot: i32) -> View<'_> { view(&self.f, doc, page, index, rot) }

    /// Плитка страницы в виде BMP: браузер читает его без распаковки.
    pub fn tile(&mut self, id: u32, t: &Tile) -> Result<Vec<u8>, String> {
        let (w, h) = (t.w.clamp(1, 4096), t.h.clamp(1, 4096));
        let page = self.page(id, t.index)?;
        let photos = if t.paper == "night" {
            let f = &self.f;
            let d = self.docs.get_mut(&id).ok_or("closed")?;
            let ptr = d.ptr;
            d.photos.entry(t.index).or_insert_with(|| unsafe { photo_rects(f, ptr, page, t.index) }).clone()
        } else { vec![] };
        let d = &self.docs[&id];
        let mut s = SizeF::default();
        unsafe { (self.f.FPDF_GetPageSizeByIndexF)(d.ptr, t.index, &mut s) };
        if t.rot % 2 == 1 { std::mem::swap(&mut s.w, &mut s.h) }
        let (pw, ph) = ((s.w as f64 * t.scale).round() as i32, (s.h as f64 * t.scale).round() as i32);
        let mut out = bmp_header(w, h);
        let at = out.len();
        out.resize(at + (w * h * 4) as usize, 255);
        unsafe {
            // 3 = BGRx, строки сверху вниз
            let b = (self.f.FPDFBitmap_CreateEx)(w, h, 3, out[at..].as_mut_ptr() as _, w * 4);
            if b.is_null() { return Err("memory".into()); }
            (self.f.FPDFBitmap_FillRect)(b, 0, 0, w, h, 0xFFFF_FFFF);
            const FLAGS: c_int = 0x01 | 0x02; // пометки, чёткий текст
            (self.f.FPDF_RenderPageBitmap)(b, page, -t.x, -t.y, pw, ph, t.rot, FLAGS);
            if !d.form.is_null() { (self.f.FPDF_FFLDraw)(d.form, b, page, -t.x, -t.y, pw, ph, t.rot, FLAGS) }
            (self.f.FPDFBitmap_Destroy)(b);
        }
        let spans: Vec<[i32; 4]> = photos.iter().map(|q| {
            let (mut a, mut b, mut c, mut e) = (0, 0, 0, 0);
            unsafe {
                (self.f.FPDF_PageToDevice)(page, -t.x, -t.y, pw, ph, t.rot, q[0] as f64, q[3] as f64, &mut a, &mut b);
                (self.f.FPDF_PageToDevice)(page, -t.x, -t.y, pw, ph, t.rot, q[2] as f64, q[1] as f64, &mut c, &mut e);
            }
            [a.min(c).clamp(0, w), b.min(e).clamp(0, h), a.max(c).clamp(0, w), b.max(e).clamp(0, h)]
        }).filter(|r| r[2] > r[0] && r[3] > r[1]).collect();
        tint(&mut out[at..], &t.paper, w as usize, &spans);
        Ok(out)
    }

    /// Исправленная строка, нарисованная шрифтом самого документа: её показывают поверх страницы до сохранения.
    /// Строка собирается на временной странице в памяти, сам документ не меняется.
    pub fn line_tile(&mut self, id: u32, index: i32, a: &Annot, r: [f64; 4], scale: f64, paper: &str) -> Result<Vec<u8>, String> {
        let page = self.page(id, index)?;
        let (f, d) = (&self.f, &self.docs[&id]);
        let Annot::Edit { objs, x, y, size, c, text, font, b, i, wd, .. } = a else { return Err("edit".into()) };
        let (w, h) = ((((r[2] - r[0]) * scale).ceil() as i32).clamp(1, 4096), (((r[3] - r[1]) * scale).ceil() as i32).clamp(1, 1024));
        let mut out = bmp_header(w, h);
        let at = out.len();
        out.resize(at + (w * h * 4) as usize, 255);
        unsafe {
            let mut s = SizeF::default();
            (f.FPDF_GetPageSizeByIndexF)(d.ptr, index, &mut s);
            let n = (f.FPDF_GetPageCount)(d.ptr);
            let tmp = (f.FPDFPage_New)(d.ptr, n, s.w as f64, s.h as f64);
            if tmp.is_null() { return Err("page".into()); }
            let tp = (f.FPDFText_LoadPage)(page);
            let first = objs.first().map_or(null_mut(), |k| (f.FPDFPage_GetObject)(page, *k));
            let mut own = if first.is_null() || (f.FPDFPageObj_GetType)(first) != 1 { null_mut() } else { (f.FPDFTextObj_GetFont)(first) };
            if !own.is_null() { let have = self.font_chars(page, tp, own); if !text.chars().all(|ch| ch == ' ' || have.contains(&ch)) { own = null_mut() } }
            if !tp.is_null() { (f.FPDFText_ClosePage)(tp) }
            let v = view(f, d.ptr, tmp, n, 0);
            let mut fonts: HashMap<String, P> = HashMap::new();
            let made = self.text_objs(d.ptr, &v, (*x, *y), *size, c, text, font, *b, *i, &mut fonts, own, *wd);
            if let Ok(list) = &made { for t in list { (f.FPDFPage_InsertObject)(tmp, *t) } }
            let bm = (f.FPDFBitmap_CreateEx)(w, h, 3, out[at..].as_mut_ptr() as _, w * 4);
            if !bm.is_null() {
                (f.FPDFBitmap_FillRect)(bm, 0, 0, w, h, 0xFFFF_FFFF);
                (f.FPDF_RenderPageBitmap)(bm, tmp, -(r[0] * scale).round() as i32, -(r[1] * scale).round() as i32, (s.w as f64 * scale).round() as i32, (s.h as f64 * scale).round() as i32, 0, 0x02);
                (f.FPDFBitmap_Destroy)(bm);
            }
            (f.FPDF_ClosePage)(tmp);
            (f.FPDFPage_Delete)(d.ptr, n);
            for (_, p) in fonts.drain() { (f.FPDFFont_Close)(p) }
            made?;
        }
        tint(&mut out[at..], paper, w as usize, &[]);
        Ok(out)
    }

    /// Свои пометки и ссылки страницы. Вызывается, когда страница впервые появляется на экране.
    pub fn page_info(&mut self, id: u32, index: i32) -> Result<Value, String> {
        let page = self.page(id, index)?;
        let (f, d) = (&self.f, &self.docs[&id]);
        let mut links = vec![];
        let v = self.view(d.ptr, page, index, 0);
        unsafe {
            for i in 0..(f.FPDFPage_GetAnnotCount)(page) {
                let a = (f.FPDFPage_GetAnnot)(page, i);
                if a.is_null() { continue; }
                if (f.FPDFAnnot_GetSubtype)(a) == LINK {
                        let mut r = RectF::default();
                        (f.FPDFAnnot_GetRect)(a, &mut r);
                        let l = (f.FPDFAnnot_GetLink)(a);
                        let r = v.rect(r.l as f64, r.t as f64, r.r as f64, r.b as f64);
                        let act = (f.FPDFLink_GetAction)(l);
                        let mut dest = (f.FPDFLink_GetDest)(d.ptr, l);
                        if dest.is_null() && !act.is_null() { dest = (f.FPDFAction_GetDest)(d.ptr, act) }
                        if !dest.is_null() {
                            links.push(json!({ "r": r, "page": (f.FPDFDest_GetDestPageIndex)(d.ptr, dest) }));
                        } else if !act.is_null() && (f.FPDFAction_GetType)(act) == 3 {
                            let n = (f.FPDFAction_GetURIPath)(d.ptr, act, null_mut(), 0);
                            let mut b = vec![0u8; n as usize];
                            (f.FPDFAction_GetURIPath)(d.ptr, act, b.as_mut_ptr() as _, n);
                            links.push(json!({ "r": r, "url": String::from_utf8_lossy(&b).trim_end_matches('\0') }));
                        }
                }
                (f.FPDFPage_CloseAnnot)(a);
            }
        }
        let mut pics = vec![];
        unsafe {
            for i in 0..(f.FPDFPage_CountObjects)(page).min(40000) {
                let o = (f.FPDFPage_GetObject)(page, i);
                if o.is_null() || (f.FPDFPageObj_GetType)(o) != 3 { continue; }
                let mut q = [0f32; 4];
                if (f.FPDFPageObj_GetBounds)(o, &mut q[0], &mut q[1], &mut q[2], &mut q[3]) == 0 || q[2] - q[0] < 20.0 || q[3] - q[1] < 20.0 { continue; }
                pics.push(json!({ "i": i, "r": v.rect(q[0] as f64, q[3] as f64, q[2] as f64, q[1] as f64) }));
                if pics.len() >= 80 { break; }
            }
        }
        Ok(json!({ "annots": d.taken.get(&index), "links": links, "pics": pics }))
    }

    /// Символы страницы и их рамки: [код, слева, сверху, справа, снизу, …]
    pub fn text(&mut self, id: u32, index: i32, rot: i32) -> Result<Value, String> {
        let page = self.page(id, index)?;
        let (f, d) = (&self.f, &self.docs[&id]);
        let v = self.view(d.ptr, page, index, rot);
        let tp = unsafe { (f.FPDFText_LoadPage)(page) };
        if tp.is_null() { return Ok(json!([])); }
        let n = unsafe { (f.FPDFText_CountChars)(tp) };
        let mut out: Vec<f32> = Vec::with_capacity(n.max(0) as usize * 5);
        for i in 0..n {
            let mut r = RectF::default();
            let code = unsafe { (f.FPDFText_GetUnicode)(tp, i) };
            unsafe { (f.FPDFText_GetLooseCharBox)(tp, i, &mut r) };
            let b = if r.l == r.r && r.t == r.b { [0.0; 4] } else { v.rect(r.l as f64, r.t as f64, r.r as f64, r.b as f64) };
            out.extend([code as f32, b[0] as f32, b[1] as f32, b[2] as f32, b[3] as f32]);
        }
        unsafe { (f.FPDFText_ClosePage)(tp) };
        Ok(json!(out))
    }

    /// Поиск по списку страниц; интерфейс отдаёт документ частями, чтобы прокрутка не ждала.
    pub fn find(&mut self, id: u32, q: &str, pages: &[i32]) -> Result<Value, String> {
        let low = q.to_lowercase(); let parts: Vec<&str> = low.split_whitespace().collect();
        let d = self.docs.get(&id).ok_or("closed")?;
        let (f, q) = (&self.f, wide(q));
        let (mut out, mut read) = (vec![], vec![]);
        for &index in pages {
            if d.words.get(&index).is_some_and(|w| !parts.iter().all(|p| w.contains(p))) { continue; }
            unsafe {
                let page = (f.FPDF_LoadPage)(d.ptr, index);
                if page.is_null() { continue; }
                let tp = (f.FPDFText_LoadPage)(page);
                if !tp.is_null() {
                    if !d.words.contains_key(&index) {
                        let n = (f.FPDFText_CountChars)(tp).max(0); let mut buf = vec![0u16; n as usize + 1];
                        let got = (f.FPDFText_GetText)(tp, 0, n, buf.as_mut_ptr()).clamp(0, n + 1) as usize;
                        read.push((index, String::from_utf16_lossy(&buf[..got]).to_lowercase().into_boxed_str()));
                    }
                    let v = self.view(d.ptr, page, index, 0);
                    let s = (f.FPDFText_FindStart)(tp, q.as_ptr(), 0, 0);
                    while !s.is_null() && (f.FPDFText_FindNext)(s) != 0 {
                        let k = (f.FPDFText_CountRects)(tp, (f.FPDFText_GetSchResultIndex)(s), (f.FPDFText_GetSchCount)(s));
                        let mut rects = vec![];
                        for i in 0..k {
                            let (mut l, mut t, mut r, mut b) = (0.0, 0.0, 0.0, 0.0);
                            (f.FPDFText_GetRect)(tp, i, &mut l, &mut t, &mut r, &mut b);
                            rects.push(v.rect(l, t, r, b));
                        }
                        out.push(json!({ "index": index, "rects": rects }));
                    }
                    if !s.is_null() { (f.FPDFText_FindClose)(s) }
                    (f.FPDFText_ClosePage)(tp);
                }
                (f.FPDF_ClosePage)(page);
            }
        }
        if let Some(d) = self.docs.get_mut(&id) { d.words.extend(read); }
        Ok(json!(out))
    }

    /// Страница с пометками как картинка PNG, 200 точек на дюйм.
    pub fn png(&mut self, path: &str, page: PageRef) -> Result<Value, String> {
        let tmp = std::env::temp_dir().join(format!("page-{}.pdf", std::process::id()));
        let tmp = tmp.to_string_lossy().into_owned();
        self.save(0, &tmp, &[page])?;
        let info = self.open(&tmp, None, true)?;
        let id = info["id"].as_u64().unwrap_or(0) as u32;
        let size = |i: usize| info["sizes"][0][i].as_f64().unwrap_or(1.0);
        let scale = (200.0 / 72.0f64).min(4096.0 / size(0).max(size(1)));
        let (w, h) = ((size(0) * scale).round() as i32, (size(1) * scale).round() as i32);
        let bmp = self.tile(id, &Tile { index: 0, rot: 0, scale, x: 0, y: 0, w, h, paper: String::new() });
        self.close(id);
        let _ = std::fs::remove_file(&tmp);
        let rgb: Vec<u8> = bmp?[HEAD..].chunks_exact(4).flat_map(|p| [p[2], p[1], p[0]]).collect();
        let file = std::fs::File::create(path).map_err(|e| e.to_string())?;
        let mut enc = png::Encoder::new(std::io::BufWriter::new(file), w as u32, h as u32);
        enc.set_color(png::ColorType::Rgb);
        enc.write_header().and_then(|mut e| e.write_image_data(&rgb)).map_err(|e| e.to_string())?;
        Ok(json!({ "path": path }))
    }

    /// Одна картинка страницы как PNG в виде data-URL: чтобы скопировать её или перенести в другое место.
    pub fn pic(&mut self, id: u32, index: i32, only: i32) -> Result<Value, String> {
        let page = self.page(id, index)?;
        let f = &self.f;
        unsafe {
            let o = (f.FPDFPage_GetObject)(page, only);
            if o.is_null() || (f.FPDFPageObj_GetType)(o) != 3 { return Err("image".into()); }
            let b = (f.FPDFImageObj_GetBitmap)(o);
            if b.is_null() { return Err("image".into()); }
            let (w, h, png) = ((f.FPDFBitmap_GetWidth)(b), (f.FPDFBitmap_GetHeight)(b), bitmap_png(f, b));
            (f.FPDFBitmap_Destroy)(b);
            let png = png.ok_or("image")?;
            use base64::Engine as _;
            Ok(json!({ "w": w, "h": h, "data": format!("data:image/png;base64,{}", base64::engine::general_purpose::STANDARD.encode(png)) }))
        }
    }

    /// Сохраняет картинки страницы как PNG: `имя-1.png`, `имя-2.png`…
    pub fn images(&mut self, id: u32, index: i32, path: &str, only: Option<i32>) -> Result<Value, String> {
        let page = self.page(id, index)?;
        let (f, base, mut n) = (&self.f, path.strip_suffix(".png").unwrap_or(path), 0);
        unsafe {
            for i in 0..(f.FPDFPage_CountObjects)(page) {
                let o = (f.FPDFPage_GetObject)(page, i);
                if o.is_null() || (f.FPDFPageObj_GetType)(o) != 3 || only.is_some_and(|k| k != i) { continue; }
                let b = (f.FPDFImageObj_GetBitmap)(o);
                if b.is_null() { continue; }
                let small = (f.FPDFBitmap_GetWidth)(b) < 24 || (f.FPDFBitmap_GetHeight)(b) < 24;
                let png = if small && only.is_none() { None } else { bitmap_png(f, b) };
                (f.FPDFBitmap_Destroy)(b);
                if let Some(png) = png { n += 1; std::fs::write(if only.is_some() { path.to_string() } else { format!("{base}-{n}.png") }, png).map_err(|e| e.to_string())?; }
            }
        }
        Ok(json!({ "count": n }))
    }

    /// Всё содержимое страницы по частям, для преобразования в Word: символы, линии, заливки, рисунки, ссылки.
    pub fn raw(&mut self, id: u32, index: i32) -> Result<crate::docx::Raw, String> {
        use crate::docx::*;
        // Маркер, перо и подписи лежат отдельным слоем: он переносится в саму страницу, чтобы ничего не пропало.
        let mut page = self.page(id, index)?;
        let marks = unsafe { (0..(self.f.FPDFPage_GetAnnotCount)(page)).any(|i| { let a = (self.f.FPDFPage_GetAnnot)(page, i); let k = if a.is_null() { LINK } else { (self.f.FPDFAnnot_GetSubtype)(a) }; if !a.is_null() { (self.f.FPDFPage_CloseAnnot)(a) } k != LINK && k != TEXT }) };
        let mut links = vec![];
        if let Some(l) = self.page_info(id, index)?["links"].as_array() { for x in l { if let (Some(u), Some(r)) = (x["url"].as_str(), x["r"].as_array()) { let n = |k: usize| r[k].as_f64().unwrap_or(0.0); links.push(([n(0), n(1), n(2), n(3)], u.to_string())); } } }
        if marks && unsafe { (self.f.FPDFPage_Flatten)(page, 1) } == 1 {
            let d = self.docs.get_mut(&id).ok_or("closed")?;
            if let Some(k) = d.pages.iter().position(|p| p.0 == index) { let (_, p) = d.pages.remove(k).unwrap(); unsafe { (self.f.FPDF_ClosePage)(p) } }
            page = self.page(id, index)?;
        }
        let (f, d) = (&self.f, &self.docs[&id]); let v = self.view(d.ptr, page, index, 0);
        let mut out = Raw { w: v.w as f64 / K, h: v.h as f64 / K, links, ..Default::default() };
        unsafe {
            let (mut order, mut n) = (HashMap::new(), 0usize); let mut todo = vec![];
            for i in 0..(f.FPDFPage_CountObjects)(page).min(60000) { todo.push(((f.FPDFPage_GetObject)(page, i), [1f64, 0.0, 0.0, 1.0, 0.0, 0.0], 0)); }
            todo.reverse();
            while let Some((o, m, deep)) = todo.pop() {
                if o.is_null() { continue; }
                n += 1; let mut q = [0f32; 6];
                let own = if (f.FPDFPageObj_GetMatrix)(o, &mut q) != 0 { let q = q.map(|x| x as f64); [q[0] * m[0] + q[1] * m[2], q[0] * m[1] + q[1] * m[3], q[2] * m[0] + q[3] * m[2], q[2] * m[1] + q[3] * m[3], q[4] * m[0] + q[5] * m[2] + m[4], q[4] * m[1] + q[5] * m[3] + m[5]] } else { m };
                let at = |x: f64, y: f64, m: &[f64; 6]| v.to_screen(x * m[0] + y * m[2] + m[4], x * m[1] + y * m[3] + m[5]);
                match (f.FPDFPageObj_GetType)(o) {
                    1 => { order.insert(o as usize, n); }
                    2 => {
                        let (mut fill, mut stroke) = (0, 0); (f.FPDFPath_GetDrawMode)(o, &mut fill, &mut stroke);
                        let (mut r, mut g, mut b, mut a) = (0, 0, 0, 255);
                        if fill != 0 { (f.FPDFPageObj_GetFillColor)(o, &mut r, &mut g, &mut b, &mut a); } else { (f.FPDFPageObj_GetStrokeColor)(o, &mut r, &mut g, &mut b, &mut a); }
                        if fill == 0 && stroke == 0 || a < 10 { continue; }
                        let mut lw = 0f32; (f.FPDFPageObj_GetStrokeWidth)(o, &mut lw); let lw = (lw as f64 * (own[0] * own[3] - own[1] * own[2]).abs().sqrt()).max(0.25);
                        let solid = a > 250 && (f.FPDFPageObj_HasTransparency)(o) == 0;
                        let color = format!("{r:02X}{g:02X}{b:02X}");
                        let mut subs: Vec<(Vec<(f64, f64)>, bool)> = vec![];
                        for i in 0..(f.FPDFPath_CountSegments)(o).min(4000) {
                            let s = (f.FPDFPath_GetPathSegment)(o, i); let (mut x, mut y) = (0f32, 0f32); (f.FPDFPathSegment_GetPoint)(s, &mut x, &mut y);
                            let (p, k) = (at(x as f64, y as f64, &own), (f.FPDFPathSegment_GetType)(s));
                            if k == 2 || subs.is_empty() { subs.push((vec![p], false)) } else { let l = subs.last_mut().unwrap(); l.0.push(p); l.1 |= k == 1; if (f.FPDFPathSegment_GetClose)(s) != 0 { let z = l.0[0]; l.0.push(z) } }
                        }
                        for (pts, curve) in subs {
                            if pts.len() < 2 { continue; }
                            let bb = pts.iter().fold([1e9, 1e9, -1e9f64, -1e9f64], |b: [f64; 4], p| [b[0].min(p.0), b[1].min(p.1), b[2].max(p.0), b[3].max(p.1)]);
                            let square = !curve && pts.windows(2).all(|p| (p[0].0 - p[1].0).abs() < 0.6 || (p[0].1 - p[1].1).abs() < 0.6);
                            let (w, h) = (bb[2] - bb[0], bb[3] - bb[1]);
                            if square && fill != 0 && w.min(h) < 2.6 && w.max(h) > 2.6 { out.rules.push(Rule { r: bb, w: w.min(h).max(0.25), c: color.clone() }); }
                            else if square && fill != 0 && (pts.len() == 4 || pts.len() == 5 || pts.len() == 6) { out.fills.push(Fill { r: bb, c: color.clone(), n, solid }); if stroke != 0 { let (mut r, mut g, mut b, mut a) = (0, 0, 0, 255); (f.FPDFPageObj_GetStrokeColor)(o, &mut r, &mut g, &mut b, &mut a); let c = format!("{r:02X}{g:02X}{b:02X}"); for p in pts.windows(2) { out.rules.push(Rule::new(p[0], p[1], lw, &c)); } } }
                            else if square && fill == 0 { for p in pts.windows(2) { if (p[0].0 - p[1].0).abs() + (p[0].1 - p[1].1).abs() > 0.5 { out.rules.push(Rule::new(p[0], p[1], lw, &color)); } } }
                            else if w.max(h) > 0.4 && w < out.w * 1.5 { out.shapes.push(bb); }
                        }
                    }
                    3 => {
                        let c = [at(0.0, 0.0, &own), at(1.0, 0.0, &own), at(0.0, 1.0, &own), at(1.0, 1.0, &own)];
                        let bb = c.iter().fold([1e9, 1e9, -1e9f64, -1e9f64], |b: [f64; 4], p| [b[0].min(p.0), b[1].min(p.1), b[2].max(p.0), b[3].max(p.1)]);
                        if bb[2] - bb[0] < 1.5 || bb[3] - bb[1] < 1.5 { continue; }
                        // Фотография JPEG переносится как есть, без повторного сжатия.
                        let upright = own[1].abs() < 1e-3 && own[2].abs() < 1e-3 && own[0] > 0.0 && own[3] > 0.0 && c[2].1 < c[0].1 && c[1].0 > c[0].0; let mut jpeg = None;
                        if upright && deep == 0 && (f.FPDFImageObj_GetImageFilterCount)(o) == 1 && (f.FPDFPageObj_HasTransparency)(o) == 0 {
                            let mut name = [0u8; 32]; (f.FPDFImageObj_GetImageFilter)(o, 0, name.as_mut_ptr() as _, 32);
                            if name.starts_with(b"DCTDecode") { let len = (f.FPDFImageObj_GetImageDataRaw)(o, null_mut(), 0); let mut raw = vec![0u8; len as usize]; (f.FPDFImageObj_GetImageDataRaw)(o, raw.as_mut_ptr() as _, len); if rgb_jpeg(&raw) { jpeg = Some(raw) } }
                        }
                        out.images.push(Image { r: bb, jpeg });
                    }
                    5 if deep < 6 => { for i in (0..(f.FPDFFormObj_CountObjects)(o).clamp(0, 60000)).rev() { todo.push(((f.FPDFFormObj_GetObject)(o, i as c_ulong), own, deep + 1)); } }
                    4 => { let mut q = [0f32; 4]; if (f.FPDFPageObj_GetBounds)(o, &mut q[0], &mut q[1], &mut q[2], &mut q[3]) != 0 { let (p, z) = (at(q[0] as f64, q[1] as f64, &m), at(q[2] as f64, q[3] as f64, &m)); let bb = [p.0.min(z.0), p.1.min(z.1), p.0.max(z.0), p.1.max(z.1)]; if bb[2] - bb[0] < out.w * 0.9 { out.shapes.push(bb) } } }
                    _ => {}
                }
            }
            let tp = (f.FPDFText_LoadPage)(page); if tp.is_null() { return Ok(out); }
            let mut styles: HashMap<usize, (u16, bool, usize, bool)> = HashMap::new();
            for i in 0..(f.FPDFText_CountChars)(tp) {
                let Some(c) = char::from_u32((f.FPDFText_GetUnicode)(tp, i)) else { continue }; if matches!(c, '\r' | '\n' | '\0') { continue; }
                let o = (f.FPDFText_GetTextObject)(tp, i); let mut b = RectF::default(); (f.FPDFText_GetLooseCharBox)(tp, i, &mut b);
                let (mut ox, mut oy) = (0.0, 0.0); (f.FPDFText_GetCharOrigin)(tp, i, &mut ox, &mut oy);
                let mut m = [0f32; 6]; (f.FPDFText_GetMatrix)(tp, i, &mut m);
                let size = (f.FPDFText_GetFontSize)(tp, i) * { let k = (m[2] as f64).hypot(m[3] as f64); if k > 1e-6 { k } else { 1.0 } };
                let r = v.rect(b.l as f64, b.t as f64, b.r as f64, b.b as f64); let base = v.to_screen(ox, oy).1;
                let e = styles.entry(o as usize).or_insert_with(|| {
                    if o.is_null() { return (0, false, 0, false) }
                    let font = (f.FPDFTextObj_GetFont)(o); let (mut r, mut g, mut b, mut a) = (0, 0, 0, 255); (f.FPDFPageObj_GetFillColor)(o, &mut r, &mut g, &mut b, &mut a);
                    let len = if font.is_null() { 0 } else { (f.FPDFFont_GetBaseFontName)(font, null_mut(), 0) }; let mut name = vec![0u8; len + 1];
                    let (mut flags, mut weight, mut slant) = (0, 0, 0); if !font.is_null() { (f.FPDFFont_GetBaseFontName)(font, name.as_mut_ptr() as _, len); flags = (f.FPDFFont_GetFlags)(font); weight = (f.FPDFFont_GetWeight)(font); (f.FPDFFont_GetItalicAngle)(font, &mut slant); }
                    let st = Style::new(&String::from_utf8_lossy(&name).trim_end_matches('\0').replace('\0', ""), flags, weight, slant, format!("{r:02X}{g:02X}{b:02X}"));
                    let k = out.styles.iter().position(|s| *s == st).unwrap_or_else(|| { out.styles.push(st); out.styles.len() - 1 });
                    (k as u16, (f.FPDFTextObj_GetTextRenderMode)(o) == 3, order.get(&(o as usize)).copied().unwrap_or(usize::MAX), true)
                });
                let ang = (f.FPDFText_GetCharAngle)(tp, i); let turned = ang > 0.03 && ang < std::f32::consts::TAU - 0.03 && c != ' ';
                out.glyphs.push(Glyph { c, r, base, size, st: e.0, hidden: e.1, n: e.2, turned, real: e.3, pic: usize::MAX, under: false });
            }
            (f.FPDFText_ClosePage)(tp);
        }
        Ok(out)
    }
    /// Совпадает ли JPEG с тем, что видно на странице: у картинки может быть маска, обрезка или своя палитра.
    pub fn same(&mut self, id: u32, index: i32, r: [f64; 4], jpeg: &[u8]) -> bool {
        let (w, h) = (r[2] - r[0], r[3] - r[1]); let scale = 48.0 / w.max(h).max(1.0); let (pw, ph) = (((w * scale).round() as i32).max(1), ((h * scale).round() as i32).max(1));
        let Ok(t) = self.tile(id, &Tile { index, rot: 0, scale, x: (r[0] * scale).round() as i32, y: (r[1] * scale).round() as i32, w: pw, h: ph, paper: String::new() }) else { return false };
        let Ok(j) = image::load_from_memory_with_format(jpeg, image::ImageFormat::Jpeg) else { return false }; let j = j.thumbnail_exact(pw as u32, ph as u32).to_rgb8();
        let far = t[HEAD..].chunks_exact(4).zip(j.pixels()).filter(|(a, b)| (a[2] as i32 - b[0] as i32).abs() + (a[1] as i32 - b[1] as i32).abs() + (a[0] as i32 - b[2] as i32).abs() > 210).count(); far * 100 < (pw * ph) as usize * 3
    }
    /// Кусок страницы картинкой, 220 точек на дюйм.
    pub fn crop(&mut self, id: u32, index: i32, r: [f64; 4]) -> Result<Vec<u8>, String> {
        let (w, h) = (r[2] - r[0], r[3] - r[1]); let scale = (220.0 / 72.0f64).min(4000.0 / w.max(h).max(1.0));
        let (pw, ph) = ((w * scale).ceil() as i32, (h * scale).ceil() as i32);
        let t = self.tile(id, &Tile { index, rot: 0, scale, x: (r[0] * scale).round() as i32, y: (r[1] * scale).round() as i32, w: pw, h: ph, paper: String::new() })?;
        let rgb: Vec<u8> = t[HEAD..].chunks_exact(4).flat_map(|p| [p[2], p[1], p[0]]).collect(); let mut out = vec![];
        let mut e = png::Encoder::new(&mut out, pw as u32, ph as u32); e.set_color(png::ColorType::Rgb); e.write_header().and_then(|mut e| e.write_image_data(&rgb)).map_err(|e| e.to_string())?;
        if out.len() > 600_000 { let mut j = vec![]; if image::codecs::jpeg::JpegEncoder::new_with_quality(&mut j, 90).encode(&rgb, pw as u32, ph as u32, image::ExtendedColorType::Rgb8).is_ok() && j.len() * 2 < out.len() { return Ok(j) } }
        Ok(out)
    }

    pub fn outline(&self, id: u32) -> Result<Value, String> {
        let d = self.docs.get(&id).ok_or("closed")?;
        let (mut out, mut seen) = (vec![], HashSet::new());
        self.bookmarks(d.ptr, null_mut(), 0, &mut out, &mut seen);
        Ok(json!(out))
    }
    fn bookmarks(&self, doc: P, parent: P, level: u32, out: &mut Vec<Value>, seen: &mut HashSet<usize>) {
        let f = &self.f;
        unsafe {
            let mut b = (f.FPDFBookmark_GetFirstChild)(doc, parent);
            while !b.is_null() && level < 8 && out.len() < 5000 && seen.insert(b as usize) {
                let n = (f.FPDFBookmark_GetTitle)(b, null_mut(), 0);
                let mut t = vec![0u8; n as usize];
                (f.FPDFBookmark_GetTitle)(b, t.as_mut_ptr() as _, n);
                let mut dest = (f.FPDFBookmark_GetDest)(doc, b);
                if dest.is_null() { let a = (f.FPDFBookmark_GetAction)(b); if !a.is_null() { dest = (f.FPDFAction_GetDest)(doc, a) } }
                let page = if dest.is_null() { -1 } else { (f.FPDFDest_GetDestPageIndex)(doc, dest) };
                out.push(json!({ "t": from_wide(&t), "l": level, "page": page }));
                self.bookmarks(doc, b, level + 1, out, seen);
                b = (f.FPDFBookmark_GetNextSibling)(doc, b);
            }
        }
    }

    /// Записывает файл. `main` — документ, чьи закладки и свойства сохраняются; 0 собирает новый файл.
    pub fn save(&mut self, main: u32, path: &str, pages: &[PageRef]) -> Result<Value, String> {
        if pages.is_empty() { return Err("empty".into()); }
        let dest = PathBuf::from(path);
        let mut tmp = dest.clone().into_os_string();
        tmp.push(".tmp");
        let tmp = PathBuf::from(tmp);
        let mut fresh: HashMap<u32, Doc> = HashMap::new();
        for p in pages {
            if p.doc != 0 && !fresh.contains_key(&p.doc) {
                let d = self.docs.get(&p.doc).ok_or("closed")?;
                let c = self.load(&d.path.clone(), d.password.clone().as_deref())?;
                fresh.insert(p.doc, c);
            }
        }
        let res = self.build(main, &fresh, pages, &tmp);
        for (_, d) in fresh.drain() { self.free(d) }
        if let Err(e) = res { let _ = std::fs::remove_file(&tmp); return Err(e); }
        // В Windows нельзя заменить файл, пока он отображён в память.
        let same = |p: &Path| p == dest || matches!((p.canonicalize(), dest.canonicalize()), (Ok(a), Ok(b)) if a == b);
        let ids: Vec<u32> = self.docs.iter().filter(|(_, d)| same(&d.path)).map(|(i, _)| *i).collect();
        let mut back = vec![];
        for i in ids { let d = self.docs.remove(&i).unwrap(); back.push((i, d.path.clone(), d.password.clone())); self.free(d) }
        let moved = std::fs::rename(&tmp, &dest).map_err(|e| e.to_string());
        for (i, p, pw) in back { if let Ok(d) = self.load(&p, pw.as_deref()) { self.docs.insert(i, d); } }
        if moved.is_err() { let _ = std::fs::remove_file(&tmp); }
        moved.map(|_| json!({ "path": path }))
    }

    fn build(&self, main: u32, fresh: &HashMap<u32, Doc>, pages: &[PageRef], tmp: &Path) -> Result<(), String> {
        let f = &self.f;
        let base = if main != 0 { fresh.get(&main) } else { None };
        let out = match base { Some(d) => d.ptr, None => unsafe { (f.FPDF_CreateNewDocument)() } };
        let res = (|| unsafe {
            if base.is_some() {
                // Лишние страницы убираются, оставшиеся встают в нужном порядке, затем вставляются чужие.
                let keep: Vec<i32> = pages.iter().filter(|p| p.doc == main).map(|p| p.index).collect();
                let set: HashSet<i32> = keep.iter().copied().collect();
                if set.len() != keep.len() { return Err("duplicate".to_string()); }
                let total = (f.FPDF_GetPageCount)(out);
                for i in (0..total).rev() { if !set.contains(&i) { (f.FPDFPage_Delete)(out, i) } }
                let mut sorted = keep.clone();
                sorted.sort_unstable();
                if sorted != keep {
                    let order: Vec<c_int> = keep.iter().map(|k| sorted.binary_search(k).unwrap() as c_int).collect();
                    if (f.FPDF_MovePages)(out, order.as_ptr(), order.len() as c_ulong, 0) == 0 { return Err("order".into()); }
                }
            }
            let mut i = 0;
            while i < pages.len() {
                let p = &pages[i];
                if base.is_some() && p.doc == main { i += 1; continue; }
                if p.doc == 0 {
                    let n = (f.FPDFPage_New)(out, i as c_int, p.w.max(1.0), p.h.max(1.0));
                    (f.FPDF_ClosePage)(n);
                    i += 1;
                    continue;
                }
                let mut j = i;
                while j < pages.len() && pages[j].doc == p.doc { j += 1 }
                let idx: Vec<c_int> = pages[i..j].iter().map(|q| q.index).collect();
                if (f.FPDF_ImportPagesByIndex)(out, fresh[&p.doc].ptr, idx.as_ptr(), idx.len() as c_ulong, i as c_int) == 0 { return Err("import".into()); }
                i = j;
            }
            let mut fonts: HashMap<String, P> = HashMap::new();
            for (i, p) in pages.iter().enumerate() {
                if p.rot % 4 == 0 && !p.seen && p.annots.is_empty() { continue; }
                let page = (f.FPDF_LoadPage)(out, i as c_int);
                if page.is_null() { return Err("page".into()); }
                if p.seen { strip(f, page) }
                {
                    let v = self.view(out, page, i as c_int, p.rot.rem_euclid(4));
                    // Правка строки: старая закрывается заплаткой цвета бумаги, новая ложится сверху шрифтом документа.
                    // Содержимое страницы при этом не переписывается: PDFium при пересборке теряет выключку и часть оформления.
                    let tp = (f.FPDFText_LoadPage)(page);
                    let mut edited = false;
                    for a in &p.annots {
                        if let Annot::Cover { rect } = a {
                            if rect.len() == 4 {
                                let (p0, p1) = (v.to_page(rect[0], rect[1]), v.to_page(rect[2], rect[3]));
                                let o = (f.FPDFPageObj_CreateNewRect)(p0.0.min(p1.0) as f32, p0.1.min(p1.1) as f32, (p1.0 - p0.0).abs() as f32, (p1.1 - p0.1).abs() as f32);
                                (f.FPDFPageObj_SetFillColor)(o, 255, 255, 255, 255);
                                (f.FPDFPath_SetDrawMode)(o, 1, 0);
                                (f.FPDFPage_InsertObject)(page, o);
                                edited = true;
                            }
                        }
                    }
                    for a in &p.annots {
                        if let Annot::Edit { objs, x, y, size, c, text, font, b, i, wd, rect } = a {
                            let first = objs.first().map_or(null_mut(), |k| (f.FPDFPage_GetObject)(page, *k));
                            let mut own = if first.is_null() || (f.FPDFPageObj_GetType)(first) != 1 { null_mut() } else { (f.FPDFTextObj_GetFont)(first) };
                            if !own.is_null() { let have = self.font_chars(page, tp, own); if !text.chars().all(|ch| ch == ' ' || have.contains(&ch)) { own = null_mut() } }
                            if rect.len() == 4 {
                                let (p0, p1) = (v.to_page(rect[0] - 0.6, rect[1] - 0.6), v.to_page(rect[2] + 0.6, rect[3] + 0.6));
                                let o = (f.FPDFPageObj_CreateNewRect)(p0.0.min(p1.0) as f32, p0.1.min(p1.1) as f32, (p1.0 - p0.0).abs() as f32, (p1.1 - p0.1).abs() as f32);
                                (f.FPDFPageObj_SetFillColor)(o, 255, 255, 255, 255);
                                (f.FPDFPath_SetDrawMode)(o, 1, 0);
                                (f.FPDFPage_InsertObject)(page, o);
                            }
                            for t in self.text_objs(out, &v, (*x, *y), *size, c, text, font, *b, *i, &mut fonts, own, *wd)? { (f.FPDFPage_InsertObject)(page, t) }
                            edited = true;
                        }
                    }
                    if !tp.is_null() { (f.FPDFText_ClosePage)(tp) }
                    if edited && (f.FPDFPage_GenerateContent)(page) == 0 { return Err("content".into()); }
                    for a in &p.annots { self.write_annot(out, &v, a, &mut fonts)? }
                }
                if p.rot % 4 != 0 { (f.FPDFPage_SetRotation)(page, ((f.FPDFPage_GetRotation)(page) + p.rot).rem_euclid(4)) }
                (f.FPDF_ClosePage)(page);
            }
            for (_, p) in fonts.drain() { (f.FPDFFont_Close)(p) }
            let file = std::fs::File::create(tmp).map_err(|e| e.to_string())?;
            let mut w = std::io::BufWriter::with_capacity(1 << 20, file);
            let mut fw = FileWrite { version: 1, write: write_block, out: &mut w, failed: false };
            let ok = (f.FPDF_SaveAsCopy)(out, &mut fw, 0) != 0 && !fw.failed;
            use std::io::Write;
            w.flush().map_err(|e| e.to_string())?;
            w.get_ref().sync_all().map_err(|e| e.to_string())?;
            if ok { Ok(()) } else { Err("write".into()) }
        })();
        if base.is_none() { unsafe { (f.FPDF_CloseDocument)(out) } }
        res
    }

    /// Какие символы в этом шрифте точно есть: те, что им уже набраны на странице; у невстроенного шрифта ещё и вся латиница.
    unsafe fn font_chars(&self, page: P, tp: P, font: P) -> std::collections::HashSet<char> {
        let f = &self.f;
        let mut set = std::collections::HashSet::new();
        if (f.FPDFFont_GetIsEmbedded)(font) == 0 { set.extend((0x21u8..0x7f).map(|c| c as char)) }
        if tp.is_null() { return set; }
        for i in 0..(f.FPDFPage_CountObjects)(page).min(40000) {
            let o = (f.FPDFPage_GetObject)(page, i);
            if o.is_null() || (f.FPDFPageObj_GetType)(o) != 1 || (f.FPDFTextObj_GetFont)(o) != font { continue; }
            let len = (f.FPDFTextObj_GetText)(o, tp, null_mut(), 0);
            let mut buf = vec![0u16; len as usize / 2 + 1];
            (f.FPDFTextObj_GetText)(o, tp, buf.as_mut_ptr(), len);
            set.extend(String::from_utf16_lossy(&buf).chars().filter(|c| *c != '\0'));
        }
        set
    }

    /// Строки текста как объекты страницы; строка стоит ровно на экране, даже если страница повёрнута.
    /// `own` — шрифт самого документа (для правки строки), `wd` — прежняя ширина строки: если она была выключена по ширине, такой и останется.
    unsafe fn text_objs(&self, doc: P, v: &View, at: (f64, f64), size: f64, c: &str, text: &str, font: &str, bold: bool, ital: bool, fonts: &mut HashMap<String, P>, own: P, wd: f64) -> Result<Vec<P>, String> {
        let f = &self.f;
        let (bytes, lean) = font_file(font, bold, ital);
        let key = format!("{font}/{bold}/{ital}");
        if own.is_null() && !fonts.contains_key(&key) {
            let p = (f.FPDFText_LoadFont)(doc, bytes.as_ptr(), bytes.len() as u32, 2, 1);
            if p.is_null() { return Err("font".into()); }
            fonts.insert(key.clone(), p);
        }
        let (face, k, (r, g, b)) = if own.is_null() { (fonts[&key], if lean { 0.21 } else { 0.0 }, rgb(c)) } else { (own, 0.0, rgb(c)) };
        let (o, e) = (v.to_page(at.0, at.1), v.to_page(at.0 + 100.0, at.1));
        let (cos, sin) = ((e.0 - o.0) / 100.0, (e.1 - o.1) / 100.0);
        let make = |s: &str| { let t = (f.FPDFPageObj_CreateTextObj)(doc, face, size as f32); (f.FPDFText_SetText)(t, wide(s).as_ptr()); t };
        // Левый и правый край набранной строки относительно её начала.
        let span = |s: &str| -> (f64, f64) { let t = make(s); let mut q = [0f32; 4]; let ok = (f.FPDFPageObj_GetBounds)(t, &mut q[0], &mut q[1], &mut q[2], &mut q[3]) != 0; (f.FPDFPageObj_Destroy)(t); if ok { (q[0] as f64, q[2] as f64) } else { (0.0, 0.0) } };
        let mut out = vec![];
        for (n, line) in text.lines().enumerate() {
            if line.trim().is_empty() { continue; }
            let base_y = at.1 + size * (1.05 + 1.35 * n as f64);
            let mut put = |s: &str, dx: f64| {
                let t = make(s);
                (f.FPDFPageObj_SetFillColor)(t, r, g, b, 255);
                let p = v.to_page(at.0 + dx, base_y);
                (f.FPDFPageObj_Transform)(t, cos, sin, -sin + k * cos, cos + k * sin, p.0, p.1);
                out.push(t);
            };
            let gaps = line.trim().matches(' ').count();
            let extra = if wd > 0.0 && gaps > 0 && n == 0 { let (l, rt) = span(line.trim_end()); (wd - (rt - l)) / gaps as f64 } else { 0.0 };
            if extra.abs() < 0.01 || extra < -0.08 * size || extra > 0.5 * size { put(line, 0.0); continue; }
            // Выключка: слова ставятся по одному, лишнее место делится между пробелами поровну.
            let (mut at_byte, mut seen) = (0usize, 0usize);
            for word in line.split(' ') {
                if !word.is_empty() {
                    let (wl, wr) = span(word);
                    let (_, pr) = span(&line[..at_byte + word.len()]);
                    put(word, pr - (wr - wl) - wl + seen as f64 * extra);
                }
                at_byte += word.len() + 1; seen += 1;
            }
        }
        Ok(out)
    }

    /// Строка текста под точкой: её объекты, рамка, размер и начертание. Нужна, чтобы править текст на месте.
    pub fn line(&mut self, id: u32, index: i32, x: f64, y: f64) -> Result<Value, String> {
        let page = self.page(id, index)?;
        let (f, d) = (&self.f, &self.docs[&id]);
        let v = self.view(d.ptr, page, index, 0);
        let (px, py) = v.to_page(x, y);
        let (px, py) = (px as f32, py as f32);
        unsafe {
            let (mut all, mut covers): (Vec<(i32, [f32; 4])>, Vec<(i32, [f32; 4])>) = (vec![], vec![]);
            for i in 0..(f.FPDFPage_CountObjects)(page).min(40000) {
                let o = (f.FPDFPage_GetObject)(page, i);
                if o.is_null() { continue; }
                if (f.FPDFPageObj_GetType)(o) == 2 {
                    // Белая заплатка от прошлой правки: текст под ней считается убранным.
                    let (mut r, mut g, mut b, mut al, mut fill, mut stroke, mut q) = (0, 0, 0, 0, 0, 0, [0f32; 4]);
                    if (f.FPDFPageObj_GetFillColor)(o, &mut r, &mut g, &mut b, &mut al) != 0 && r > 250 && g > 250 && b > 250 && al > 250 && (f.FPDFPath_GetDrawMode)(o, &mut fill, &mut stroke) != 0 && fill != 0
                        && (f.FPDFPageObj_GetBounds)(o, &mut q[0], &mut q[1], &mut q[2], &mut q[3]) != 0 { covers.push((i, q)); }
                    continue;
                }
                if (f.FPDFPageObj_GetType)(o) != 1 { continue; }
                let (mut m, mut q) = ([0f32; 6], [0f32; 4]);
                (f.FPDFPageObj_GetMatrix)(o, &mut m);
                if m[0] <= 0.0 || m[1].abs() > 0.02 * m[0] { continue; } // только обычный горизонтальный текст
                if (f.FPDFPageObj_GetBounds)(o, &mut q[0], &mut q[1], &mut q[2], &mut q[3]) != 0 { all.push((i, q)); }
            }
            all.retain(|(i, q)| { let (cx, cy) = ((q[0] + q[2]) / 2.0, (q[1] + q[3]) / 2.0); !covers.iter().any(|(j, c)| j > i && cx > c[0] && cx < c[2] && cy > c[1] && cy < c[3]) });
            let Some(&(hi, hq)) = all.iter().find(|(_, q)| px >= q[0] - 1.0 && px <= q[2] + 1.0 && py >= q[1] - 1.0 && py <= q[3] + 1.0) else { return Ok(Value::Null) };
            let h = hq[3] - hq[1];
            let mut row: Vec<_> = all.into_iter().filter(|(_, q)| q[3].min(hq[3]) - q[1].max(hq[1]) > 0.6 * h.min(q[3] - q[1])).collect();
            row.sort_by(|a, b| a.1[0].total_cmp(&b.1[0]));
            let k = row.iter().position(|r| r.0 == hi).unwrap_or(0);
            let (mut a, mut b) = (k, k);
            while a > 0 && row[a].1[0] - row[a - 1].1[2] < 1.2 * h { a -= 1 }
            while b + 1 < row.len() && row[b + 1].1[0] - row[b].1[2] < 1.2 * h { b += 1 }
            let part = &row[a..=b];
            let tp = (f.FPDFText_LoadPage)(page);
            let mut text = String::new();
            for (n, (i, q)) in part.iter().enumerate() {
                let o = (f.FPDFPage_GetObject)(page, *i);
                let len = (f.FPDFTextObj_GetText)(o, tp, null_mut(), 0);
                let mut buf = vec![0u16; len as usize / 2 + 1];
                (f.FPDFTextObj_GetText)(o, tp, buf.as_mut_ptr(), len);
                let piece = String::from_utf16_lossy(&buf).trim_end_matches('\0').to_string();
                if n > 0 && q[0] - part[n - 1].1[2] > 0.18 * h && !text.ends_with(' ') && !piece.starts_with(' ') { text.push(' ') }
                text.push_str(&piece);
            }
            let first = (f.FPDFPage_GetObject)(page, part[0].0);
            let fo = (f.FPDFTextObj_GetFont)(first);
            let mut have: Vec<char> = if fo.is_null() { vec![] } else { self.font_chars(page, tp, fo).into_iter().collect() };
            have.sort_unstable();
            let have: String = have.into_iter().collect();
            if !tp.is_null() { (f.FPDFText_ClosePage)(tp) }
            let (mut m, mut size) = ([0f32; 6], 0f32);
            (f.FPDFPageObj_GetMatrix)(first, &mut m);
            (f.FPDFTextObj_GetFontSize)(first, &mut size);
            let size = if size * m[0] > 1.0 { (size * m[0]) as f64 } else { h as f64 * 0.8 };
            let font = (f.FPDFTextObj_GetFont)(first);
            let (mut flags, mut weight, mut angle) = (0, 400, 0);
            let mut name = String::new();
            if !font.is_null() {
                flags = (f.FPDFFont_GetFlags)(font); weight = (f.FPDFFont_GetWeight)(font); (f.FPDFFont_GetItalicAngle)(font, &mut angle);
                let mut b = vec![0u8; 256];
                let n = (f.FPDFFont_GetBaseFontName)(font, b.as_mut_ptr() as _, b.len());
                name = String::from_utf8_lossy(&b[..n.min(b.len())]).to_lowercase();
            }
            // У стандартных шрифтов жирность и наклон записаны только в имени.
            let has = |w: &[&str]| w.iter().any(|k| name.contains(k));
            let (mut r, mut g, mut bl, mut al) = (0, 0, 0, 255);
            (f.FPDFPageObj_GetFillColor)(first, &mut r, &mut g, &mut bl, &mut al);
            let (l, btm, rt, top) = part.iter().fold((f32::MAX, f32::MAX, f32::MIN, f32::MIN), |s, (_, q)| (s.0.min(q[0]), s.1.min(q[1]), s.2.max(q[2]), s.3.max(q[3])));
            let o = v.to_screen(m[4] as f64, m[5] as f64);
            Ok(json!({ "objs": part.iter().map(|p| p.0).collect::<Vec<_>>(), "rect": v.rect(l as f64, top as f64, rt as f64, btm as f64), "x": o.0, "y": o.1 - size * 1.05, "size": size,
                "font": if flags & 1 != 0 || has(&["courier", "mono", "consol"]) { "mono" } else if flags & 2 != 0 || has(&["times", "serif", "georgia", "garamond", "minion"]) && !has(&["sans"]) { "serif" } else { "sans" },
                "b": weight >= 600 || flags & 0x40000 != 0 || has(&["bold", "black", "heavy", "semibold", "demi"]), "i": angle != 0 || flags & 0x40 != 0 || has(&["italic", "oblique"]),
                "c": format!("#{r:02x}{g:02x}{bl:02x}"), "text": text.trim_end(), "have": have }))
        }
    }

    unsafe fn write_annot(&self, doc: P, v: &View, a: &Annot, fonts: &mut HashMap<String, P>) -> Result<(), String> {
        let f = &self.f;
        let new = |kind: c_int, r: RectF| {
            let x = (f.FPDFPage_CreateAnnot)(v.page, kind);
            if x.is_null() { return Err("annot".to_string()); }
            (f.FPDFAnnot_SetRect)(x, &r);
            (f.FPDFAnnot_SetFlags)(x, 4); // печатать
            // Своя запись нужна, чтобы при следующем открытии пометку снова можно было править.
            // Координаты в ней заданы относительно страницы, повёрнутой на `rot` четвертей.
            let mut own = json!({ "a": a, "r": v.rot, "v": 1 });
            if own["a"]["k"] == "img" { own["a"]["data"] = json!(""); } // сама картинка лежит в файле, дублировать её незачем
            let own = own.to_string();
            (f.FPDFAnnot_SetStringValue)(x, KEY.as_ptr() as _, wide(&own).as_ptr());
            Ok(x)
        };
        let around = |pts: &[(f64, f64)], pad: f64| {
            let (mut l, mut t, mut r, mut b) = (f64::MAX, f64::MAX, f64::MIN, f64::MIN);
            for p in pts { l = l.min(p.0); r = r.max(p.0); t = t.min(p.1); b = b.max(p.1) }
            v.page_rect([l - pad, t - pad, r + pad, b + pad])
        };
        match a {
            Annot::Hl { c, rects, note } => {
                let pts: Vec<_> = rects.iter().flat_map(|r| [(r[0], r[1]), (r[2], r[3])]).collect();
                if pts.is_empty() { return Ok(()); }
                let x = new(HIGHLIGHT, around(&pts, 0.0))?;
                let (r, g, b) = rgb(c);
                (f.FPDFAnnot_SetColor)(x, 0, r, g, b, 255);
                for r in rects {
                    let q = [v.to_page(r[0], r[1]), v.to_page(r[2], r[1]), v.to_page(r[0], r[3]), v.to_page(r[2], r[3])];
                    let mut p = [0f32; 8];
                    for (i, c) in q.iter().enumerate() { p[i * 2] = c.0 as f32; p[i * 2 + 1] = c.1 as f32 }
                    (f.FPDFAnnot_AppendAttachmentPoints)(x, &Quad { p });
                }
                if !note.is_empty() { (f.FPDFAnnot_SetStringValue)(x, c"Contents".as_ptr(), wide(note).as_ptr()); }
                (f.FPDFPage_CloseAnnot)(x);
            }
            Annot::Path { c, w, dash, ops } => {
                let pts: Vec<_> = ops.iter().flat_map(|o| o.1.chunks_exact(2).map(|p| (p[0], p[1])).collect::<Vec<_>>()).collect();
                if pts.is_empty() { return Ok(()); }
                let x = new(STAMP, around(&pts, w / 2.0 + 1.0))?;
                let g = |n: &[f64], i: usize| { let p = v.to_page(n[i], n[i + 1]); (p.0 as f32, p.1 as f32) };
                let mut o: P = null_mut();
                let flush = |o: P| {
                    if o.is_null() { return; }
                    let (r, g, b) = rgb(c);
                    (f.FPDFPath_SetDrawMode)(o, 0, 1);
                    (f.FPDFPageObj_SetStrokeColor)(o, r, g, b, 255);
                    (f.FPDFPageObj_SetStrokeWidth)(o, *w as f32);
                    (f.FPDFPageObj_SetLineJoin)(o, 1);
                    (f.FPDFPageObj_SetLineCap)(o, if *dash { 0 } else { 1 });
                    if *dash { let d = [*w as f32 * 3.0, *w as f32 * 2.2]; (f.FPDFPageObj_SetDashArray)(o, d.as_ptr(), 2, 0.0); }
                    (f.FPDFAnnot_AppendObject)(x, o);
                };
                for (op, n) in ops {
                    match (op.as_str(), n.len()) {
                        ("M", 2) => { flush(o); let p = g(n, 0); o = (f.FPDFPageObj_CreateNewPath)(p.0, p.1) }
                        ("L", 2) if !o.is_null() => { let p = g(n, 0); (f.FPDFPath_LineTo)(o, p.0, p.1); }
                        ("C", 6) if !o.is_null() => { let (p, q, r) = (g(n, 0), g(n, 2), g(n, 4)); (f.FPDFPath_BezierTo)(o, p.0, p.1, q.0, q.1, r.0, r.1); }
                        ("Z", _) if !o.is_null() => { (f.FPDFPath_Close)(o); }
                        _ => {}
                    }
                }
                flush(o);
                (f.FPDFPage_CloseAnnot)(x);
            }
            Annot::Note { x, y, text } => {
                let a = new(TEXT, v.page_rect([*x, *y - 20.0, *x + 20.0, *y]))?;
                (f.FPDFAnnot_SetColor)(a, 0, 255, 225, 77, 255);
                (f.FPDFAnnot_SetStringValue)(a, c"Contents".as_ptr(), wide(text).as_ptr());
                (f.FPDFPage_CloseAnnot)(a);
            }
            Annot::Text { x, y, size, c, text, font, b, i } => {
                if text.trim().is_empty() { return Ok(()); }
                let lines: Vec<&str> = text.lines().collect();
                let long = lines.iter().map(|l| l.chars().count()).max().unwrap_or(1) as f64;
                let a = new(STAMP, v.page_rect([x - 2.0, y - 2.0, x + long * size * 0.75 + 4.0, y + lines.len() as f64 * size * 1.35 + 4.0]))?;
                for t in self.text_objs(doc, v, (*x, *y), *size, c, text, font, *b, *i, fonts, null_mut(), 0.0)? { (f.FPDFAnnot_AppendObject)(a, t); }
                (f.FPDFPage_CloseAnnot)(a);
            }
            Annot::Edit { .. } | Annot::Cover { .. } => {} // записываются в само содержимое страницы, см. build
            Annot::Img { x, y, w, h, r, data } => {
                use base64::Engine as _;
                let raw = base64::engine::general_purpose::STANDARD.decode(data.split_once(',').map_or("", |p| p.1)).map_err(|_| "image")?;
                let img = image::load_from_memory(&raw).map_err(|_| "image")?.to_rgba8();
                let (iw, ih) = (img.width() as c_int, img.height() as c_int);
                let a = new(STAMP, v.page_rect([*x, *y, x + w, y + h]))?;
                let bmp = (f.FPDFBitmap_CreateEx)(iw, ih, 3, null_mut(), 0);
                if bmp.is_null() { return Err("memory".into()); }
                let (buf, stride) = ((f.FPDFBitmap_GetBuffer)(bmp) as *mut u8, (f.FPDFBitmap_GetStride)(bmp) as usize);
                for (row, line) in img.as_raw().chunks_exact(iw as usize * 4).enumerate() {
                    let out = std::slice::from_raw_parts_mut(buf.add(row * stride), iw as usize * 4);
                    for (o, p) in out.chunks_exact_mut(4).zip(line.chunks_exact(4)) {
                        // прозрачное ложится на белое
                        let al = p[3] as u32;
                        for k in 0..3 { o[2 - k] = ((p[k] as u32 * al + 255 * (255 - al)) / 255) as u8 }
                        o[3] = 255;
                    }
                }
                let o = (f.FPDFPageObj_NewImageObj)(doc);
                (f.FPDFImageObj_SetBitmap)(null_mut(), 0, o, bmp);
                (f.FPDFBitmap_Destroy)(bmp);
                // углы картинки на экране: левый нижний, правый нижний, левый верхний
                let (x1, y1) = (x + w, y + h);
                let c = match r.rem_euclid(4) { 0 => [(*x, y1), (x1, y1), (*x, *y)], 1 => [(*x, *y), (*x, y1), (x1, *y)], 2 => [(x1, *y), (*x, *y), (x1, y1)], _ => [(x1, y1), (x1, *y), (*x, y1)] };
                let [bl, br, tl] = c.map(|p| v.to_page(p.0, p.1));
                (f.FPDFImageObj_SetMatrix)(o, br.0 - bl.0, br.1 - bl.1, tl.0 - bl.0, tl.1 - bl.1, bl.0, bl.1);
                (f.FPDFAnnot_AppendObject)(a, o);
                (f.FPDFPage_CloseAnnot)(a);
            }
        }
        Ok(())
    }
}

fn view(f: &Pdfium, doc: P, page: P, index: i32, rot: i32) -> View<'_> {
    let mut s = SizeF::default();
    unsafe { (f.FPDF_GetPageSizeByIndexF)(doc, index, &mut s) };
    let (w, h) = ((s.w as f64 * K).round() as i32, (s.h as f64 * K).round() as i32);
    if rot % 2 == 1 { View { f, page, rot, w: h, h: w } } else { View { f, page, rot, w, h } }
}

unsafe fn read_all(f: &Pdfium, page: P, v: &View) -> Vec<Value> {
    let mut out = vec![];
    for i in 0..(f.FPDFPage_GetAnnotCount)(page) {
        let a = (f.FPDFPage_GetAnnot)(page, i);
        if a.is_null() { continue; }
        out.extend(read_annot(f, a, v));
        (f.FPDFPage_CloseAnnot)(a);
    }
    out
}

unsafe fn bitmap_png(f: &Pdfium, b: P) -> Option<Vec<u8>> {
    let (w, h, stride) = ((f.FPDFBitmap_GetWidth)(b) as usize, (f.FPDFBitmap_GetHeight)(b) as usize, (f.FPDFBitmap_GetStride)(b) as usize);
    let (kind, buf) = ((f.FPDFBitmap_GetFormat)(b), (f.FPDFBitmap_GetBuffer)(b) as *const u8);
    let step = match kind { 1 => 1, 2 => 3, 3 | 4 | 5 => 4, _ => return None };
    if buf.is_null() || w == 0 || h == 0 || stride < w * step { return None; }
    let mut rgb = Vec::with_capacity(w * h * 3);
    for y in 0..h {
        let row = std::slice::from_raw_parts(buf.add(y * stride), w * step);
        for p in row.chunks_exact(step) { if step == 1 { rgb.extend([p[0]; 3]) } else { rgb.extend([p[2], p[1], p[0]]) } }
    }
    let mut out = vec![];
    let mut enc = png::Encoder::new(&mut out, w as u32, h as u32);
    enc.set_color(png::ColorType::Rgb);
    enc.write_header().and_then(|mut e| e.write_image_data(&rgb)).ok()?;
    Some(out)
}

/// Ищет на странице фотографии. Страница рисуется мелко один раз, и для каждой картинки считается доля полутонов:
/// у схемы или скана текста почти всё белое и чёрное, у фотографии полутонов много.
unsafe fn photo_rects(f: &Pdfium, doc: P, page: P, index: i32) -> Vec<[f32; 4]> {
    let mut cand = vec![];
    for i in 0..(f.FPDFPage_CountObjects)(page).min(5000) {
        let o = (f.FPDFPage_GetObject)(page, i);
        let kind = if o.is_null() { 0 } else { (f.FPDFPageObj_GetType)(o) };
        if kind != 3 && kind != 5 { continue; } // картинка или вложенная форма
        let (mut l, mut b, mut r, mut t) = (0f32, 0f32, 0f32, 0f32);
        if (f.FPDFPageObj_GetBounds)(o, &mut l, &mut b, &mut r, &mut t) != 0 && r - l > 18.0 && t - b > 18.0 { cand.push((kind, [l, b, r, t])); }
    }
    if cand.is_empty() { return vec![]; }
    let mut s = SizeF::default();
    (f.FPDF_GetPageSizeByIndexF)(doc, index, &mut s);
    let k = (460.0 / s.w.max(s.h).max(1.0)).min(1.0);
    let (bw, bh) = (((s.w * k) as c_int).max(1), ((s.h * k) as c_int).max(1));
    let bmp = (f.FPDFBitmap_CreateEx)(bw, bh, 3, null_mut(), 0);
    if bmp.is_null() { return vec![]; }
    (f.FPDFBitmap_FillRect)(bmp, 0, 0, bw, bh, 0xFFFF_FFFF);
    (f.FPDF_RenderPageBitmap)(bmp, page, 0, 0, bw, bh, 0, 0);
    let (buf, stride) = ((f.FPDFBitmap_GetBuffer)(bmp) as *const u8, (f.FPDFBitmap_GetStride)(bmp) as usize);
    let mut out = vec![];
    for (kind, q) in cand {
        let (mut x0, mut y0, mut x1, mut y1) = (0, 0, 0, 0);
        (f.FPDF_PageToDevice)(page, 0, 0, bw, bh, 0, q[0] as f64, q[3] as f64, &mut x0, &mut y0);
        (f.FPDF_PageToDevice)(page, 0, 0, bw, bh, 0, q[2] as f64, q[1] as f64, &mut x1, &mut y1);
        let (xa, xb, ya, yb) = (x0.min(x1).clamp(0, bw), x0.max(x1).clamp(0, bw), y0.min(y1).clamp(0, bh), y0.max(y1).clamp(0, bh));
        let (mut mid, mut all) = (0u32, 0u32);
        for y in ya..yb {
            let row = std::slice::from_raw_parts(buf.add(y as usize * stride), bw as usize * 4);
            for p in row[xa as usize * 4..xb as usize * 4].chunks_exact(4) {
                let (hi, lo) = (p[0].max(p[1]).max(p[2]), p[0].min(p[1]).min(p[2]));
                all += 1;
                if hi - lo > 48 || (hi > 56 && lo < 200) { mid += 1 }
            }
        }
        if all >= 60 && mid as f32 / all as f32 > if kind == 3 { 0.3 } else { 0.55 } { out.push(q); }
    }
    (f.FPDFBitmap_Destroy)(bmp);
    out
}

/// Убирает со страницы то, чем управляет интерфейс: свои пометки и выделения маркером.
fn strip(f: &Pdfium, page: P) {
    unsafe {
        for i in (0..(f.FPDFPage_GetAnnotCount)(page)).rev() {
            let a = (f.FPDFPage_GetAnnot)(page, i);
            if a.is_null() { continue; }
            let ours = (f.FPDFAnnot_HasKey)(a, KEY.as_ptr() as _) != 0 || (f.FPDFAnnot_GetSubtype)(a) == HIGHLIGHT && (f.FPDFAnnot_CountAttachmentPoints)(a) > 0;
            (f.FPDFPage_CloseAnnot)(a);
            if ours { (f.FPDFPage_RemoveAnnot)(page, i); }
        }
    }
}

unsafe fn read_annot(f: &Pdfium, a: P, v: &View) -> Option<Value> {
    let get = |k: *const std::ffi::c_char| {
        let n = (f.FPDFAnnot_GetStringValue)(a, k, null_mut(), 0);
        let mut b = vec![0u16; n as usize / 2 + 1];
        (f.FPDFAnnot_GetStringValue)(a, k, b.as_mut_ptr(), n);
        String::from_utf16_lossy(&b).trim_end_matches('\0').to_string()
    };
    if (f.FPDFAnnot_HasKey)(a, KEY.as_ptr() as _) != 0 {
        if let Ok(own) = serde_json::from_str::<Value>(&get(KEY.as_ptr() as _)) {
            // Проверка формы; рамка выделения ниже берётся из самого файла.
            if serde_json::from_value::<Annot>(own["a"].clone()).is_ok() {
                let mut v = own["a"].clone();
                if v["k"] == "img" {
                    use base64::Engine as _;
                    let o = (f.FPDFAnnot_GetObject)(a, 0);
                    let b = if o.is_null() { null_mut() } else { (f.FPDFImageObj_GetBitmap)(o) };
                    if b.is_null() { return None; }
                    let png = bitmap_png(f, b);
                    (f.FPDFBitmap_Destroy)(b);
                    v["data"] = json!(format!("data:image/png;base64,{}", base64::engine::general_purpose::STANDARD.encode(png?)));
                }
                return Some(v);
            }
        }
        return None;
    }
    if (f.FPDFAnnot_GetSubtype)(a) != HIGHLIGHT { return None; }
    let n = (f.FPDFAnnot_CountAttachmentPoints)(a);
    if n == 0 { return None; }
    let rects: Vec<[f64; 4]> = (0..n).map(|i| {
        let mut q = Quad::default();
        (f.FPDFAnnot_GetAttachmentPoints)(a, i, &mut q);
        let xs = [q.p[0], q.p[2], q.p[4], q.p[6]];
        let ys = [q.p[1], q.p[3], q.p[5], q.p[7]];
        let lo = |v: &[f32]| v.iter().copied().fold(f32::MAX, f32::min) as f64;
        let hi = |v: &[f32]| v.iter().copied().fold(f32::MIN, f32::max) as f64;
        v.rect(lo(&xs), hi(&ys), hi(&xs), lo(&ys))
    }).collect();
    let (mut r, mut g, mut b, mut al) = (255, 225, 77, 255);
    (f.FPDFAnnot_GetColor)(a, 0, &mut r, &mut g, &mut b, &mut al);
    Some(json!({ "k": "hl", "c": format!("#{r:02x}{g:02x}{b:02x}"), "rects": rects, "note": get(c"Contents".as_ptr()) }))
}

/// Пиксели начинаются с 56-го байта: PDFium работает только с адресами, кратными четырём.
const HEAD: usize = 56;

fn bmp_header(w: i32, h: i32) -> Vec<u8> {
    let mut o = Vec::with_capacity(HEAD + (w * h * 4) as usize);
    o.extend(b"BM");
    o.extend((HEAD as u32 + w as u32 * h as u32 * 4).to_le_bytes());
    o.extend([0; 4]);
    o.extend((HEAD as u32).to_le_bytes());
    o.extend(40u32.to_le_bytes());
    o.extend(w.to_le_bytes());
    o.extend((-h).to_le_bytes()); // минус: строки сверху вниз
    o.extend(1u16.to_le_bytes());
    o.extend(32u16.to_le_bytes());
    o.extend([0; 24 + HEAD - 54]);
    o
}

/// Цвет бумаги. Ночная переворачивает яркость, но сохраняет оттенок, поэтому синий остаётся синим.
/// Фотографии (`keep`, рамки в пикселях плитки) не переворачиваются, только слегка приглушаются.
fn tint(px: &mut [u8], paper: &str, w: usize, keep: &[[i32; 4]]) {
    match paper {
        "night" => {
            const LO: [i32; 3] = [31, 28, 27]; // бумага #1b1c1f
            const HI: i32 = 236; // чернила
            for (y, row) in px.chunks_exact_mut(w * 4).enumerate() {
                let spans: Vec<(usize, usize)> = keep.iter().filter(|r| (r[1]..r[3]).contains(&(y as i32))).map(|r| (r[0] as usize, r[2] as usize)).collect();
                for (x, p) in row.chunks_exact_mut(4).enumerate() {
                    if !spans.is_empty() && spans.iter().any(|s| x >= s.0 && x < s.1) {
                        for c in &mut p[..3] { *c = (*c as u32 * 225 / 255) as u8 }
                        continue;
                    }
                    let (b, g, r) = (p[0] as i32, p[1] as i32, p[2] as i32);
                    let m = 255 - b.max(g).max(r) - b.min(g).min(r);
                    for (i, c) in [b, g, r].into_iter().enumerate() { p[i] = (LO[i] + (c + m) * (HI - LO[i]) / 255) as u8 }
                }
            }
        }
        "grey" => for p in px.chunks_exact_mut(4) {
            for (i, k) in [240u32, 239, 238].into_iter().enumerate() { p[i] = (p[i] as u32 * k / 255) as u8 }
        },
        _ => {}
    }
}

/// Обычный цветной или серый JPEG: у CMYK цвета в Word вышли бы вывернутыми.
fn rgb_jpeg(d: &[u8]) -> bool {
    let mut i = 2; if !d.starts_with(&[0xFF, 0xD8]) { return false }
    while i + 9 < d.len() { if d[i] != 0xFF { return false } let m = d[i + 1]; if matches!(m, 0xC0..=0xC2) { return d[i + 9] == 3 || d[i + 9] == 1 } i += 2 + u16::from_be_bytes([d[i + 2], d[i + 3]]) as usize }
    false
}
