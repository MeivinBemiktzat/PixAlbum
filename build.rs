// Compiles the icon, version info and manifest into the executable.
use std::process::Command;
fn main() {
    println!("cargo:rerun-if-changed=res");
    let target = std::env::var("TARGET").unwrap_or_default();
    if !target.ends_with("windows-gnu") { return; }
    let dir = std::env::var("OUT_DIR").unwrap(); let out = format!("{dir}/app.o"); let v = std::env::var("CARGO_PKG_VERSION").unwrap();
    std::fs::write(format!("{dir}/version.h"), format!("#define VER_NUM {},0\n#define VER_STR \"{v}\"\n", v.replace('.', ","))).unwrap();
    for tool in ["x86_64-w64-mingw32-windres", "windres"] {
        if Command::new(tool).args(["-I", "res", "-I", &dir, "-O", "coff", "res/app.rc", &out]).status().map(|s| s.success()).unwrap_or(false) { println!("cargo:rustc-link-arg-bins={out}"); return; }
    }
    println!("cargo:warning=windres not found, building without icon");
}
