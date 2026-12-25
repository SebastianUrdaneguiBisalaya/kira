//! Generates the Tauri build context and links what the bundled speech engine needs.

use std::{env, error::Error, path::Path, process::Command};

fn main() -> Result<(), Box<dyn Error>> {
    if env::var("CARGO_CFG_TARGET_OS")? == "macos" {
        link_clang_runtime()?;
    }
    tauri_build::build();
    Ok(())
}

/// Links clang's runtime into the app.
///
/// The Metal code of the speech engine checks the macOS version with
/// `@available`, which calls `__isPlatformVersionAtLeast`. Rust's `std` defines
/// it, but LTO drops it because no Rust code uses it, and rustc does not link
/// clang's runtime by itself, so release builds would fail to link.
fn link_clang_runtime() -> Result<(), Box<dyn Error>> {
    let output = Command::new("cc").arg("--print-resource-dir").output()?;
    if !output.status.success() {
        return Err("cc did not report its resource directory".into());
    }
    let resources = String::from_utf8(output.stdout)?;
    let runtime = Path::new(resources.trim()).join("lib/darwin/libclang_rt.osx.a");
    if !runtime.is_file() {
        return Err(format!("clang runtime not found at {}", runtime.display()).into());
    }
    println!("cargo:rustc-link-arg-bins={}", runtime.display());
    Ok(())
}
