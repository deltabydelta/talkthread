//! The engine asks at run time which macOS it is on. Apple's compiler keeps that check in a library of its own, which
//! Rust does not link. It is needed as soon as the program is built for an older macOS than this one.
use std::process::Command;

fn main() {
    println!("cargo::rerun-if-changed=build.rs");
    if std::env::var("CARGO_CFG_TARGET_OS").is_ok_and(|system| system == "macos") {
        let told =
            Command::new("clang").arg("--print-runtime-dir").output().expect("Apple's command line tools are needed");
        println!("cargo::rustc-link-search=native={}", String::from_utf8_lossy(&told.stdout).trim());
        println!("cargo::rustc-link-lib=static=clang_rt.osx");
    }
}
