fn main() {
    #[cfg(target_os = "macos")]
    {
        println!("cargo:rerun-if-changed=src/macos_touchbar.m");
        cc::Build::new()
            .file("src/macos_touchbar.m")
            .flag("-fobjc-arc")
            .compile("macos_touchbar");
        println!("cargo:rustc-link-lib=framework=AppKit");
        println!("cargo:rustc-link-lib=framework=Foundation");
    }
}
