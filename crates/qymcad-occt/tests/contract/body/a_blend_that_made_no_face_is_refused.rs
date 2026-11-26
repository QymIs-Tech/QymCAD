//! A BLEND THAT MADE NO FACE IS REFUSED: every edge of a cube of 10 rounded or bevelled at sizes about half its side
//! lands with faces of the blend and less volume - below half its side always - or is refused past it; the cube as it
//! was never lands as a blend.

use qymcad_kernel_port::{EdgeChoice, Intent};
use qymcad_math::{Point3, Vec3};

use crate::contract::cross_shapes::{chamfer, fillet};
use crate::contract::fixture::{Ask, Kernel, Lands, block_at};

/// The cube.
const CUBE: u64 = 1;
/// The blend.
const OUT: u64 = 2;
/// The side of the cube, mm.
const SIDE: f64 = 10.0;
/// The faces of the cube.
const CUBE_FACES: usize = 6;
/// The sizes of the table: below half the side, a hair past it and well past it, mm.
const SIZES: [f64; 5] = [4.9, 5.001, 5.1, 6.0, 8.0];

/// The two forms of a blend.
#[derive(Clone, Copy, Debug)]
enum Form {
    Rounding,
    Bevel,
}

#[test]
fn every_edge_of_a_cube_blended_about_half_its_side_lands_changed_or_is_refused() {
    for form in [Form::Rounding, Form::Bevel] {
        for size in SIZES {
            let mut k = Kernel::new();
            let cube =
                block_at(Vec3 { x: SIDE, y: SIDE, z: SIDE }, Point3::ORIGIN, qymcad_kernel_port::Combine::NewBody);
            k.apply(Ask::new_body(CUBE, cube)).expect("the cube");
            let edges = EdgeChoice::Named { edges: k.edges(CUBE).into_iter().map(|e| e.edge.name).collect() };
            let work = match form {
                Form::Rounding => fillet(edges, size),
                Form::Bevel => chamfer(edges, size),
            };
            if k.apply(Ask::on(Lands { body: OUT, from: CUBE }, work, Intent::ChangesFaces)).is_err() {
                // below half the side the faces hold the blend: it lands, a guard refusing every blend is no guard
                assert!(size > SIDE / 2.0, "{form:?} {size} of every edge of a cube of {SIDE} is refused");
                continue;
            }
            let faces = k.faces(OUT).len();
            let volume = k.volume(OUT);
            assert!(
                faces > CUBE_FACES && volume < SIDE * SIDE * SIDE - 1.0,
                "{form:?} {size} of every edge of a cube of {SIDE} landed with {faces} faces and {volume} mm^3: \
                 the cube as it was, not a blend"
            );
        }
    }
}
