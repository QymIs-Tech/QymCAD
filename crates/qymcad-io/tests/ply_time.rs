//! A PLY of the size a scanner writes reads within its budget in the tier of time of a release build
//! ([`qymcad_math::work::measures_time`]), and in every run its reading time grows with its size, not with the
//! number of its colours: every face carries a colour of its own, the worst case of the colour rule (a colour per
//! triangle, the piece's colour the one most of them have). Reported behaviour: 60,000 faces each of its own colour
//! took minutes when the colours were looked up one against the other.
//!
//! A binary of its own: a time is measured, so no other check runs beside it.

use std::time::{Duration, Instant};

use qymcad_io::{FormatId, NoSideFiles, ReadLimits, read_mesh};

/// A binary PLY of a grid of `side` x `side` cells, two faces each, every face in a colour of its own.
fn scan(side: u32) -> Vec<u8> {
    let points = (side + 1) * (side + 1);
    let faces = 2 * side * side;
    let mut out = format!(
        "ply\nformat binary_little_endian 1.0\ncomment a scan\nelement vertex {points}\nproperty float x\n\
         property float y\nproperty float z\nelement face {faces}\nproperty list uchar int vertex_indices\n\
         property uchar red\nproperty uchar green\nproperty uchar blue\nend_header\n"
    )
    .into_bytes();
    for row in 0..=side {
        for col in 0..=side {
            let height = f32::from(u16::try_from((row * 7 + col * 3) % 11).expect("small")) * 0.1;
            for v in [
                f32::from(u16::try_from(col).expect("a small grid")),
                f32::from(u16::try_from(row).expect("a small grid")),
                height,
            ] {
                out.extend_from_slice(&v.to_le_bytes());
            }
        }
    }
    let mut colour = 0u32;
    for row in 0..side {
        for col in 0..side {
            let at = |r: u32, c: u32| r * (side + 1) + c;
            for corners in [
                [at(row, col), at(row, col + 1), at(row + 1, col + 1)],
                [at(row, col), at(row + 1, col + 1), at(row + 1, col)],
            ] {
                out.push(3);
                for k in corners {
                    out.extend_from_slice(&i32::try_from(k).expect("an index").to_le_bytes());
                }
                colour += 1;
                let [_, r, g, b] = colour.to_be_bytes();
                out.extend_from_slice(&[r, g, b]);
            }
        }
    }
    out
}

/// The time of one read of `bytes`, which must bring `faces` triangles of as many colours.
fn read_time(bytes: &[u8], faces: usize) -> Duration {
    let started = Instant::now();
    let tree = read_mesh(bytes, FormatId::Ply, &ReadLimits::STANDARD, &NoSideFiles).expect("the scan reads");
    let took = started.elapsed();
    let piece = tree.nodes().first().and_then(|n| match &n.content {
        qymcad_io::NodeContent::Piece(p) => Some(p),
        qymcad_io::NodeContent::Group | qymcad_io::NodeContent::Repeat { .. } => None,
    });
    let piece = piece.expect("one piece");
    assert_eq!(piece.mesh.triangles().len(), faces, "every face read");
    assert_eq!(piece.triangle_colours.len(), faces, "every face in its own colour");
    took
}

/// The budget of a scan of a million faces read by a check's build (no optimisation of the crate's own code): 3.4 s
/// measured on the machine of the checks (0.21 s for a sixteenth of it), the budget three times that for a machine
/// busy with other checks. A colour rule that compares colours one against the other takes hours at this size.
const BUDGET: Duration = Duration::from_secs(10);

#[test]
fn a_scan_of_a_million_faces_each_of_its_own_colour_reads_within_its_budget_and_in_linear_time() {
    // 708 x 708 cells: 1,002,528 faces
    let big = scan(708);
    let small = scan(177);
    let small_took = read_time(&small, 2 * 177 * 177);
    let big_took = read_time(&big, 2 * 708 * 708);
    assert!(
        !qymcad_math::work::measures_time() || big_took <= BUDGET,
        "a scan of a million faces took {big_took:?}, the budget is {BUDGET:?}"
    );
    // sixteen times the faces: linear time takes about sixteen times as long (16.5 measured), a square law 256 times
    let ratio = big_took.as_secs_f64() / small_took.as_secs_f64().max(1e-6);
    assert!(ratio < 48.0, "sixteen times the faces took {ratio:.1} times as long ({small_took:?} -> {big_took:?})");
}
