use std::path::{Path, PathBuf};
use std::process::Command;

fn main() {
    println!("cargo:rerun-if-changed=src");
    println!("cargo:rerun-if-changed=Cargo.toml");
    println!("cargo:rerun-if-env-changed=KELVIN_BUILD_GUARD");
    let Some(guard) = std::env::var_os("KELVIN_BUILD_GUARD") else { return };
    if !Path::new(&guard).exists() {
        return;
    }
    let out = PathBuf::from(std::env::var_os("OUT_DIR").expect("cargo sets OUT_DIR"));
    let build_directory = out.ancestors().nth(4).expect("OUT_DIR lies four levels below the build directory");
    let run = Command::new("python").arg(&guard).arg(build_directory).output().expect("the build guard needs python on the path");
    if !run.status.success() {
        panic!("{}", String::from_utf8_lossy(&run.stdout));
    }
}
