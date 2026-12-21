//! A FACING DOWN TO THE TOP OF A PART takes the whole top of the stock off down to the top of the part, from either
//! side the setup cuts from, as deep as a facing down to the top face of the same part; kept in a file it reads back
//! as it was, and a facing down to a face picked keeps its curves as they were always kept.
//!
//! Reported behaviour: a cylinder laid on its side could not be faced: it has no level face to pick.

#[expect(dead_code, reason = "each probe of the section takes what it needs of the shared parts")]
mod common;

use common::{chain, path_asked, places, set_up};
use qymcad_cam::{CurvesTaken, FaceRecord, FaceTo, OperationKind, SetupSide};
use qymcad_math::{Frame3, Point3, tol};
use qymcad_toolpath::RunKind;

/// The lowest and the highest a facing of `to` cuts at, in the world, from `side` of the part.
fn cut_levels(to: FaceTo, side: SetupSide) -> Vec<f64> {
    let held = set_up(1);
    let record = FaceRecord::of(to, &qymcad_cam::CamTool::fresh_end_mill());
    let path = path_asked(&held, side, &OperationKind::Face(record)).expect("a path");
    let levels: Vec<f64> = places(&path, RunKind::Cut).iter().map(|p| p.z).collect();
    assert!(!levels.is_empty(), "{side:?}: nothing cut");
    levels
}

#[test]
fn a_facing_down_to_the_top_of_a_part_cuts_as_deep_as_one_down_to_its_top_face() {
    let held = set_up(1);
    let part = held.parts[0];
    // the part is a box 10 mm on a side from the origin: its top face lies at 10
    let top = Frame3 { origin: Point3 { x: 0.0, y: 0.0, z: 10.0 }, ..Frame3::WORLD };
    let face = CurvesTaken { plane: top, ..chain(part, 4) };
    let deepest = |levels: &[f64]| levels.iter().copied().fold(f64::INFINITY, f64::min);
    let to_top = cut_levels(FaceTo::TopOf(part), SetupSide::Top);
    let to_face = cut_levels(FaceTo::Plane(face), SetupSide::Top);
    assert!((deepest(&to_top) - 10.0).abs() <= tol::WELD.mm, "down to the top at {}", deepest(&to_top));
    assert!((deepest(&to_top) - deepest(&to_face)).abs() <= tol::WELD.mm, "not as deep as down to the top face");
    // from below the part's top toward the spindle is its bottom, at 0
    let from_below = cut_levels(FaceTo::TopOf(part), SetupSide::Bottom);
    let highest = from_below.iter().copied().fold(f64::NEG_INFINITY, f64::max);
    assert!(highest.abs() <= tol::WELD.mm, "from below down to {highest}");
}

#[test]
fn a_facing_reads_back_as_it_was_kept_down_to_a_part_and_down_to_a_face() {
    let held = set_up(1);
    let mill = qymcad_cam::CamTool::fresh_end_mill();
    for to in [FaceTo::TopOf(held.parts[0]), FaceTo::Plane(chain(held.parts[0], 4))] {
        let record = FaceRecord::of(to, &mill);
        let kept = ron::to_string(&record).expect("written");
        let read: FaceRecord = ron::from_str(&kept).expect("read");
        assert_eq!(read, record, "{kept}");
        let plane = matches!(record.to, FaceTo::Plane(_));
        assert_eq!(kept.contains("curves:"), plane, "{kept}");
        assert_eq!(kept.contains("top_of:"), !plane, "{kept}");
    }
}
