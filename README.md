<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="brand/space-pdf-logo-dark.svg">
    <img alt="Space.pdf" src="brand/space-pdf-logo-light.svg" width="340">
  </picture>
</p>

<p align="center"><b>English</b> &nbsp;|&nbsp; <a href="README.uk.md">Українська</a></p>

A fast PDF editor for Windows. Pages lie on one continuous canvas over blurred glass made from your wallpaper, the glass panels can be hidden, and recent files stand on shelves as office binders. It also shows Word, Excel and PowerPoint files.

[Download](https://github.com/soobshoob/Space.pdf/releases/latest) | [License](LICENSE.md)

I believe software is becoming personal: you say what you need, and AI makes it. Space.pdf was made that way, AI did the development. I share it here without advertising and without a price. Use it and change it freely. Do not sell it or pass it off as your own.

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

## Install and set up

You can install the program yourself, free of charge, by the steps below. Only the author may offer paid installation, setup or support.

You need Windows 10 or 11, 64-bit. Windows 11 already has the Microsoft WebView2 component the program needs. If it is missing, the installer offers to open the Microsoft download page.

**With the installer**

1. Download `Space-pdf-Setup.exe` from [the latest release](https://github.com/soobshoob/Space.pdf/releases/latest) and run it. Administrator rights are not needed.
2. The file is not signed, so Windows may show "Windows protected your PC". Choose **More info**, then **Run anyway**.
3. Open Space.pdf from the Start menu.

To update, press **Update** when the program says that a new version is out. It downloads the installer from this page, checks it, replaces the old version, removes the installer and opens again. The library and settings stay. You can also run a new installer over the old version yourself. To remove the program, use Windows Settings → Apps.

**Without installing**

Download `Space.pdf-<version>-portable.zip`, unpack the whole folder and run `space-pdf.exe`. Keep the files next to it.

**First settings**

- **Tour:** on the first start the program offers a two-minute tour on a test file. To take it again, press the **i** button in the library and choose **Take the tour**.
- **Language, theme, program icon:** the button with sliders at the top right. The icon can be color or black and white.
- **Open all PDFs in Space.pdf:** open the command palette (Ctrl Shift P), run **Open PDF files with Space.pdf**. In the Windows page that opens, click the row under `.pdf`, choose Space.pdf and confirm.
- **Updates:** once a day the program asks GitHub for the number of the latest release. Nothing about you or your files is sent; like any website, GitHub sees your IP address. Turn it off with **Tell me about updates** in the same settings. A portable copy only opens the download page.
- **All commands:** Ctrl Shift P. Type what you need, in English or Ukrainian.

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

The core is Rust on top of [PDFium](https://pdfium.googlesource.com/pdfium/), the window is [Tauri 2](https://tauri.app), the interface is plain JavaScript. How the parts fit together is described in [docs/architecture.md](docs/architecture.md).

Icons and logos are laid out by `python3 gen/logo.py`, the list of third-party licenses by `python3 gen/licenses.py`.

## License

Space.pdf is source available: you can read the source, change it and share it free of charge, at work too. Selling the program is not allowed, only the author may offer paid installation, setup or support, and the name and the author must stay. The full terms are in [LICENSE.md](LICENSE.md) ([Ukrainian](LICENSE.uk.md)).

Parts made by other people keep their own licenses: PDFium, the Onest and Liberation fonts, the Rust libraries and others. They are listed with full texts in [THIRD-PARTY-LICENSES.txt](THIRD-PARTY-LICENSES.txt).

## The Space family

- [Space.desk](https://github.com/soobshoob/Space.desk): a desktop shell for Windows
- [Space.explore](https://github.com/soobshoob/Space.explore): a file manager
- [Space.tools (Backpack)](https://github.com/soobshoob/backpack): a set of tools
