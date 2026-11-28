//! A ROUNDING BETWEEN TWO BOSSES driven through the window: the top front edge of the plate with bosses rounded R5,
//! kept on its edge and kept on its surface, applied by Enter as a person applies it.

use qymcad_doc::FeatureCode;
use qymcad_harness::Fixture;
use qymcad_math::Point3;
use qymcad_rebuild::NodeOutcome;
use qymcad_tool::{Aim, FieldKey, Lit, SwitchIs, SwitchKey, code};

use crate::part_view::outcome_of;
use crate::start;

/// The top front edge of the plate 60 x 40 x 10 between its bosses at (0, 0) and (60, 0).
const TOP_FRONT: Point3 = Point3 { x: 30.0, y: 0.0, z: 10.0 };
/// The volume of the plate with bosses, mm^3 (its fixture).
const PLATE: f64 = 34_053.096_5;

/// THE TOP FRONT EDGE BETWEEN TWO BOSSES ROUNDED R5 IS BUILT KEPT ON ITS EDGE AND KEPT ON ITS SURFACE: the fillet taken,
/// the edge clicked, "Keep surface" left off and ticked, 5 typed and Enter pressed - the node is built and the body
/// holds less than the plate. Reported behaviour: no preview and nothing built with "Keep surface" ticked on such a
/// part of the person's own.
#[test]
fn the_top_front_edge_between_two_bosses_rounded_r5_is_built_kept_on_its_edge_and_on_its_surface() {
    let mut faults = Vec::new();
    for kept in [Lit::Off, Lit::On] {
        let mut driver = start(&format!("bosses-r5-{kept:?}"));
        Fixture::PlateWithBosses.build(&mut driver).expect("the plate with bosses");
        let fillet = driver.tool("part", code!("fillet")).expect("the fillet");
        driver.take(&fillet).expect("the fillet taken");
        driver.click_aim(&Aim::Edge(TOP_FRONT)).expect("the top front edge clicked");
        driver.settle().expect("settled");
        let surface = SwitchIs { key: SwitchKey::of(code!("keep-surface")), is: kept };
        driver.set_switch(&surface).expect("keep surface set");
        driver.type_field(&FieldKey::of(code!("radius")), "5").expect("5 typed");
        driver.settle().expect("the trial answered");
        driver.enter().expect("Enter");
        driver.settle().expect("applied");
        let outcome = outcome_of(&mut driver, FeatureCode::Fillet);
        let volume = crate::volume(&mut driver);
        driver.quit();
        if !matches!(outcome, Some(NodeOutcome::Built)) || volume >= PLATE {
            faults.push(format!("keep surface {kept:?}: {outcome:?}, {volume} mm^3 of {PLATE}"));
        }
    }
    assert!(faults.is_empty(), "{faults:#?}");
}
