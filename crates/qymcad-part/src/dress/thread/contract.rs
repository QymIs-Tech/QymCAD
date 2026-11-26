//! The contract of the thread: what an outer M20 on the cylinder of the fixture makes, each standard and a rounding of
//! one's own on it, an inner M20 in the tapped block, the thread reopened shorter and the hole laid down its axis after
//! it. The one job owned here: the cases the thread is checked against, their volumes worked out by
//! [`groove`].

use std::f64::consts::PI;

use qymcad_curve2::thread::{CustomProfile, Hand, Pitch, ThreadSide, ThreadSpec, ThreadStandard};
use qymcad_doc::{FeatureCode, FeatureField};
use qymcad_math::{Angle, Box3, Length, Point3};
use qymcad_phrase::{MessageKey, key};
use qymcad_tool::{
    Aim, BodyOutcome, ContractPoint, Downstream, FieldCase, FieldKey, FixtureCase, Lit, ModeCase, ModeIs, ModeOutcome,
    Outcome, RefusalKind, Skip, SkipWhy, SwitchCase, SwitchIs, TypedNumber, Upstream, UpstreamChange, Within,
    WorkbenchId, WrongAim,
};

use super::super::kit::{self, Basis, BlockSize, Dressed, Dressing};
use super::{Helix, fresh, rim};
use crate::common::{PartFault, builtin, tool_id};
use crate::dress::{groove, hole};

/// The diameter of the cylinder of the thread's fixture, 10 high, standing on XY about (20, 15).
const SHAFT: f64 = 20.0;
/// Its height, the length of the thread over it.
const SHAFT_HEIGHT: f64 = 10.0;
/// The pitch of M20.
const M20_PITCH: f64 = 2.5;
/// A pitch of one's own the contract types on the thread reopened.
const OWN_PITCH: f64 = 4.0;
/// The hole of the fixture `block-tapped-for-m20`: the block 40 x 30 x 10 drilled right through at (20, 15) with the
/// tap drill of M20, 17.5 across.
const TAP_DRILL: f64 = 17.5;
/// How far the volume of a threaded body may stray from the groove's sum: 1 % of the groove, and 1 mm^3 more for the
/// two ends of a helix cut over part of a turn (0.57 mm^3 measured over 0.5 of length, a fifth of a pitch).
const GROOVE_SHARE: f64 = 0.01;
/// The ends' stray, mm^3.
const ENDS_STRAY: f64 = 1.0;
/// The height the contract's change upstream extrudes the shaft to.
const TALLER: f64 = 15.0;
/// The length the contracts type into a thread reopened: half the cylinder, from its top.
const LENGTH_REOPENED: f64 = 5.0;

/// The point of the cylinder's side the contracts click: on its surface at 45 deg, three quarters up, so the rim
/// nearest the click, where the thread starts, is the top one.
const SIDE: Point3 = Point3 { x: 27.071, y: 7.929, z: 7.5 };
/// The point of the wall of the tapped hole the contracts click: on the wall at the back, three quarters up, so the
/// thread starts at the top rim; the wall is a hole, so the thread is cut inside.
const TAPPED_WALL: Point3 = Point3 { x: 20.0, y: 15.0 + TAP_DRILL / 2.0, z: 7.5 };

/// The ISO metric thread of the contracts: M20 over `length`.
fn m20(length: f64) -> groove::Iso {
    groove::Iso { nominal: SHAFT, pitch: M20_PITCH, length }
}

/// What a thread is cut in: the volume of the body before the thread and its bounds.
#[derive(Clone, Copy, Debug)]
struct Stock {
    volume: f64,
    bounds: Box3,
}

/// What a thread takes out of its stock: the groove, and the most the ends take besides (the cones of the run-ins of a
/// fresh take), mm^3.
#[derive(Clone, Copy, Debug)]
struct Taken {
    groove: f64,
    ends: f64,
}

/// A body of `stock` with `taken` cut out of it: the groove, and anything up to the ends' allowance besides, within the
/// groove's share; its faces and edges are as many as the profile's pieces and the turns cut, which the kernel lays
/// and no contract counts.
fn grooved(stock: Stock, taken: Taken) -> Outcome {
    let Taken { groove, ends } = taken;
    let body = Outcome::Body(BodyOutcome {
        volume: stock.volume - groove - ends,
        faces: None,
        edges: None,
        bounds: stock.bounds,
    });
    Outcome::Within(Box::new(Within { outcome: body, within: ends + groove * GROOVE_SHARE + ENDS_STRAY }))
}

/// The groove a thread on the shaft takes, and what a node downstream takes besides.
#[derive(Clone, Copy, Debug)]
struct Cut {
    groove: f64,
    taken: f64,
}

/// The cylinder of the fixture extruded `height` tall, as a stock a thread is cut in.
fn shaft(height: f64) -> Stock {
    Stock { volume: PI * SHAFT * SHAFT / 4.0 * height, bounds: kit::cylinder::bounds(height) }
}

/// The shaft with the flight of an auger welded on it: the flight 60 across (three times the shaft, the fresh outer)
/// laid along the shaft and no further - the shaft's 10 of height - so the body stands within the flight's circle about
/// the shaft's axis and the shaft's height; its volume lies between the shaft's and the shaft's with half the ring up
/// to the flight's rim (the flight's thickness and taper are the kernel's law, not worked out here).
fn auger_on_shaft() -> Outcome {
    let stock = shaft(SHAFT_HEIGHT);
    let outer = 3.0 * SHAFT / 2.0;
    let ring = PI * (outer * outer - SHAFT * SHAFT / 4.0) * SHAFT_HEIGHT;
    let centre = stock.bounds.centre().unwrap_or(Point3::ORIGIN);
    let low = Point3 { x: centre.x - outer, y: centre.y - outer, z: 0.0 };
    let high = Point3 { x: centre.x + outer, y: centre.y + outer, z: SHAFT_HEIGHT };
    let body = Outcome::Body(BodyOutcome {
        volume: stock.volume + ring / 4.0,
        faces: None,
        edges: None,
        bounds: Box3::of_points([low, high]),
    });
    Outcome::Within(Box::new(Within { outcome: body, within: ring / 4.0 }))
}

/// The cylinder with a thread cut as `cut` says.
fn on_shaft(cut: Cut) -> Outcome {
    let stock = shaft(SHAFT_HEIGHT);
    grooved(Stock { volume: stock.volume - cut.taken, ..stock }, Taken { groove: cut.groove, ends: 0.0 })
}

/// How far a thread on the shaft runs and what a node downstream takes besides.
#[derive(Clone, Copy, Debug)]
struct Run {
    length: f64,
    taken: f64,
}

/// The cylinder with an outer M20 cut over `run.length` from its top, to the standard: no clearance, no run-in or
/// run-out, less what is taken downstream. The groove is the ISO 68-1 profile swept by Pappus.
fn threaded(run: Run) -> Outcome {
    on_shaft(Cut { groove: groove::outer_iso(m20(run.length)), taken: run.taken })
}

/// The cylinder with an outer thread of 20 of `standard` cut its whole length at the standard's pitch for 20, as a
/// fresh take cuts it ([`at_fresh`]).
///
/// # Errors
///
/// [`PartFault::BadGroove`] when the program's profile of the standard is no closed contour.
fn of_standard(standard: ThreadStandard) -> Result<Outcome, PartFault> {
    let spec = metric_like(standard, ThreadSide::External);
    at_fresh(Fresh { spec, stock: shaft(SHAFT_HEIGHT), surface: SHAFT / 2.0 })
}

/// The block of the tapped fixture with an inner M20 cut the whole 10 of its hole, as a fresh take cuts it
/// ([`at_fresh`]): the block less the hole drilled, less the room the bolt's tooth takes out of the wall.
///
/// # Errors
///
/// [`PartFault::BadGroove`] when the program's profile of the thread is no closed contour.
fn tapped() -> Result<Outcome, PartFault> {
    let BlockSize { width, depth, height } = kit::BLOCK;
    let drilled = width * depth * height - PI * TAP_DRILL * TAP_DRILL / 4.0 * height;
    let bounds = Box3::of_points([Point3::ORIGIN, Point3 { x: width, y: depth, z: height }]);
    let spec = metric_like(ThreadStandard::MetricIso, ThreadSide::Internal);
    at_fresh(Fresh { spec, stock: Stock { volume: drilled, bounds }, surface: TAP_DRILL / 2.0 })
}

/// A thread of 20 of `standard` on `side`, at the standard's pitch, one start, right hand, the roundings of the
/// standard, at the fresh fit clearance.
fn metric_like(standard: ThreadStandard, side: ThreadSide) -> ThreadSpec {
    ThreadSpec {
        standard,
        nominal: Length::mm(SHAFT),
        pitch: Pitch::Standard,
        starts: 1,
        hand: Hand::Right,
        side,
        fit: Length::mm(fresh::FIT),
        crest_radius: None,
        root_radius: None,
        custom: CustomProfile { depth: None, angle: Angle::degrees(fresh::PROFILE_ANGLE) },
    }
}

/// What a fresh take cuts in: its thread, the stock, and the radius of the stock's round face.
#[derive(Clone, Copy)]
struct Fresh {
    spec: ThreadSpec,
    stock: Stock,
    surface: f64,
}

/// THE BODY A FRESH TAKE OF THE THREAD CUTS over the whole `SHAFT_HEIGHT`: at the fresh fit clearance and run-ins, the
/// groove the program's profile takes ([`groove::of_profile`]) and at each open end the cone of the run-in, from the
/// root at the end face to the surface `fresh::RUN_OUT` along. A cone takes no more past the groove than the ring of
/// its triangle (root to surface over the run-in), so the body stands between the stock less the groove and the stock
/// less the groove and both rings. A clearance the groove has no room for is refused, and the case types the contract's
/// typical numbers - no clearance, no run-in - so the body is the stock less the groove at no clearance.
fn at_fresh(fresh_take: Fresh) -> Result<Outcome, PartFault> {
    let Fresh { mut spec, stock, surface } = fresh_take;
    let standard = spec.standard;
    let typed = spec.fit_overflow().is_some();
    if typed {
        spec.fit = Length::mm(0.0);
    }
    let groove = groove::of_profile(&spec, SHAFT_HEIGHT).ok_or(PartFault::BadGroove { standard })?;
    let geom = spec.geometry_in(Some(Length::mm(2.0 * surface)));
    let root = match spec.side {
        ThreadSide::External => geom.minor.mm / 2.0,
        ThreadSide::Internal => geom.major.mm / 2.0,
    };
    let ring = if typed {
        0.0
    } else {
        2.0 * PI * (root + 2.0 * surface) / 3.0 * (fresh::RUN_OUT * (surface - root).abs() / 2.0)
    };
    Ok(grooved(stock, Taken { groove, ends: ring }))
}

/// The hole the contracts lay downstream of a thread: the hole tool on the top of the shaft at its middle, a hole's
/// fresh take, 6 across and 15 deep, right through the end of the shaft along its axis, well inside the thread's minor
/// diameter, so the hole and the groove do not meet.
fn hole_after() -> Result<crate::common::Downstream, PartFault> {
    let field = |code: &str, value: f64| -> Result<TypedNumber, PartFault> {
        Ok(TypedNumber { field: FieldKey::new(code)?, value })
    };
    let how = Downstream {
        tool: tool_id(&crate::common::bench()?, crate::dress::HOLE)?,
        picks: vec![Aim::Face(Point3 { x: 20.0, y: 15.0, z: SHAFT_HEIGHT })],
        values: vec![field(hole::DIAMETER_FIELD, hole::DIAMETER)?, field(hole::DEPTH_FIELD, hole::DEPTH)?],
    };
    Ok(crate::common::Downstream { follows: FeatureCode::Hole, how })
}

/// The thread and its contract: an outer M20 the whole 10 of the cylinder, its side clicked, the size opening on the
/// cylinder's, no fit clearance and no run-out, so the groove is the standard's profile. Each other standard cuts its
/// own profile at its pitch for 20, a rounding of one's own cuts the metric profile with it; in the hole of the tapped
/// block the thread is cut inside.
pub(in crate::dress) fn thread(bench: &WorkbenchId) -> Result<Dressing, PartFault> {
    let recipe = Helix::new(bench)?;
    let result = threaded(Run { length: SHAFT_HEIGHT, taken: 0.0 });
    let bored = PI * hole::DIAMETER * hole::DIAMETER / 4.0 * SHAFT_HEIGHT;
    let mut contract = kit::contract(Basis {
        tool: recipe.spec.id.clone(),
        fixture: "cylinder-body",
        picks: vec![Aim::Face(SIDE)],
        result: result.clone(),
        wider: result.clone(),
        followed: threaded(Run { length: LENGTH_REOPENED, taken: bored }),
        node: FeatureCode::Thread,
        undo: key!("f-thread"),
    })?;
    // Upstream the shaft has no sketch dimension the thread reads: the extrusion that makes it is made taller, and the
    // thread, cut from the top over 10, keeps its groove on the taller shaft.
    contract.upstream = Some(Upstream {
        change: UpstreamChange::Node { kind: FeatureCode::Prism, field: FeatureField::Distance, to: TALLER },
        outcome: grooved(shaft(TALLER), Taken { groove: groove::outer_iso(m20(SHAFT_HEIGHT)), ends: 0.0 }),
    });
    // Downstream of a thread no edge of the block is there to round: a hole drilled down the shaft's axis follows it.
    contract.dependency = Some(hole_after()?.making(threaded(Run { length: LENGTH_REOPENED, taken: bored })));
    // a pitch of one's own typed on the thread reopened cuts the ISO profile at that pitch, as the released contract
    // held a pitch of 4 on its shaft
    let own_pitch = groove::Iso { nominal: SHAFT, pitch: OWN_PITCH, length: SHAFT_HEIGHT };
    contract.reopened = vec![
        FieldCase {
            field: recipe.threads.length.clone(),
            typical: LENGTH_REOPENED,
            outcome: threaded(Run { length: LENGTH_REOPENED, taken: 0.0 }),
        },
        FieldCase {
            field: recipe.threads.pitch.clone(),
            typical: OWN_PITCH,
            outcome: on_shaft(Cut { groove: groove::outer_iso(own_pitch), taken: 0.0 }),
        },
    ];
    // A left hand cuts the same groove mirrored.
    contract.switches = vec![SwitchCase {
        mode: None,
        switch: SwitchIs { key: recipe.left.clone(), is: Lit::On },
        outcome: ModeOutcome::Builds(result.clone()),
    }];
    contract.modes = ThreadStandard::ALL
        .into_iter()
        .map(|standard| {
            let outcome = if standard == ThreadStandard::MetricIso { result.clone() } else { of_standard(standard)? };
            Ok(ModeCase {
                mode: ModeIs { group: recipe.standard.clone(), choice: recipe.standards.key(standard).clone() },
                outcome: ModeOutcome::Builds(outcome),
            })
        })
        .collect::<Result<Vec<_>, PartFault>>()?;
    // the auger's flight on the shaft: a measured body, its taper the kernel's law; the thread cut inside a shaft
    contract.modes.push(ModeCase {
        mode: ModeIs { group: recipe.kind.clone(), choice: recipe.auger.clone() },
        outcome: ModeOutcome::Builds(auger_on_shaft()),
    });
    // an inner thread asked on the shaft is refused in words: it is cut in a hole
    contract.modes.push(ModeCase {
        mode: ModeIs { group: recipe.side.clone(), choice: recipe.internal.clone() },
        outcome: ModeOutcome::Refuses(RefusalKind::Said(MessageKey::Builtin(key!("th-inner-on-shaft")))),
    });
    contract.fixtures = vec![FixtureCase {
        fixture: crate::common::fixture("block-tapped-for-m20")?,
        picks: vec![Aim::Face(TAPPED_WALL)],
        outcome: ModeOutcome::Builds(tapped()?),
        mode: None,
        setup: qymcad_tool::FixtureSetup::default(),
    }];
    contract.budget.apply = kit::LONG_APPLY;
    let t = &recipe.threads;
    let case = |field: &FieldKey, typical: f64| FieldCase { field: field.clone(), typical, outcome: result.clone() };
    // The fields hidden on a fresh take are shown by the mode their condition names before they are typed (the
    // profile of one's own for the pitch, the crest and the root), and by the mode case of its standard at the fresh
    // angle and depth. A pitch of one's own typed at the standard's 2.5 cuts the standard's, and a rounding of 0 is the
    // standard's. The auger's flight has no volume worked out: its taper's law is the kernel's, and no
    // measured number of it exists.
    // The run-in leads: the value a preview is read for is the first, and a second one apart from it must build on
    // this cylinder - a run-in of 1 does, where a nominal of 30 is no size of a face of 20 and a length of 15 runs
    // past its end.
    contract.typical = vec![
        case(&t.lead_in, 0.0),
        case(&t.nominal, SHAFT),
        case(&t.pitch, M20_PITCH),
        case(&t.fit, 0.0),
        case(&t.crest, 0.0),
        case(&t.root, 0.0),
        case(&t.starts, fresh::STARTS),
        case(&t.length, SHAFT_HEIGHT),
        case(&t.lead_out, 0.0),
    ];
    contract.skips.push(Skip { point: ContractPoint::ValidValues, why: SkipWhy::HiddenByDefault });
    contract.wrong.push(WrongAim {
        aim: Aim::Face(Point3 { x: 20.0, y: 15.0, z: SHAFT_HEIGHT }),
        refused: RefusalKind::Said(builtin(rim::RimMiss::NotRound.key())),
    });
    Ok(Dressing { tool: Dressed::tool(recipe), contract })
}
