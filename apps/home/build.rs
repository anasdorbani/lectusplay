//! Puts the web app into the program when apps/pack/web.sh made it (web.pack).
fn main() {
    let at = std::path::Path::new(&std::env::var("CARGO_MANIFEST_DIR").unwrap()).join("web.pack");
    println!("cargo::rustc-check-cfg=cfg(web_pack)");
    println!("cargo::rerun-if-changed={}", at.display());
    if at.is_file() {
        println!("cargo::rustc-cfg=web_pack");
        println!("cargo::rustc-env=WEB_PACK={}", at.display());
    }
}
