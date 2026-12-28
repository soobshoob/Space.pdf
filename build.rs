fn main() {
    #[cfg(feature = "app")]
    {
        // Второй значок в exe, для PDF-файлов. Номер больше, чем у значка программы (32512): первым в файле должен оставаться он.
        let ico = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("icons/pdf-file.ico").display().to_string().replace('\\', "/");
        println!("cargo:rerun-if-changed=icons/pdf-file.ico");
        let w = tauri_build::WindowsAttributes::new().append_rc_content(format!("32513 ICON \"{ico}\"\n"));
        tauri_build::try_build(tauri_build::Attributes::new().windows_attributes(w)).expect("tauri build");
    }
}
