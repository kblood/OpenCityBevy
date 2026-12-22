//! Gives the Windows program its icon. The linker takes the compiled resource as it is; `art/icon/draw.py` makes it.

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed=art/icon/icon.res");
    let is = |name: &str, wanted: &str| std::env::var(name).is_ok_and(|v| v == wanted);
    if is("CARGO_CFG_TARGET_OS", "windows") && is("CARGO_CFG_TARGET_ENV", "msvc") {
        let here = std::env::var("CARGO_MANIFEST_DIR").expect("cargo says where we are");
        println!("cargo:rustc-link-arg-bins={here}/art/icon/icon.res");
    }
}
