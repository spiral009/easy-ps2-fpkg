//! Points `include_bytes!` at the converter to embed. No binary is committed:
//! it is the one `build-releases.sh win-x64` produces, or `PS2FPKG_EXE`.

use std::env;
use std::path::PathBuf;

fn main() {
    println!("cargo:rerun-if-env-changed=PS2FPKG_EXE");
    let exe = env::var_os("PS2FPKG_EXE")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("../dist/ps2fpkg-win-x64.exe"));
    let exe = std::path::absolute(&exe).expect("invalid converter path");
    assert!(
        exe.is_file(),
        "converter not found at {}: run `bash build-releases.sh win-x64` first, or set PS2FPKG_EXE",
        exe.display()
    );
    println!("cargo:rerun-if-changed={}", exe.display());
    println!("cargo:rustc-env=PS2FPKG_EXE_PATH={}", exe.display());
}
