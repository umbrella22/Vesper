fn main() {
    #[cfg(target_os = "macos")]
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("macos") {
        cc::Build::new()
            .file("src/macos_display.m")
            .flag("-fobjc-arc")
            .compile("vesper_display_probe");
        println!("cargo:rerun-if-changed=src/macos_display.m");
        for framework in ["AppKit", "QuartzCore", "Metal"] {
            println!("cargo:rustc-link-lib=framework={framework}");
        }
    }
}
