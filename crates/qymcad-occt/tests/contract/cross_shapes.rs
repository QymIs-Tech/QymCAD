//! The rows of the cross matrix that carve or grow a body or place it: the profile works (prism, revolve, sweep, loft),
//! primitives meeting the body, blends, holes, the helical groove, booleans, patterns, mirrors and moves. Each finds
//! where to work from the facts of the body and bounds its volume by a hand computation.

use std::f64::consts::{PI, TAU};

use qymcad_curve2::wire::{ProfileWire, encode_curves};
use qymcad_curve2::{Curve, Segment2};
use qymcad_kernel_port::{
    BodyKey, BooleanAsk, ChamferAsk, ChamferSize, Combine, EdgeChoice, FeatureCopy, FeaturePatternAsk, FilletAsk,
    FilletRadius, Hand, HelicalAsk, HelixKind, HelixPitch, HelixRun, HoleAsk, HoleDepth, HoleSite, HoleTool, Intent,
    Joining, LoftAsk, LoftResult, LoftWalls, MirrorAsk, MirrorKeeps, MirrorOf, MoveAsk, OpKind, PatternAsk, PlacedWire,
    PrimitiveAsk, PrimitiveShape, PrismAsk, PrismReach, Profiles, Recess, RevolveAsk, RevolveTurn, SiteName, SweepAsk,
    SweepPath, ToolEnds, ToolSpan, Way, Work,
};
use qymcad_math::{Angle, AxisLine, Frame3, Length, Placement, Plane, Point2, Point3, Span2, Unit3, Vec3};

use super::bodies::{BASE, Facts, FlatFace, frame_into, frame_on};
use super::cross::{AUX, Bound, Expect, Plan, Probe, Size, Sizes};
use super::fixture::{Ask, Kernel, Lands, block_at, rectangle};

/// A square of `side` centred on the origin of its plane.
fn square(side: f64) -> ProfileWire {
    let h = 0.5 * side;
    rectangle(Span2 { min: Point2 { x: -h, y: -h }, max: Point2 { x: h, y: h } })
}

/// A flat face of the body to work on: its largest.
fn flat(facts: &Facts) -> Option<FlatFace> {
    facts.any_flat()
}

/// The rows that carve or grow a body from a profile.
#[expect(clippy::too_many_lines, reason = "one row per profile work: the rows read as one table")]
fn profile_rows() -> Vec<Probe> {
    vec![
        Probe {
            name: "a square pocket cut into the largest flat face",
            kind: OpKind::Prism,
            sizes: Sizes::Ranged,
            plan: |_, f, size| {
                let face = flat(f)?;
                let v = size.length;
                let reach = PrismReach::Span(ToolSpan {
                    start: Length::mm(0.0),
                    length: Length::mm(v),
                    ends: ToolEnds::OneSidedCut,
                });
                let profiles = Profiles { plane: frame_into(face), regions: vec![square(v)] };
                let work = Work::Prism(PrismAsk { profiles, reach, combine: Combine::Cut });
                Some(Plan::on(
                    work,
                    Intent::RemovesVolumeInside,
                    Expect::less(Bound { before: f.volume, limit: f.volume - v * v * v }),
                ))
            },
        },
        Probe {
            name: "a square boss raised on the largest flat face",
            kind: OpKind::Prism,
            sizes: Sizes::Ranged,
            plan: |_, f, size| {
                let face = flat(f)?;
                let v = size.length;
                let reach =
                    PrismReach::Span(ToolSpan { start: Length::mm(0.0), length: Length::mm(v), ends: ToolEnds::Kept });
                let profiles = Profiles { plane: frame_on(face), regions: vec![square(v)] };
                let work = Work::Prism(PrismAsk { profiles, reach, combine: Combine::Add });
                Some(Plan::on(
                    work,
                    Intent::AddsVolume,
                    Expect::more(Bound { before: f.volume, limit: f.volume + v * v * v }),
                ))
            },
        },
        Probe {
            name: "a ring groove turned into the largest flat face about its normal",
            kind: OpKind::Revolve,
            sizes: Sizes::Ranged,
            plan: |_, f, size| {
                let face = flat(f)?;
                let v = size.length;
                let on = frame_on(face);
                let plane = Frame3 { origin: face.at, x: on.x, y: face.normal };
                let ring = rectangle(Span2 { min: Point2 { x: v, y: -v }, max: Point2 { x: 2.0 * v, y: 0.0 } });
                let work = Work::Revolve(RevolveAsk {
                    profiles: Profiles { plane, regions: vec![ring] },
                    axis: AxisLine { origin: face.at, direction: face.normal },
                    turn: RevolveTurn { angle: Angle::radians(TAU), way: Way::Forward },
                    combine: Combine::Cut,
                });
                let removed = PI * 3.0 * v * v * v;
                Some(Plan::on(
                    work,
                    Intent::RemovesVolumeInside,
                    Expect::less(Bound { before: f.volume, limit: f.volume - removed }),
                ))
            },
        },
        Probe {
            name: "a square swept into the largest flat face along its normal",
            kind: OpKind::Sweep,
            sizes: Sizes::Ranged,
            plan: |_, f, size| {
                let face = flat(f)?;
                let v = size.length;
                let into = frame_into(face);
                let side = Frame3 { origin: face.at, x: into.x, y: face.normal.reversed() };
                let line = Curve::Line(Segment2 { from: Point2 { x: 0.0, y: 0.0 }, to: Point2 { x: 0.0, y: v } });
                let path = PlacedWire { plane: side, wire: encode_curves(&[line]) };
                let profiles = Profiles { plane: into, regions: vec![square(v)] };
                let work = Work::Sweep(SweepAsk { profiles, path: SweepPath::Sketch { path }, combine: Combine::Cut });
                Some(Plan::on(
                    work,
                    Intent::RemovesVolumeInside,
                    Expect::less(Bound { before: f.volume, limit: f.volume - v * v * v }),
                ))
            },
        },
        Probe {
            name: "a frustum lofted onto the largest flat face",
            kind: OpKind::Loft,
            sizes: Sizes::Ranged,
            plan: |_, f, size| {
                let face = flat(f)?;
                let v = size.length;
                let low = frame_on(face);
                let high = Frame3 { origin: face.at + face.normal.get() * v, ..low };
                let sections =
                    vec![PlacedWire { plane: low, wire: square(2.0 * v) }, PlacedWire { plane: high, wire: square(v) }];
                let result = LoftResult::Solid { combine: Combine::Add };
                let work = Work::Loft(LoftAsk { sections, walls: LoftWalls::Ruled, result, path: None });
                let frustum = 7.0 / 3.0 * v * v * v;
                Some(Plan::on(
                    work,
                    Intent::AddsVolume,
                    Expect::more(Bound { before: f.volume, limit: f.volume + frustum }),
                ))
            },
        },
    ]
}

/// The rows of primitives meeting the body.
fn primitive_rows() -> Vec<Probe> {
    vec![
        Probe {
            name: "a block added flush with the top over its rim, its top on the top's plane",
            kind: OpKind::Primitive,
            sizes: Sizes::Ranged,
            plan: |_, f, size| {
                let top = f.top()?;
                let v = size.length;
                let at = Point3 { x: f.span.max.x - 0.5 * v, y: top.at.y - 0.5 * v, z: top.at.z - v };
                let work = block_at(Vec3 { x: v, y: v, z: v }, at, Combine::Add);
                Some(Plan::on(
                    work,
                    Intent::AddsVolume,
                    Expect::more(Bound { before: f.volume, limit: f.volume + v * v * v }),
                ))
            },
        },
        Probe {
            name: "a ball cut out at a point of the surface",
            kind: OpKind::Primitive,
            sizes: Sizes::Ranged,
            plan: |_, f, size| {
                let at = f.surface_point();
                let v = size.length;
                let work = Work::Primitive(PrimitiveAsk {
                    shape: PrimitiveShape::Sphere { radius: Length::mm(v) },
                    placement: Placement::shift(at.at.to_vec()),
                    combine: Combine::Cut,
                });
                let ball = 4.0 / 3.0 * PI * v * v * v;
                Some(Plan::on(
                    work,
                    Intent::RemovesVolumeInside,
                    Expect::less(Bound { before: f.volume, limit: f.volume - ball }),
                ))
            },
        },
        Probe {
            name: "the lower part of the body kept by a block",
            kind: OpKind::Primitive,
            sizes: Sizes::Ranged,
            plan: |_, f, size| {
                let e = f.span.max - f.span.min;
                let share = size.length / f.size();
                let at = f.span.min - Vec3 { x: 1.0, y: 1.0, z: 1.0 };
                let work = block_at(
                    Vec3 { x: e.x + 2.0, y: e.y + 2.0, z: 1.0 + e.z * (0.25 + share) },
                    at,
                    Combine::Intersect,
                );
                Some(Plan::on(work, Intent::KeepsVolumeInside, Expect::less(Bound { before: f.volume, limit: 0.0 })))
            },
        },
    ]
}

/// A fillet of `edges` at `radius`.
pub(crate) fn fillet(edges: EdgeChoice, radius: f64) -> Work {
    Work::Fillet(FilletAsk {
        spans: Vec::new(),
        partial: qymcad_kernel_port::FilletPartial::Whole,
        overflow: qymcad_kernel_port::BlendOverflow::KeepEdge,
        edges,
        radius: FilletRadius::Constant { radius: Length::mm(radius) },
        chain: qymcad_kernel_port::ChainReach::Tangent,
        corner: qymcad_kernel_port::FilletCorner::Ball,
        section: qymcad_kernel_port::FilletSection::Circular,
        turned: Vec::new(),
    })
}

/// `work`, a blend, kept on the surface of its faces: a rounding wider than its face is refused saying the largest it
/// holds, where kept on its edge it rolls on the far edge of the face.
pub(crate) fn on_surface(work: Work) -> Work {
    with_overflow(work, qymcad_kernel_port::BlendOverflow::KeepSurface)
}

/// `work`, a blend, running off its faces as `asked` asks.
pub(crate) fn with_overflow(mut work: Work, asked: qymcad_kernel_port::BlendOverflow) -> Work {
    if let Work::Fillet(FilletAsk { overflow, .. }) | Work::Chamfer(ChamferAsk { overflow, .. }) = &mut work {
        *overflow = asked;
    }
    work
}

/// A chamfer of `edges` at `leg`.
pub(crate) fn chamfer(edges: EdgeChoice, leg: f64) -> Work {
    Work::Chamfer(ChamferAsk {
        overflow: qymcad_kernel_port::BlendOverflow::KeepEdge,
        edges,
        size: ChamferSize::Equal { leg: Length::mm(leg) },
        sets: Vec::new(),
        turned: Vec::new(),
        chain: qymcad_kernel_port::ChainReach::Tangent,
        corner: qymcad_kernel_port::ChamferCorner::Flat,
        partial: qymcad_kernel_port::FilletPartial::Whole,
        spans: Vec::new(),
    })
}

/// Edges blended: how long they run and the size of the blend, mm.
#[derive(Clone, Copy)]
struct Blending {
    /// How long the edges run.
    along: f64,
    /// The size of the blend.
    size: f64,
}

/// The bound of the volume a blend moves, either way.
fn blended(f: &Facts, blend: Blending) -> Expect {
    let moved = blend.along * blend.size * blend.size + 1e-6 * f.volume;
    Expect::Between { least: f.volume - moved, most: f.volume + moved }
}

/// The rows of blends: one sharp edge and every edge, rounded and bevelled.
fn blend_rows() -> Vec<Probe> {
    vec![
        Probe {
            name: "the highest sharp edge rounded",
            kind: OpKind::Fillet,
            sizes: Sizes::Ranged,
            plan: |_, f, size| {
                let edge = f.sharp_edge()?;
                let work = fillet(EdgeChoice::Named { edges: vec![edge.edge.name] }, size.length);
                Some(Plan::on(
                    work,
                    Intent::ChangesFaces,
                    blended(f, Blending { along: Facts::length(edge), size: size.length }),
                ))
            },
        },
        Probe {
            name: "every edge rounded",
            kind: OpKind::Fillet,
            sizes: Sizes::Ranged,
            plan: |_, f, size| {
                let along: f64 = f.sharp_edges().into_iter().map(Facts::length).sum();
                if along <= 0.0 {
                    return None;
                }
                Some(Plan::on(
                    fillet(EdgeChoice::Every, size.length),
                    Intent::ChangesFaces,
                    blended(f, Blending { along, size: size.length }),
                ))
            },
        },
        Probe {
            name: "the highest sharp edge bevelled",
            kind: OpKind::Chamfer,
            sizes: Sizes::Ranged,
            plan: |_, f, size| {
                let edge = f.sharp_edge()?;
                let work = chamfer(EdgeChoice::Named { edges: vec![edge.edge.name] }, size.length);
                Some(Plan::on(
                    work,
                    Intent::ChangesFaces,
                    blended(f, Blending { along: Facts::length(edge), size: size.length }),
                ))
            },
        },
        Probe {
            name: "every edge bevelled",
            kind: OpKind::Chamfer,
            sizes: Sizes::Ranged,
            plan: |_, f, size| {
                let along: f64 = f.sharp_edges().into_iter().map(Facts::length).sum();
                if along <= 0.0 {
                    return None;
                }
                Some(Plan::on(
                    chamfer(EdgeChoice::Every, size.length),
                    Intent::ChangesFaces,
                    blended(f, Blending { along, size: size.length }),
                ))
            },
        },
    ]
}

/// A hole of `tool` at the point of the largest flat face.
fn hole_at(face: FlatFace, tool: HoleTool) -> Work {
    let frame = frame_on(face);
    Work::Hole(HoleAsk { tool, sites: vec![HoleSite { frame, name: SiteName::OnFace }] })
}

/// The rows of holes and of the helical groove.
fn hole_rows() -> Vec<Probe> {
    vec![
        Probe {
            name: "a blind hole into the largest flat face",
            kind: OpKind::Hole,
            sizes: Sizes::Ranged,
            plan: |_, f, size| {
                let v = size.length;
                let tool = HoleTool {
                    diameter: Length::mm(v),
                    depth: HoleDepth::Blind { depth: Length::mm(2.0 * v) },
                    recess: Recess::Plain,
                };
                let drilled = 0.5 * PI * v * v * v;
                Some(Plan::on(
                    hole_at(flat(f)?, tool),
                    Intent::RemovesVolumeInside,
                    Expect::less(Bound { before: f.volume, limit: f.volume - drilled }),
                ))
            },
        },
        Probe {
            name: "a counterbored hole through all from the largest flat face",
            kind: OpKind::Hole,
            sizes: Sizes::Ranged,
            plan: |_, f, size| {
                let v = size.length;
                let recess = Recess::Counterbore { diameter: Length::mm(2.0 * v), depth: Length::mm(0.5 * v) };
                let tool = HoleTool { diameter: Length::mm(v), depth: HoleDepth::ThroughAll, recess };
                Some(Plan::on(
                    hole_at(flat(f)?, tool),
                    Intent::RemovesVolumeInside,
                    Expect::less(Bound { before: f.volume, limit: 0.0 }),
                ))
            },
        },
        Probe {
            name: "a helical groove along a shaft",
            kind: OpKind::Helical,
            sizes: Sizes::Ranged,
            plan: |_, f, size| {
                let shaft = f.shaft()?;
                let scale = size.length;
                let at = |x: f64, y: f64| Point2 { x: x * scale, y: y * scale };
                let side = |from: Point2, to: Point2| Curve::Line(Segment2 { from, to });
                let (left, right, tip) = (at(-0.4, -0.5), at(0.4, -0.5), at(0.0, 0.2));
                let work = Work::Helical(HelicalAsk {
                    axis: shaft.axis,
                    radius: Length::mm(shaft.radius),
                    profile: encode_curves(&[side(left, right), side(right, tip), side(tip, left)]),
                    pitch: HelixPitch { lead: Length::mm(2.0 * scale), starts: 1, hand: Hand::Right },
                    run: HelixRun {
                        length: Length::mm(0.5 * f.size()),
                        lead_in: Length::mm(0.0),
                        lead_out: Length::mm(0.0),
                    },
                    kind: HelixKind::Groove,
                    crest_relief: Length::mm(0.0),
                });
                Some(Plan::on(
                    work,
                    Intent::RemovesVolumeInside,
                    Expect::less(Bound { before: f.volume, limit: 0.5 * f.volume }),
                ))
            },
        },
    ]
}

/// A cube of side `2 v` centred on the point of the surface, held as [`AUX`].
fn cube_on_surface(k: &mut Kernel, f: &Facts, v: f64) -> Option<()> {
    let at = f.surface_point().at - Vec3 { x: v, y: v, z: v };
    let work = block_at(Vec3 { x: 2.0 * v, y: 2.0 * v, z: 2.0 * v }, at, Combine::NewBody);
    k.apply(Ask::new_body(AUX, work)).ok().map(|_| ())
}

/// A boolean with the cube on the surface.
fn with_cube(k: &mut Kernel, f: &Facts, size: Size, joining: Joining) -> Option<Plan> {
    let v = size.length;
    cube_on_surface(k, f, v)?;
    let cube = 8.0 * v * v * v;
    let (intent, expect) = match joining {
        Joining::Add => (Intent::AddsVolume, Expect::more(Bound { before: f.volume, limit: f.volume + cube })),
        Joining::Cut => (Intent::RemovesVolumeInside, Expect::less(Bound { before: f.volume, limit: f.volume - cube })),
        Joining::Intersect => (Intent::KeepsVolumeInside, Expect::Between { least: 1e-9, most: cube * (1.0 + 1e-6) }),
    };
    let work = Work::Boolean(BooleanAsk { tool: BodyKey::from_bits(AUX), joining, carry: Placement::IDENTITY });
    Some(Plan::on(work, intent, expect).reading(&[AUX]))
}

/// The cube on the surface cut from the body as a feature, and that cut repeated in its own place by a pattern of
/// features: the body is left as the cut left it - what the cut took away is taken away again, the cut added nothing
/// and is skipped on that side.
fn with_cut_repeated(k: &mut Kernel, f: &Facts, size: Size) -> Option<Plan> {
    let v = size.length;
    cube_on_surface(k, f, v)?;
    let cut =
        Work::Boolean(BooleanAsk { tool: BodyKey::from_bits(AUX), joining: Joining::Cut, carry: Placement::IDENTITY });
    k.apply(Ask::on(Lands { body: AUX + 1, from: BASE }, cut, Intent::RemovesVolumeInside)).ok()?;
    let feature = FeatureCopy { before: Some(BodyKey::from_bits(BASE)), after: BodyKey::from_bits(AUX + 1) };
    let copies = vec![Placement::IDENTITY, Placement::IDENTITY];
    let work = Work::FeaturePattern(FeaturePatternAsk { features: vec![feature], copies });
    // on a cylinder recognised from a mesh the kernel sees the body before the cut and after it as apart (the
    // difference is the whole body, 3890.2 of 3890.2 mm^3): the pattern refuses that in words rather than land the
    // body uncut
    Some(Plan::on(work, Intent::ChangesFaces, Expect::about(k.volume(AUX + 1))).reading(&[AUX, AUX + 1]).may_refuse())
}

/// The rows of booleans and of placing the body.
fn placing_rows() -> Vec<Probe> {
    vec![
        Probe {
            name: "a cube on the surface united",
            kind: OpKind::Boolean,
            sizes: Sizes::Ranged,
            plan: |k, f, size| with_cube(k, f, size, Joining::Add),
        },
        Probe {
            name: "a cube on the surface cut out",
            kind: OpKind::Boolean,
            sizes: Sizes::Ranged,
            plan: |k, f, size| with_cube(k, f, size, Joining::Cut),
        },
        Probe {
            name: "the common part with a cube on the surface",
            kind: OpKind::Boolean,
            sizes: Sizes::Ranged,
            plan: |k, f, size| with_cube(k, f, size, Joining::Intersect),
        },
        Probe {
            name: "a cut of a cube on the surface repeated in its place",
            kind: OpKind::FeaturePattern,
            sizes: Sizes::Ranged,
            plan: with_cut_repeated,
        },
        Probe {
            name: "two copies apart",
            kind: OpKind::Pattern,
            sizes: Sizes::Once,
            plan: |_, f, _| {
                let e = f.span.max - f.span.min;
                let copies = vec![Placement::IDENTITY, Placement::shift(Vec3 { x: e.x + 1.0, y: 0.0, z: 0.0 })];
                Some(Plan::on(
                    Work::Pattern(PatternAsk { joins: qymcad_kernel_port::PatternJoins::United, copies }),
                    Intent::Places,
                    Expect::about(2.0 * f.volume),
                ))
            },
        },
        Probe {
            name: "two copies overlapping, united into one body",
            kind: OpKind::Pattern,
            sizes: Sizes::Ranged,
            plan: |_, f, size| {
                let e = f.span.max - f.span.min;
                let shift = e.x * (0.3 + size.length / f.size());
                let copies = vec![Placement::IDENTITY, Placement::shift(Vec3 { x: shift, y: 0.0, z: 0.0 })];
                let expect = Expect::Between { least: f.volume, most: 2.0 * f.volume };
                Some(Plan::on(
                    Work::Pattern(PatternAsk { joins: qymcad_kernel_port::PatternJoins::United, copies }),
                    Intent::Places,
                    expect,
                ))
            },
        },
        Probe {
            name: "the image alone through a plane apart",
            kind: OpKind::Mirror,
            sizes: Sizes::Ranged,
            plan: |_, f, size| {
                let plane = Plane { origin: Point3 { x: f.span.min.x - size.length, ..f.span.min }, normal: Unit3::X };
                let work = Work::Mirror(MirrorAsk {
                    plane,
                    of: MirrorOf::Body { keeps: MirrorKeeps::Image },
                    with: Vec::new(),
                });
                Some(Plan::on(work, Intent::Places, Expect::about(f.volume)))
            },
        },
        Probe {
            name: "the body and its image through the plane of its side, joined along it",
            kind: OpKind::Mirror,
            sizes: Sizes::Once,
            plan: |_, f, _| {
                let plane = Plane { origin: f.span.max, normal: Unit3::X };
                let work = Work::Mirror(MirrorAsk {
                    plane,
                    of: MirrorOf::Body { keeps: MirrorKeeps::Both },
                    with: Vec::new(),
                });
                Some(Plan::on(work, Intent::Places, Expect::about(2.0 * f.volume)))
            },
        },
        Probe {
            name: "the body turned about an upright line through its centre and shifted",
            kind: OpKind::Move,
            sizes: Sizes::Ranged,
            plan: |_, f, size| {
                let turn = Angle::degrees(90.0 * size.length / f.size());
                let about = Placement::about_line(AxisLine { origin: f.centre(), direction: Unit3::Z }, turn);
                let by = about.then(Placement::shift(Vec3 { x: size.length, y: -size.length, z: 2.0 * size.length }));
                Some(Plan::on(
                    Work::Move(MoveAsk { by, names: qymcad_kernel_port::MovedNames::Kept, with: Vec::new() }),
                    Intent::Places,
                    Expect::about(f.volume),
                ))
            },
        },
    ]
}

/// Every row of this file.
pub(crate) fn probes() -> Vec<Probe> {
    let mut all = profile_rows();
    all.extend(primitive_rows());
    all.extend(blend_rows());
    all.extend(hole_rows());
    all.extend(placing_rows());
    all
}
