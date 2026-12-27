# Устройство Space.pdf

Ядро на Rust (`src/engine.rs`) поверх PDFium, окно на Tauri 2 (`src/main.rs`), интерфейс без фреймворков (`ui/`).
Интерфейс общается с ядром через одну команду `call(cmd, args)` и картинки страниц по адресу `pdf://…/tile`,
поэтому его можно заменить нативным, не трогая ядро.

Собрать в Windows: установить Rust и Visual Studio Build Tools (C++), затем в этой папке `cargo build --release`. Рядом с `space-pdf.exe` положить `lib/win/pdfium.dll`.
Проверка в браузере (Linux): `cargo run --release --no-default-features --features devserver`, адрес http://127.0.0.1:8899
Замер скорости: `cargo run --release --no-default-features --bin bench -- файл.pdf`

Как хранятся правки: страницы и пометки держит интерфейс, исходный файл не меняется до сохранения.
При сохранении правки ложатся на свежую копию файла, затем копия заменяет оригинал.
Пометки записываются обычными аннотациями PDF и видны в других программах.

Сборка для Windows из Linux (так собираются выпуски): `cargo build --release --target x86_64-pc-windows-gnu --config 'target.x86_64-pc-windows-gnu.linker="x86_64-w64-mingw32-gcc"'`, затем `makensis setup.nsi`.

## Файлы Office

`src/office.rs` определяет вид файла и готовит PDF для просмотра. Современные таблицы рисует `src/sheet.rs`, остальное преобразует Microsoft Office через COM или LibreOffice. Результат кэшируется по пути, размеру и времени изменения файла. Интерфейс получает поле `view` и отключает правки.
