//! A BLEND REACHES AS ITS SWITCH "ALONG TANGENT EDGES" SAYS, driven through the window: on the block 40 x 30 x 10 whose
//! two front upright edges are rounded R3, the top's front line, the arcs at its ends and the side lines after them are
//! one tangent chain. The front line picked with the switch ticked lays a blend reaching along the chain and takes it
//! all; unticked, a blend of the line only, which takes off its section along the 34 mm of the line and not the chain.

use qymcad_doc::{AnyId, EdgeReach, FeatureCode, FeatureKind};
use qymcad_harness::{Driver, Fixture};
use qymcad_math::Point3;
use qymcad_tool::{Aim, Code, FieldKey, Lit, SwitchIs, SwitchKey, code};

use crate::{start, volume};

/// The middles of the two front upright edges of the block: the ones the view shows, a click on a back one landing on
/// the face before it.
const UPRIGHTS: [Point3; 2] = [Point3 { x: 0.0, y: 0.0, z: 5.0 }, Point3 { x: 40.0, y: 0.0, z: 5.0 }];
/// The middle of the top front line once the uprights are rounded.
const TOP_FRONT: Point3 = Point3 { x: 20.0, y: 0.0, z: 10.0 };
/// The length of that line between the roundings of the uprights, mm.
const LINE: f64 = 34.0;

/// A blend of the top tried: its tool, its size field and the section it takes off a straight edge, mm^2.
struct Form {
    tool: Code,
    size: Code,
    section: f64,
}

/// The block with its front uprights rounded R3, through the fillet tool.
pub(crate) fn posts(driver: &mut Driver) {
    Fixture::Block.build(driver).expect("the block");
    let fillet = driver.tool("part", code!("fillet")).expect("the fillet");
    driver.take(&fillet).expect("taken");
    for at in UPRIGHTS {
        driver.click_aim(&Aim::Edge(at)).expect("an upright clicked");
    }
    driver.type_field(&FieldKey::of(code!("radius")), "3").expect("the radius");
    driver.settle().expect("the trial answered");
    driver.enter().expect("Enter");
    driver.settle().expect("the posts rounded");
}

/// The reach the last node of `code` was laid with.
fn reach(driver: &Driver, code: FeatureCode) -> Option<EdgeReach> {
    let AnyId::Node(node) = driver.last_node(Some(code)).ok()? else { return None };
    driver
        .harness()
        .read(|read| match read.doc().node(node).map(|n| &n.kind) {
            Some(FeatureKind::Fillet(fillet)) => Some(fillet.reach),
            Some(FeatureKind::Chamfer(chamfer)) => Some(chamfer.reach),
            _ => None,
        })
        .flatten()
}

#[test]
fn a_blend_of_a_line_of_a_tangent_chain_reaches_along_the_chain_ticked_and_takes_the_line_only_unticked() {
    let forms = [
        Form { tool: code!("fillet"), size: code!("radius"), section: 1.0 - std::f64::consts::PI / 4.0 },
        Form { tool: code!("chamfer"), size: code!("leg"), section: 0.5 },
    ];
    let mut faults = Vec::new();
    for form in &forms {
        let mut taken = Vec::new();
        for lit in [Lit::On, Lit::Off] {
            let mut driver = start("dress-reach");
            posts(&mut driver);
            let before = volume(&mut driver);
            driver.clear_selection().expect("the uprights let go");
            let tool = driver.tool("part", form.tool.clone()).expect("the blend");
            driver.take(&tool).expect("taken");
            driver.set_switch(&SwitchIs { key: SwitchKey::of(code!("tangent")), is: lit }).expect("the switch");
            driver.click_aim(&Aim::Edge(TOP_FRONT)).expect("the top front line clicked");
            driver.type_field(&FieldKey::of(form.size.clone()), "1").expect("the size");
            driver.settle().expect("the trial answered");
            driver.enter().expect("Enter");
            driver.settle().expect("the blend built");
            let code = if form.tool == code!("fillet") { FeatureCode::Fillet } else { FeatureCode::Chamfer };
            let want = match lit {
                Lit::On => EdgeReach::TangentChain,
                Lit::Off => EdgeReach::PickedOnly,
            };
            let laid = reach(&driver, code);
            if laid != Some(want) {
                faults.push(format!("{} {lit:?}: laid {laid:?}, wanted {want:?}", form.tool.as_str()));
            }
            taken.push(before - volume(&mut driver));
            driver.quit();
        }
        let line = form.section * LINE;
        if let [chain, alone] = taken[..]
            && (alone < 0.8 * line || alone > 0.5 * chain)
        {
            let tool = form.tool.as_str();
            faults.push(format!(
                "{tool}: the line alone took {alone} mm^3 (its section along it {line}), the chain {chain}"
            ));
        }
    }
    assert!(faults.is_empty(), "{faults:#?}");
}
