fn main() {
    // macOS: the game runs in the launcher's process (game.rs), its guest
    // (Game.dll, 32-bit) in the low 4 GB: wc3-run's own linking (a small
    // __PAGEZERO, the image above 4 GB).
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("macos") {
        println!("cargo:rustc-link-arg=-Wl,-pagezero_size,0x1000");
        println!("cargo:rustc-link-arg=-Wl,-image_base,0x200000000");
        println!("cargo:rustc-link-arg=-Wl,-no_pie");
    }
    // Windows: the manifest (the common controls of today, not Windows 95's
    // look; the screen's DPI per monitor) in the program.
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        println!("cargo:rerun-if-changed=windows");
        embed_resource::compile("windows/launcher.rc", embed_resource::NONE).manifest_required().unwrap();
    }
}
