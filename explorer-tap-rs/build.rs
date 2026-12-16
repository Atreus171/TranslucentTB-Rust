fn main() {
    println!("cargo:rerun-if-changed=host.manifest");
    if std::env::var("CARGO_CFG_TARGET_ENV").as_deref() == Ok("msvc") {
        let path = std::path::PathBuf::from(std::env::var_os("CARGO_MANIFEST_DIR").unwrap())
            .join("host.manifest");
        let manifest = std::fs::read_to_string(&path).unwrap();
        let version = std::env::var("CARGO_PKG_VERSION").unwrap();
        assert!(
            manifest.contains(&format!("version=\"{version}.0\"")),
            "host.manifest version must match Cargo.toml"
        );
        // Native XAML Islands requires a Windows 10 maxversiontested manifest
        // in the standalone test host. Also embed it in DLL/examples.
        println!("cargo:rustc-link-arg=/MANIFEST:EMBED");
        println!("cargo:rustc-link-arg=/MANIFESTINPUT:{}", path.display());
    }
}
