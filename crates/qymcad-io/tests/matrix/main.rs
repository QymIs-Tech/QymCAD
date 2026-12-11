//! The io matrix: every row of the format table x {round trip of a fixture, damaged inputs} -> the exact result or
//! the exact refusal. A row of the table that no check reaches is itself a failure, so a format added to the table
//! without its checks does not pass.

mod bounds;
mod bundle_files;
mod bundle_rows;
mod drawing;
mod drawing_writers;
mod foreign;
mod generate;
mod generated;
mod generated_drawing;
mod mesh;
mod mesh_trees_written;
mod names;
mod section_files;

use qymcad_io::{
    FORMATS, FileRefusal, Format, FormatId, Lands, NoSideFiles, ReadLimits, Writes, read_drawing, read_mesh,
};
use qymcad_io::{write_drawing, write_mesh};
use qymcad_kernel_port::ExactFormat;

/// How a file is damaged in a row of the damage table.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Damaged {
    /// A number that is NaN.
    NotANumber,
    /// An index past the items, negative or not whole.
    IndexOutOfRange,
    /// Nesting past the limit of the format.
    DeepNesting,
    /// Placements past the budget of a read.
    FanOut,
    /// Nothing to read.
    Empty,
    /// A side file named outside the folder.
    SideFileOutside,
}

/// The damages every reader of a format meets in the table.
fn needed(format: FormatId) -> Vec<Damaged> {
    use Damaged::{DeepNesting, Empty, FanOut, IndexOutOfRange, NotANumber, SideFileOutside};
    match format {
        FormatId::Stl => vec![NotANumber, Empty],
        FormatId::Obj | FormatId::Ply => vec![NotANumber, IndexOutOfRange, Empty],
        FormatId::Glb => vec![NotANumber, IndexOutOfRange, DeepNesting, FanOut, Empty, SideFileOutside],
        FormatId::ThreeMf | FormatId::Amf => vec![NotANumber, IndexOutOfRange, DeepNesting, Empty],
        FormatId::Dxf | FormatId::Iges => vec![NotANumber, DeepNesting, FanOut, Empty],
        FormatId::Svg => vec![NotANumber, DeepNesting, Empty],
        FormatId::Qcad | FormatId::Qpart => vec![Empty],
        FormatId::Step => Vec::new(),
    }
}

/// What a damaged read must give.
pub(crate) enum Expect {
    /// This refusal, exactly.
    Refused(FileRefusal),
    /// A drawing of this many curves, with this left out.
    Curves { count: usize, left_out: Vec<qymcad_io::LeftOutCount> },
}

/// One row of the damage table.
pub(crate) struct Damage {
    pub(crate) format: FormatId,
    pub(crate) damaged: Damaged,
    pub(crate) bytes: Vec<u8>,
    pub(crate) limits: ReadLimits,
    pub(crate) expect: Expect,
}

/// What a drawing read gave, as the damage table compares it.
#[derive(Debug)]
struct DrawingSeen {
    count: usize,
    left_out: Vec<qymcad_io::LeftOutCount>,
}

/// The read of a damaged file against what it must give.
fn check_damage(row: &Damage) -> Option<String> {
    let lands = row.format.format().reads;
    let what = format!("{:?} {:?}", row.format, row.damaged);
    let got = match lands {
        Some(Lands::Mesh) => read_mesh(&row.bytes, row.format, &row.limits, &NoSideFiles).map(|_| None),
        Some(Lands::Drawing | Lands::Solid) => read_drawing(&row.bytes, row.format, &row.limits)
            .map(|d| Some(DrawingSeen { count: d.curves.len(), left_out: d.left_out })),
        Some(Lands::Project | Lands::Part) => qymcad_io::read_bundle(&row.bytes, &row.limits).map(|_| None),
        None => return Some(format!("{what}: the format reads nothing")),
    };
    match (&row.expect, got) {
        (Expect::Refused(want), Err(refusal)) if *want == refusal => None,
        (Expect::Curves { count, left_out }, Ok(Some(seen))) if seen.count == *count && seen.left_out == *left_out => {
            None
        }
        (Expect::Refused(want), other) => Some(format!("{what}: wanted {want:?}, got {other:?}")),
        (Expect::Curves { count, left_out }, other) => {
            Some(format!("{what}: wanted {count} curves leaving out {left_out:?}, got {other:?}"))
        }
    }
}

/// The checks of a format that reads and writes nothing here: exact formats go to the kernel.
fn check_exact(format: &Format) -> Vec<String> {
    let mut failures = Vec::new();
    let id = format.id;
    if ExactFormat::try_from(id).is_err() {
        failures.push(format!("{id:?}: no exact format of the kernel"));
    }
    let not_read = FileRefusal::NotReadHere { format: id };
    if read_mesh(b"", id, &ReadLimits::STANDARD, &NoSideFiles).err() != Some(not_read.clone()) {
        failures.push(format!("{id:?}: the mesh door does not send it to the kernel"));
    }
    let tree = mesh::fixture_tree();
    if write_mesh(&tree, id).err() != Some(FileRefusal::NotWrittenHere { format: id }) {
        failures.push(format!("{id:?}: the mesh writer does not send it to the kernel"));
    }
    if id == FormatId::Step && read_drawing(b"", id, &ReadLimits::STANDARD).err() != Some(not_read) {
        failures.push(format!("{id:?}: the drawing door reads it"));
    }
    if write_drawing(&drawing::fixture_curves(), id).err() != Some(FileRefusal::NotWrittenHere { format: id }) {
        failures.push(format!("{id:?}: the drawing writer writes it"));
    }
    failures
}

#[test]
fn every_format_row_round_trips_its_fixture_and_refuses_every_damage_exactly() {
    let mut failures = Vec::new();
    let damages: Vec<Damage> =
        mesh::damages().into_iter().chain(drawing::damages()).chain(bundle_rows::damages()).collect();
    for format in &FORMATS {
        let id = format.id;
        if id.format().id != id {
            failures.push(format!("{id:?}: the row of the format is another's"));
        }
        let round = match (format.reads, format.writes) {
            (Some(Lands::Mesh), Some(Writes::Mesh)) => mesh::round_trip(format),
            (Some(Lands::Drawing), Some(Writes::Drawing)) => drawing::round_trip(id),
            (Some(Lands::Project), Some(Writes::Project)) | (Some(Lands::Part), Some(Writes::Part)) => {
                bundle_rows::round_trip(id)
            }
            (Some(Lands::Solid), Some(Writes::Exact)) => {
                let mut exact = check_exact(format);
                if id == FormatId::Iges {
                    exact.extend(drawing::iges_fixture());
                }
                exact
            }
            (reads, writes) => vec![format!("{id:?}: no check for a format reading {reads:?} and writing {writes:?}")],
        };
        failures.extend(round);
        for damaged in needed(id) {
            if !damages.iter().any(|d| d.format == id && d.damaged == damaged) {
                failures.push(format!("{id:?}: no damage row for {damaged:?}"));
            }
        }
    }
    failures.extend(damages.iter().filter_map(check_damage));
    assert!(failures.is_empty(), "{} failures:\n{}", failures.len(), failures.join("\n"));
}

/// Base64 for a data URI.
pub(crate) fn base64(bytes: &[u8]) -> String {
    const ALPHABET: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::new();
    for chunk in bytes.chunks(3) {
        let mut n = 0u32;
        for (k, b) in chunk.iter().enumerate() {
            n |= u32::from(*b) << (16 - 8 * k);
        }
        for k in 0..=chunk.len() {
            let six = usize::try_from((n >> (18 - 6 * k)) & 63).expect("six bits");
            out.push(char::from(ALPHABET[six]));
        }
        for _ in chunk.len()..3 {
            out.push('=');
        }
    }
    out
}
