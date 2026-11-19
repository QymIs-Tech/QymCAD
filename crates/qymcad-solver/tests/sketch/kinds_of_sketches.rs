//! SKETCHES OF EVERY KIND AT ANY COUNT, each shape standing off a constraint it is given: separate lines, arcs,
//! rectangles, circles, hexagons and circles with a tangent line, one array of rectangles tied into a single part, and
//! a mixture of the separate shapes. Shapes are laid on a grid 20 mm apart; the problem is what the translator gives the
//! solver for such a sketch - an arc is a radius of its centre and its two ends held on its circle.

use qymcad_math::Point2;
use qymcad_solver::sketch::{DistanceAxis, LineKeys, PointKey, SolverConstraint};

use crate::fixtures::{PLACES, Sketch};

/// A kind of sketch.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Kind {
    /// Separate lines, each 2 deg off level and held level.
    Lines,
    /// Separate arcs, the two ends of each held level while standing 2 deg off.
    Arcs,
    /// Separate rectangles of four lines, square by level and upright, their width dimensioned 1 mm off.
    Rectangles,
    /// Separate circles of radius 4, each held at a diameter of 4.5.
    Circles,
    /// Separate closed hexagons, every side equal to the first, the first dimensioned 1 mm off.
    Hexagons,
    /// Separate circles each with a line tangent to it, the line held level while standing 2 deg off.
    Tangents,
    /// One array: rectangles in a row, every width equal to the first and each corner dimensioned 21 mm along the row
    /// from the one before it - one part, as big as the sketch.
    Array,
    /// The separate shapes above in a mixture, chosen and tilted by a fixed pseudo-random sequence.
    Mixed,
}

/// Every kind.
pub(crate) const KINDS: [Kind; 8] = [
    Kind::Lines,
    Kind::Arcs,
    Kind::Rectangles,
    Kind::Circles,
    Kind::Hexagons,
    Kind::Tangents,
    Kind::Array,
    Kind::Mixed,
];

/// The width an array and a rectangle are dimensioned to.
pub(crate) const WIDTH: f64 = 11.0;
/// The step of the corners of an array along its row.
pub(crate) const STEP: f64 = 21.0;

/// Where a shape is laid, and how far off its constraints it stands, deg.
#[derive(Clone, Copy)]
struct Cell {
    at: Point2,
    tilt: f64,
}

/// The sketch being laid, and the state of the pseudo-random sequence of [`Kind::Mixed`].
struct Laying {
    s: Sketch,
    seed: u64,
}

impl Laying {
    /// The next number of the pseudo-random sequence, in `0..n`.
    fn pick(&mut self, n: u64) -> u64 {
        self.seed = self.seed.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
        (self.seed >> 33) % n
    }

    fn free(&mut self, at: Point2) -> PointKey {
        self.s.free(at)
    }

    fn hold(&mut self, constraint: SolverConstraint) {
        let _key = self.s.hold(constraint);
    }

    fn line(&mut self, c: Cell) {
        let t = c.tilt.to_radians();
        let from = self.free(c.at);
        let to = self.free(Point2 { x: c.at.x + 10.0 * t.cos(), y: c.at.y + 10.0 * t.sin() });
        self.hold(SolverConstraint::Horizontal(LineKeys { from, to }));
    }

    fn arc(&mut self, c: Cell) {
        let t = c.tilt.to_radians();
        let centre = self.free(Point2 { x: c.at.x + 5.0, y: c.at.y });
        let start = self.free(Point2 { x: c.at.x + 5.0 + 5.0 * t.cos(), y: c.at.y + 5.0 * t.sin() });
        let end = self.free(Point2 { x: c.at.x + 5.0 - 5.0 * t.cos(), y: c.at.y + 5.0 * t.sin() + 0.2 });
        self.s.radius(centre, 5.0);
        self.hold(SolverConstraint::PointOnCircle { point: start, centre });
        self.hold(SolverConstraint::PointOnCircle { point: end, centre });
        self.hold(SolverConstraint::Horizontal(LineKeys { from: start, to: end }));
    }

    /// The four corners of a rectangle, held square by level and upright sides.
    fn rectangle(&mut self, c: Cell) -> [PointKey; 4] {
        let Point2 { x, y } = c.at;
        let corners = [
            self.free(Point2 { x, y }),
            self.free(Point2 { x: x + 10.0, y }),
            self.free(Point2 { x: x + 10.0, y: y + 6.0 }),
            self.free(Point2 { x, y: y + 6.0 + c.tilt * 0.1 }),
        ];
        let side = |from: usize, to: usize| LineKeys { from: corners[from], to: corners[to] };
        self.hold(SolverConstraint::Horizontal(side(0, 1)));
        self.hold(SolverConstraint::Horizontal(side(3, 2)));
        self.hold(SolverConstraint::Vertical(side(1, 2)));
        self.hold(SolverConstraint::Vertical(side(0, 3)));
        corners
    }

    fn sized_rectangle(&mut self, c: Cell) {
        let corners = self.rectangle(c);
        let value = self.s.length(WIDTH);
        let between = LineKeys { from: corners[0], to: corners[1] };
        self.hold(SolverConstraint::Distance { between, along: DistanceAxis::Direct, value });
    }

    fn circle(&mut self, c: Cell) {
        let centre = self.free(Point2 { x: c.at.x + 5.0, y: c.at.y + 5.0 });
        self.s.radius(centre, 4.0);
        let value = self.s.length(4.5 / 2.0);
        self.hold(SolverConstraint::Radius { centre, value });
    }

    fn hexagon(&mut self, c: Cell) {
        let t = c.tilt.to_radians();
        let corners: Vec<PointKey> = (0..6u32)
            .map(|i| {
                let a = t + f64::from(i) * core::f64::consts::PI / 3.0;
                self.free(Point2 { x: c.at.x + 5.0 + 5.0 * a.cos(), y: c.at.y + 5.0 + 5.0 * a.sin() })
            })
            .collect();
        let side = |i: usize| LineKeys { from: corners[i], to: corners[(i + 1) % 6] };
        for i in 1..6 {
            self.hold(SolverConstraint::EqualLength { first: side(0), second: side(i) });
        }
        let value = self.s.length(6.0);
        self.hold(SolverConstraint::Distance { between: side(0), along: DistanceAxis::Direct, value });
    }

    fn tangent(&mut self, c: Cell) {
        let t = c.tilt.to_radians();
        let centre = self.free(Point2 { x: c.at.x + 5.0, y: c.at.y + 5.0 });
        self.s.radius(centre, 3.0);
        let from = self.free(Point2 { x: c.at.x, y: c.at.y + 1.5 });
        let to = self.free(Point2 { x: c.at.x + 10.0 * t.cos(), y: c.at.y + 1.5 + 10.0 * t.sin() });
        self.hold(SolverConstraint::TangentLine { line: LineKeys { from, to }, centre });
        self.hold(SolverConstraint::Horizontal(LineKeys { from, to }));
    }
}

/// The number of cells along a side of the square grid that holds `n` shapes.
fn side_of(n: u32) -> u32 {
    let mut side = 1;
    while side * side < n {
        side += 1;
    }
    side
}

/// A sketch of `n` shapes of `kind`, each with a constraint not yet met.
pub(crate) fn build(kind: Kind, n: u32) -> Sketch {
    let mut l = Laying { s: Sketch::new(PLACES[0]), seed: 0x9E37_79B9_7F4A_7C15 };
    let side = side_of(n);
    let mut first_width: Option<LineKeys> = None;
    let mut corner_before: Option<PointKey> = None;
    for k in 0..n {
        let at = Point2 { x: f64::from(k % side) * 20.0, y: f64::from(k / side) * 20.0 };
        let cell = Cell { at, tilt: 2.0 };
        match kind {
            Kind::Lines => l.line(cell),
            Kind::Arcs => l.arc(cell),
            Kind::Rectangles => l.sized_rectangle(cell),
            Kind::Circles => l.circle(cell),
            Kind::Hexagons => l.hexagon(cell),
            Kind::Tangents => l.tangent(cell),
            Kind::Array => {
                let corners = l.rectangle(Cell { at: Point2 { x: f64::from(k) * 20.0, y: 0.0 }, tilt: 2.0 });
                let width = LineKeys { from: corners[0], to: corners[1] };
                if let Some(first) = first_width {
                    l.hold(SolverConstraint::EqualLength { first, second: width });
                } else {
                    let value = l.s.length(WIDTH);
                    l.hold(SolverConstraint::Distance { between: width, along: DistanceAxis::Direct, value });
                    first_width = Some(width);
                }
                if let Some(before) = corner_before {
                    let value = l.s.length(STEP);
                    let between = LineKeys { from: before, to: corners[0] };
                    l.hold(SolverConstraint::Distance { between, along: DistanceAxis::AlongX, value });
                }
                corner_before = Some(corners[0]);
            }
            Kind::Mixed => {
                let cell = Cell { tilt: 1.0 + f64::from(u32::try_from(l.pick(5)).unwrap_or(0)), ..cell };
                match l.pick(6) {
                    0 => l.line(cell),
                    1 => l.arc(cell),
                    2 => l.sized_rectangle(cell),
                    3 => l.circle(cell),
                    4 => l.hexagon(cell),
                    _ => l.tangent(cell),
                }
            }
        }
    }
    l.s
}

/// The number of shapes of `kind` that makes about 300 unknowns: past the size a step of a part is solved dense at.
pub(crate) fn size_of(kind: Kind) -> u32 {
    let unknowns = |n: u32| {
        let s = build(kind, n);
        s.problem.points.len() * 2 + s.problem.radii.len()
    };
    let mut n = 1;
    while unknowns(n + 1) <= 300 {
        n += 1;
    }
    n
}
