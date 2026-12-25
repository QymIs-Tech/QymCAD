//! THE WALLS OF A POCKET TOLD TO THE CONTROLLER. The loops along the walls and round the islands, by rings and
//! adaptive, with a finishing pass and without, are told as the walls of a contour are: the line of the part offset by
//! the radius lays the centre the program lays, on the side the cut keeps the wall, once a level or once at the full
//! depth; every ring inside them stays the centre; and every refusal of it is reached by its input and says its own
//! key.

use qymcad_curve2::arrange::Region;
use qymcad_math::{Length, Point2, Vec2};
use qymcad_phrase::{Said, Tone};
use qymcad_toolpath::{
    ClearBy, CompSide, Compensation, Direction, FinishStock, InnerCorners, Lead, Leads, PocketJob, PocketRefusal,
    SpindleTurn, Stepover,
};

#[expect(dead_code, reason = "the walls of a pocket take a part of the laws of the control model")]
#[path = "common/control.rs"]
mod control;
#[expect(dead_code, reason = "each probe of the toolpath takes what it needs of the shared kit")]
#[path = "common/kit.rs"]
mod kit;
use control::{LeadShape, TOLD, leads, places, spans_hold, the_controller_lays_the_centre, told_the_centre};
use kit::{Hand, rounded_rectangle, wanted};

/// The pocket of `region` cleared by `clearing`, its walls led onto by `leads`.
fn walls_of(region: &Region<usize>, clearing: ClearBy, leads: Leads) -> PocketJob<'_, usize> {
    let step = match clearing {
        ClearBy::Rings => 2.0,
        ClearBy::Adaptive => 1.2,
    };
    let stepover = Stepover::new(Length::mm(step)).expect("a stepover");
    PocketJob { clearing, leads, ..kit::pocket(std::slice::from_ref(region), stepover) }
}

/// A room of 50 x 40 with corners of 5 round an island of radius 5.
fn room_round_an_island() -> Region<usize> {
    let outer = rounded_rectangle(Vec2 { x: 50.0, y: 40.0 }, 5.0);
    Region { outer, holes: vec![kit::circle(Point2::ORIGIN, 5.0)] }
}

#[test]
fn the_walls_of_a_pocket_and_its_island_are_told_to_the_controller_and_the_rings_inside_them_are_not() {
    let region = room_round_an_island();
    let layer = FinishStock::new(Length::mm(0.5)).expect("a layer");
    for clearing in [ClearBy::Rings, ClearBy::Adaptive] {
        for lead in [leads(2.0, LeadShape::Straight), leads(1.5, LeadShape::Arc)] {
            for direction in [Direction::Climb, Direction::Conventional] {
                for finish in [None, Some(layer)] {
                    for stock in [0.0, 4e-5, 0.3] {
                        let stock_to_leave = Length::mm(stock);
                        let base = PocketJob { direction, finish, stock_to_leave, ..walls_of(&region, clearing, lead) };
                        let case = format!("{clearing:?} {lead:?} {direction:?} {finish:?} stock {stock}");
                        let made = |compensation| {
                            let path = PocketJob { compensation, ..base }.toolpath();
                            path.unwrap_or_else(|refusal| panic!("{case} {compensation:?}: {refusal:?}"))
                        };
                        assert!(made(Compensation::InComputer).spans().is_empty(), "{case}: a span told");
                        let control = made(Compensation::InControl);
                        let wear = made(Compensation::Wear);
                        assert_eq!(control.moves(), wear.moves(), "{case}: the centre differs by what is told");
                        assert_eq!(places(&control), places(&wear), "{case}: the spans differ by what is told");
                        // the wall and the island: at every one of four levels, or once at the full depth
                        let spans = if finish.is_some() { 2 } else { 8 };
                        assert_eq!(control.spans().len(), spans, "{case}: the loops told");
                        let kept = match wanted(direction, SpindleTurn::Clockwise) {
                            Hand::Right => CompSide::Left,
                            Hand::Left => CompSide::Right,
                        };
                        assert!(control.spans().iter().all(|span| span.side() == kept), "{case}: the side told");
                        spans_hold(&control);
                        told_the_centre(&wear);
                        the_controller_lays_the_centre(&control);
                    }
                }
            }
        }
    }
}

/// A pocket whose walls the controller cannot be told, the refusal, and the ways of compensating it is reached under.
struct PocketRefused {
    /// What is refused.
    what: &'static str,
    /// The pocket, compensated in the program.
    job: PocketJob<'static, usize>,
    /// The refusal.
    refusal: PocketRefusal,
    /// Its key.
    key: &'static str,
    /// The ways it is reached under.
    under: &'static [Compensation],
}

#[test]
fn every_refusal_of_compensation_of_a_pocket_is_reached_by_its_input_and_says_its_own_key() {
    let straight = leads(2.0, LeadShape::Straight);
    // the regions live as long as the table of the jobs over them
    let room: &'static Region<usize> = Box::leak(Box::new(room_round_an_island()));
    let tight = Region { outer: rounded_rectangle(Vec2 { x: 50.0, y: 40.0 }, 1.5), holes: Vec::new() };
    let tight: &'static Region<usize> = Box::leak(Box::new(tight));
    let off_only = Leads { lead_in: Lead::Direct, ..straight };
    let rows = [
        PocketRefused {
            what: "no lead in",
            job: walls_of(room, ClearBy::Rings, off_only),
            refusal: PocketRefusal::CompensationNeedsLead,
            key: "toolpath-pocket-compensation-needs-lead",
            under: TOLD,
        },
        PocketRefused {
            what: "the inner corners relieved",
            job: PocketJob { corners: InnerCorners::Relieved, ..walls_of(room, ClearBy::Rings, straight) },
            refusal: PocketRefusal::CompensationWithRelief,
            key: "toolpath-pocket-compensation-with-relief",
            under: TOLD,
        },
        PocketRefused {
            what: "an inner corner tighter than the cutter",
            job: walls_of(tight, ClearBy::Rings, straight),
            refusal: PocketRefusal::CompensationGouges { diameter: Length::mm(6.0) },
            key: "toolpath-pocket-compensation-gouges",
            under: &[Compensation::InControl],
        },
    ];
    for PocketRefused { what, job, refusal, key, under } in rows {
        for compensation in Compensation::ALL {
            let made = PocketJob { compensation, ..job }.toolpath();
            if under.contains(&compensation) {
                let refused = made.expect_err(what);
                assert_eq!(refused, refusal, "{what} under {compensation:?}");
                assert_eq!(refused.phrase().key.text(), key, "the key of {what}");
                assert_eq!(refused.tone(), Tone::Refusal, "the tone of {what}");
            } else {
                made.unwrap_or_else(|refusal| panic!("{what} under {compensation:?}: {refusal:?}"));
            }
        }
    }
}
