fn main() {
    println!("cargo:rerun-if-changed=assets/senkron.ico");
    #[cfg(target_os = "windows")]
    {
        if std::path::Path::new("assets/senkron.ico").exists() {
            let mut res = winres::WindowsResource::new();
            res.set_icon("assets/senkron.ico");
            if let Err(e) = res.compile() {
                panic!("winres derleme hatası: {e}");
            }
        }
    }
}
