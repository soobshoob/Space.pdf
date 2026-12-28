//! Привязка к PDFium: только те функции, которые нужны программе.
#![allow(non_snake_case, clippy::type_complexity)]
use std::ffi::{c_char, c_double, c_float, c_int, c_uint, c_ulong, c_void};
use std::path::Path;

pub type P = *mut c_void;

#[repr(C)]
#[derive(Default, Clone, Copy, Debug)]
pub struct SizeF { pub w: c_float, pub h: c_float }
#[repr(C)]
#[derive(Default, Clone, Copy, Debug)]
pub struct RectF { pub l: c_float, pub t: c_float, pub r: c_float, pub b: c_float }
#[repr(C)]
#[derive(Default, Clone, Copy, Debug)]
pub struct Quad { pub p: [c_float; 8] }
#[repr(C)]
pub struct LibConfig { pub version: c_int, pub fonts: *const *const c_char, pub isolate: P, pub slot: c_uint, pub platform: P }
#[repr(C)]
pub struct FileWrite {
    pub version: c_int,
    pub write: unsafe extern "C" fn(*mut FileWrite, *const c_void, c_ulong) -> c_int,
    pub out: *mut std::io::BufWriter<std::fs::File>,
    pub failed: bool,
}
/// FPDF_FORMFILLINFO с пустыми обработчиками: поля форм только рисуются.
#[repr(C)]
pub struct FormInfo { pub version: c_int, pub rest: [usize; 64] }

macro_rules! api {
    ($($name:ident($($a:ty),*) $(-> $r:ty)?;)*) => {
        pub struct Pdfium { _lib: libloading::Library, $(pub $name: unsafe extern "C" fn($($a),*) $(-> $r)?),* }
        impl Pdfium {
            pub fn load(path: &Path) -> Result<Self, String> {
                unsafe {
                    let lib = libloading::Library::new(path).map_err(|e| format!("{}: {e}", path.display()))?;
                    $(let $name = *lib.get::<unsafe extern "C" fn($($a),*) $(-> $r)?>(concat!(stringify!($name), "\0").as_bytes()).map_err(|e| e.to_string())?;)*
                    Ok(Self { _lib: lib, $($name),* })
                }
            }
        }
    };
}

api! {
    FPDF_InitLibraryWithConfig(*const LibConfig);
    FPDF_GetLastError() -> c_ulong;
    FPDF_LoadMemDocument64(*const c_void, usize, *const c_char) -> P;
    FPDF_CreateNewDocument() -> P;
    FPDF_CloseDocument(P);
    FPDF_GetPageCount(P) -> c_int;
    FPDF_GetPageSizeByIndexF(P, c_int, *mut SizeF) -> c_int;
    FPDF_LoadPage(P, c_int) -> P;
    FPDF_ClosePage(P);
    FPDFBitmap_CreateEx(c_int, c_int, c_int, *mut c_void, c_int) -> P;
    FPDFBitmap_FillRect(P, c_int, c_int, c_int, c_int, c_ulong) -> c_int;
    FPDFBitmap_Destroy(P);
    FPDF_RenderPageBitmap(P, P, c_int, c_int, c_int, c_int, c_int, c_int);
    FPDF_PageToDevice(P, c_int, c_int, c_int, c_int, c_int, c_double, c_double, *mut c_int, *mut c_int) -> c_int;
    FPDF_DeviceToPage(P, c_int, c_int, c_int, c_int, c_int, c_int, c_int, *mut c_double, *mut c_double) -> c_int;
    FPDF_MovePages(P, *const c_int, c_ulong, c_int) -> c_int;
    FPDF_ImportPagesByIndex(P, P, *const c_int, c_ulong, c_int) -> c_int;
    FPDF_SaveAsCopy(P, *mut FileWrite, c_ulong) -> c_int;
    FPDFPage_Delete(P, c_int);
    FPDFPage_New(P, c_int, c_double, c_double) -> P;
    FPDFPage_GetRotation(P) -> c_int;
    FPDFPage_SetRotation(P, c_int);
    FPDFDOC_InitFormFillEnvironment(P, *mut FormInfo) -> P;
    FPDFDOC_ExitFormFillEnvironment(P);
    FPDF_FFLDraw(P, P, P, c_int, c_int, c_int, c_int, c_int, c_int);
    FPDFText_LoadPage(P) -> P;
    FPDFText_ClosePage(P);
    FPDFText_CountChars(P) -> c_int;
    FPDFText_GetUnicode(P, c_int) -> c_uint;
    FPDFText_GetLooseCharBox(P, c_int, *mut RectF) -> c_int;
    FPDFText_FindStart(P, *const u16, c_ulong, c_int) -> P;
    FPDFText_FindNext(P) -> c_int;
    FPDFText_GetSchResultIndex(P) -> c_int;
    FPDFText_GetSchCount(P) -> c_int;
    FPDFText_FindClose(P);
    FPDFText_CountRects(P, c_int, c_int) -> c_int;
    FPDFText_GetRect(P, c_int, *mut c_double, *mut c_double, *mut c_double, *mut c_double) -> c_int;
    FPDFPage_GetAnnotCount(P) -> c_int;
    FPDFPage_GetAnnot(P, c_int) -> P;
    FPDFPage_RemoveAnnot(P, c_int) -> c_int;
    FPDFPage_CreateAnnot(P, c_int) -> P;
    FPDFPage_CloseAnnot(P);
    FPDFAnnot_GetSubtype(P) -> c_int;
    FPDFAnnot_HasKey(P, *const c_char) -> c_int;
    FPDFAnnot_GetStringValue(P, *const c_char, *mut u16, c_ulong) -> c_ulong;
    FPDFAnnot_SetStringValue(P, *const c_char, *const u16) -> c_int;
    FPDFAnnot_SetColor(P, c_int, c_uint, c_uint, c_uint, c_uint) -> c_int;
    FPDFAnnot_GetColor(P, c_int, *mut c_uint, *mut c_uint, *mut c_uint, *mut c_uint) -> c_int;
    FPDFAnnot_SetRect(P, *const RectF) -> c_int;
    FPDFAnnot_GetRect(P, *mut RectF) -> c_int;
    FPDFAnnot_SetFlags(P, c_int) -> c_int;
    FPDFAnnot_CountAttachmentPoints(P) -> usize;
    FPDFAnnot_GetAttachmentPoints(P, usize, *mut Quad) -> c_int;
    FPDFAnnot_AppendAttachmentPoints(P, *const Quad) -> c_int;
    FPDFAnnot_AppendObject(P, P) -> c_int;
    FPDFAnnot_GetLink(P) -> P;
    FPDFLink_GetDest(P, P) -> P;
    FPDFLink_GetAction(P) -> P;
    FPDFAction_GetType(P) -> c_ulong;
    FPDFAction_GetDest(P, P) -> P;
    FPDFAction_GetURIPath(P, P, *mut c_void, c_ulong) -> c_ulong;
    FPDFDest_GetDestPageIndex(P, P) -> c_int;
    FPDFBookmark_GetFirstChild(P, P) -> P;
    FPDFBookmark_GetNextSibling(P, P) -> P;
    FPDFBookmark_GetTitle(P, *mut c_void, c_ulong) -> c_ulong;
    FPDFBookmark_GetDest(P, P) -> P;
    FPDFBookmark_GetAction(P) -> P;
    FPDFPageObj_CreateNewPath(c_float, c_float) -> P;
    FPDFPath_LineTo(P, c_float, c_float) -> c_int;
    FPDFPath_BezierTo(P, c_float, c_float, c_float, c_float, c_float, c_float) -> c_int;
    FPDFPath_Close(P) -> c_int;
    FPDFPath_SetDrawMode(P, c_int, c_int) -> c_int;
    FPDFPath_GetDrawMode(P, *mut c_int, *mut c_int) -> c_int;
    FPDFPageObj_CreateNewRect(c_float, c_float, c_float, c_float) -> P;
    FPDFPageObj_SetStrokeColor(P, c_uint, c_uint, c_uint, c_uint) -> c_int;
    FPDFPageObj_SetFillColor(P, c_uint, c_uint, c_uint, c_uint) -> c_int;
    FPDFPageObj_SetStrokeWidth(P, c_float) -> c_int;
    FPDFPageObj_SetLineJoin(P, c_int) -> c_int;
    FPDFPageObj_SetLineCap(P, c_int) -> c_int;
    FPDFPageObj_SetDashArray(P, *const c_float, usize, c_float) -> c_int;
    FPDFPageObj_Transform(P, c_double, c_double, c_double, c_double, c_double, c_double);
    FPDFPageObj_CreateTextObj(P, P, c_float) -> P;
    FPDFText_LoadFont(P, *const u8, c_uint, c_int, c_int) -> P;
    FPDFText_SetText(P, *const u16) -> c_int;
    FPDFFont_Close(P);
    FPDFPage_CountObjects(P) -> c_int;
    FPDFPage_GetObject(P, c_int) -> P;
    FPDFPageObj_GetType(P) -> c_int;
    FPDFPageObj_GetBounds(P, *mut c_float, *mut c_float, *mut c_float, *mut c_float) -> c_int;
    FPDFPageObj_NewImageObj(P) -> P;
    FPDFImageObj_SetBitmap(*mut P, c_int, P, P) -> c_int;
    FPDFImageObj_SetMatrix(P, c_double, c_double, c_double, c_double, c_double, c_double) -> c_int;
    FPDFImageObj_GetBitmap(P) -> P;
    FPDFBitmap_GetWidth(P) -> c_int;
    FPDFBitmap_GetHeight(P) -> c_int;
    FPDFBitmap_GetStride(P) -> c_int;
    FPDFBitmap_GetBuffer(P) -> *mut c_void;
    FPDFBitmap_GetFormat(P) -> c_int;
    FPDFAnnot_GetObject(P, c_int) -> P;
    FPDFPageObj_GetMatrix(P, *mut [c_float; 6]) -> c_int;
    FPDFTextObj_GetFontSize(P, *mut c_float) -> c_int;
    FPDFText_GetTextObject(P, c_int) -> P;
    FPDFText_GetFontSize(P, c_int) -> c_double;
    FPDFText_GetMatrix(P, c_int, *mut [c_float; 6]) -> c_int;
    FPDFText_GetCharOrigin(P, c_int, *mut c_double, *mut c_double) -> c_int;
    FPDFText_GetCharAngle(P, c_int) -> c_float;
    FPDFTextObj_GetTextRenderMode(P) -> c_int;
    FPDFPath_CountSegments(P) -> c_int;
    FPDFPath_GetPathSegment(P, c_int) -> P;
    FPDFPathSegment_GetPoint(P, *mut c_float, *mut c_float) -> c_int;
    FPDFPathSegment_GetType(P) -> c_int;
    FPDFPathSegment_GetClose(P) -> c_int;
    FPDFFormObj_CountObjects(P) -> c_int;
    FPDFFormObj_GetObject(P, c_ulong) -> P;
    FPDFPageObj_GetStrokeColor(P, *mut c_uint, *mut c_uint, *mut c_uint, *mut c_uint) -> c_int;
    FPDFPageObj_GetStrokeWidth(P, *mut c_float) -> c_int;
    FPDFPageObj_HasTransparency(P) -> c_int;
    FPDFImageObj_GetImageFilterCount(P) -> c_int;
    FPDFImageObj_GetImageFilter(P, c_int, *mut c_void, c_ulong) -> c_ulong;
    FPDFImageObj_GetImageDataRaw(P, *mut c_void, c_ulong) -> c_ulong;
    FPDFPage_Flatten(P, c_int) -> c_int;
    FPDFText_GetText(P, c_int, c_int, *mut u16) -> c_int;
    FPDFTextObj_GetText(P, P, *mut u16, c_ulong) -> c_ulong;
    FPDFTextObj_GetFont(P) -> P;
    FPDFFont_GetFlags(P) -> c_int;
    FPDFFont_GetBaseFontName(P, *mut c_char, usize) -> usize;
    FPDFFont_GetIsEmbedded(P) -> c_int;
    FPDFFont_GetWeight(P) -> c_int;
    FPDFFont_GetGlyphWidth(P, c_uint, c_float, *mut c_float) -> c_int;
    FPDFFont_GetItalicAngle(P, *mut c_int) -> c_int;
    FPDFPageObj_GetFillColor(P, *mut c_uint, *mut c_uint, *mut c_uint, *mut c_uint) -> c_int;
    FPDFPage_RemoveObject(P, P) -> c_int;
    FPDFPageObj_Destroy(P);
    FPDFPage_InsertObject(P, P);
    FPDFPage_GenerateContent(P) -> c_int;
}
