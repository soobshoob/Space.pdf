#!/bin/sh
# Сборка для проб в папку dev/. Стабильную (dist/, setup.nsi) этот сценарий не трогает.
set -e; cd "$(dirname "$0")"
export TAURI_CONFIG='{"productName":"Space.pdf Dev","identifier":"io.github.soobshoob.spacepdf.dev","bundle":{"icon":["icons/dev.png","icons/dev.ico"]}}'
cargo build --release --features app --bin space-pdf --target x86_64-pc-windows-gnu --target-dir target-dev
mkdir -p dev; cp target-dev/x86_64-pc-windows-gnu/release/space-pdf.exe dev/Space-pdf-dev.exe; cp -r dist/Space-pdf/pdfium.dll dist/Space-pdf/WebView2Loader.dll dist/Space-pdf/licenses dev/
