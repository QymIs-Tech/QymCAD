//! The one table of file formats, for import and export alike.
//!
//! Every chooser filter, every dispatch from a path to a reader or a writer, every name of a format and every row
//! of the export menu is read from [`FORMATS`]. A format missing here is opened by nobody and offered by nobody, so
//! a reader that is not listed cannot hide; a second list of formats elsewhere is a second door. `.ron` is not a
//! project extension: a project is a bundle and only a bundle.

use std::path::{Path, PathBuf};

use qymcad_kernel_port::ExactFormat;

use crate::refusal::FileRefusal;

/// A format the program reads or writes.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum FormatId {
    /// The project bundle.
    Qcad,
    /// The library part bundle.
    Qpart,
    /// ISO 10303-21, exact.
    Step,
    /// IGES: solids are exact (the kernel's), a file of curves only is a drawing (read here).
    Iges,
    /// STL, text or binary.
    Stl,
    /// Wavefront OBJ.
    Obj,
    /// The polygon file format of scanners.
    Ply,
    /// glTF 2.0, binary (`.glb`) or text with its buffers (`.gltf`).
    Glb,
    /// 3MF, the package of printing.
    ThreeMf,
    /// AMF, plain or zipped.
    Amf,
    /// DXF drawing.
    Dxf,
    /// SVG drawing, plain or compressed.
    Svg,
}

/// What a file becomes once read.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Lands {
    /// A document opened in its own window.
    Project,
    /// A library part inserted into an assembly.
    Part,
    /// Exact bodies with faces and edges (read by the kernel).
    Solid,
    /// Triangles: mesh bodies ([`crate::read_mesh`]).
    Mesh,
    /// Flat curves for a sketch ([`crate::read_drawing`]).
    Drawing,
}

/// What a format is written from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Writes {
    /// A whole document ([`crate::save_bundle`]).
    Project,
    /// A component as a library part.
    Part,
    /// Exact bodies (written by the kernel).
    Exact,
    /// Triangles ([`crate::write_mesh`]).
    Mesh,
    /// The curves of a sketch ([`crate::write_drawing`]).
    Drawing,
}

/// Whether a format holds something across a write and a read.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Holds {
    /// Written and read back.
    Kept,
    /// Not held by the format: lost on the way out.
    Dropped,
}

/// How far a format holds colours.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ColourHold {
    /// The colour of every triangle.
    PerTriangle,
    /// The colour of every piece; colours of single triangles are lost.
    PerPiece,
    /// No colour.
    Dropped,
}

/// What a mesh format keeps of a tree written into it: the export menu says what is lost, and the round-trip
/// contract checks exactly this.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Keeps {
    /// The names of pieces and groups.
    pub names: Holds,
    /// Colours.
    pub colours: ColourHold,
    /// The tree: groups and the places of pieces in them. A format that drops it holds the pieces where they stand
    /// in the world, one level.
    pub tree: Holds,
    /// Pieces apart: a format that drops it holds every triangle in one mesh.
    pub pieces: Holds,
}

/// One row of the table.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Format {
    /// The format.
    pub id: FormatId,
    /// The name a person knows the format by: a name in no language, so not in the catalogue.
    pub name: &'static str,
    /// The extensions, lower case, the one written first.
    pub extensions: &'static [&'static str],
    /// What a file of it becomes when read; `None` for a format only written.
    pub reads: Option<Lands>,
    /// What it is written from; `None` for a format only read.
    pub writes: Option<Writes>,
    /// What a mesh written into it keeps (every part kept for a format that is no mesh).
    pub keeps: Keeps,
}

/// Every part kept: a bundle, an exact file, a drawing.
const KEEPS_ALL: Keeps =
    Keeps { names: Holds::Kept, colours: ColourHold::PerTriangle, tree: Holds::Kept, pieces: Holds::Kept };

/// The table, in the order the choosers list it.
pub const FORMATS: [Format; 12] = [
    Format {
        id: FormatId::Qcad,
        name: "QymCAD",
        extensions: &["qcad"],
        reads: Some(Lands::Project),
        writes: Some(Writes::Project),
        keeps: KEEPS_ALL,
    },
    Format {
        id: FormatId::Qpart,
        name: "QymCAD part",
        extensions: &["qpart"],
        reads: Some(Lands::Part),
        writes: Some(Writes::Part),
        keeps: KEEPS_ALL,
    },
    Format {
        id: FormatId::Step,
        name: "STEP",
        extensions: &["step", "stp"],
        reads: Some(Lands::Solid),
        writes: Some(Writes::Exact),
        keeps: KEEPS_ALL,
    },
    Format {
        id: FormatId::Iges,
        name: "IGES",
        extensions: &["igs", "iges"],
        reads: Some(Lands::Solid),
        writes: Some(Writes::Exact),
        keeps: Keeps { names: Holds::Kept, colours: ColourHold::PerPiece, tree: Holds::Dropped, pieces: Holds::Kept },
    },
    Format {
        id: FormatId::Stl,
        name: "STL",
        extensions: &["stl"],
        reads: Some(Lands::Mesh),
        writes: Some(Writes::Mesh),
        keeps: Keeps {
            names: Holds::Dropped,
            colours: ColourHold::Dropped,
            tree: Holds::Dropped,
            pieces: Holds::Dropped,
        },
    },
    Format {
        id: FormatId::Obj,
        name: "OBJ",
        extensions: &["obj"],
        reads: Some(Lands::Mesh),
        writes: Some(Writes::Mesh),
        keeps: Keeps { names: Holds::Kept, colours: ColourHold::Dropped, tree: Holds::Dropped, pieces: Holds::Kept },
    },
    Format {
        id: FormatId::Ply,
        name: "PLY",
        extensions: &["ply"],
        reads: Some(Lands::Mesh),
        writes: Some(Writes::Mesh),
        keeps: Keeps {
            names: Holds::Dropped,
            colours: ColourHold::PerTriangle,
            tree: Holds::Dropped,
            pieces: Holds::Dropped,
        },
    },
    Format {
        id: FormatId::Glb,
        name: "glTF",
        // the single binary file first: it is what is written
        extensions: &["glb", "gltf"],
        reads: Some(Lands::Mesh),
        writes: Some(Writes::Mesh),
        keeps: KEEPS_ALL,
    },
    Format {
        id: FormatId::ThreeMf,
        name: "3MF",
        extensions: &["3mf"],
        reads: Some(Lands::Mesh),
        writes: Some(Writes::Mesh),
        keeps: KEEPS_ALL,
    },
    Format {
        id: FormatId::Amf,
        name: "AMF",
        extensions: &["amf"],
        reads: Some(Lands::Mesh),
        writes: Some(Writes::Mesh),
        keeps: Keeps { names: Holds::Kept, colours: ColourHold::PerPiece, tree: Holds::Dropped, pieces: Holds::Kept },
    },
    Format {
        id: FormatId::Dxf,
        name: "DXF",
        extensions: &["dxf"],
        reads: Some(Lands::Drawing),
        writes: Some(Writes::Drawing),
        keeps: KEEPS_ALL,
    },
    Format {
        id: FormatId::Svg,
        name: "SVG",
        // a compressed drawing is opened too: the released table did not list `.svgz`, though its reader read the same
        // bytes in a `.svg`
        extensions: &["svg", "svgz"],
        reads: Some(Lands::Drawing),
        writes: Some(Writes::Drawing),
        keeps: KEEPS_ALL,
    },
];

impl FormatId {
    /// The row of the table of this format.
    #[must_use]
    pub fn format(self) -> &'static Format {
        // One row per variant, in the order of the variants: the match is exhaustive, so a variant without a row
        // does not compile, and the contract test checks that every row's `id` is its own.
        let row = match self {
            FormatId::Qcad => 0,
            FormatId::Qpart => 1,
            FormatId::Step => 2,
            FormatId::Iges => 3,
            FormatId::Stl => 4,
            FormatId::Obj => 5,
            FormatId::Ply => 6,
            FormatId::Glb => 7,
            FormatId::ThreeMf => 8,
            FormatId::Amf => 9,
            FormatId::Dxf => 10,
            FormatId::Svg => 11,
        };
        &FORMATS[row]
    }
}

/// The format of a file, told by its extension in any case (`PART.STP` is as much STEP as `part.step`); `None` for
/// a file the program neither reads nor writes, `.ron` among them.
#[must_use]
pub fn format_of(path: &Path) -> Option<&'static Format> {
    format_of_extension(path.extension()?.to_str()?)
}

/// The row of the format a file of `extension` is in, in any case: what an embedded file, stored under its extension,
/// is read by.
#[must_use]
pub fn format_of_extension(extension: &str) -> Option<&'static Format> {
    let extension = extension.to_ascii_lowercase();
    FORMATS.iter().find(|f| f.extensions.contains(&extension.as_str()))
}

/// THE FILE A FILE OF `format` IS WRITTEN UNDER when a person named it `path`: the name as typed where it ends in one
/// of the format's extensions, in any case (`part.STP` is a STEP file); otherwise the format's first extension added
/// after the whole name, whatever extension it held (`chosen` -> `chosen.qcad`, `chosen.step` -> `chosen.step.qcad`),
/// as the professional programs name a file typed without its extension; a name ending in a dot takes the extension
/// after that dot (`chosen.` -> `chosen.qcad`), and a path that names no file (a folder, `..`) is left for the writer
/// to refuse. Reported behaviour: a project saved under a
/// name typed without `.qcad` was written under the bare name, and the file was not known as a project after.
#[must_use]
pub fn named_for(path: &Path, format: FormatId) -> PathBuf {
    named_with(path, format.format().extensions)
}

/// The file a file whose extensions are `extensions` (the first the one written) is written under when a person named
/// it `path`, by the rule of [`named_for`]: the one naming of a file typed without its extension, for a format of the
/// table and for a file a workbench writes (a program of a controller).
#[must_use]
pub fn named_with(path: &Path, extensions: &[&str]) -> PathBuf {
    let Some(file) = path.file_name() else { return path.to_path_buf() };
    let dotted = file.as_encoded_bytes().ends_with(b".");
    let held = path.extension().and_then(|extension| extension.to_str()).is_some_and(|extension| {
        let extension = extension.to_ascii_lowercase();
        extensions.iter().any(|one| one.eq_ignore_ascii_case(&extension))
    });
    match extensions.first() {
        Some(first) if !held => {
            let mut name = path.as_os_str().to_owned();
            if !dotted {
                name.push(".");
            }
            name.push(first);
            PathBuf::from(name)
        }
        Some(_) | None => path.to_path_buf(),
    }
}

/// What a chooser is for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Choose {
    /// Open a document.
    OpenProject,
    /// Save a document under a name.
    SaveProject,
    /// Bring a file in.
    Import(Want),
    /// Write a file out.
    Export(ExportWhat),
}

/// What an import is for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Want {
    /// Anything the program reads into a document: solids, meshes, drawings.
    Anything,
    /// A component of an assembly: solids and meshes.
    Part,
}

/// What an export writes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ExportWhat {
    /// Bodies: exact and mesh formats.
    Bodies,
    /// The curves of a sketch.
    Drawing,
}

/// The formats a chooser offers, in the order of the table.
#[must_use]
pub fn choosable(choose: Choose) -> Vec<&'static Format> {
    FORMATS
        .iter()
        .filter(|f| match choose {
            Choose::OpenProject => f.reads == Some(Lands::Project),
            Choose::SaveProject => f.writes == Some(Writes::Project),
            Choose::Import(Want::Anything) => {
                matches!(f.reads, Some(Lands::Solid | Lands::Mesh | Lands::Drawing))
            }
            Choose::Import(Want::Part) => matches!(f.reads, Some(Lands::Solid | Lands::Mesh)),
            Choose::Export(ExportWhat::Bodies) => matches!(f.writes, Some(Writes::Exact | Writes::Mesh)),
            Choose::Export(ExportWhat::Drawing) => f.writes == Some(Writes::Drawing),
        })
        .collect()
}

impl TryFrom<FormatId> for ExactFormat {
    type Error = FileRefusal;

    /// The kernel's name of an exact format: the one conversion between the table and the kernel port.
    fn try_from(format: FormatId) -> Result<ExactFormat, FileRefusal> {
        match format {
            FormatId::Step => Ok(ExactFormat::Step),
            FormatId::Iges => Ok(ExactFormat::Iges),
            FormatId::Qcad
            | FormatId::Qpart
            | FormatId::Stl
            | FormatId::Obj
            | FormatId::Ply
            | FormatId::Glb
            | FormatId::ThreeMf
            | FormatId::Amf
            | FormatId::Dxf
            | FormatId::Svg => Err(FileRefusal::NotReadHere { format }),
        }
    }
}
