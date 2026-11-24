//! A FAULT OF OCCT NEVER ENDS THE PROGRAM: what OCCT faults or throws on comes back as a refusal, and the session goes
//! on answering. Four kinds of input, each a table: roundings of the arc of an R10 rounding on a staircase tried one
//! radius after another (R9.9999998 read memory OCCT does not own inside `BRepFilletAPI` and ended the released
//! process with SIGSEGV), bytes that are no exchange file or half of one, geometry of no area or no height, and a
//! stored body with an edge OCCT cannot sample (an offset curve over a B-spline whose first four poles stand at one
//! point), which must lose its own line only.

use std::sync::Arc;

use qymcad_curve2::wire::encode_curves;
use qymcad_kernel_port::{
    Answer, BodyBlob, BodyKey, BooleanAsk, BoxReading, ChamferAsk, ChamferSize, Combine, EdgeChoice, EdgeName,
    EndFaces, ExactFormat, ExchangeSource, FacePair, Intent, Joining, NameId, NoNames, PrismAsk, Question,
    ReferenceFace, RefusalReason, ReleasedBodies, ReleasedName, ReleasedRecipe, ShapeBytes, Work,
};
use qymcad_math::{AxisLine, Box3, Length, Point2, Point3, Span2, Unit3};

use crate::contract::fixture::{Ask, Kernel, Lands, on_table, rectangle};
use crate::contract::matrix::fillet;
use crate::contract::merges::up;
use crate::contract::naming::kit::polygon;
use crate::contract::refusals::revolve;

/// How far the middle of an edge picked by a point may stand from it, mm: the staircase's edges stand 10 mm apart.
const PICKED_WITHIN: f64 = 0.2;

/// The bodies of the staircase: the steps, then each step blended.
const STEPS: u64 = 1;
/// The first step chamfered 10 x 10.
const FIRST: u64 = 2;
/// The second step rounded R10: the body the radii are tried on.
const ROUNDED: u64 = 3;
/// The third step chamfered 10 x 30.
const THIRD: u64 = 4;
/// The line of the first chamfer on the near side rounded R2.
const NEAR: u64 = 6;

/// A prism of `profile` on the world XY plane, `length` high, a body of its own.
fn prism(profile: qymcad_curve2::wire::ProfileWire, length: f64) -> Work {
    Work::Prism(PrismAsk { profiles: on_table(profile), reach: up(length), combine: Combine::NewBody })
}

/// The edge of `body` whose middle stands at `at`, or why the setup does not hold.
fn edge_at(k: &Kernel, body: u64, at: Point3) -> Result<NameId, String> {
    let name = k.edge(body, at);
    let edges = k.edges(body);
    let found = edges.iter().find(|e| e.edge.name == name).ok_or_else(|| format!("setup: no edge of body {body}"))?;
    let off = found.edge.middle.distance(at);
    (off < PICKED_WITHIN)
        .then_some(name)
        .ok_or_else(|| format!("setup: no edge of body {body} stands at {at:?}, the nearest {off:.3} mm off"))
}

/// A chamfer of `edge` with legs `first` and `second` measured from `from`.
fn chamfer(edge: NameId, legs: [f64; 2], from: ReferenceFace) -> Work {
    let [first, second] = legs;
    Work::Chamfer(ChamferAsk {
        overflow: qymcad_kernel_port::BlendOverflow::KeepEdge,
        edges: EdgeChoice::Named { edges: vec![edge] },
        size: ChamferSize::TwoLegs { first: Length::mm(first), second: Length::mm(second), from },
        sets: Vec::new(),
        turned: Vec::new(),
        chain: qymcad_kernel_port::ChainReach::Tangent,
        corner: qymcad_kernel_port::ChamferCorner::Flat,
    })
}

/// The staircase of the report, each blend landed as a node builds it. Across the steps X, up Y, along Z: three steps
/// 10 high, 50 deep along Z, their fronts at X = 0, 10 and 20; the first chamfered 10 x 10, the second rounded R10,
/// the third chamfered 10 x 30 across its whole top (7500 mm^3 taken), each eating its faces whole; then the line of
/// the first chamfer on the near side rounded R2.
fn staircase(k: &mut Kernel) -> Result<(), String> {
    let p = |x: f64, y: f64| Point2 { x, y };
    let corners = [
        p(0.0, 0.0),
        p(50.0, 0.0),
        p(50.0, 30.0),
        p(20.0, 30.0),
        p(20.0, 20.0),
        p(10.0, 20.0),
        p(10.0, 10.0),
        p(0.0, 10.0),
    ];
    let steps = prism(encode_curves(&polygon(&corners)), 50.0);
    k.apply(Ask::new_body(STEPS, steps)).map_err(|r| format!("the steps: {r:?}"))?;
    let e = edge_at(k, STEPS, Point3 { x: 0.0, y: 10.0, z: 25.0 })?;
    let work = chamfer(e, [10.0, 10.0], ReferenceFace::FirstSide);
    k.apply(Ask::on(Lands { body: FIRST, from: STEPS }, work, Intent::ChangesFaces))
        .map_err(|r| format!("the first step chamfered 10 x 10: {r:?}"))?;
    let e = edge_at(k, FIRST, Point3 { x: 10.0, y: 20.0, z: 25.0 })?;
    k.apply(Ask::on(Lands { body: ROUNDED, from: FIRST }, fillet(vec![e], 10.0), Intent::ChangesFaces))
        .map_err(|r| format!("the second step rounded R10: {r:?}"))?;
    let e = edge_at(k, ROUNDED, Point3 { x: 20.0, y: 30.0, z: 25.0 })?;
    let before = k.volume(ROUNDED);
    let mut third = false;
    for from in [ReferenceFace::FirstSide, ReferenceFace::SecondSide] {
        let work = chamfer(e, [10.0, 30.0], from);
        let landed = k.apply(Ask::on(Lands { body: THIRD, from: ROUNDED }, work, Intent::ChangesFaces));
        if landed.is_ok() && (k.volume(THIRD) - (before - 7500.0)).abs() < 1.0 {
            third = true;
            break;
        }
        k.session().drop_body(BodyKey::from_bits(THIRD));
    }
    if !third {
        return Err(String::from("setup: the third step is not chamfered 10 x 30 across its whole top"));
    }
    let e = edge_at(k, THIRD, Point3 { x: 5.0, y: 5.0, z: 50.0 })?;
    k.apply(Ask::on(Lands { body: NEAR, from: THIRD }, fillet(vec![e], 2.0), Intent::ChangesFaces))
        .map_err(|r| format!("the line of the first chamfer rounded R2: {r:?}"))?;
    Ok(())
}

/// How far the box of `body` stands past `around`, mm, the most of its six sides; `None` for a body with no box.
fn past(k: &Kernel, body: u64, around: Box3) -> Option<f64> {
    let Answer::Bounds(Box3::Spanned(got)) =
        k.ask(&Question::Bounds { body: BodyKey::from_bits(body), reading: BoxReading::Exact })
    else {
        return None;
    };
    let Box3::Spanned(src) = around else { return None };
    let low = [src.min.x - got.min.x, src.min.y - got.min.y, src.min.z - got.min.z];
    let high = [got.max.x - src.max.x, got.max.y - src.max.y, got.max.z - src.max.z];
    Some(low.into_iter().chain(high).fold(0.0_f64, f64::max))
}

/// THE ROUNDINGS OF THE ARC OF THE R10, one radius after another on the same body, as a person trying radii does:
/// each tried, then landed, gives a body inside the box of its source grown by the radius, or a refusal; R9.9999998
/// after them faulted inside OCCT. The session answers a block after the last of them.
#[test]
fn a_fault_inside_a_rounding_is_a_refusal_and_the_session_goes_on() {
    let mut k = Kernel::new();
    staircase(&mut k).unwrap_or_else(|why| panic!("{why}"));
    let arc = edge_at(&k, ROUNDED, Point3 { x: 12.93, y: 17.07, z: 0.0 }).unwrap_or_else(|why| panic!("{why}"));
    let Answer::Bounds(around) =
        k.ask(&Question::Bounds { body: BodyKey::from_bits(ROUNDED), reading: BoxReading::Exact })
    else {
        panic!("setup: the rounded staircase has no box");
    };
    let mut faults = Vec::new();
    for (place, radius) in (20_u64..).zip([0.5, 1.0, 2.0, 2.0 * (1.0 - 2e-8), 3.0, 5.0, 9.999_999_8]) {
        let ask = || Ask::on(Lands { body: place, from: ROUNDED }, fillet(vec![arc], radius), Intent::ChangesFaces);
        let _tried = k.trial(ask());
        if k.apply(ask()).is_ok() {
            match past(&k, place, around) {
                Some(out) if out <= radius + 1e-3 => {}
                Some(out) => faults.push(format!("R{radius}: a body {out:.3} mm past the box of its source")),
                None => faults.push(format!("R{radius}: landed with no box")),
            }
        }
    }
    let alive = k.apply(Ask::new_body(99, prism(square(), 10.0)));
    if alive.is_err() {
        faults.push(format!("after the roundings the session builds no block: {alive:?}"));
    }
    assert!(faults.is_empty(), "{}", faults.join("\n"));
}

/// BYTES THAT ARE NO EXCHANGE FILE, OR HALF OF ONE, are read as nothing or refused: rubbish with no header, and the
/// first half of a STEP and of an IGES file of a block written by this kernel - a header and a body cut off, the most
/// treacherous case. What comes through lands sound or refused; the session answers after every case.
#[test]
fn rubbish_and_half_a_file_are_read_as_nothing_or_refused() {
    let rubbish: &[u8] = b"\x00\x01\x02 not a step file at all \xff\xfe";
    let mut faults = Vec::new();
    for format in [ExactFormat::Step, ExactFormat::Iges] {
        let mut k = Kernel::new();
        let read = k.session().read(&ExchangeSource::Bytes { bytes: Arc::from(rubbish.to_vec()) }, format);
        if let Ok(tree) = read
            && !tree.solids.is_empty()
        {
            faults.push(format!("{format:?}: rubbish read as {} solids", tree.solids.len()));
        }
        let whole = crate::contract::fuzz::written(&mut k, format);
        let half = whole[..whole.len() / 2].to_vec();
        if let Ok(tree) = k.session().read(&ExchangeSource::Bytes { bytes: Arc::from(half) }, format) {
            for (place, solid) in (10_u64..).zip(tree.solids) {
                let landed = crate::contract::fuzz::landed_sound(&mut k, solid.shape, place);
                faults.extend(landed.map(|f| format!("{format:?}, half a file: {f}")));
            }
        }
        if k.session().mesh(BodyKey::from_bits(1)).is_err() {
            faults.push(format!("{format:?}: after the bytes the block written is no longer drawn"));
        }
    }
    assert!(faults.is_empty(), "{}", faults.join("\n"));
}

/// One degenerate input and the body it would land as.
struct Degenerate {
    /// What it is, as a fault names it.
    name: &'static str,
    /// The work.
    work: fn() -> Work,
}

/// A profile of no area: three corners at one point.
fn no_area() -> qymcad_curve2::wire::ProfileWire {
    encode_curves(&polygon(&[Point2 { x: 0.0, y: 0.0 }; 3]))
}

/// The square 10 x 10 at the origin.
fn square() -> qymcad_curve2::wire::ProfileWire {
    rectangle(Span2 { min: Point2 { x: 0.0, y: 0.0 }, max: Point2 { x: 10.0, y: 10.0 } })
}

/// GEOMETRY OF NO AREA OR NO HEIGHT IS REFUSED, NEVER A CRASH: OCCT throws on these rather than returning. A profile
/// of no area pushed and turned, a square pushed by nothing; then the session still builds and draws a block; two
/// blocks apart kept by each other come to nothing; the block asked at a deflection below zero and at the largest
/// number is answered or refused, and drawn as it should after them.
#[test]
fn degenerate_geometry_is_refused_and_the_session_goes_on() {
    let rows = [
        Degenerate { name: "a profile of no area pushed 10", work: || prism(no_area(), 10.0) },
        Degenerate { name: "a square pushed 0", work: || prism(square(), 0.0) },
        Degenerate {
            name: "a profile of no area turned a whole turn",
            work: || revolve(no_area(), AxisLine { origin: Point3::ORIGIN, direction: Unit3::Y }),
        },
    ];
    let mut k = Kernel::new();
    let mut faults = Vec::new();
    for row in rows {
        if let Ok(landed) = k.apply(Ask::new_body(5, (row.work)())) {
            faults.push(format!("{}: landed as {:?}, not refused", row.name, landed.body));
        }
        k.session().drop_body(BodyKey::from_bits(5));
    }
    match k.apply(Ask::new_body(6, prism(square(), 10.0))) {
        Ok(landed) if !landed.built.mesh().triangles().is_empty() => {}
        other => faults.push(format!("after the degenerate inputs a block lands as {other:?}")),
    }
    // the block kept by a block 100 off, which it does not meet: refused as having nothing in common, never a crash
    let far = rectangle(Span2 { min: Point2 { x: 100.0, y: 100.0 }, max: Point2 { x: 110.0, y: 110.0 } });
    if k.apply(Ask::new_body(7, prism(far, 10.0))).is_ok() {
        let kept = Work::Boolean(BooleanAsk { tool: BodyKey::from_bits(7), joining: Joining::Intersect });
        match k.apply(Ask::on(Lands { body: 8, from: 6 }, kept, Intent::KeepsVolumeInside)) {
            Err(refused) if refused.reason == RefusalReason::NothingInCommon => {}
            Err(refused) => faults.push(format!("two blocks apart intersect refused as {:?}", refused.reason)),
            Ok(landed) => faults.push(format!("two blocks apart intersect into {:?}, not refused", landed.body)),
        }
    } else {
        faults.push(String::from("the block far off does not land"));
    }
    // the block drawn at a deflection below zero and at the largest number: answered or refused, and after them the
    // session draws it as it should
    for absurd in [-5.0, f64::MAX] {
        let _either =
            k.session().ask(&Question::ExportMesh { body: BodyKey::from_bits(6), deflection: Length::mm(absurd) });
    }
    let drawn = k.session().ask(&Question::ExportMesh { body: BodyKey::from_bits(6), deflection: Length::mm(0.5) });
    if !matches!(&drawn, Ok(Answer::ExportMesh(built)) if !built.mesh().triangles().is_empty()) {
        faults.push(format!("after the absurd deflections the block is drawn as {drawn:?}"));
    }
    assert!(faults.is_empty(), "{}", faults.join("\n"));
}

/// The name of the `index`-th edge of the stored body: its two edges are loose, between no faces, so their names are
/// told apart by the number alone.
fn loose_edge(index: u16) -> EdgeName {
    EdgeName {
        faces: FacePair::of([NameId::from_bits(0x0ed6_e001), NameId::from_bits(0x0ed6_e002)]),
        ends: EndFaces::of([None, None]),
        index,
    }
}

/// A STORED BODY WITH AN EDGE OCCT CANNOT SAMPLE: an offset curve whose basis starts degenerate throws when a point of
/// it is asked for. Loaded from the released blob and drawn, the body gives both edges, the bad one with no points and
/// the straight one whole; the edges asked of it are answered or refused. In the released program the exception left
/// the C bridge and the whole program closed the moment the edges of such a project were drawn.
///
/// The body is `tests/data/unsampled_edge.qymb` of the released kernel (two edges in a compound, descriptors 1 and 2,
/// written by `tests/data/gen_unsampled_edge.cpp` with OCCT 7.9.3).
#[test]
fn an_edge_that_cannot_be_sampled_loses_only_its_own_line() {
    let bytes = include_bytes!("../../data/unsampled_edge.qymb").to_vec();
    let names: Vec<ReleasedName> = [1_u32, 2]
        .into_iter()
        .zip([loose_edge(0), loose_edge(1)])
        .map(|(descriptor, edge)| ReleasedName {
            descriptor,
            name: NameId::of_edge(&edge),
            recipe: ReleasedRecipe::Edge(edge),
        })
        .collect();
    let body = BodyKey::from_bits(1);
    let blobs = vec![BodyBlob { body, shape: ShapeBytes::new(bytes) }];
    let released = ReleasedBodies { blobs, names: names.clone() };
    let mut k = Kernel::new();
    k.session().load_released(&released).expect("the stored body reads");
    let _edges = k.session().ask(&Question::Edges { body });
    let landed = k.session().describe(body, &NoNames).expect("the stored body is described");
    let drawn = |name: NameId| landed.lines.iter().find(|l| l.name == name).map(|l| l.points.len());
    let [bad, straight] = [names[0].name, names[1].name];
    assert_eq!(drawn(bad), Some(0), "the edge on the offset curve is not listed bare: {:?}", landed.lines);
    assert!(drawn(straight).is_some_and(|n| n >= 2), "the straight edge is not drawn whole: {:?}", landed.lines);
}
