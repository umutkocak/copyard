//! The translation has one part in C++, and Android has no library for it that every app could use.

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("android") {
        println!("cargo:rustc-link-arg-cdylib=-lc++abi");
        // What is missing should be told here, and not when the app starts.
        println!("cargo:rustc-link-arg-cdylib=-Wl,--no-undefined");
    }
}
