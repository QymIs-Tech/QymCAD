//! THE PRIMITIVES a joint is taken apart into, their residuals and their exact derivatives by the step of each body
//! (a shift and a turn in world axes, see [`super::pose`]).
//!
//! A point of a body moves by `dp = dt + dw x a` (`a` its lever from the body origin), a direction by `dd = dw x d`;
//! so `along . p` changes by `along . dt + (a x along) . dw`, and `along . d` by `(d x along) . dw`. Every row below is
//! made of these two rules. A test compares every primitive with a central difference.

use qymcad_math::{Placement, Unit3, Vec3};

use super::AxisIndex;
use super::SlotMotion;
use super::pose::axis;

/// The shortest length a row divides by.
const SHORTEST: f64 = 1e-12;

/// The least `s^2 + c^2` a turn is read from.
const NO_TURN: f64 = 1e-18;

/// A frame on a body of the group, by the body's place in the group.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Frame {
    pub(crate) body: usize,
    pub(crate) local: Placement,
}

/// A measure of one slot: how far frame `b` stands from frame `a` along or about an axis of `a`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Measure {
    pub(crate) a: Frame,
    pub(crate) b: Frame,
    pub(crate) axis: AxisIndex,
    pub(crate) motion: SlotMotion,
}

/// The requirement of a primitive, between frames `a` and `b` (residuals read "b less a").
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Prim {
    /// The origins coincide: 3 rows.
    PointCoincident,
    /// The main axes point the same way: 3 rows of rank 2. The whole difference, not two projections: at a half turn
    /// both projections vanish and a flipped body would read as held.
    AxisAligned,
    /// The X axes point the same way: 3 rows of rank 1.
    RollAligned,
    /// The origin of `b` lies on the axis of `a`: 3 rows of rank 2.
    OnAxis,
    /// The origin of `b` lies in the plane of `a` at `offset` along its normal: 1 row.
    OnPlane { offset: f64 },
    /// The main axes stand `angle` radians apart: 1 row.
    Angle { angle: f64 },
    /// The origins stand `distance` apart: 1 row.
    PointDistance { distance: f64 },
    /// The origin of `b` stands `distance` from the axis of `a`: 1 row.
    AxisDistance { distance: f64 },
}

/// `driven = ratio x driver + offset`, the residual taken modulo `period` (zero: not circular): 1 row. A driver held
/// at a value is read about it (`driver_near`), its whole turns kept: a measure of a turn reads within half a turn.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct RatioRelation {
    pub(crate) driven: Measure,
    pub(crate) driver: Measure,
    pub(crate) ratio: f64,
    pub(crate) offset: f64,
    pub(crate) period: f64,
    pub(crate) driver_near: Option<f64>,
}

/// A slot held at a value by its own measure: `measure = value`, the residual taken modulo `period` (zero: not
/// circular): 1 row. What holds a turn of a ball, whose three turns share no axis a roll could be aligned about.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct SlotHeld {
    pub(crate) measure: Measure,
    pub(crate) value: f64,
    pub(crate) period: f64,
}

/// A primitive between two frames.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct FramePair {
    pub(crate) prim: Prim,
    pub(crate) a: Frame,
    pub(crate) b: Frame,
}

/// The origin of `tab` midway between the origins of `first_wall` and `second_wall`, measured along the main axis of
/// `first_wall`: 1 row, `n . (t - (p1 + p2) / 2)`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Centring {
    pub(crate) first_wall: Frame,
    pub(crate) second_wall: Frame,
    pub(crate) tab: Frame,
}

/// A primitive between two frames, a relation between two slots, or a point centred between two walls; every payload
/// is boxed, two, four and three frames large.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Primitive {
    Pair(Box<FramePair>),
    Ratio(Box<RatioRelation>),
    Width(Box<Centring>),
    Held(Box<SlotHeld>),
}

/// The derivative of a scalar by the step of one body: by its shift and by its turn.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct Six {
    pub(crate) shift: Vec3,
    pub(crate) turn: Vec3,
}

impl Six {
    fn scaled(self, by: f64) -> Six {
        Six { shift: self.shift * by, turn: self.turn * by }
    }

    fn plus(self, other: Six) -> Six {
        Six { shift: self.shift + other.shift, turn: self.turn + other.turn }
    }
}

/// The derivative of a row by the step of one body.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct BodySlope {
    pub(crate) body: usize,
    pub(crate) six: Six,
}

/// One row: its value and its derivatives.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct AsmRow {
    pub(crate) value: f64,
    pub(crate) slopes: Vec<BodySlope>,
}

/// A point of a body, by its lever from the body's origin, and the direction a row reads it along.
#[derive(Clone, Copy, Debug)]
struct PointPush {
    lever: Vec3,
    along: Vec3,
}

/// A direction of a body and the direction a row reads it along.
#[derive(Clone, Copy, Debug)]
struct DirectionPush {
    direction: Vec3,
    along: Vec3,
}

/// `along . p` for a point of a body with lever `lever`.
fn by_point(push: PointPush) -> Six {
    let PointPush { lever, along } = push;
    Six { shift: along, turn: lever.cross(along) }
}

/// `along . d` for a direction of a body.
fn by_direction(push: DirectionPush) -> Six {
    let DirectionPush { direction, along } = push;
    Six { shift: Vec3::ZERO, turn: direction.cross(along) }
}

/// A frame where its body stands.
struct Placed {
    origin: Vec3,
    lever: Vec3,
    frame: Placement,
}

fn placed(frame: Frame, poses: &[Placement]) -> Placed {
    let body = poses.get(frame.body).copied().unwrap_or(Placement::IDENTITY);
    let w = frame.local.then(body);
    Placed { origin: w.shift, lever: w.shift - body.shift, frame: w }
}

/// How many rows a primitive gives.
pub(crate) fn row_count(primitive: &Primitive) -> usize {
    match primitive {
        Primitive::Pair(pair) => match pair.prim {
            Prim::PointCoincident | Prim::AxisAligned | Prim::RollAligned | Prim::OnAxis => 3,
            Prim::OnPlane { .. } | Prim::Angle { .. } | Prim::PointDistance { .. } | Prim::AxisDistance { .. } => 1,
        },
        Primitive::Ratio(_) | Primitive::Width(_) | Primitive::Held(_) => 1,
    }
}

/// The bodies a primitive joins.
pub(crate) fn bodies_of(primitive: &Primitive) -> Vec<usize> {
    match primitive {
        Primitive::Pair(pair) => vec![pair.a.body, pair.b.body],
        Primitive::Ratio(relation) => {
            vec![relation.driven.a.body, relation.driven.b.body, relation.driver.a.body, relation.driver.b.body]
        }
        Primitive::Width(centring) => vec![centring.first_wall.body, centring.second_wall.body, centring.tab.body],
        Primitive::Held(held) => vec![held.measure.a.body, held.measure.b.body],
    }
}

const E: [Vec3; 3] =
    [Vec3 { x: 1.0, y: 0.0, z: 0.0 }, Vec3 { x: 0.0, y: 1.0, z: 0.0 }, Vec3 { x: 0.0, y: 0.0, z: 1.0 }];

fn row(value: f64, slopes: Vec<BodySlope>) -> AsmRow {
    AsmRow { value, slopes }
}

fn on(body: usize, six: Six) -> BodySlope {
    BodySlope { body, six }
}

/// The rows of a primitive where the bodies stand at `poses` (by their place in the group).
pub(crate) fn rows(primitive: &Primitive, poses: &[Placement]) -> Vec<AsmRow> {
    match primitive {
        Primitive::Pair(pair) => pair_rows(**pair, poses),
        Primitive::Ratio(relation) => {
            let RatioRelation { driven, driver, ratio, offset, period, driver_near } = **relation;
            let one = measure(&driven, poses);
            let two = measure(&driver, poses);
            // the driver read about where it is held, its whole turns kept: held at 190 deg it reads 190, not -170
            let driver_value = driver_near.map_or(two.value, |near| {
                near + wrap(Periodic { value: two.value - near, period: core::f64::consts::TAU })
            });
            let mut slopes = one.slopes;
            slopes.extend(two.slopes.into_iter().map(|s| on(s.body, s.six.scaled(-ratio))));
            vec![row(wrap(Periodic { value: one.value - ratio * driver_value - offset, period }), slopes)]
        }
        Primitive::Width(centring) => vec![centring_row(centring, poses)],
        Primitive::Held(held) => {
            let SlotHeld { measure: m, value, period } = **held;
            let one = measure(&m, poses);
            vec![row(wrap(Periodic { value: one.value - value, period }), one.slopes)]
        }
    }
}

/// The row of a width mate. The tab's point moves the row along the normal, each wall's point against it by half, and
/// the first wall's turn tilts the normal against the gap from the midpoint.
fn centring_row(centring: &Centring, poses: &[Placement]) -> AsmRow {
    let Centring { first_wall, second_wall, tab } = *centring;
    let (one, other, middle) = (placed(first_wall, poses), placed(second_wall, poses), placed(tab, poses));
    let normal = axis(one.frame, AxisIndex::Z);
    let gap = middle.origin - (one.origin + other.origin) * 0.5;
    let slopes = vec![
        on(tab.body, by_point(PointPush { lever: middle.lever, along: normal })),
        on(second_wall.body, by_point(PointPush { lever: other.lever, along: normal }).scaled(-0.5)),
        on(
            first_wall.body,
            by_point(PointPush { lever: one.lever, along: normal })
                .scaled(-0.5)
                .plus(by_direction(DirectionPush { direction: normal, along: gap })),
        ),
    ];
    row(normal.dot(gap), slopes)
}

fn pair_rows(frames: FramePair, poses: &[Placement]) -> Vec<AsmRow> {
    let FramePair { prim, a, b } = frames;
    let (pa, pb) = (placed(a, poses), placed(b, poses));
    let gap = pb.origin - pa.origin;
    let za = axis(pa.frame, AxisIndex::Z);
    match prim {
        Prim::PointCoincident => E
            .iter()
            .map(|unit| {
                row(
                    unit.dot(gap),
                    vec![
                        on(b.body, by_point(PointPush { lever: pb.lever, along: *unit })),
                        on(a.body, by_point(PointPush { lever: pa.lever, along: *unit }).scaled(-1.0)),
                    ],
                )
            })
            .collect(),
        Prim::AxisAligned | Prim::RollAligned => {
            let which = if prim == Prim::AxisAligned { AxisIndex::Z } else { AxisIndex::X };
            let (va, vb) = (axis(pa.frame, which), axis(pb.frame, which));
            E.iter()
                .map(|unit| {
                    let slopes = vec![
                        on(b.body, by_direction(DirectionPush { direction: vb, along: *unit })),
                        on(a.body, by_direction(DirectionPush { direction: va, along: *unit }).scaled(-1.0)),
                    ];
                    row(unit.dot(vb - va), slopes)
                })
                .collect()
        }
        Prim::OnAxis => {
            let along = za.dot(gap);
            E.iter()
                .map(|unit| {
                    let ez = unit.dot(za);
                    let across = *unit - za * ez;
                    let tilt = *unit * along + gap * ez;
                    let slopes = vec![
                        on(b.body, by_point(PointPush { lever: pb.lever, along: across })),
                        on(
                            a.body,
                            by_point(PointPush { lever: pa.lever, along: across })
                                .scaled(-1.0)
                                .plus(by_direction(DirectionPush { direction: za, along: tilt }).scaled(-1.0)),
                        ),
                    ];
                    row(unit.dot(gap) - ez * along, slopes)
                })
                .collect()
        }
        Prim::OnPlane { offset } => {
            let slopes = vec![
                on(b.body, by_point(PointPush { lever: pb.lever, along: za })),
                on(
                    a.body,
                    by_point(PointPush { lever: pa.lever, along: za })
                        .scaled(-1.0)
                        .plus(by_direction(DirectionPush { direction: za, along: gap })),
                ),
            ];
            vec![row(za.dot(gap) - offset, slopes)]
        }
        Prim::Angle { angle } => {
            let zb = axis(pb.frame, AxisIndex::Z);
            let cross = za.cross(zb);
            let sine = cross.length();
            let way = cross.unit().map_or_else(|| any_square(za), Unit3::get);
            let turn = Six { shift: Vec3::ZERO, turn: way };
            vec![row(sine.atan2(za.dot(zb)) - angle, vec![on(b.body, turn), on(a.body, turn.scaled(-1.0))])]
        }
        Prim::PointDistance { distance } => {
            let length = gap.length();
            let toward = if length > SHORTEST { gap * (1.0 / length) } else { Vec3::ZERO };
            vec![row(
                length - distance,
                vec![
                    on(b.body, by_point(PointPush { lever: pb.lever, along: toward })),
                    on(a.body, by_point(PointPush { lever: pa.lever, along: toward }).scaled(-1.0)),
                ],
            )]
        }
        Prim::AxisDistance { distance } => {
            let along = za.dot(gap);
            let perp = gap - za * along;
            let length = perp.length();
            let toward = if length > SHORTEST { perp * (1.0 / length) } else { Vec3::ZERO };
            let slopes = vec![
                on(b.body, by_point(PointPush { lever: pb.lever, along: toward })),
                on(
                    a.body,
                    by_point(PointPush { lever: pa.lever, along: toward })
                        .scaled(-1.0)
                        .plus(by_direction(DirectionPush { direction: za, along: toward * along }).scaled(-1.0)),
                ),
            ];
            vec![row(length - distance, slopes)]
        }
    }
}

/// A direction square to `v`; `v` of no length gives X.
fn any_square(v: Vec3) -> Vec3 {
    v.unit().map_or(Vec3 { x: 1.0, y: 0.0, z: 0.0 }, |u| u.any_perpendicular().get())
}

/// The axis measured along and the axis whose turn is read about it: X against Y, Y against Z, Z against X.
fn measure_axes(frame: Placement, which: AxisIndex) -> MeasureAxes {
    let (pointer, along) = match which {
        AxisIndex::X => (AxisIndex::Y, AxisIndex::X),
        AxisIndex::Y => (AxisIndex::Z, AxisIndex::Y),
        AxisIndex::Z => (AxisIndex::X, AxisIndex::Z),
    };
    MeasureAxes { along: axis(frame, along), pointer: axis(frame, pointer) }
}

struct MeasureAxes {
    along: Vec3,
    pointer: Vec3,
}

/// The value of a measure (millimetres or radians) and its derivatives. Radians, not degrees: in degrees the row of
/// a relation would weigh 57 times its neighbours, and the solve would prefer turning to shifting for a unit's sake.
pub(crate) fn measure(m: &Measure, poses: &[Placement]) -> AsmRow {
    let (pa, pb) = (placed(m.a, poses), placed(m.b, poses));
    let axes_a = measure_axes(pa.frame, m.axis);
    let n = axes_a.along;
    match m.motion {
        SlotMotion::Travel => {
            let d = pb.origin - pa.origin;
            let slopes = vec![
                on(m.b.body, by_point(PointPush { lever: pb.lever, along: n })),
                on(
                    m.a.body,
                    by_point(PointPush { lever: pa.lever, along: n })
                        .scaled(-1.0)
                        .plus(by_direction(DirectionPush { direction: n, along: d })),
                ),
            ];
            row(n.dot(d), slopes)
        }
        SlotMotion::Turn => {
            let pointer_a = axes_a.pointer;
            let pointer_b = measure_axes(pb.frame, m.axis).pointer;
            let sine = n.dot(pointer_a.cross(pointer_b));
            let cosine = pointer_a.dot(pointer_b);
            let spread = sine * sine + cosine * cosine;
            let mut slopes = Vec::new();
            if spread > NO_TURN {
                let npb = n.dot(pointer_b);
                let sine_by_a = pointer_a * npb - n * cosine;
                let cosine_by_a = pointer_a.cross(pointer_b);
                let sine_by_b = n * cosine - pointer_a * npb;
                let cosine_by_b = pointer_b.cross(pointer_a);
                let turn = |by_sine: Vec3, by_cosine: Vec3| Six {
                    shift: Vec3::ZERO,
                    turn: (by_sine * cosine - by_cosine * sine) * (1.0 / spread),
                };
                slopes.push(on(m.a.body, turn(sine_by_a, cosine_by_a)));
                slopes.push(on(m.b.body, turn(sine_by_b, cosine_by_b)));
            }
            row(sine.atan2(cosine), slopes)
        }
    }
}

/// A residual and the period it repeats over; no period is 0.
#[derive(Clone, Copy, Debug)]
struct Periodic {
    value: f64,
    period: f64,
}

/// A residual reduced modulo its period: a gear turned a whole turn stands where it stood.
fn wrap(residual: Periodic) -> f64 {
    let Periodic { value: r, period } = residual;
    if period > 0.0 { r - period * (r / period).round() } else { r }
}
