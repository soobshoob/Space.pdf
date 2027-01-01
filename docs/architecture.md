# How Space.pdf is built

The core is Rust (`src/engine.rs`) on top of PDFium, the window is Tauri 2 (`src/main.rs`), the interface uses no framework (`ui/`).
The interface talks to the core through one command, `call(cmd, args)`, and gets page images from the address `pdf://…/tile`,
so it could be replaced with a native one without touching the core.

To build on Windows, install Rust and Visual Studio Build Tools (C++), then run `cargo build --release` in this folder. Put `lib/win/pdfium.dll` next to `space-pdf.exe`.
To check in a browser (Linux): `cargo run --release --no-default-features --features devserver`, address http://127.0.0.1:8899
To measure speed: `cargo run --release --no-default-features --bin bench -- file.pdf`

How edits are kept: pages and marks live in the interface, the original file does not change until you save.
On saving, the edits are applied to a fresh copy of the file, then the copy replaces the original.
Marks are written as ordinary PDF annotations and are visible in other programs.

Windows build from Linux (this is how releases are made): `cargo build --release --target x86_64-pc-windows-gnu --config 'target.x86_64-pc-windows-gnu.linker="x86_64-w64-mingw32-gcc"'`, then `makensis setup.nsi`.

## Editing text as a block

`src/engine/block.rs` finds the paragraph under the cursor (`block`), lays the changed text out in lines (`fit`) and creates new text objects. Only the lines that changed are covered and drawn again. The font comes from the document if it has the needed letters, then the same font from the system, then the built-in one.

## Liquid Glass theme

`src/wall.rs` returns the wallpaper of each monitor as a small blurred image. Brightness and tone are applied by `ui/app.js` (the glass background section), and the image stays still relative to the screen. To check on Linux, set the path to an image in the `SPACE_WALL` variable.

## 3D PDF

`src/solid.rs` takes the model out of the page annotation (PDFium does not expose it, so the file is read with `lopdf`). `src/prc.rs` parses PRC by ISO 14739-1: the assembly tree, part positions, colors, mesh and edges. Exact geometry is not read. The interface gets ready arrays from the tile address with the `m3` parameter.

`ui/solid.js` draws the model with WebGL2, without third-party libraries. The section is capped through the stencil buffer, its outline is computed from the triangles, and the ruler snaps to it too.

## Office files

`src/office.rs` detects the kind of file and prepares a PDF for viewing. Modern formats are drawn by the program itself; old ones and Exact view are prepared by Microsoft Office through COM or by LibreOffice. If the program's own view fails, it also turns to Office. The result is cached by path, size, modification time and interface language. The interface gets the `view` field and turns editing off.

Word, Excel and PowerPoint have separate queues. The Office program stays running for three minutes after the last file; if it hangs, it is closed after 45 seconds. The time of each stage is written to `%LOCALAPPDATA%\Space-pdf-view\log.txt`.

| Module | What it does |
|---|---|
| `xml.rs` | parses the parts of a file and the links between them |
| `paint.rs` | the PDF canvas: system fonts, paths, pictures, links, outline |
| `text.rs` | line breaking, tabs, justification with spaces squeezed as in Word |
| `math.rs` | OMML formulas, using the MATH table of the font |
| `shapes.rs`, `emf.rs`, `chart.rs` | DrawingML shapes, EMF and WMF pictures, charts |
| `sheet.rs`, `word.rs`, `pptx.rs` | workbooks, documents, presentations |

All of them produce an ordinary PDF, so search, printing and saving work the same way. To check apart from the program: `cargo run --release --no-default-features --bin render -- folder file.docx`.

If Word saved the places of page breaks in the document (`lastRenderedPageBreak`), the view follows them.

## Export to Word

`Engine::raw` returns a page in parts (characters, lines, fills, pictures); `src/docx.rs` assembles paragraphs, tables and headers and footers from them and writes DOCX. The core is locked for one page at a time. Progress is kept by `src/progress.rs`.

## Updates

`src/update.rs` reads `update.json` from the latest release and, if that fails, asks `api.github.com`, which allows only 60 requests per hour from one IP address (WinHTTP, no extra libraries). The release workflow writes `update.json` in the form of the API's answer. If no answer comes at all, the request is repeated once after a second. Then the program downloads `Space-pdf-Setup.exe` into `%LOCALAPPDATA%\Space-pdf-update`, compares its size and SHA-256 with that answer, and starts it with `/S /UPDATE`. In that mode `setup.nsi` waits until every window is closed (it asks them to close, never kills them), replaces the files and opens the program. The new version deletes the folder. The notice itself is in `ui/app.js`, the update section. Only the installed copy updates itself.

## Tour

`ui/tour.js` holds the steps: what to point at, and how to tell that the step is done. The test document is drawn by `gen/tour.py`, lives inside the program (`samples/tour-*.pdf`) and is never added to the library. The layout settings changed during the tour are put back at the end.
