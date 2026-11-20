fn main() {
    // Forced by Windows: the linker gives the main thread 1 MB of stack unless told otherwise,
    // and a debug build of the shell needs more; Linux and macOS give 8 MB.
    if std::env::var("CARGO_CFG_TARGET_ENV").as_deref() == Ok("msvc") {
        println!("cargo:rustc-link-arg-bin=kelvin-app=/STACK:8388608");
    }
}
