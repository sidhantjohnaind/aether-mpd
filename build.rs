fn main() {
    println!("cargo:rerun-if-env-changed=CARGO_CFG_TARGET_OS");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        #[cfg(target_os = "windows")]
        {
            let mut res = winres::WindowsResource::new();
            res.set_icon("app_icon.ico");
            res.set("ProductName", "Aether MPD");
            res.set("FileDescription", "Aether MPD — Music Player Daemon Controller");
            res.set("OriginalFilename", "aether-mpd.exe");
            let _ = res.compile();
        }
    }
}
