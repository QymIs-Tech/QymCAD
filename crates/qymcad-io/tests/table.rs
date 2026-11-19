//! The format table: one row per format, every extension found in any case and owned by one row, `.ron` owned by
//! none, every chooser reading the table, and the one conversion to the kernel's exact formats.

use std::path::Path;

use qymcad_io::{Choose, ExportWhat, FORMATS, FileRefusal, FormatId, Lands, Want, Writes, choosable, format_of};
use qymcad_kernel_port::ExactFormat;

#[test]
fn every_extension_of_every_row_finds_its_row_in_any_case_and_no_other() {
    let mut failures = Vec::new();
    for format in &FORMATS {
        if format.id.format() != format {
            failures.push(format!("{:?}: its row is another's", format.id));
        }
        if format.extensions.is_empty() {
            failures.push(format!("{:?}: no extension", format.id));
        }
        for extension in format.extensions {
            for written in [(*extension).to_owned(), extension.to_uppercase()] {
                let path = format!("folder/part.{written}");
                if format_of(Path::new(&path)).map(|f| f.id) != Some(format.id) {
                    failures.push(format!("{path}: not found as {:?}", format.id));
                }
            }
            let owners = FORMATS.iter().filter(|f| f.extensions.contains(extension)).count();
            if owners != 1 {
                failures.push(format!(".{extension}: owned by {owners} rows"));
            }
        }
    }
    // a compressed drawing is opened as the SVG it is (the released door answered `.svgz` "unknown kind of file",
    // though its reader read the same bytes in a `.svg`)
    if format_of(Path::new("drawing.svgz")).map(|f| f.id) != Some(FormatId::Svg) {
        failures.push("drawing.svgz: not opened as SVG".to_owned());
    }
    for path in ["project.ron", "notes.txt", "noextension"] {
        if format_of(Path::new(path)).is_some() {
            failures.push(format!("{path}: found a format"));
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

#[test]
fn every_chooser_offers_exactly_the_rows_that_read_or_write_what_it_asks() {
    let ids = |choose: Choose| choosable(choose).into_iter().map(|f| f.id).collect::<Vec<_>>();
    assert_eq!(ids(Choose::OpenProject), vec![FormatId::Qcad]);
    assert_eq!(ids(Choose::SaveProject), vec![FormatId::Qcad]);
    let solids_and_meshes: Vec<FormatId> =
        FORMATS.iter().filter(|f| matches!(f.reads, Some(Lands::Solid | Lands::Mesh))).map(|f| f.id).collect();
    assert_eq!(ids(Choose::Import(Want::Part)), solids_and_meshes);
    let anything: Vec<FormatId> = FORMATS
        .iter()
        .filter(|f| matches!(f.reads, Some(Lands::Solid | Lands::Mesh | Lands::Drawing)))
        .map(|f| f.id)
        .collect();
    assert_eq!(ids(Choose::Import(Want::Anything)), anything);
    assert_eq!(
        ids(Choose::Export(ExportWhat::Bodies)),
        vec![
            FormatId::Step,
            FormatId::Iges,
            FormatId::Stl,
            FormatId::Obj,
            FormatId::Ply,
            FormatId::Glb,
            FormatId::ThreeMf,
            FormatId::Amf
        ]
    );
    assert_eq!(ids(Choose::Export(ExportWhat::Drawing)), vec![FormatId::Dxf, FormatId::Svg]);
    assert!(FORMATS.iter().all(|f| f.reads.is_some() || f.writes.is_some()));
    assert_eq!(FORMATS.iter().filter(|f| f.writes == Some(Writes::Project)).count(), 1);
}

#[test]
fn only_step_and_iges_convert_to_the_kernels_exact_formats() {
    for format in &FORMATS {
        let converted = ExactFormat::try_from(format.id);
        let want = match format.id {
            FormatId::Step => Ok(ExactFormat::Step),
            FormatId::Iges => Ok(ExactFormat::Iges),
            other @ (FormatId::Qcad
            | FormatId::Qpart
            | FormatId::Stl
            | FormatId::Obj
            | FormatId::Ply
            | FormatId::Glb
            | FormatId::ThreeMf
            | FormatId::Amf
            | FormatId::Dxf
            | FormatId::Svg) => Err(FileRefusal::NotReadHere { format: other }),
        };
        assert_eq!(converted, want, "{:?}", format.id);
    }
}
