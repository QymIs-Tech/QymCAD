//! The link of the program: the stack of the main thread, on which the window runs, is 8 MiB on every system
//! (`qymcad_threads::THREAD_STACK`): Linux and macOS give the main thread 8 MiB by default, Windows 1 MiB unless the
//! link asks, and a formula or a file read on the window's thread goes down a call per level of nesting. On Windows the
//! icon of the program goes into the `.exe`, where the desktop, the task bar and a shortcut read it.

use std::process::ExitCode;

fn main() -> ExitCode {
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
    #[cfg(windows)]
    if let Err(error) = icon() {
        eprintln!("the icon of the program is not put into it: {error}");
        return ExitCode::FAILURE;
    }
    ExitCode::SUCCESS
}

/// The icon put into the program: only a program of Windows carries it in itself, the packages of the other systems
/// bring it beside. A build that cannot put it in stops, or a release would go out without it.
#[cfg(windows)]
fn icon() -> std::io::Result<()> {
    const ICON: &str = "../../assets/icons/windows/qymcad.ico";
    println!("cargo:rerun-if-changed={ICON}");
    let mut resources = winresource::WindowsResource::new();
    resources.set_icon(ICON);
    resources.compile()
}
