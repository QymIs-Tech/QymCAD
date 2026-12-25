//! The contracts of the datum tools on the block of the fixtures (the rectangle 40 x 30 from the origin extruded 10):
//! the plane on its top face, the axis on its top front edge, the point at coordinates. A datum leaves the block as it
//! is. The one job owned here: what each datum tool is checked against.

use qymcad_doc::{FeatureCode, FeatureField};
use qymcad_math::{Box3, Point3};
use qymcad_phrase::key;
use qymcad_tool::{
    Aim, BodyOutcome, ContractPoint, Dependency, Downstream, FieldCase, FieldKey, ModeCase, ModeIs, ModeOutcome,
    Outcome, RefusalKind, Skip, SkipWhy, ToolContract, TypedNumber, Upstream, UpstreamChange, WrongAim,
};

use super::super::frame::{BUDGET, Framed, NOWHERE, RECTANGLE, Rise, WIDER, block, fixture, slab};
use super::{Datum, Hooked, OFFSET};
use crate::common::{BLOCK, PartFault, bench, builtin, copies, tool_id};

/// What a datum's contract clicks, which modes it checks, what it types on the datum reopened, and what it skips.
struct Cases {
    picks: Vec<Aim>,
    modes: Vec<ModeCase>,
    reopened: Vec<FieldCase>,
    skips: Vec<Skip>,
}

/// The typical value of a field of a datum: the plane's offset and shifts of 10, tilts of 15 deg, a turn of 30 deg; a
/// direction along Z; coordinates at the origin.
fn typical(datum: Datum, field: &str) -> f64 {
    match (datum, field) {
        (Datum::Plane, "offset" | "shift-x" | "shift-y") => OFFSET,
        (Datum::Plane, "tilt-x" | "tilt-y") => 15.0,
        (Datum::Plane, _) => 30.0,
        (Datum::Axis, "dir-z") => 1.0,
        (Datum::Axis | Datum::Point, _) => 0.0,
    }
}

/// Where a contract clicks the datum plane it made: the middle of the plane, 10 over the block's top.
const PLANE_MIDDLE: Point3 = Point3 { x: 20.0, y: 15.0, z: 20.0 };

/// The middle of the block's top front edge: where the axis is laid along it and where the datum axis is clicked.
const AXIS_MIDDLE: Point3 = Point3 { x: 20.0, y: 0.0, z: 10.0 };

/// The datum point, at the coordinates its contract types (the origin, a corner of the block).
const POINT_AT: Point3 = Point3 { x: 0.0, y: 0.0, z: 0.0 };

/// A point of the plane XY far behind the block, past the square the plane is drawn as (half side 60 about the
/// origin), to the right of the box a datum plane opens with ((899, 335) of 1280 x 800): a click there meets no body
/// and no square of a base plane.
const NOWHERE_BESIDE: Point3 = Point3 { x: 23.0, y: 110.0, z: 0.0 };

/// The middle of the block's top: where the plane is laid on it and where the pattern about the datum axis takes it.
const BLOCK_TOP: Point3 = BLOCK.top();

/// The copies of the block the circular pattern about the datum axis makes over the whole turn: the block and one
/// copy turned half a turn about its top front edge, standing above and in front of it (y from -30 to 0, z from 10
/// to 20) and touching it along that edge only.
const AXIS_COPIES: u32 = 2;

/// THE DATUM MADE AT AN ASSEMBLY over the part of the fixture: the assembly's own, standing where the ordinary use puts
/// it - the plane the offset over the top of the block, the axis along its top front edge, the point at its corner.
fn over_part(datum: Datum) -> qymcad_tool::DatumOutcome {
    let stands = match datum {
        Datum::Plane => qymcad_tool::DatumStands::Plane(qymcad_math::Plane {
            origin: Point3 { x: BLOCK_TOP.x, y: BLOCK_TOP.y, z: BLOCK_TOP.z + OFFSET },
            normal: qymcad_math::Unit3::Z,
        }),
        Datum::Axis => qymcad_tool::DatumStands::Axis(qymcad_math::AxisLine {
            origin: AXIS_MIDDLE,
            direction: qymcad_math::Unit3::X,
        }),
        Datum::Point => qymcad_tool::DatumStands::Point(POINT_AT),
    };
    qymcad_tool::DatumOutcome { level: qymcad_doc::ComponentKind::Assembly, stands }
}

/// How the node downstream of a datum is laid, and its kind: on the plane, a new sketch clicked at its middle (a click
/// on the plane in space, as no face is there); about the axis, a circular pattern of the block turned about the datum
/// axis (the datum axis tool itself refuses a datum axis as the edge it is laid along); at the point, a box of its
/// first sizes placed at the point.
fn laid_after(datum: Datum) -> Result<Downstream, PartFault> {
    let bench = bench()?;
    Ok(match datum {
        Datum::Plane => Downstream {
            tool: tool_id(&bench, crate::profile::SKETCH)?,
            picks: vec![Aim::Space(PLANE_MIDDLE)],
            values: Vec::new(),
        },
        Datum::Axis => Downstream {
            tool: tool_id(&bench, crate::body::ARRAY_CIRCULAR)?,
            picks: vec![Aim::Face(BLOCK_TOP), Aim::DatumAxis(AXIS_MIDDLE)],
            values: vec![TypedNumber { field: FieldKey::new("copies")?, value: f64::from(AXIS_COPIES) }],
        },
        Datum::Point => Downstream {
            tool: tool_id(&bench, crate::profile::BOX)?,
            picks: vec![Aim::DatumPoint(POINT_AT)],
            values: Vec::new(),
        },
    })
}

/// The kind of the node downstream of a datum ([`laid_after`]).
fn follows(datum: Datum) -> FeatureCode {
    match datum {
        Datum::Plane => FeatureCode::Sketch,
        Datum::Axis => FeatureCode::CircularArray,
        Datum::Point => FeatureCode::Primitive,
    }
}

/// What the part makes once the datum changed, the node downstream laid: a sketch on the plane leaves the block as it
/// is; the axis on its edge is reopened with no number to type, so the pattern about it stays the block and its copy,
/// each a body of its own of 12 000 (the pattern lays its copies as new bodies unless told otherwise). A box of 20 x 20
/// x 20 about the point (its base on the point) is added to the block where it was placed: a primitive keeps its
/// placement, not the point it was placed at, so it stands where the point stood when it was laid (its middle at the
/// origin) whatever the point is changed to - 12 000 + 8 000 less the 10 x 10 x 10 they share, x from -10 to 40, y from
/// -10 to 30, z from 0 to 20.
fn after_change(datum: Datum) -> Outcome {
    match datum {
        Datum::Plane => block(),
        Datum::Axis => copies(AXIS_COPIES, BLOCK.volume()),
        Datum::Point => Outcome::Body(BodyOutcome {
            volume: 19_000.0,
            faces: None,
            edges: None,
            bounds: Box3::of_points([Point3 { x: -10.0, y: -10.0, z: 0.0 }, Point3 { x: 40.0, y: 30.0, z: 20.0 }]),
        }),
    }
}

/// The contract of a datum tool. The plane on the block's top face, the axis on its top front edge (or by hand), the
/// point at coordinates; each value typed leaves the block as it is. The plane reopened takes an offset of 20 and the
/// point a coordinate of 5, the block still as it is; an axis through two points, or a point at a vertex, with none
/// picked waits for them and says what it wants. The sketch's first dimension set to 50 widens the block the plane and
/// the axis stand on, and a node laid on the datum ([`laid_after`]) is built again after the datum changes. The point
/// given outright reads nothing upstream.
pub(super) fn contract(made: &Framed<Hooked>) -> Result<ToolContract, PartFault> {
    let datum = made.hooks.datum;
    let keys = &made.hooks.keys;
    let typical = made
        .spec
        .fields
        .iter()
        .map(|f| FieldCase { field: f.key.clone(), typical: typical(datum, f.key.as_str()), outcome: block() })
        .collect();
    let by = |choice: &qymcad_tool::ChoiceKey| ModeIs { group: keys.by.clone(), choice: choice.clone() };
    let asks_for = |ask| ModeOutcome::Refuses(RefusalKind::Said(builtin(ask)));
    let cases = match datum {
        Datum::Plane => Cases {
            picks: vec![Aim::Face(BLOCK_TOP)],
            modes: Vec::new(),
            reopened: vec![FieldCase { field: keys.offset.clone(), typical: 20.0, outcome: block() }],
            skips: Vec::new(),
        },
        Datum::Axis => Cases {
            picks: vec![Aim::Edge(AXIS_MIDDLE)],
            modes: vec![
                ModeCase { mode: by(&keys.manual), outcome: ModeOutcome::Builds(block()) },
                ModeCase { mode: by(&keys.two_points), outcome: asks_for(key!("cmd-two-points")) },
            ],
            reopened: Vec::new(),
            skips: vec![Skip { point: ContractPoint::ValidValues, why: SkipWhy::HiddenByDefault }],
        },
        Datum::Point => Cases {
            picks: Vec::new(),
            modes: vec![ModeCase { mode: by(&keys.at_vertex), outcome: asks_for(key!("cmd-pick-vertex")) }],
            reopened: vec![FieldCase { field: keys.at.fields.x.clone(), typical: 5.0, outcome: block() }],
            skips: vec![Skip { point: ContractPoint::BaseGone, why: SkipWhy::NothingUpstream }],
        },
    };
    let upstream = match datum {
        Datum::Plane | Datum::Axis => Some(Upstream {
            change: UpstreamChange::SketchDimension { to: 50.0 },
            outcome: slab(WIDER, Rise { bottom: 0.0, top: 10.0 }),
        }),
        // a point at its coordinates reads nothing: the block before it reopened and made 20 high builds 24000 mm^3,
        // 40 x 30 x 20, with the point laid after it, as the released contract held it; the outcome reads the body
        Datum::Point => Some(Upstream {
            change: UpstreamChange::Node { kind: FeatureCode::Prism, field: FeatureField::Distance, to: 20.0 },
            outcome: slab(RECTANGLE, Rise { bottom: 0.0, top: 20.0 }),
        }),
    };
    Ok(ToolContract {
        taken: qymcad_tool::TakenBy::Command,
        fixtures: Vec::new(),
        items: Vec::new(),
        sequences: Vec::new(),
        reopened: cases.reopened,
        switches: Vec::new(),
        tool: made.spec.id.clone(),
        fixture: fixture("block")?,
        picks: cases.picks,
        // a click past every vertex of a point at coordinates, or past every plane with the plane in hand, is refused
        // as the released snap and pick of a plane refused it; the box of the plane, open before its base is picked,
        // stands over the point an empty click usually lands on (its Apply at (557, 240) of 1280 x 800), so the click
        // goes beside the box, its line of sight past the squares of the base planes
        wrong: vec![WrongAim {
            aim: Aim::Space(match datum {
                Datum::Plane => NOWHERE_BESIDE,
                Datum::Point | Datum::Axis => NOWHERE,
            }),
            refused: match datum {
                Datum::Point => RefusalKind::Said(builtin(key!("vp-miss-vertex-or-xyz"))),
                Datum::Plane => RefusalKind::Said(builtin(key!("vp-miss-plane-short"))),
                Datum::Axis => RefusalKind::Missed,
            },
        }],
        typical,
        words: Vec::new(),
        modes: cases.modes,
        result: block(),
        node: Some(datum.node()),
        undo: Some(builtin(key!("f-operation"))),
        undo_steps: 1,
        kernel_refusal: None,
        upstream,
        dependency: Some(Dependency {
            laid: Some(laid_after(datum)?),
            follows: follows(datum),
            outcome: after_change(datum),
        }),
        contexts: vec![qymcad_tool::ContextCase {
            context: qymcad_tool::ContextKind::AssemblyOverPart,
            outcome: ModeOutcome::Builds(Outcome::Datum(over_part(datum))),
        }],
        curves: Vec::new(),
        budget: BUDGET,
        skips: cases.skips,
    })
}
