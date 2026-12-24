//! What the build of the bridge decides from the target and from the OCCT it finds: the OCCT version the bridge is
//! written against and the warning a build against another gets, the libraries it links, the compiler on the other
//! side of the ABI and the C++ runtime the linker is told about. The build script includes this file and so does the
//! check of its table (`tests/link.rs`), so the decisions are checked without running a build.

/// The OCCT the bridge is written against and measured on: the simple offset of a sheet gives no history, the
/// history of a split seam is partial, the loose bounding box is built from poles. The bridge calls entries a plain
/// 8.0.1 lacks, which the patches of the fillets this program is built with add: `StripeMessage` and
/// `FaultyVertexMessage` (the words of a failure kept per chain and per vertex) and `SetTangentPropagation` (the edges
/// asked only) on `BRepFilletAPI_MakeFillet` and `BRepFilletAPI_MakeChamfer`, and the readers of a failure the fillet
/// had (`NbFaultyContours`, `FaultyContour`, `NbFaultyVertices`, `StripeStatus`) on the chamfer too; without them the
/// bridge does not compile. Another version may behave otherwise under the same calls, so a build against it is warned
/// about, not refused.
pub(crate) const OCCT_VERSION: &str = "8.0.1";

/// Every OCCT library the bridge links (OCCT 7.8 and later, consolidated toolkits), most dependent first.
pub(crate) const OCCT_LIBRARIES: &[&str] = &[
    // the document framework that reads a STEP file with its tree, names and colours
    "TKXCAF",
    "TKLCAF",
    "TKCAF",
    "TKCDF",
    // the readers and writers of STEP and IGES and their exchange base
    "TKDESTEP",
    "TKDEIGES",
    "TKXSBase",
    "TKDE",
    // tessellation
    "TKMesh",
    // repair: `ShapeFix_*`, `ShapeUpgrade_*`, `ShapeAnalysis_*`
    "TKShHealing",
    // the outlines of a face seen along a direction (`HLRAppli_ReflectLines`)
    "TKHLR",
    // fillets and chamfers
    "TKFillet",
    // offsets, shells, thickening, pipes, lofts, drafts, filling
    "TKOffset",
    // booleans and their algorithms
    "TKBool",
    "TKPrim",
    "TKBO",
    // `BRepFeat_SplitShape`, which splits faces without cutting the body
    "TKFeat",
    // geometry, topology and their algorithms, `BinTools`
    "TKGeomAlgo",
    "TKTopAlgo",
    "TKBRep",
    "TKGeomBase",
    "TKG3d",
    "TKG2d",
    "TKMath",
    "TKernel",
];

/// The target the bridge is compiled for, as cargo names it.
pub(crate) struct Target {
    /// `CARGO_CFG_TARGET_OS`.
    pub(crate) os: String,
    /// `CARGO_CFG_TARGET_ENV`.
    pub(crate) env: String,
}

/// Which compiler is on the other side. The C++ ABI does not mix: the bridge is compiled by the compiler that built
/// OCCT, MSVC on Windows (the mainstream Rust target there) and GCC or Clang elsewhere.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Toolchain {
    /// MSVC: `/EHa` turns a fault into an exception by itself.
    Msvc,
    /// GCC or Clang: a fault jumps to the nearest `OCC_CATCH_SIGNALS`, which exists only under `OCC_CONVERT_SIGNALS`,
    /// the macro OCCT on those systems is built with.
    GnuOrClang,
}

impl Target {
    /// The toolchain of the target.
    pub(crate) fn toolchain(&self) -> Toolchain {
        if self.env == "msvc" { Toolchain::Msvc } else { Toolchain::GnuOrClang }
    }

    /// The C++ runtime the linker must be told about. GNU toolchains (Linux, `*-pc-windows-gnu`) call it `stdc++`;
    /// Apple ships libc++ alone, named `c++`; MSVC links its own and takes no name. Reported behaviour: a macOS
    /// release build failed after 18 minutes with `ld: library 'stdc++' not found`.
    pub(crate) fn cxx_runtime(&self) -> Option<&'static str> {
        match self.toolchain() {
            Toolchain::Msvc => None,
            Toolchain::GnuOrClang if self.os == "macos" || self.os == "ios" => Some("c++"),
            Toolchain::GnuOrClang => Some("stdc++"),
        }
    }
}

/// The version a `Standard_Version.hxx` names: the string of its `OCC_VERSION_COMPLETE`.
pub(crate) fn occt_version_in(header: &str) -> Option<&str> {
    header.lines().find_map(|line| {
        let rest = line.trim_start().strip_prefix("#define")?.trim_start().strip_prefix("OCC_VERSION_COMPLETE")?;
        rest.trim().strip_prefix('"')?.split('"').next()
    })
}

/// The warning a build against this header gets, or none when it names the version the bridge is written against.
pub(crate) fn version_warning(header: &str) -> Option<String> {
    match occt_version_in(header) {
        Some(found) if found == OCCT_VERSION => None,
        Some(found) => Some(format!(
            "OCCT {found} found; the bridge is written and tested against OCCT {OCCT_VERSION} - see packaging/README.md"
        )),
        None => Some(format!(
            "the version of OCCT was not read from Standard_Version.hxx; the bridge is written and tested against \
             OCCT {OCCT_VERSION}"
        )),
    }
}
