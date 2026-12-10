//! THE SEAM OF A ROUND FACE DOES NOT DECIDE A BLEND: the seam stands where the face happened to be made, not on the
//! shape, so a blend of an edge that ends on it - the seam running straight on from its end - answers as the same blend
//! of the same body turned half a turn, the seam far off: both built to one volume, or both refused. And the seam of a
//! round face made of arcs stands inside an arc, never on a point where two arcs met.
//!
//! The round trip of the contract (`qymcad-occt` tests `contract/seams.rs`) cuts the quarter right through the body
//! and runs four blends; these rows add the quarter cut partway, so the seam runs on past the end of the edge, the
//! blends it does not run (a rounding of radii given at the vertices, a bevel of every edge), and the yellow note of an
//! edge left out, which a volume compared alone does not see.
//!
//! Reported behaviour: of eight edges of a symmetric part one would not take any radius, the seam of the round corner
//! beside it running up from its end.

use qymcad_curve2::wire::{ProfileWire, encode_curves};
use qymcad_curve2::{Arc2, Curve, Segment2, Sweep};
use qymcad_kernel_port::{
    Answer, BodyKey, BoxReading, ChamferAsk, ChamferSize, Combine, EdgeChoice, EdgeInfo, FilletAsk, FilletRadius,
    Intent, Junction, LandingNote, NameId, NameLookup, PrimitiveAsk, PrimitiveShape, PrismAsk, PrismReach, Profiles,
    Question, RadiusAt, ToolEnds, ToolSpan, Work,
};
use qymcad_math::{Angle, Box3, Frame3, Length, Placement, Point2, Point3, Span2, Vec3};

use crate::contract::fixture::{Ask, Kernel, Lands, on_table, rectangle};
use crate::contract::invariant::Held;
use crate::contract::naming::kit::{ByPlace, bar, kind_of};
use crate::contract::seams::{Quarter, Round, SAME_VOLUME, blends, rounds};

/// The round body.
const ROUND: u64 = 1;
/// The body with its quarter cut out.
const CUT: u64 = 2;
/// The blend.
const BLENDED: u64 = 3;

/// The least change of volume a blend that took its edge makes, mm^3: a rounding of R0.3 along an edge 4 long takes
/// 0.08 mm^3; the release told "changed nothing" under 1e-3.
const CHANGED: f64 = 1e-3;

/// How far off the plane y = 0 a point of the edge on the line of the cut may lie, mm.
const ON_THE_LINE: f64 = 1e-3;

/// How far the quarter is cut.
#[derive(Clone, Copy, Debug)]
enum Depth {
    /// Right through the body: the edge on the seam ends where the seam ends.
    Through,
    /// Up to two thirds of the height of the body: the seam runs on past the end of the edge.
    Partway,
}

/// What a blend asks of the edge on the line of the cut.
#[derive(Clone, Copy)]
enum BlendWork {
    /// The edge by its name alone.
    Named(fn(NameId) -> Work),
    /// The edge with its ends: a rounding given a radius at a vertex.
    WithEnds(fn(&EdgeInfo) -> Work),
}

/// A blend of the edge on the line of the cut.
struct Tool {
    /// The name a fault is told under.
    name: &'static str,
    /// The work.
    work: BlendWork,
    /// How far the blend at the seam and turned away may stand apart, as a share of the volume.
    same: f64,
}

/// The blends the round trip of the contract does not run.
fn new_tools() -> Vec<Tool> {
    vec![
        Tool {
            name: "a rounding of R0.4, R0.6 at the lower end of the edge",
            // the lower end - of two as low, the one nearer the axis - not the start: the body turned half a turn
            // walks the edge the other way
            work: BlendWork::WithEnds(|edge| {
                let a = edge.edge.start;
                let b = edge.edge.end;
                let a_first = a.z.total_cmp(&b.z).then(a.x.abs().total_cmp(&b.x.abs())).is_le();
                let lower = if a_first { a } else { b };
                Work::Fillet(FilletAsk {
                    spans: Vec::new(),
                    partial: qymcad_kernel_port::FilletPartial::Whole,
                    overflow: qymcad_kernel_port::BlendOverflow::KeepEdge,
                    edges: EdgeChoice::Named { edges: vec![edge.edge.name] },
                    radius: FilletRadius::Varied {
                        default: Length::mm(0.4),
                        at: vec![RadiusAt { at: lower, radius: Length::mm(0.6) }],
                        along: Vec::new(),
                        transition: qymcad_kernel_port::RadiusTransition::Smooth,
                    },
                    chain: qymcad_kernel_port::ChainReach::Tangent,
                    corner: qymcad_kernel_port::FilletCorner::Ball,
                    section: qymcad_kernel_port::FilletSection::Circular,
                    turned: Vec::new(),
                })
            }),
            same: SAME_VOLUME,
        },
        Tool {
            name: "every edge bevelled 0.3",
            work: BlendWork::Named(|_| {
                Work::Chamfer(ChamferAsk {
                    overflow: qymcad_kernel_port::BlendOverflow::KeepEdge,
                    edges: EdgeChoice::Every,
                    size: ChamferSize::Equal { leg: Length::mm(0.3) },
                    sets: Vec::new(),
                    turned: Vec::new(),
                    chain: qymcad_kernel_port::ChainReach::Tangent,
                    corner: qymcad_kernel_port::ChamferCorner::Flat,
                    partial: qymcad_kernel_port::FilletPartial::Whole,
                    spans: Vec::new(),
                })
            }),
            same: SAME_VOLUME,
        },
    ]
}

/// Every blend: those of the round trip of the contract and the new ones.
fn every_tool() -> Vec<Tool> {
    let mut all: Vec<Tool> =
        blends().into_iter().map(|b| Tool { name: b.name, work: BlendWork::Named(b.work), same: b.same }).collect();
    all.extend(new_tools());
    all
}

/// What one blend came to.
enum Outcome {
    /// Built, of this volume.
    Took {
        /// The volume.
        volume: f64,
    },
    /// Refused, with the reason.
    Refused {
        /// The reason, as told.
        why: String,
    },
    /// Built wrong or set up wrong: the words.
    Fault {
        /// What went wrong.
        what: String,
    },
}

impl Outcome {
    /// What it came to, in words for a fault.
    fn told(&self) -> String {
        match self {
            Outcome::Took { volume } => format!("built, {volume:.6} mm^3"),
            Outcome::Refused { why } => format!("refused {why}"),
            Outcome::Fault { what } => what.clone(),
        }
    }
}

/// `round` landed with its quarter on `quarter` cut out to `depth`.
fn cut(k: &mut Kernel, round: &Round, quarter: Quarter, depth: Depth) -> Result<(), String> {
    k.apply(Ask::new_body(ROUND, (round.work)())).map_err(|r| format!("not built: {:?}", r.reason))?;
    let corner = quarter.corner();
    let height = match depth {
        Depth::Through => 80.0,
        Depth::Partway => {
            let answer = k.ask(&Question::Bounds { body: BodyKey::from_bits(ROUND), reading: BoxReading::Exact });
            let Answer::Bounds(Box3::Spanned(span)) = answer else { return Err(format!("a box answered {answer:?}")) };
            span.min.z + 2.0 / 3.0 * (span.max.z - span.min.z) - corner.z
        }
    };
    let tool = crate::contract::fixture::block_at(Vec3 { x: 40.0, y: 40.0, z: height }, corner, Combine::Cut);
    k.apply(Ask::on(Lands { body: CUT, from: ROUND }, tool, Intent::RemovesVolumeInside))
        .map(|_| ())
        .map_err(|r| format!("the quarter was not cut: {:?}", r.reason))
}

/// The edge the cut leaves on the line y = 0 on the side of `quarter`: the one farthest from the axis. The whole edge
/// lies in the plane y = 0: the middle of a rim circle lies on it too, half a turn round from the seam, as far out.
fn edge_on_the_line(k: &Kernel, quarter: Quarter) -> Result<EdgeInfo, String> {
    let sign = quarter.sign();
    k.edges(CUT)
        .into_iter()
        .filter(|e| {
            e.junction != Junction::Seam
                && e.polyline.iter().all(|p| p.y.abs() < ON_THE_LINE)
                && sign * e.edge.middle.x > 0.1
        })
        .max_by(|a, b| (sign * a.edge.middle.x).total_cmp(&(sign * b.edge.middle.x)))
        .ok_or_else(|| String::from("no edge of the cut on the line y = 0"))
}

/// What `tool` makes of the edge on the line of a quarter cut out of `round`.
fn blended(round: &Round, quarter: Quarter, depth: Depth, tool: &Tool) -> Outcome {
    let mut k = Kernel::new();
    if let Err(what) = cut(&mut k, round, quarter, depth) {
        return Outcome::Fault { what };
    }
    let edge = match edge_on_the_line(&k, quarter) {
        Ok(edge) => edge,
        Err(what) => return Outcome::Fault { what },
    };
    let before = k.volume(CUT);
    let work = match tool.work {
        BlendWork::Named(work) => work(edge.edge.name),
        BlendWork::WithEnds(work) => work(&edge),
    };
    let held = Held::read(&mut k, &[CUT]);
    let landed = k.apply(Ask::on(Lands { body: BLENDED, from: CUT }, work, Intent::ChangesFaces));
    if let Some(what) = held.changed(&mut k) {
        return Outcome::Fault { what };
    }
    match landed {
        Err(refusal) => Outcome::Refused { why: format!("{:?}; noted {:?}", refusal.reason, k.notes()) },
        Ok(landed) => {
            let dropped = landed.notes.iter().find(|n| matches!(n, LandingNote::EdgesDropped { .. }));
            if let Some(note) = dropped {
                return Outcome::Fault { what: format!("built, leaving edges out: {note:?}") };
            }
            let volume = k.volume(BLENDED);
            if (volume - before).abs() < CHANGED {
                return Outcome::Fault { what: format!("changed nothing ({before:.6} -> {volume:.6})") };
            }
            // every element of the blend named by its recipe: the moving of seams remakes the edges of the faces
            // beside a joined face, and an edge it lost track of is named by where it lies
            let table: &dyn NameLookup = &*k.table;
            let below = bar(table, &landed, ByPlace::Refused, kind_of(&k, &landed));
            if !below.is_empty() {
                return Outcome::Fault { what: format!("built {volume:.6} mm^3, named below the bar: {below:?}") };
            }
            Outcome::Took { volume }
        }
    }
}

/// Every pair of `tools` x every round body cut to `depth`, at the seam and turned half a turn: the faults, and the
/// cases neither took, told apart (the geometry's, not the seam's).
fn round_trip(depth: Depth, tools: &[Tool]) -> Vec<String> {
    let mut faults = Vec::new();
    for round in rounds() {
        for tool in tools {
            let what = format!("{}, {:?}, {}", round.name, depth, tool.name);
            let at = blended(&round, Quarter::AtTheSeam, depth, tool);
            let away = blended(&round, Quarter::TurnedHalfATurn, depth, tool);
            match (at, away) {
                (Outcome::Took { volume: a }, Outcome::Took { volume: b }) if (a - b).abs() <= tool.same * b.abs() => {}
                (Outcome::Refused { .. }, Outcome::Refused { .. }) => {}
                (at, away) => faults.push(format!("{what}: at the seam {}; turned away {}", at.told(), away.told())),
            }
        }
    }
    faults
}

#[test]
fn every_blend_of_an_edge_the_seam_runs_on_from_answers_as_the_same_blend_turned_half_a_turn() {
    let faults = round_trip(Depth::Partway, &every_tool());
    assert!(faults.is_empty(), "blends on a seam running on from the edge ({}):\n{}", faults.len(), faults.join("\n"));
}

#[test]
fn a_rounding_by_vertices_and_a_bevel_of_every_edge_on_the_seam_answer_as_turned_half_a_turn() {
    let faults = round_trip(Depth::Through, &new_tools());
    assert!(faults.is_empty(), "blends on the seam ({}):\n{}", faults.len(), faults.join("\n"));
}

/// The cylinder R5 x 6 with the quarter x 0..10, y -10..0 cut 4 deep from its foot, as a sketch on its base cuts it:
/// the upright edge at (5, 0) from z 0 to 4 lies under the seam, which runs on up to z 6.
fn a_cylinder_cut_at_its_foot(k: &mut Kernel) {
    let shape = PrimitiveShape::Cylinder { radius: Length::mm(5.0), height: Length::mm(6.0) };
    let cylinder = Work::Primitive(PrimitiveAsk { shape, placement: Placement::IDENTITY, combine: Combine::NewBody });
    k.apply(Ask::new_body(ROUND, cylinder)).expect("setup: the cylinder");
    let quarter = rectangle(Span2 { min: Point2 { x: 0.0, y: -10.0 }, max: Point2 { x: 10.0, y: 0.0 } });
    let reach =
        PrismReach::Span(ToolSpan { start: Length::mm(0.0), length: Length::mm(4.0), ends: ToolEnds::OneSidedCut });
    let work = Work::Prism(PrismAsk { profiles: on_table(quarter), reach, combine: Combine::Cut });
    k.apply(Ask::on(Lands { body: CUT, from: ROUND }, work, Intent::RemovesVolumeInside)).expect("setup: the cut");
}

#[test]
fn an_upright_edge_under_the_seam_of_a_cylinder_takes_a_rounding_and_a_bevel_of_1() {
    let tools: [Tool; 2] = [
        Tool {
            name: "a rounding R1",
            work: BlendWork::Named(|edge| {
                Work::Fillet(FilletAsk {
                    spans: Vec::new(),
                    partial: qymcad_kernel_port::FilletPartial::Whole,
                    overflow: qymcad_kernel_port::BlendOverflow::KeepEdge,
                    edges: EdgeChoice::Named { edges: vec![edge] },
                    radius: FilletRadius::Constant { radius: Length::mm(1.0) },
                    chain: qymcad_kernel_port::ChainReach::Tangent,
                    corner: qymcad_kernel_port::FilletCorner::Ball,
                    section: qymcad_kernel_port::FilletSection::Circular,
                    turned: Vec::new(),
                })
            }),
            same: SAME_VOLUME,
        },
        Tool {
            name: "a bevel of 1",
            work: BlendWork::Named(|edge| {
                Work::Chamfer(ChamferAsk {
                    overflow: qymcad_kernel_port::BlendOverflow::KeepEdge,
                    edges: EdgeChoice::Named { edges: vec![edge] },
                    size: ChamferSize::Equal { leg: Length::mm(1.0) },
                    sets: Vec::new(),
                    turned: Vec::new(),
                    chain: qymcad_kernel_port::ChainReach::Tangent,
                    corner: qymcad_kernel_port::ChamferCorner::Flat,
                    partial: qymcad_kernel_port::FilletPartial::Whole,
                    spans: Vec::new(),
                })
            }),
            same: SAME_VOLUME,
        },
    ];
    let mut faults = Vec::new();
    for tool in &tools {
        let mut k = Kernel::new();
        a_cylinder_cut_at_its_foot(&mut k);
        let upright = Point3 { x: 5.0, y: 0.0, z: 2.0 };
        let Some(edge) = k.edges(CUT).into_iter().find(|e| e.edge.middle.distance(upright) < 1e-3) else {
            faults.push(format!("{}: setup: no upright edge at (5, 0, 2)", tool.name));
            continue;
        };
        let before = k.volume(CUT);
        let work = match tool.work {
            BlendWork::Named(work) => work(edge.edge.name),
            BlendWork::WithEnds(work) => work(&edge),
        };
        match k.apply(Ask::on(Lands { body: BLENDED, from: CUT }, work, Intent::ChangesFaces)) {
            Err(refusal) => faults.push(format!("{}: refused {:?}", tool.name, refusal.reason)),
            Ok(landed) if !landed.notes.is_empty() => faults.push(format!("{}: noted {:?}", tool.name, landed.notes)),
            Ok(_) => {
                let after = k.volume(BLENDED);
                if (after - before).abs() <= 0.1 {
                    faults.push(format!("{}: changed nothing ({before:.2} -> {after:.2})", tool.name));
                }
            }
        }
    }
    assert!(faults.is_empty(), "the upright edge under the seam:\n{}", faults.join("\n"));
}

/// The post: the body made of the two regions the line x = 2 cuts a circle of radius `r` about the origin into,
/// pushed 6 up; its round face is one face of two arcs, meeting at (2, +-sqrt(r^2 - 4)).
const POST: u64 = 11;
/// The boss x 2..20, y -20..20, 4 high, joined to the post: its wall x = 2 meets the post along the lines through
/// the points where the arcs met.
const BOSS: u64 = 12;
/// The rounding R1 of the two upright edges where the boss meets the post.
const ROUNDED: u64 = 13;

/// The two regions of the circle of radius `r` cut by the line x = 2: the larger first.
fn halves(r: f64) -> Vec<ProfileWire> {
    let theta = (2.0 / r).acos();
    let low = Point2 { x: 2.0, y: -r * theta.sin() };
    let high = Point2 { x: 2.0, y: r * theta.sin() };
    let arc = |start: f64, sweep: f64| {
        Curve::Round(Arc2 {
            centre: Point2 { x: 0.0, y: 0.0 },
            radius: r,
            start: Angle::radians(start),
            sweep: Sweep::Part(Angle::radians(sweep)),
        })
    };
    let larger = encode_curves(&[
        arc(theta, std::f64::consts::TAU - 2.0 * theta),
        Curve::Line(Segment2 { from: low, to: high }),
    ]);
    let smaller = encode_curves(&[arc(-theta, 2.0 * theta), Curve::Line(Segment2 { from: high, to: low })]);
    vec![larger, smaller]
}

/// The post of radius `r`, the boss and the rounding, built in `k` over whatever they were before (the keys are the
/// nodes of a timeline, an edit of `r` rebuilding them); the faults of the seams and of the rounding.
fn post_and_boss(k: &mut Kernel, r: f64) -> Vec<String> {
    let mut faults = Vec::new();
    let reach = |length: f64| {
        PrismReach::Span(ToolSpan { start: Length::mm(0.0), length: Length::mm(length), ends: ToolEnds::Kept })
    };
    let post = Work::Prism(PrismAsk {
        profiles: Profiles { plane: Frame3::WORLD, regions: halves(r) },
        reach: reach(6.0),
        combine: Combine::NewBody,
    });
    if let Err(refusal) = k.apply(Ask::new_body(POST, post)) {
        return vec![format!("r = {r}: the post was not built: {:?}", refusal.reason)];
    }
    let boss_profile = rectangle(Span2 { min: Point2 { x: 2.0, y: -20.0 }, max: Point2 { x: 20.0, y: 20.0 } });
    let boss = Work::Prism(PrismAsk { profiles: on_table(boss_profile), reach: reach(4.0), combine: Combine::Add });
    if let Err(refusal) = k.apply(Ask::on(Lands { body: BOSS, from: POST }, boss, Intent::AddsVolume)) {
        return vec![format!("r = {r}: the boss was not built: {:?}", refusal.reason)];
    }
    for seam in k.edges(POST).into_iter().filter(|e| e.junction == Junction::Seam) {
        if (seam.edge.middle.x - 2.0).abs() < 1e-6 {
            faults.push(format!(
                "r = {r}: the seam of the post stands where the arcs met, at ({:.3}, {:.3})",
                seam.edge.middle.x, seam.edge.middle.y
            ));
        }
    }
    let up = Vec3 { x: 0.0, y: 0.0, z: 1.0 };
    let meeting: Vec<NameId> = k
        .edges(BOSS)
        .into_iter()
        .filter(|e| {
            let m = e.edge.middle;
            e.edge.tangent.get().dot(up).abs() > 0.99
                && (m.x - 2.0).abs() < 1e-6
                && m.y.abs() < 10.0
                && (m.z - 2.0).abs() < 1e-6
        })
        .map(|e| e.edge.name)
        .collect();
    if meeting.len() != 2 {
        faults.push(format!("r = {r}: setup: the boss meets the post along {} edges, not 2", meeting.len()));
        return faults;
    }
    let rounding = Work::Fillet(FilletAsk {
        spans: Vec::new(),
        partial: qymcad_kernel_port::FilletPartial::Whole,
        overflow: qymcad_kernel_port::BlendOverflow::KeepEdge,
        edges: EdgeChoice::Named { edges: meeting },
        radius: FilletRadius::Constant { radius: Length::mm(1.0) },
        chain: qymcad_kernel_port::ChainReach::Tangent,
        corner: qymcad_kernel_port::FilletCorner::Ball,
        section: qymcad_kernel_port::FilletSection::Circular,
        turned: Vec::new(),
    });
    match k.apply(Ask::on(Lands { body: ROUNDED, from: BOSS }, rounding, Intent::ChangesFaces)) {
        Err(refusal) => faults.push(format!("r = {r}: the rounding refused: {:?}", refusal.reason)),
        Ok(landed) if !landed.notes.is_empty() => {
            faults.push(format!("r = {r}: the rounding left edges out: {:?}", landed.notes));
        }
        Ok(_) => {}
    }
    faults
}

#[test]
fn the_seam_of_a_post_of_two_arcs_stands_inside_an_arc_and_the_edge_at_their_joint_is_rounded() {
    let mut k = Kernel::new();
    let mut faults = post_and_boss(&mut k, 5.0);
    // the radius edited: the points where the arcs meet move along the line, the seam moves within its arc
    faults.extend(post_and_boss(&mut k, 5.5));
    assert!(faults.is_empty(), "{}", faults.join("\n"));
}
