//! THE TABLE OF FORMATS IS WHOLE AND UNAMBIGUOUS, the cases `table.rs` leaves out: an extension found in a path whose
//! folders hold dots too, names of files the program does not read (a foreign drawing, a foreign solid, a zipped STEP,
//! a dot file named like an extension) taken for no format, every variant of `FormatId` standing in the table once,
//! what a file becomes following from its format, and the import chooser listing the formats in the released order.

use std::path::Path;

use qymcad_io::{Choose, FORMATS, FormatId, Lands, Want, choosable, format_of};

/// A name of a file and the format it must be taken for; `None` for a file the program does not read.
struct Taken {
    path: &'static str,
    format: Option<FormatId>,
}

#[test]
fn a_file_is_taken_for_its_format_by_its_last_extension_alone() {
    let rows = [
        Taken { path: "/some/dir.v2/part.step", format: Some(FormatId::Step) },
        Taken { path: "/some/dir.stl/part.obj", format: Some(FormatId::Obj) },
        Taken { path: "PART.STP", format: Some(FormatId::Step) },
        Taken { path: "Part.Igs", format: Some(FormatId::Iges) },
        Taken { path: "drawing.cdw", format: None },
        Taken { path: "model.x_t", format: None },
        Taken { path: "archive.step.zip", format: None },
        Taken { path: "readme", format: None },
        // a dot file has a name and no extension
        Taken { path: ".stl", format: None },
        Taken { path: "folder/.step", format: None },
    ];
    let mut failures = Vec::new();
    for Taken { path, format } in rows {
        let got = format_of(Path::new(path)).map(|f| f.id);
        if got != format {
            failures.push(format!("{path}: taken for {got:?}, not {format:?}"));
        }
    }
    // every extension of every row, in a folder whose name holds another row's extension
    for f in &FORMATS {
        for extension in f.extensions {
            if *extension != extension.to_ascii_lowercase() {
                failures.push(format!("{:?}: the table keeps .{extension} not in lower case", f.id));
            }
            let path = format!("/some/dir.v2.stl/part.{extension}");
            if format_of(Path::new(&path)).map(|r| r.id) != Some(f.id) {
                failures.push(format!("{path}: not taken for {:?}", f.id));
            }
        }
    }
    assert!(failures.is_empty(), "{} failures:\n{}", failures.len(), failures.join("\n"));
}

/// The place of every variant in the table. The match has no wildcard: a variant added without a place here stops
/// this file compiling, and the count then asks for its row.
fn place(id: FormatId) -> usize {
    match id {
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
    }
}

/// A format and what a file of it becomes once read.
struct Becomes {
    id: FormatId,
    lands: Lands,
}

#[test]
fn every_format_stands_in_the_table_once_and_what_a_file_becomes_follows_from_it() {
    let mut failures = Vec::new();
    let mut places: Vec<usize> = FORMATS.iter().map(|f| place(f.id)).collect();
    places.sort_unstable();
    if places != (0..FORMATS.len()).collect::<Vec<_>>() || FORMATS.len() != 12 {
        failures.push(format!("the table holds a format twice or misses one: places {places:?}"));
    }
    // exact geometry is a solid, triangles a mesh, curves a drawing
    for Becomes { id, lands } in [
        Becomes { id: FormatId::Qcad, lands: Lands::Project },
        Becomes { id: FormatId::Qpart, lands: Lands::Part },
        Becomes { id: FormatId::Step, lands: Lands::Solid },
        Becomes { id: FormatId::Iges, lands: Lands::Solid },
        Becomes { id: FormatId::Stl, lands: Lands::Mesh },
        Becomes { id: FormatId::Obj, lands: Lands::Mesh },
        Becomes { id: FormatId::Ply, lands: Lands::Mesh },
        Becomes { id: FormatId::Glb, lands: Lands::Mesh },
        Becomes { id: FormatId::ThreeMf, lands: Lands::Mesh },
        Becomes { id: FormatId::Amf, lands: Lands::Mesh },
        Becomes { id: FormatId::Dxf, lands: Lands::Drawing },
        Becomes { id: FormatId::Svg, lands: Lands::Drawing },
    ] {
        if id.format().reads != Some(lands) {
            failures.push(format!("{id:?}: becomes {:?}, not {lands:?}", id.format().reads));
        }
    }
    // the one import door lists the formats it opens in the order the released door named them
    let names: Vec<&str> = choosable(Choose::Import(Want::Anything)).iter().map(|f| f.name).collect();
    if names.join(", ") != "STEP, IGES, STL, OBJ, PLY, glTF, 3MF, AMF, DXF, SVG" {
        failures.push(format!("the import door lists {names:?}"));
    }
    assert!(failures.is_empty(), "{} failures:\n{}", failures.len(), failures.join("\n"));
}
