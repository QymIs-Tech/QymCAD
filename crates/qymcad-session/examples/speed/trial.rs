//! THE TRIAL OF A COMMAND AND ITS APPLY on the heaviest body the document shows, as the released program's measure
//! made them: a fillet of R0.5 on its longest straight edges in turn until one builds, a shell of 0.3 then 0.1 mm with
//! its largest face open, a hole D2 x 3 at the centre of its largest face. The trial is the preview door the tools
//! call ([`qymcad_ops::OpDoor::preview`]), asked until it answers, the pause it waits for the person to stop typing
//! skipped; the apply is the edit door and the rebuild that follows, taken back after.

use std::time::Instant;

use qymcad_doc::{
    BodyRef, FeatureKind, FilletFeature, HoleFeature, HolePlace, HoleShape, HoleShift, NameId, NodePlace, Picked,
    ShellFeature, ShellSide, TopoRef, Value,
};
use qymcad_kernel_port::EdgeLine;
use qymcad_ops::{FeatureOp, NewFeature, OpRequest, Preview};
use qymcad_rebuild::BodyKey;
use qymcad_session::OpOutcome;

use crate::meter::Meter;
use crate::{Area, Bench, cost_row, load_row, preview, row};

/// The radius of the fillet tried, mm.
const FILLET_RADIUS: f64 = 0.5;

/// The straight edges tried for the fillet, longest first.
const FILLET_EDGES: usize = 6;

/// The shell thicknesses tried, mm.
const SHELLS: [f64; 2] = [0.3, 0.1];

/// The hole: diameter and depth, mm.
const HOLE_DIAMETER: f64 = 2.0;
const HOLE_DEPTH: f64 = 3.0;

/// What a command is: its name in the output and its operation.
struct Command {
    name: String,
    family: Family,
    spec: FeatureKind,
}

/// Which commands stop at the first that builds.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Family {
    Fillet,
    Shell,
    Hole,
}

/// A straight edge of a body and its length.
struct Straight {
    name: NameId,
    length: f64,
}

/// How far a point of an edge laid as points may stand off the chord of its ends for the edge to count as straight,
/// mm: the points of an exact line stand on its chord to the rounding of the numbers.
const STRAIGHT_SAG: f64 = 1e-6;

/// The edge as a straight edge, when every point of it stands on the chord of its ends.
fn straight_edge(line: &EdgeLine) -> Option<Straight> {
    let first = line.points.first()?;
    let last = line.points.last()?;
    let chord = *last - *first;
    let length = chord.length();
    if length <= STRAIGHT_SAG {
        return None;
    }
    let on_chord = line.points.iter().all(|p| (*p - *first).cross(chord).length() / length <= STRAIGHT_SAG);
    on_chord.then_some(Straight { name: line.name, length })
}

fn pick(bench: &Bench, key: BodyKey, name: NameId) -> Picked {
    Picked { name, seen: bench.session.read().derived().seen_place(key, name) }
}

/// The commands tried on the body `key`.
fn commands(bench: &Bench, key: BodyKey) -> Vec<Command> {
    let read = bench.session.read();
    let Some(body) = read.derived().body(key) else { return Vec::new() };
    let source = BodyRef { node: key.node, slot: key.slot };
    let mut straight: Vec<Straight> = body.lines.iter().filter_map(straight_edge).collect();
    straight.sort_by(|a, b| b.length.total_cmp(&a.length));
    let mut out = Vec::new();
    for (k, Straight { name: edge, .. }) in straight.iter().take(FILLET_EDGES).enumerate() {
        out.push(Command {
            name: format!("fillet R0.5 on straight edge #{} by length", k + 1),
            family: Family::Fillet,
            spec: FeatureKind::Fillet(FilletFeature {
                legs: qymcad_doc::FilletLegs::Equal,
                counted_from: Vec::new(),
                edge_spans: Vec::new(),
                partial: qymcad_doc::FilletPartial::Whole,
                source,
                edges: TopoRef::picks(vec![pick(bench, key, *edge)]),
                radius: Value::literal(FILLET_RADIUS),
                at_vertices: Vec::new(),
                edge_radii: Vec::new(),
                along: Vec::new(),
                transition: qymcad_doc::FilletTransition::Smooth,
                reach: qymcad_doc::EdgeReach::TangentChain,
                corner: qymcad_doc::FilletCorner::Ball,
                by: qymcad_doc::FilletBy::Radius,
                section: qymcad_doc::FilletSection::Circular,
                tangency: Value::literal(1.0),
                overflow: qymcad_doc::BlendOverflow::KeepEdge,
            }),
        });
    }
    let largest = body.built.faces().iter().max_by(|a, b| a.face.area().total_cmp(&b.face.area())).map(|f| f.name);
    if let Some(face) = largest {
        for thickness in SHELLS {
            out.push(Command {
                name: format!("shell {thickness} inward, the largest face open"),
                family: Family::Shell,
                spec: FeatureKind::Shell(ShellFeature {
                    reach: qymcad_doc::EdgeReach::PickedOnly,
                    source,
                    open: TopoRef::picks(vec![pick(bench, key, face)]),
                    thickness: Value::literal(thickness),
                    side: ShellSide::Inward,
                }),
            });
        }
        out.push(Command {
            name: "hole D2 x 3 at the centre of the largest face".to_owned(),
            family: Family::Hole,
            spec: FeatureKind::Hole(HoleFeature {
                source,
                place: HolePlace::Face {
                    face: TopoRef::one(pick(bench, key, face)),
                    shift: HoleShift { u: Value::literal(0.0), v: Value::literal(0.0) },
                },
                diameter: Value::literal(HOLE_DIAMETER),
                depth: Value::literal(HOLE_DEPTH),
                shape: HoleShape::Simple,
            }),
        });
    }
    out
}

/// The first characters of a long answer, enough to tell it.
fn short(text: &str) -> String {
    text.chars().take(SHORT).collect()
}

/// How many characters of an answer a row keeps.
const SHORT: usize = 110;

fn said(preview: &Preview) -> String {
    match preview {
        Preview::Refused(refused) => short(&format!("refused {:?}", refused.refusal.cause)),
        Preview::Pending => "pending".to_owned(),
        Preview::Body(_) => "builds".to_owned(),
        Preview::Shown => "shown".to_owned(),
        Preview::Nothing => "nothing".to_owned(),
    }
}

/// The body the trials work on: the one of most faces the document shows.
struct Heaviest {
    key: BodyKey,
    part: qymcad_doc::Id<qymcad_doc::ComponentRec>,
    faces: usize,
    triangles: usize,
}

/// The trials and the applies on the heaviest body.
pub(crate) fn features(bench: &mut Bench) {
    let heaviest = {
        let read = bench.session.read();
        read.derived()
            .bodies()
            .iter()
            .filter(|(_, b)| b.consumed_by.is_none())
            .max_by_key(|(_, b)| b.built.faces().len())
            .map(|(key, b)| Heaviest {
                key: *key,
                part: b.owner,
                faces: b.built.faces().len(),
                triangles: b.built.mesh().triangles().len(),
            })
    };
    let Some(Heaviest { key, part, faces, triangles }) = heaviest else {
        row(Area::Trial, "no body", "-");
        return;
    };
    row(Area::Trial, "body", format!("{}: {faces} faces, {triangles} triangles", key.node.raw()));
    let mut built = Vec::new();
    for command in commands(bench, key) {
        if built.contains(&command.family) {
            continue;
        }
        let request = OpRequest::Feature(FeatureOp::Create(Box::new(NewFeature {
            spec: command.spec.clone(),
            part,
            place: NodePlace::AtBar,
        })));
        load_row(&format!("before trial {}", command.name));
        let meter = Meter::start();
        let began = Instant::now();
        let mut answer = preview(bench, &request);
        bench.skip_pause();
        while matches!(answer, Preview::Pending) {
            let _tick = bench.tick();
            answer = preview(bench, &request);
            if matches!(answer, Preview::Pending) {
                std::thread::sleep(std::time::Duration::from_millis(1));
            }
            assert!(began.elapsed() < std::time::Duration::from_secs(600), "the trial did not answer");
        }
        cost_row(Area::Trial, &format!("{} -> {}", command.name, said(&answer)), meter.cost());
        if matches!(answer, Preview::Body(_)) {
            built.push(command.family);
        }
        // the apply: the edit door, the rebuild that follows, taken back after
        load_row(&format!("before apply {}", command.name));
        let meter = Meter::start();
        let outcome = bench.session.run(&request);
        bench.settle();
        let failed = bench.session.read().derived().report().failed.len();
        cost_row(
            Area::Apply,
            &format!(
                "{} -> {}, nodes failed after {failed}",
                command.name,
                match &outcome {
                    OpOutcome::Done { .. } => "done".to_owned(),
                    other @ (OpOutcome::Unchanged | OpOutcome::Pending | OpOutcome::Refused(_) | OpOutcome::Busy) =>
                        short(&format!("{other:?}")),
                }
            ),
            meter.cost(),
        );
        if matches!(outcome, OpOutcome::Done { .. }) {
            let _undone = bench.session.undo();
            bench.settle();
        }
    }
}

/// THE RADIUS OF THE LAST ROUNDING TYPED OVER, as a person types 2, 3 and 4 in its field a pause apart: the preview
/// asked for each value through the door the tool calls, the clock skipped past the pause for each, the next value
/// asked 300 ms after the one before; the time until the preview of the last lands, beside the time of that preview
/// asked alone.
pub(crate) fn retype(bench: &mut Bench) {
    let rounding = {
        let read = bench.session.read();
        let doc = read.doc();
        doc.timeline().order().iter().rev().find_map(|node| {
            let FeatureKind::Fillet(fillet) = &doc.node(*node)?.kind else { return None };
            Some(Rounding { node: *node, fillet: fillet.clone() })
        })
    };
    let Some(Rounding { node, fillet }) = rounding else {
        row(Area::Trial, "no rounding", "-");
        return;
    };
    let asked = |radius: f64| {
        let mut spec = fillet.clone();
        spec.radius = Value::literal(radius);
        OpRequest::Feature(FeatureOp::Change(Box::new(qymcad_ops::ChangeFeature {
            node,
            spec: FeatureKind::Fillet(spec),
        })))
    };
    let landed = |bench: &mut Bench, request: &OpRequest, began: Instant| {
        let mut answer = preview(bench, request);
        while matches!(answer, Preview::Pending) {
            let _tick = bench.tick();
            answer = preview(bench, request);
            if matches!(answer, Preview::Pending) {
                std::thread::sleep(std::time::Duration::from_millis(1));
            }
            assert!(began.elapsed() < std::time::Duration::from_secs(900), "the trial did not answer");
        }
        answer
    };
    let began = Instant::now();
    for radius in [2.5, 3.0] {
        let request = asked(radius);
        let _asked = preview(bench, &request);
        bench.skip_pause();
        let until = Instant::now() + std::time::Duration::from_millis(300);
        while Instant::now() < until {
            let _tick = bench.tick();
            let _asked = preview(bench, &request);
            std::thread::sleep(std::time::Duration::from_millis(1));
        }
    }
    let last = asked(4.0);
    let _asked = preview(bench, &last);
    bench.skip_pause();
    let answer = landed(bench, &last, began);
    row(
        Area::Trial,
        "retyped 2.5, 3, 4: the preview of 4 landed after, ms",
        format!("{} ({})", began.elapsed().as_millis(), said(&answer)),
    );
    let began = Instant::now();
    let alone = asked(3.5);
    let _asked = preview(bench, &alone);
    bench.skip_pause();
    let answer = landed(bench, &alone, began);
    row(Area::Trial, "the preview of 3.5 alone, ms", format!("{} ({})", began.elapsed().as_millis(), said(&answer)));
}

/// The last rounding of the document: its node and its operation.
struct Rounding {
    node: qymcad_doc::Id<qymcad_doc::Node>,
    fillet: FilletFeature,
}
