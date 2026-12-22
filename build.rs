use std::env;

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed=without-unwind-tables.ld");

    let release = env::var("PROFILE").is_ok_and(|profile| profile == "release");
    let folds_with_lld =
        env::var("CARGO_ENCODED_RUSTFLAGS").is_ok_and(|flags| flags.contains("--icf=all"));
    if release && folds_with_lld {
        let directory = env::var("CARGO_MANIFEST_DIR").unwrap_or_default();
        println!("cargo:rustc-link-arg-bins=-Wl,--no-eh-frame-hdr");
        println!("cargo:rustc-link-arg-bins=-Wl,-T,{directory}/without-unwind-tables.ld");
    }
}
