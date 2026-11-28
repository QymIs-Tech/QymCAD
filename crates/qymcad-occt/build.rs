//! Builds the C++ half of the bridge against a system OCCT (Open CASCADE Technology) and tells cargo what to link.
//! An installed OCCT is required, its headers and libraries in place; other systems and paths are reached through
//! `OCCT_INCLUDE_DIR` and `OCCT_LIB_DIR`. Every `.cpp` file under `cpp/` is compiled as C++17 with every warning on
//! and warnings as errors; the OCCT headers are included as system headers, so their own warnings are not the
//! bridge's.

use std::env;
use std::error::Error;
use std::fs;
use std::io::{self, Write};
use std::path::{Path, PathBuf};

#[path = "build/link.rs"]
mod link;

use link::{OCCT_LIBRARIES, Target, Toolchain, version_warning};

/// Every `.cpp` file of `folder`, in name order so two builds compile the same list the same way.
fn cpp_sources(folder: &Path) -> Result<Vec<PathBuf>, Box<dyn Error>> {
    let mut sources = Vec::new();
    for entry in fs::read_dir(folder)? {
        let path = entry?.path();
        if path.extension().is_some_and(|extension| extension == "cpp") {
            sources.push(path);
        }
    }
    sources.sort();
    if sources.is_empty() {
        return Err(format!("no C++ source under {}", folder.display()).into());
    }
    Ok(sources)
}

fn main() -> Result<(), Box<dyn Error>> {
    let mut cargo = io::stdout().lock();
    let root = PathBuf::from(env::var("CARGO_MANIFEST_DIR")?);
    let cpp = root.join("cpp");
    let include = env::var("OCCT_INCLUDE_DIR").unwrap_or_else(|_| String::from("/usr/include/opencascade"));
    let libraries = env::var("OCCT_LIB_DIR").unwrap_or_else(|_| String::from("/usr/lib"));
    let target = Target {
        os: env::var("CARGO_CFG_TARGET_OS").unwrap_or_default(),
        env: env::var("CARGO_CFG_TARGET_ENV").unwrap_or_default(),
    };

    let header = Path::new(&include).join("Standard_Version.hxx");
    if let Some(said) = version_warning(&fs::read_to_string(&header).unwrap_or_default()) {
        writeln!(cargo, "cargo:warning={said}")?;
    }

    let mut build = cc::Build::new();
    build
        .cpp(true)
        .std("c++17")
        // the runtime is named below by one rule for every target, not by cc's guess
        .cpp_link_stdlib(None)
        // `M_PI` and its relatives are hidden under strict C++17 on some toolchains; the OCCT headers need them
        .define("_USE_MATH_DEFINES", None)
        .include(&cpp)
        .warnings(true)
        .extra_warnings(true)
        .warnings_into_errors(true)
        .files(cpp_sources(&cpp)?);
    match target.toolchain() {
        Toolchain::Msvc => {
            // `windows.h` declares `min` and `max` as macros, which the OCCT headers do not compile beside
            build
                .flag("/EHa")
                .flag("/external:W0")
                .flag(format!("/external:I{include}"))
                .define("NOMINMAX", None)
                .define("WIN32_LEAN_AND_MEAN", None);
        }
        Toolchain::GnuOrClang => {
            build.flag("-isystem").flag(&include).define("OCC_CONVERT_SIGNALS", None);
        }
    }
    build.try_compile("qymcad_occt_bridge")?;

    writeln!(cargo, "cargo:rustc-link-search=native={libraries}")?;
    for library in OCCT_LIBRARIES {
        writeln!(cargo, "cargo:rustc-link-lib=dylib={library}")?;
    }
    if let Some(runtime) = target.cxx_runtime() {
        writeln!(cargo, "cargo:rustc-link-lib=dylib={runtime}")?;
    }
    writeln!(cargo, "cargo:rerun-if-changed=cpp")?;
    // the bridge holds classes of the kernel by value, so their layout comes from these headers: a header changed under
    // a bridge not compiled again reads past the object (measured: 98 of 162 probes of the blends refused)
    writeln!(cargo, "cargo:rerun-if-changed={include}")?;
    writeln!(cargo, "cargo:rerun-if-env-changed=OCCT_INCLUDE_DIR")?;
    writeln!(cargo, "cargo:rerun-if-env-changed=OCCT_LIB_DIR")?;
    Ok(())
}
