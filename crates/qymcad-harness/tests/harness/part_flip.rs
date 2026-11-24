//! AN EDGE OF A CHAMFER FLIPPED IN THE WINDOW: the chamfer of two distances on the top front edge of the block, "Flip
//! an edge" pressed and the edge clicked - the edge stays picked, lies among the edges flipped, and both legs take
//! what is typed at it; clicked again it lies as asked once more; and the edge let go from the chamfer after it was
//! flipped takes its flip with it.

use qymcad_harness::{Driver, Fixture};
use qymcad_math::Point3;
use qymcad_tool::{Aim, ChoiceKey, FieldKey, Lit, ModeIs, ModeKey, PressKey, SlotKey, SwitchIs, SwitchKey, code};

use crate::part_dress::choose;
use crate::start;

/// The top front edge of the block 40 x 30 x 10.
const TOP_FRONT: Point3 = Point3 { x: 20.0, y: 0.0, z: 10.0 };

/// A row: the clicks after the edge is picked, the edges picked and flipped after them.
struct Row {
    what: &'static str,
    clicks: Vec<Aim>,
    picked: usize,
    flipped: usize,
}

/// What the tool holds after the clicks: the edges picked and the edges flipped.
#[derive(Debug, PartialEq)]
struct Held {
    picked: usize,
    flipped: usize,
}

/// The button "Flip an edge".
fn flip() -> Aim {
    Aim::Press(PressKey::of(code!("turn-edge")))
}

/// The chamfer taken on the block, two distances chosen, not along tangent edges, one size, its edge picked.
fn chamfer_picked(name: &str) -> Driver {
    let mut driver = start(name);
    Fixture::Block.build(&mut driver).expect("the block");
    let chamfer = driver.tool("part", code!("chamfer")).expect("the chamfer");
    driver.take(&chamfer).expect("taken");
    choose(&mut driver, &ModeIs { group: ModeKey::of(code!("size")), choice: ChoiceKey::of(code!("two-distances")) });
    for switch in [code!("tangent"), code!("size-per-edge")] {
        driver.set_switch(&SwitchIs { key: SwitchKey::of(switch), is: Lit::Off }).expect("the switch set");
    }
    driver.click_aim(&Aim::Edge(TOP_FRONT)).expect("the edge");
    driver
}

#[test]
fn an_edge_of_a_chamfer_flipped_stays_picked_with_its_legs_and_goes_unflipped_when_clicked_again_or_let_go() {
    let edge = || Aim::Edge(TOP_FRONT);
    let rows = [
        Row { what: "flipped", clicks: vec![flip(), edge()], picked: 1, flipped: 1 },
        Row { what: "flipped and clicked again", clicks: vec![flip(), edge(), edge()], picked: 1, flipped: 0 },
        Row { what: "flipped, then let go", clicks: vec![flip(), edge(), flip(), edge()], picked: 0, flipped: 0 },
    ];
    let edges = SlotKey::of(code!("edges"));
    let turned = SlotKey::of(code!("turned-edges"));
    let mut faults = Vec::new();
    for (at, row) in rows.iter().enumerate() {
        let mut driver = chamfer_picked(&format!("chamfer-flip-{at}"));
        for click in &row.clicks {
            driver.click_aim(click).expect("clicked");
        }
        driver.settle().expect("settled");
        if row.picked > 0 {
            let typed = driver
                .type_field(&FieldKey::of(code!("leg")), "1")
                .and_then(|()| driver.type_field(&FieldKey::of(code!("leg2")), "2"));
            if let Err(fault) = typed {
                faults.push(format!("{}: the legs not typed, {fault:?}", row.what));
            }
        }
        let got = driver
            .harness()
            .held(|held| Held { picked: held.state.values(&edges).len(), flipped: held.state.values(&turned).len() });
        if got != Some(Held { picked: row.picked, flipped: row.flipped }) {
            faults.push(format!("{}: {got:?}", row.what));
        }
        driver.quit();
    }
    assert!(faults.is_empty(), "{faults:#?}");
}
