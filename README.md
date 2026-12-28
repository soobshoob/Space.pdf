<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="brand/space-pdf-logo-dark.svg">
    <img alt="Space.pdf" src="brand/space-pdf-logo-light.svg" width="340">
  </picture>
</p>

A fast PDF editor for Windows. Pages lie on one continuous canvas over blurred glass made from your wallpaper, the glass panels can be hidden, and recent files stand on shelves as office binders. It also shows Word, Excel and PowerPoint files.

[Українською](README.uk.md) | [Download](https://github.com/soobshoob/Space.pdf/releases/latest)

![Library with binders on a shelf](docs/library.png)

![A 3D PDF cut in half](docs/3d.png)

## What it does

- **Reading.** Column, rows or columns of pages, merged or separated. Night paper that keeps photos as they are, or a dark theme with white pages.
- **Moving around.** Type `to 7` in the command palette (Ctrl Shift P), use the ruler at the side, thumbnails or the outline. Back returns you to where you were.
- **Liquid Glass theme.** The background is your desktop wallpaper, blurred and toned for a light or dark theme. Transparency is adjustable, and the theme can be turned off.
- **Editing.** Edit a whole paragraph in the document's own font: lines reflow, bold words and indices stay as they were, the block can be moved and made wider or narrower. You can also add text, highlight, draw, sign, comment, insert pictures. Every mark is a standard PDF annotation that other readers show too.
- **Pages.** Reorder, cut and paste, rotate, extract, merge, save as PNG.
- **3D PDF.** Turn the model, front, top, left and isometric views, a ruler that snaps to corners and edges, and a section with hatching. Try the files in [samples/](samples).
- **Word, Excel, PowerPoint.** View only, on the same canvas with the same search, matrix and dark theme. Modern formats are drawn by the program itself, formulas, charts and SmartArt included, so Office is not needed and nothing waits for it. A worksheet ends at its last filled cell. **Exact view** prepares the pages with Microsoft Office, for example before printing. Save any of them as PDF.
- **Export.** PDF to Word or plain text, without Word installed: paragraphs, lists, links and real tables stay editable. Progress is shown page by page and can be cancelled.
- **Library.** Each folder on disk is a shelf. PDFs are ring binders, Word files card folders, workbooks green ledgers, presentations spiral-bound, 3D models discs in clear cases. Search and sorting included. A document opens where you left it.
- **Languages.** Ukrainian and English. Commands work in both.

## Limits

- Edited text and cut pictures are covered with a white patch, the original stays in the file underneath. Do not use this to hide confidential data.
- An edited paragraph does not push the text below it. If it grows, move it or make it wider.
- The glass shows the wallpaper, not the windows behind the program.
- 3D models are shown from the PRC format, which Inventor writes. U3D models and PRC with packed meshes are not supported yet.
- Old formats (.doc, .ppt, .xls, .rtf, .odt, .odp) and Exact view need Microsoft Office or LibreOffice on the computer.
- The program's own view of Word and PowerPoint files is close to Office but not identical: a line or a page can break elsewhere, shadows and animations are not drawn, rare shapes are simplified.
- In workbooks, charts and conditional formatting are not drawn.
- In exported Word files, formulas, charts and drawings become pictures, and scans stay pictures. If a font is missing on the computer, lines can shift.
- No form filling, OCR, or password protection.
- The installer is not code signed, so Windows SmartScreen will warn about it.

## Build

You need Rust and, on Windows, Visual Studio Build Tools for C++.

```
cargo build --release
```

Put `lib/win/pdfium.dll` next to `space-pdf.exe`. Releases are cross-compiled from Linux:

```
cargo build --release --target x86_64-pc-windows-gnu
makensis setup.nsi
```

The core is Rust on top of [PDFium](https://pdfium.googlesource.com/pdfium/), the window is [Tauri 2](https://tauri.app), the interface is plain JavaScript. How the parts fit together is described in [docs/architecture.md](docs/architecture.md) (in Russian).

## Third-party parts

PDFium, the Onest typeface and the Liberation fonts come with their own licences, all in [`lib/`](lib). The licence for Space.pdf itself has not been chosen yet.
