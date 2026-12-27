// Compiles the icon, version info and manifest into the executable.
use std::process::Command;
fn main() {
    println!("cargo:rerun-if-changed=res");
    let target = std::env::var("TARGET").unwrap_or_default();
    if !target.ends_with("windows-gnu") { return; }
    let out = format!("{}/app.o", std::env::var("OUT_DIR").unwrap());
    for tool in ["x86_64-w64-mingw32-windres", "windres"] {
        if Command::new(tool).args(["-I", "res", "-O", "coff", "res/app.rc", &out]).status().map(|s| s.success()).unwrap_or(false) { println!("cargo:rustc-link-arg-bins={out}"); return; }
    }
    println!("cargo:warning=windres not found, building without icon");
}
