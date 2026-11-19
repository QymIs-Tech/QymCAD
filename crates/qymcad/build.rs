//! The link of the program: the stack of the main thread, on which the window runs, is 8 MiB on every system
//! (`qymcad_threads::THREAD_STACK`): Linux and macOS give the main thread 8 MiB by default, Windows 1 MiB unless the link asks,
//! and a formula or a file read on the window's thread goes down a call per level of nesting.

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    let stack = qymcad_threads::THREAD_STACK;
    let os = std::env::var("CARGO_CFG_TARGET_OS").unwrap_or_default();
    let env = std::env::var("CARGO_CFG_TARGET_ENV").unwrap_or_default();
    if os == "windows" {
        if env == "msvc" {
            println!("cargo:rustc-link-arg-bins=/STACK:{stack}");
        } else {
            println!("cargo:rustc-link-arg-bins=-Wl,--stack,{stack}");
        }
    }
}
