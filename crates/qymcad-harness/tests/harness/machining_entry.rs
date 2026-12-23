//! HOW THE CUTTER GETS IN AND OUT, from the click: what is chosen and typed in the section "Entry and exit" of the box
//! of a contour, a pocket, a slot and a facing - its run past the edge and its way between levels - is kept in the
//! record and stands in the box again when the operation is reopened; the place a contour begins at is clicked on its
//! part and its path begins there.

use qymcad_cam::{ContourRecord, OpEntry, OpLead, OpLeads, PocketRecord};
use qymcad_harness::{Driver, Fixture};
use qymcad_math::Point3;
use qymcad_phrase::key;
use qymcad_tool::{Aim, ChoiceKey, Code, FieldKey, Lit, ModeIs, ModeKey, SwitchIs, SwitchKey, code};
use qymcad_toolpath::{Between, Compensation, EntrySlope, InnerCorners};

use crate::machining::{block_in_hand, contours, enter, facings, pockets, reopened, slots, the_one};

/// The fields and the groups of the section.
const SLOPE: Code = code!("entry-slope");
const HELIX: Code = code!("helix-radius");
const LEAD_IN: Code = code!("lead-in-size");
const LEAD_OUT: Code = code!("lead-out-size");
const RUN_OUT: Code = code!("run-out");

/// A choice of a group of the section.
pub(crate) struct Chosen {
    /// The group.
    pub(crate) group: Code,
    /// The choice of it.
    pub(crate) choice: Code,
}

/// Chooses `chosen`.
pub(crate) fn choose(driver: &mut Driver, chosen: Chosen) {
    let Chosen { group, choice } = chosen;
    let mode = ModeIs { group: ModeKey::of(group), choice: ChoiceKey::of(choice) };
    driver.set_mode(&mode).unwrap_or_else(|fault| panic!("{mode:?}: {fault:?}"));
    driver.settle().expect("the program comes to rest");
}

/// Turns the switch `key` on.
fn turn_on(driver: &mut Driver, key: Code) {
    let switch = SwitchIs { key: SwitchKey::of(key), is: Lit::On };
    driver.set_switch(&switch).unwrap_or_else(|fault| panic!("{switch:?}: {fault:?}"));
    driver.settle().expect("the program comes to rest");
}

/// Types `text` in the field `field`.
pub(crate) fn put(driver: &mut Driver, field: &Code, text: &str) {
    driver.type_field(&FieldKey::of(field.clone()), text).unwrap_or_else(|fault| panic!("{field:?}: {fault:?}"));
}

/// A number asked.
struct Near {
    to: f64,
}

impl Near {
    /// Whether the number kept is the one asked.
    fn holds(&self, kept: f64) -> bool {
        (kept - self.to).abs() < 1e-6
    }
}

#[test]
fn the_way_in_and_out_of_a_contour_is_kept_as_chosen_and_shown_again() {
    let mut driver = block_in_hand("machining-entry-contour", code!("contour"));
    choose(&mut driver, Chosen { group: code!("entry"), choice: code!("helix") });
    put(&mut driver, &SLOPE, "7");
    put(&mut driver, &HELIX, "1.5");
    choose(&mut driver, Chosen { group: code!("lead-in"), choice: code!("arc") });
    put(&mut driver, &LEAD_IN, "2");
    choose(&mut driver, Chosen { group: code!("lead-out"), choice: code!("line") });
    put(&mut driver, &LEAD_OUT, "4");
    turn_on(&mut driver, code!("relieved-corners"));
    enter(&mut driver);
    let made = the_one(contours(&driver));
    let helix = matches!(made.entry, OpEntry::Helix { radius, slope }
            if Near { to: 1.5 }.holds(radius.mm) && Near { to: 7.0 }.holds(slope.to_degrees()));
    assert!(helix, "{:?}", made.entry);
    assert!(matches!(made.lead_in, OpLead::Arc { radius } if Near { to: 2.0 }.holds(radius.mm)), "{:?}", made.lead_in);
    assert!(
        matches!(made.lead_out, OpLead::Straight { length } if Near { to: 4.0 }.holds(length.mm)),
        "{:?}",
        made.lead_out
    );
    assert_eq!(made.corners, InnerCorners::Relieved);

    // one choice changed: every other stays
    reopened(&mut driver, key!("cam-plan-contour-row"));
    choose(&mut driver, Chosen { group: code!("lead-out"), choice: code!("none") });
    enter(&mut driver);
    assert_eq!(the_one(contours(&driver)), ContourRecord { lead_out: OpLead::Direct, ..made });
    driver.quit();
}

#[test]
fn a_contour_left_as_offered_goes_down_a_ramp_and_leaves_by_an_arc_of_half_its_cutter() {
    let mut driver = block_in_hand("machining-entry-offered", code!("contour"));
    put(&mut driver, &code!("diameter"), "5");
    enter(&mut driver);
    let made = the_one(contours(&driver));
    assert_eq!(made.entry, OpEntry::default());
    assert_eq!(made.lead_in, OpLead::Direct);
    assert!(
        matches!(made.lead_out, OpLead::Arc { radius } if Near { to: 2.5 }.holds(radius.mm)),
        "{:?}",
        made.lead_out
    );
    assert_eq!(made.corners, InnerCorners::Rounded);
    assert_eq!(made.start, None);
    driver.quit();
}

#[test]
fn the_leads_of_the_walls_of_a_pocket_are_none_until_chosen_kept_and_shown_again() {
    let mut driver = block_in_hand("machining-entry-pocket-leads", code!("pocket"));
    put(&mut driver, &code!("depth"), "4");
    enter(&mut driver);
    let plain = the_one(pockets(&driver));
    assert_eq!(plain.leads, OpLeads::default(), "a lead nobody asked");
    reopened(&mut driver, key!("cam-plan-pocket-row"));
    choose(&mut driver, Chosen { group: code!("lead-in"), choice: code!("arc") });
    put(&mut driver, &LEAD_IN, "1.5");
    choose(&mut driver, Chosen { group: code!("lead-out"), choice: code!("line") });
    put(&mut driver, &LEAD_OUT, "2");
    enter(&mut driver);
    let led = the_one(pockets(&driver));
    let kept = matches!(led.leads, OpLeads { lead_in: OpLead::Arc { radius }, lead_out: OpLead::Straight { length } }
        if Near { to: 1.5 }.holds(radius.mm) && Near { to: 2.0 }.holds(length.mm));
    assert!(kept, "{:?}", led.leads);
    assert_eq!(led, PocketRecord { leads: led.leads, ..plain }, "the leads change the rest");

    // the walls told to the controller along those leads
    reopened(&mut driver, key!("cam-plan-pocket-row"));
    choose(&mut driver, Chosen { group: code!("compensation"), choice: code!("in-control") });
    enter(&mut driver);
    let told = the_one(pockets(&driver));
    assert_eq!(told, PocketRecord { compensation: Compensation::InControl, ..led.clone() });
    reopened(&mut driver, key!("cam-plan-pocket-row"));
    choose(&mut driver, Chosen { group: code!("compensation"), choice: code!("in-computer") });
    enter(&mut driver);
    assert_eq!(the_one(pockets(&driver)), led, "the compensation let go");

    // one lead let go: the other stands in the box as it was
    reopened(&mut driver, key!("cam-plan-pocket-row"));
    choose(&mut driver, Chosen { group: code!("lead-out"), choice: code!("none") });
    enter(&mut driver);
    let leads = OpLeads { lead_out: OpLead::Direct, ..led.leads };
    assert_eq!(the_one(pockets(&driver)), PocketRecord { leads, ..led });
    driver.quit();
}

#[test]
fn the_way_into_a_pocket_and_a_slot_and_the_run_out_of_a_facing_are_kept_and_shown_again() {
    let mut driver = block_in_hand("machining-entry-pocket", code!("pocket"));
    put(&mut driver, &code!("depth"), "4");
    choose(&mut driver, Chosen { group: code!("entry"), choice: code!("plunge") });
    turn_on(&mut driver, code!("relieved-corners"));
    enter(&mut driver);
    let made = the_one(pockets(&driver));
    assert_eq!((made.entry == OpEntry::Plunge, made.corners), (true, InnerCorners::Relieved));
    reopened(&mut driver, key!("cam-plan-pocket-row"));
    choose(&mut driver, Chosen { group: code!("entry"), choice: code!("helix") });
    enter(&mut driver);
    let changed = the_one(pockets(&driver));
    let offered = 0.45 * 6.0;
    let helix = matches!(changed.entry, OpEntry::Helix { radius, slope }
        if Near { to: offered }.holds(radius.mm)
            && Near { to: EntrySlope::DEFAULT.angle().to_degrees() }.holds(slope.to_degrees()));
    assert!(helix, "{:?}", changed.entry);
    assert_eq!(changed, PocketRecord { entry: changed.entry, ..made });
    driver.quit();

    let mut driver = block_in_hand("machining-entry-face", code!("face"));
    put(&mut driver, &RUN_OUT, "5");
    choose(&mut driver, Chosen { group: code!("between"), choice: code!("stay-down") });
    enter(&mut driver);
    let made = the_one(facings(&driver));
    assert!(Near { to: 5.0 }.holds(made.run_out.mm), "{made:?}");
    assert_eq!(made.between, Between::StayDown, "{made:?}");
    reopened(&mut driver, key!("cam-plan-face-row"));
    put(&mut driver, &code!("stepover"), "2");
    enter(&mut driver);
    let changed = the_one(facings(&driver));
    assert!(Near { to: 5.0 }.holds(changed.run_out.mm), "a change of the stepover loses the run past the edge");
    assert_eq!(changed.between, Between::StayDown, "a change of the stepover loses the way between levels");
    driver.quit();

    let mut driver = crate::start("machining-entry-slot");
    Fixture::LinedBlockOnSetup.build(&mut driver).expect("the block with a line on its setup");
    let line = Point3 { x: 15.0, y: 5.0, z: qymcad_tool::kit::BLOCK.height };
    qymcad_harness::run_on_line(&mut driver, code!("slot"), line).expect("Cut slot on the line");
    put(&mut driver, &SLOPE, "10");
    enter(&mut driver);
    let made = the_one(slots(&driver));
    assert!(
        matches!(made.entry, OpEntry::Ramp { slope } if Near { to: 10.0 }.holds(slope.to_degrees())),
        "{:?}",
        made.entry
    );
    reopened(&mut driver, key!("cam-plan-slot-row"));
    choose(&mut driver, Chosen { group: code!("entry"), choice: code!("plunge") });
    enter(&mut driver);
    assert_eq!(the_one(slots(&driver)).entry, OpEntry::Plunge);
    driver.quit();
}

#[test]
fn a_contour_begins_at_the_place_clicked_on_its_part_which_is_marked_and_comes_back() {
    let height = qymcad_tool::kit::BLOCK.height;
    let mut driver = block_in_hand("machining-entry-place", code!("contour"));
    let marks = [qymcad_scheme::Role::SnapPoint];
    let before = driver.pixels_of(&marks).expect("a picture of the view");
    turn_on(&mut driver, code!("start-placed"));
    let asked = driver.say(key!("cam-start-ask"));
    assert!(driver.command_bar_shows(&asked), "the tool does not say where to click");
    // the right edge of the top, 5 from its near end: the opened box of the tool stands over the left one; its middle
    // is 15
    let place = Point3 { x: qymcad_tool::kit::BLOCK.width, y: 5.0, z: height };
    driver.click_aim(&Aim::Edge(place)).expect("the edge clicked");
    driver.settle().expect("the program comes to rest");
    assert!(driver.pixels_of(&marks).expect("a picture of the view") > before + 10, "the place clicked is not marked");
    enter(&mut driver);
    let made = the_one(contours(&driver));
    assert_eq!(made.curves.len(), 1, "the click on the edge changed what is cut");
    let start = made.start.expect("the place is kept");
    let part = crate::machining::cam_section(&driver).part(start.part).expect("its part").placed;
    assert!(part.point(start.at).distance(place) < 1.0, "{:?}", part.point(start.at));

    reopened(&mut driver, key!("cam-plan-contour-row"));
    put(&mut driver, &code!("step-down"), "2");
    enter(&mut driver);
    let changed = the_one(contours(&driver));
    let kept = changed.start.expect("the place is kept after a change");
    assert_eq!(kept.part, start.part);
    assert!(kept.at.distance(start.at) < 1e-9, "the place moved by a change of the step: {kept:?}");
    driver.quit();
}
