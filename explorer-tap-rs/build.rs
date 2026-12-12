fn main() {
    println!("cargo:rerun-if-changed=host.manifest");
    if std::env::var("CARGO_CFG_TARGET_ENV").as_deref() == Ok("msvc") {
        let path = std::path::PathBuf::from(std::env::var_os("CARGO_MANIFEST_DIR").unwrap())
            .join("host.manifest");
        // Native XAML Islands requires a Windows 10 maxversiontested manifest
        // in the standalone test host. Also embed it in DLL/examples.
        println!("cargo:rustc-link-arg=/MANIFEST:EMBED");
        println!("cargo:rustc-link-arg=/MANIFESTINPUT:{}", path.display());
    }
}
