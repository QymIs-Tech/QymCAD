//! The walls of a layer along a face, chosen in the box at the figure: straight, or normal to the face.

use qymcad_doc::{Extent, FeatureKind, LayerWalls};
use qymcad_harness::{Driver, ListChoice};

use super::faces::onto_a_sphere;
use super::{Aim, ChoiceKey, FeatureCode, ModeKey, Point3, code, key, last_kind, refusals};

/// The walls the last extrusion holds; `None` for one that does not run along a face.
fn walls_held(driver: &Driver) -> Option<LayerWalls> {
    let FeatureKind::Prism(prism) = last_kind(driver, FeatureCode::Prism)? else { return None };
    let Extent::AlongFace { walls, .. } = prism.extent else { return None };
    Some(walls)
}

/// THE WALLS OF A LAYER ARE CHOSEN FROM A LIST IN THE BOX: a cut 2 deep along a sphere, the list "Walls" in the box at
/// the figure and not on the command bar, shown for that extent alone, opening straight; normal to the face chosen and
/// applied, the extrusion holds it, and reopened shows it and gives it back to straight. Reported behaviour: the walls
/// of a pocket along a round ran straight down and never toward the centre of the round.
#[test]
fn the_walls_of_a_layer_are_chosen_from_a_list_in_the_box_and_kept() {
    let mut driver = onto_a_sphere("extent-layer-walls").driver;
    let mut faults = Vec::new();
    let straight = driver.say(key!("cmd-walls-straight"));
    let normal = driver.say(key!("cmd-walls-normal"));
    if driver.list_showing(&straight).is_some() {
        faults.push("the list stands for an extrusion by its length".to_owned());
    }
    let mode = |group, choice| qymcad_tool::ModeIs { group: ModeKey::of(group), choice: ChoiceKey::of(choice) };
    driver.set_mode(&mode(code!("extent"), code!("along-face"))).expect("along a face");
    driver.set_mode(&mode(code!("combine"), code!("cut"))).expect("a cut");
    driver.settle().expect("settled");
    driver.click_aim(&Aim::Face(Point3 { x: 0.0, y: -30.0, z: 40.0 })).expect("the sphere clicked");
    driver.settle().expect("settled");
    driver.type_field(&qymcad_tool::FieldKey::of(code!("length")), "2").expect("the depth typed");
    driver.settle().expect("settled");
    let list = driver.list_showing(&straight).expect("the list of the walls, straight at first");
    let bar = driver.harness().panel_laid("command_bar").expect("the command bar");
    if bar.contains(list.center()) {
        faults.push("the list stands on the command bar, not in the box".to_owned());
    }
    driver.choose_in_list(ListChoice { showing: &straight, choice: &normal }).expect("normal to the face chosen");
    driver.settle().expect("settled");
    driver.enter().expect("Enter");
    driver.settle().expect("settled");
    if walls_held(&driver) != Some(LayerWalls::NormalToFace) {
        faults.push(format!("applied: {:?} held, refused {:?}", walls_held(&driver), refusals(&driver)));
    }
    let node = driver.last_node(Some(FeatureCode::Prism)).expect("the cut");
    driver.open_row(node).expect("the cut reopened");
    driver.settle().expect("settled");
    if driver.list_showing(&normal).is_none() {
        faults.push("reopened, the list does not show the walls normal to the face".to_owned());
    } else {
        driver.choose_in_list(ListChoice { showing: &normal, choice: &straight }).expect("straight chosen");
        driver.settle().expect("settled");
        driver.enter().expect("Enter");
        driver.settle().expect("settled");
        if walls_held(&driver) != Some(LayerWalls::Straight) {
            faults.push(format!("changed: {:?} held, refused {:?}", walls_held(&driver), refusals(&driver)));
        }
    }
    driver.quit();
    assert!(faults.is_empty(), "{faults:#?}");
}
