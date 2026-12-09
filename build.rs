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
    // The game runs on the main thread (game.rs), its stack 64 MB as
    // wc3-run's own (the guest's calls through replaced functions nest
    // there; 8 MB isn't enough for a deep one). Linux: `big_stack`.
    match (std::env::var("CARGO_CFG_TARGET_OS").as_deref(), std::env::var("CARGO_CFG_TARGET_ENV").as_deref()) {
        (Ok("macos"), _) => println!("cargo:rustc-link-arg-bins=-Wl,-stack_size,0x4000000"),
        (Ok("windows"), Ok("msvc")) => println!("cargo:rustc-link-arg-bins=/STACK:67108864"),
        (Ok("windows"), _) => println!("cargo:rustc-link-arg-bins=-Wl,--stack,67108864"),
        _ => {}
    }
}
