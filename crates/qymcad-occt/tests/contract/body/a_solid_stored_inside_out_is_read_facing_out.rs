//! A SOLID STORED INSIDE OUT IS READ FACING OUT: a block of 10 whose shell faces in, stored in a blob of the released
//! kernel (`tests/data/inside_out_block.qymb`, written by `tests/data/gen_inside_out_block.cpp`), reads as the block
//! of 1000 mm^3 - the check of a body passes it either way, its volume -1000 - and a block of 10 cut from its corner at
//! (5, 5, 5) leaves 875, where on the inside-out block the cut left -1875, the volume of the union.

use qymcad_kernel_port::{BodyBlob, BodyKey, Combine, Intent, ReleasedBodies, ShapeBytes};
use qymcad_math::Point3;

use crate::contract::fixture::{Ask, Kernel, Lands};

/// The stored block.
const STORED: u64 = 1;
/// The cut.
const OUT: u64 = 2;

#[test]
fn a_solid_stored_inside_out_reads_facing_out_and_a_cut_takes_off_what_it_cuts() {
    let bytes = include_bytes!("../../data/inside_out_block.qymb").to_vec();
    let body = BodyKey::from_bits(STORED);
    let released = ReleasedBodies { blobs: vec![BodyBlob { body, shape: ShapeBytes::new(bytes) }], names: Vec::new() };
    let mut k = Kernel::new();
    k.session().load_released(&released).expect("the stored block reads");
    let read = k.volume(STORED);
    let tool = crate::contract::fixture::block_work(10.0, Point3 { x: 5.0, y: 5.0, z: 5.0 }, Combine::Cut);
    let cut =
        k.apply(Ask::on(Lands { body: OUT, from: STORED }, tool, Intent::RemovesVolumeInside)).map(|_| k.volume(OUT));
    assert!(
        (read - 1000.0).abs() < 1e-6 && cut.as_ref().is_ok_and(|v| (v - 875.0).abs() < 1e-6),
        "the stored block read {read} mm^3, cut {cut:?}"
    );
}
