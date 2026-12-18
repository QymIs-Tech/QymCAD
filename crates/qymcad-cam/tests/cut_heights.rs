//! A DEPTH TYPED FROM THE TOP OF THE STOCK IS KEPT AGAINST THE CHAIN: for a part cut from its top and from its bottom,
//! under any margins and any depth, the height kept reads back as the depth asked, and under any other margins it
//! stands at the same height of the part; the depth down to the chain is the chain itself.

#[expect(dead_code, reason = "each probe of the section takes what it needs of the shared parts")]
mod common;

use common::{brought, chain, span};
use proptest::prelude::*;
use qymcad_cam::{
    CamOp, CamSection, HeightAt, HeightFrom, Margins, MarginsAsked, PartCopyId, RecordOp, Setup, SetupAsk, SetupSide,
    Stock, apply,
};
use qymcad_math::{Length, Point3, Vec3, tol};

/// The margins over the part, mm.
fn margins() -> impl Strategy<Value = Margins> {
    (0.0..20.0f64, 0.0..20.0f64).prop_map(|(side, top)| {
        Margins::new(MarginsAsked { side: Length::mm(side), top: Length::mm(top), bottom: Length::mm(0.0) })
            .expect("margins")
    })
}

/// The section with the part `part` set up under `margins`, cut from `side`.
fn set_up(section: &CamSection, part: PartCopyId, side: SetupSide, margins: Margins) -> CamSection {
    let setup = Setup { side, stock: Stock::AroundParts(margins), ..Setup::of(vec![part]) };
    apply(section, &CamOp::Record(RecordOp::AddSetup(Box::new(SetupAsk::plain(setup))))).expect("a setup").section
}

/// The height of the part, in the world, `height` of a cut along its top stands at in the one setup of `section`.
fn in_the_part(section: &CamSection, part: PartCopyId, height: HeightAt) -> f64 {
    let entry = section.setups().next().expect("the setup");
    let refs = section.height_refs(entry.id, &chain(part, 4)).expect("what the heights are measured from");
    let laid = section.measured(entry.setup).expect("the setup measured");
    laid.frame.point(Point3 { x: 0.0, y: 0.0, z: refs.level(height) }).z
}

proptest! {
    #[test]
    fn a_depth_typed_stays_at_its_height_of_the_part_whatever_the_margins(
        side in prop_oneof![Just(SetupSide::Top), Just(SetupSide::Bottom)],
        was in margins(),
        now in margins(),
        depth in 0.0..60.0f64,
    ) {
        let held = brought(&[span(Point3::ORIGIN, Vec3 { x: 20.0, y: 20.0, z: 10.0 })]);
        let part = held.parts[0];
        let before = set_up(&held.section, part, side, was);
        let after = set_up(&held.section, part, side, now);
        let refs = |section: &CamSection| {
            let id = section.setups().next().expect("the setup").id;
            section.height_refs(id, &chain(part, 4)).expect("what the heights are measured from")
        };
        let kept = refs(&before).at_depth(Length::mm(depth));
        prop_assert!((refs(&before).depth(kept).mm - depth).abs() <= tol::SAME_POINT.mm, "{depth} reads back {kept:?}");
        let moved = in_the_part(&after, part, kept) - in_the_part(&before, part, kept);
        prop_assert!(moved.abs() <= tol::SAME_POINT.mm, "other margins move it by {moved}");
        let chain_itself = HeightAt { from: HeightFrom::Chain, offset: Length::mm(0.0) };
        let down = refs(&before).depth(chain_itself);
        prop_assert_eq!(refs(&before).at_depth(down), chain_itself);
    }
}
