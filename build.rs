fn main() {
    #[cfg(feature = "app")]
    {
        // Ещё три значка в exe: для PDF-файлов и чёрно-белые самой программы. Номера больше, чем у цветного (32512): первым в файле должен оставаться он.
        let mut rc = String::new();
        for (id, f) in [(32513, "icons/pdf-file.ico"), (32514, "brand/family/space-pdf-white.ico"), (32515, "brand/family/space-pdf-black.ico")] {
            let ico = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join(f).display().to_string().replace('\\', "/");
            println!("cargo:rerun-if-changed={f}"); rc += &format!("{id} ICON \"{ico}\"\n");
        }
        let w = tauri_build::WindowsAttributes::new().append_rc_content(rc);
        tauri_build::try_build(tauri_build::Attributes::new().windows_attributes(w)).expect("tauri build");
    }
}
