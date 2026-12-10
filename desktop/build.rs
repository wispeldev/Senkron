fn main() {
    println!("cargo:rerun-if-changed=assets/senkron.ico");
    #[cfg(target_os = "windows")]
    {
        let mut res = winres::WindowsResource::new();
        if std::path::Path::new("assets/senkron.ico").exists() {
            res.set_icon("assets/senkron.ico");
        }
        res.set("ProductName", "Senkron");
        res.set(
            "FileDescription",
            "Senkron Desktop - Multi-Channel E2EE Sync Workspace",
        );
        res.set("OriginalFilename", "senkron-desktop.exe");
        res.set("InternalName", "senkron-desktop");
        res.set("CompanyName", "wispeldev");
        res.set("LegalCopyright", "Copyright (c) wispeldev - AGPLv3");
        if let Err(e) = res.compile() {
            panic!("winres derleme hatası: {e}");
        }
    }
}
