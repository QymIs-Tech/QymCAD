//! THE LINK AND VERSION TABLE of the build of the bridge, checked without running a build: every target the program
//! is built for x the compiler on the other side of the C++ ABI and the runtime the linker is told about; every kind
//! of version header (the version the bridge is written against, another, none readable) x the warning a build
//! against it gets; every OCCT library named once, the base of the kernel last.

#[path = "../build/link.rs"]
mod link;

use std::collections::BTreeSet;

use link::{OCCT_LIBRARIES, OCCT_VERSION, Target, Toolchain, occt_version_in, version_warning};

/// A target as cargo names it and what its build decides.
struct TargetRow {
    /// `CARGO_CFG_TARGET_OS`.
    os: &'static str,
    /// `CARGO_CFG_TARGET_ENV`.
    env: &'static str,
    /// The compiler on the other side of the ABI.
    toolchain: Toolchain,
    /// The C++ runtime the linker is told about.
    runtime: Option<&'static str>,
}

#[test]
fn every_target_links_the_runtime_of_its_own_compiler() {
    let rows = [
        TargetRow { os: "linux", env: "gnu", toolchain: Toolchain::GnuOrClang, runtime: Some("stdc++") },
        TargetRow { os: "linux", env: "musl", toolchain: Toolchain::GnuOrClang, runtime: Some("stdc++") },
        TargetRow { os: "macos", env: "", toolchain: Toolchain::GnuOrClang, runtime: Some("c++") },
        TargetRow { os: "ios", env: "", toolchain: Toolchain::GnuOrClang, runtime: Some("c++") },
        TargetRow { os: "windows", env: "msvc", toolchain: Toolchain::Msvc, runtime: None },
        TargetRow { os: "windows", env: "gnu", toolchain: Toolchain::GnuOrClang, runtime: Some("stdc++") },
    ];
    let mut faults = Vec::new();
    for row in rows {
        let target = Target { os: row.os.to_owned(), env: row.env.to_owned() };
        if target.toolchain() != row.toolchain || target.cxx_runtime() != row.runtime {
            faults.push(format!(
                "{} / {}: {:?} with {:?}, not {:?} with {:?}",
                row.os,
                row.env,
                target.toolchain(),
                target.cxx_runtime(),
                row.toolchain,
                row.runtime
            ));
        }
    }
    assert!(faults.is_empty(), "{}", faults.join("\n"));
}

/// A version header and what a build against it is told.
struct HeaderRow {
    /// What the header holds.
    header: String,
    /// The version read from it.
    version: Option<&'static str>,
    /// Whether the build is warned.
    warned: bool,
}

#[test]
fn a_header_of_another_version_or_of_none_is_warned_and_the_pinned_one_is_not() {
    let pinned = format!("#ifndef _Standard_Version_HeaderFile\n#define OCC_VERSION_COMPLETE \"{OCCT_VERSION}\"\n");
    let rows = [
        HeaderRow { header: pinned, version: Some(OCCT_VERSION), warned: false },
        HeaderRow {
            header: format!("  #define   OCC_VERSION_COMPLETE   \"{OCCT_VERSION}\"  "),
            version: Some(OCCT_VERSION),
            warned: false,
        },
        HeaderRow {
            header: String::from("#define OCC_VERSION_COMPLETE \"7.8.1\""),
            version: Some("7.8.1"),
            warned: true,
        },
        HeaderRow {
            header: String::from("#define OCC_VERSION_COMPLETE \"7.9.3.dev\""),
            version: Some("7.9.3.dev"),
            warned: true,
        },
        HeaderRow { header: String::new(), version: None, warned: true },
        HeaderRow { header: String::from("#define OCC_VERSION_COMPLETE 793"), version: None, warned: true },
        HeaderRow { header: String::from("// OCC_VERSION_COMPLETE \"7.9.3\""), version: None, warned: true },
    ];
    let mut faults = Vec::new();
    for row in rows {
        let read = occt_version_in(&row.header);
        let warning = version_warning(&row.header);
        if read != row.version || warning.is_some() != row.warned {
            faults.push(format!("{:?}: read {read:?}, warned {warning:?}", row.header));
        }
        if let (Some(words), Some(found)) = (&warning, read)
            && !(words.contains(found) && words.contains(OCCT_VERSION))
        {
            faults.push(format!("{:?}: the warning does not name both versions: {words}", row.header));
        }
    }
    assert!(faults.is_empty(), "{}", faults.join("\n"));
}

#[test]
fn every_library_is_named_once_and_the_base_of_the_kernel_last() {
    let named: BTreeSet<&str> = OCCT_LIBRARIES.iter().copied().collect();
    assert_eq!(named.len(), OCCT_LIBRARIES.len(), "a library is named twice: {OCCT_LIBRARIES:?}");
    assert_eq!(OCCT_LIBRARIES.last(), Some(&"TKernel"), "the base every library depends on links last");
    assert!(
        OCCT_LIBRARIES.iter().all(|l| l.starts_with("TK")),
        "a library that is no OCCT toolkit: {OCCT_LIBRARIES:?}"
    );
}
