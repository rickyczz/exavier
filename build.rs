fn main() {
    for path in ["ui/exavier.ico", "ui/tray.ico", "ui/exavier.manifest"] {
        println!("cargo:rerun-if-changed={path}");
    }
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        let mut resource = winresource::WindowsResource::new();
        resource
            .set_icon("ui/exavier.ico")
            .set_icon_with_id("ui/tray.ico", "2")
            .set_manifest_file("ui/exavier.manifest");
        resource.compile().expect("Compile Windows resources");
    }
}
