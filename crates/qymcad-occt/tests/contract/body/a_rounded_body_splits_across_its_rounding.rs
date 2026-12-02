//! A ROUNDED BODY SPLITS ACROSS ITS ROUNDING: the ellipse where a plane cuts a cylinder, rounded, is split by planes
//! through the axis of the cylinder into two pieces whose volumes make the body. The free surface of the rounding meets
//! itself at the two ends of its parameters; split across it, one piece holds two faces on it meeting there, and the
//! merge of a monolith must leave them two. Reported behaviour: merged into one face that spans the other piece too,
//! the split was refused `ToleranceOverCeiling` at 0.1159 mm.

use std::f64::consts::PI;

use qymcad_kernel_port::{
    ChainReach, EdgeChoice, FilletAsk, FilletCorner, FilletRadius, Intent, PieceCount, SplitAsk, Work,
};
use qymcad_math::{Length, Plane, Point3, Vec3};

use super::a_rounding_by_a_chord_keeps_its_width_across_its_edge::{CHORD, CUT, ROUNDED, cut_cylinder, on_the_cut};
use crate::contract::fixture::{Ask, Kernel, Lands};

/// The rounded body split across.
const ACROSS: u64 = 9;

/// The ellipse of the cut rounded by `radius`, then split by the plane through the axis at each of eight turns: the
/// turns where the split was refused or its pieces do not make the body.
fn splits_refused(radius: &FilletRadius) -> Vec<String> {
    let mut k = Kernel::new();
    cut_cylinder(&mut k);
    let edge = k.edge(CUT, on_the_cut(PI / 2.0));
    let work = Work::Fillet(FilletAsk {
        spans: Vec::new(),
        partial: qymcad_kernel_port::FilletPartial::Whole,
        overflow: qymcad_kernel_port::BlendOverflow::KeepEdge,
        edges: EdgeChoice::Named { edges: vec![edge] },
        radius: radius.clone(),
        chain: ChainReach::Tangent,
        corner: FilletCorner::Ball,
        section: qymcad_kernel_port::FilletSection::Circular,
        turned: Vec::new(),
    });
    k.apply(Ask::on(Lands { body: ROUNDED, from: CUT }, work, Intent::ChangesFaces)).expect("the rounding");
    let whole = k.volume(ROUNDED);
    let mut refused = Vec::new();
    for step in 0..8 {
        let angle = (20.0 + 45.0 * f64::from(step)).to_radians();
        let normal = Vec3 { x: -angle.sin(), y: angle.cos(), z: 0.0 }.unit().expect("the normal");
        let split = Work::SplitBody(SplitAsk { plane: Plane { origin: Point3::ORIGIN, normal } });
        let intent = Intent::SplitsInto { pieces: PieceCount::of(2) };
        match k.apply(Ask::on(Lands { body: ACROSS, from: ROUNDED }, split, intent)) {
            Ok(_) if (k.volume(ACROSS) - whole).abs() < 1e-6 * whole => {}
            Ok(_) => refused.push(format!(
                "{radius:?} at {:.0} deg: {} of {whole} mm^3",
                angle.to_degrees(),
                k.volume(ACROSS)
            )),
            Err(refusal) => refused.push(format!("{radius:?} at {:.0} deg: {:?}", angle.to_degrees(), refusal.reason)),
        }
    }
    refused
}

/// ROUNDED R1, R2.83 AND BY A CHORD OF 4, the cut cylinder splits at eight turns round its axis, its pieces making the
/// body to a millionth.
#[test]
fn a_rounded_body_splits_across_its_rounding_at_every_turn() {
    let sizes = [
        FilletRadius::Constant { radius: Length::mm(1.0) },
        FilletRadius::Constant { radius: Length::mm(2.83) },
        FilletRadius::Chord { width: Length::mm(CHORD) },
    ];
    let refused: Vec<String> = sizes.iter().flat_map(splits_refused).collect();
    assert!(refused.is_empty(), "the rounded body did not split across its rounding:\n{}", refused.join("\n"));
}
