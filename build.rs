fn main() {
    let version = std::env::var("CARGO_PKG_VERSION").unwrap();
    let resource = std::fs::read_to_string("app.rc").unwrap();
    let numeric = format!("{},0", version.replace('.', ","));
    assert!(
        resource.contains(&format!("FILEVERSION {numeric}")),
        "app.rc FILEVERSION must match Cargo.toml"
    );
    assert!(
        resource.contains(&format!("PRODUCTVERSION {numeric}")),
        "app.rc PRODUCTVERSION must match Cargo.toml"
    );
    assert!(
        resource.contains(&format!("\"FileVersion\", \"{version}\\0\"")),
        "app.rc FileVersion must match Cargo.toml"
    );
    assert!(
        std::fs::read_to_string("app.manifest")
            .unwrap()
            .contains(&format!("version=\"{version}.0\"")),
        "manifest version must match Cargo.toml"
    );
    println!("cargo:rerun-if-changed=app.manifest");
    println!("cargo:rerun-if-changed=app.rc");
    println!("cargo:rerun-if-changed=assets/app.ico");
    embed_resource::compile("app.rc", embed_resource::NONE)
        .manifest_required()
        .unwrap();
    if std::env::var("CARGO_CFG_TARGET_ENV").as_deref() == Ok("msvc") {
        let manifest = std::path::PathBuf::from(std::env::var_os("CARGO_MANIFEST_DIR").unwrap())
            .join("app.manifest");
        println!("cargo:rustc-link-arg-bin=translucent-rs=/MANIFEST:EMBED");
        println!(
            "cargo:rustc-link-arg-bin=translucent-rs=/MANIFESTINPUT:{}",
            manifest.display()
        );
    }
}
