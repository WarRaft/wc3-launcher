fn main() {
    // Windows: the manifest (the common controls of today, not Windows 95's
    // look; the screen's DPI per monitor) in the program.
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        println!("cargo:rerun-if-changed=windows");
        embed_resource::compile("windows/launcher.rc", embed_resource::NONE).manifest_required().unwrap();
    }
}
