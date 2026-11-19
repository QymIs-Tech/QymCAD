//! The construction of the thread profiles from their sizes: the groove of a thread (flanks, tangent crest and root
//! roundings, the vertical overshoot) and the flight of an auger, as exact lines and arcs.

use qymcad_math::Point2;

use super::{
    Angle, AugerSpec, BETA_MAX, BETA_MIN, Curve, FULL_ROOT_SHARE, GrooveShape, HALF_WIDTH_CAP, HALF_WIDTH_FLOOR,
    Length, SMALLEST, ThreadSide, tol,
};
use crate::{Arc2, Ends2, Segment2, Sweep, Winding};

/// An arc of the profile by its ends and centre.
#[derive(Clone, Copy)]
struct ArcBy {
    from: Point2,
    to: Point2,
    centre: Point2,
    turn: Winding,
}

/// The arc from `from` to `to` about `centre`, running `turn`.
fn arc(by: ArcBy) -> Curve {
    // the one arc from its ends; the arcs of a thread's profile have a radius, one of none turns nowhere
    Curve::Round(Arc2::from_ends(by.centre, Ends2 { start: by.from, end: by.to }, by.turn).unwrap_or(Arc2 {
        centre: by.centre,
        radius: by.from.distance(by.centre),
        start: Angle::ZERO,
        sweep: Sweep::Part(Angle::ZERO),
    }))
}

/// The edges of the root of the groove and the point where the right flank meets it.
struct Root {
    edges: Vec<Curve>,
    flank_end: Point2,
}

/// The root of a groove of half-width `bottom_half` at depth `depth` between flanks of slope `slope` (`tan(beta)`),
/// `secant` = `1 / cos(beta)`. Both cases are tangent: corner arcs with a flat between them while the radius fits,
/// one arc touching both flanks at the full-rounding radius past it. The radius is capped where the root still
/// reaches its own depth: on a Tr thread of pitch 0.5 the tabulated 0.15 gave a depth of 0.16 instead of 0.40.
fn root_of(groove: &Flanks, radius: f64) -> Root {
    let Flanks { slope, secant, bottom_half, depth, pitch, .. } = *groove;
    let bottom = -depth;
    let full = if secant - slope > tol::DIRECTION { bottom_half / (secant - slope) } else { 0.0 };
    let radius = radius.min(depth * 0.45).min(full.max(0.0));
    if radius <= tol::SAME_POINT.mm {
        let flank_end = Point2 { x: bottom_half, y: bottom };
        return Root {
            edges: vec![Curve::Line(Segment2 { from: flank_end, to: Point2 { x: -bottom_half, y: bottom } })],
            flank_end,
        };
    }
    if radius < full - FULL_ROOT_SHARE * pitch {
        let centre_x = bottom_half - radius * (secant - slope);
        let centre = Point2 { x: centre_x, y: bottom + radius };
        let flank_end = Point2 { x: centre_x + radius / secant, y: bottom + radius - radius * slope / secant };
        let touch = Point2 { x: centre_x, y: bottom };
        let mirror = |p: Point2| Point2 { x: -p.x, y: p.y };
        let edges = vec![
            arc(ArcBy { from: flank_end, to: touch, centre, turn: Winding::Clockwise }),
            Curve::Line(Segment2 { from: touch, to: mirror(touch) }),
            arc(ArcBy { from: mirror(touch), to: mirror(flank_end), centre: mirror(centre), turn: Winding::Clockwise }),
        ];
        return Root { edges, flank_end };
    }
    // Full rounding at exactly the limiting radius: from a near-limiting one the centre drifts down with a lever of
    // secant / slope and the root drops below its own depth.
    let centre_y = bottom + full;
    let flank_end = Point2 { x: full / secant, y: centre_y - full * slope / secant };
    let edges = vec![arc(ArcBy {
        from: flank_end,
        to: Point2 { x: -flank_end.x, y: flank_end.y },
        centre: Point2 { x: 0.0, y: centre_y },
        turn: Winding::Clockwise,
    })];
    Root { edges, flank_end }
}

/// The flanks of a groove: their slope from the radial, `1 / cos` of it, the half-widths at the root and at the
/// surface, the depth and the pitch.
#[derive(Clone, Copy)]
struct Flanks {
    slope: f64,
    secant: f64,
    bottom_half: f64,
    surface_half: f64,
    depth: f64,
    pitch: f64,
}

/// The crest of the right side of the groove: where the vertical overshoot ends, the centre of the crest arc (none
/// for a sharp crest) and where the flank starts.
struct Crest {
    wall: Point2,
    centre: Option<Point2>,
    flank_start: Point2,
}

/// The crest rounding: an arc tangent to the flank and to the surface, cut short of the surface by a step of 2 per
/// cent of its radius and continued vertically. A tangential meeting of tool and cylinder yields a band of slivers:
/// M30x3.5 gave 436 862 triangles with the arc carried to tangency, 5 044 with a sharp crest.
fn crest_of(groove: &Flanks, radius: f64) -> Crest {
    let Flanks { slope, secant, surface_half, depth, pitch, .. } = *groove;
    let radius = radius.min(((pitch * HALF_WIDTH_CAP - surface_half) / (secant - slope)).max(0.0)).min(depth * 0.45);
    if radius <= tol::SAME_POINT.mm {
        let corner = Point2 { x: surface_half, y: 0.0 };
        return Crest { wall: corner, centre: None, flank_start: corner };
    }
    let touch_x = surface_half + radius * (secant - slope);
    let foot = Point2 { x: touch_x - radius / secant, y: -radius + radius * slope / secant };
    let step = (0.02 * radius).min(0.02 * depth);
    let wall = Point2 { x: touch_x - (step * (2.0 * radius - step)).max(0.0).sqrt(), y: -step };
    Crest { wall, centre: Some(Point2 { x: touch_x, y: -radius }), flank_start: foot }
}

/// The axial profile of the groove, one closed loop: right overshoot down, crest, right flank, root, left flank,
/// left crest, left overshoot, the top across. Every arc is tangent to what it joins; the profile stays within
/// half a pitch either side (`|x| <= 0.49 P`) so neighbouring turns do not overlap, and the overshoot above the
/// surface runs vertically for that reason (a flank continued outwards reached the next turn on a pitch of 3.5).
pub(super) fn groove_profile(pitch: f64, shape: GrooveShape, side: ThreadSide) -> Vec<Curve> {
    let half = shape.angle.to_radians() * 0.5;
    let beta = Angle::radians(half.clamp(BETA_MIN, BETA_MAX));
    let (slope, secant) = (beta.sin() / beta.cos(), 1.0 / beta.cos());
    let depth = shape.depth.max(SMALLEST);
    let over = 0.15 * pitch;
    let surface_half =
        ((pitch - shape.crest_flat) * 0.5 + shape.fit).clamp(HALF_WIDTH_FLOOR * pitch, HALF_WIDTH_CAP * pitch);
    let flanks =
        Flanks { slope, secant, bottom_half: (surface_half - depth * slope).max(0.0), surface_half, depth, pitch };
    let crest = crest_of(&flanks, shape.crest_radius);
    let root = root_of(&flanks, shape.root_radius);
    let mirror = |p: Point2| Point2 { x: -p.x, y: p.y };
    let mut edges = vec![Curve::Line(Segment2 { from: Point2 { x: crest.wall.x, y: over }, to: crest.wall })];
    // Counter-clockwise: run the other way the crest arc took the long way round, 312 deg instead of 48, and M30x3.5
    // grew from five thousand triangles to 437 thousand.
    let ccw = Winding::CounterClockwise;
    if let Some(centre) = crest.centre {
        edges.push(arc(ArcBy { from: crest.wall, to: crest.flank_start, centre, turn: ccw }));
    }
    edges.push(Curve::Line(Segment2 { from: crest.flank_start, to: root.flank_end }));
    edges.extend(root.edges);
    edges.push(Curve::Line(Segment2 { from: mirror(root.flank_end), to: mirror(crest.flank_start) }));
    if let Some(centre) = crest.centre {
        edges.push(arc(ArcBy {
            from: mirror(crest.flank_start),
            to: mirror(crest.wall),
            centre: mirror(centre),
            turn: ccw,
        }));
    }
    edges.push(Curve::Line(Segment2 { from: mirror(crest.wall), to: Point2 { x: -crest.wall.x, y: over } }));
    edges.push(Curve::Line(Segment2 {
        from: Point2 { x: -crest.wall.x, y: over },
        to: Point2 { x: crest.wall.x, y: over },
    }));
    // Edges of zero length do not reach the wire: the kernel stumbles on them. They arise on a metric thread whose
    // root closes to a point and on Rd whose crest flat all but disappears.
    edges.retain(|e| match e {
        Curve::Line(s) => s.from.distance(s.to) > tol::SAME_POINT.mm,
        Curve::Round(_) | Curve::Oval(_) | Curve::Spline(_) => true,
    });
    match side {
        ThreadSide::External => edges,
        // Inside a hole the groove runs into the wall: mirrored radially. Unmirrored, an internal ACME 30 x 5 cut air
        // and removed 1.2 cm^3 instead of 26.
        ThreadSide::Internal => edges.iter().map(mirrored_radially).collect(),
    }
}

/// A curve of the profile mirrored across the axis line `y = 0`: an arc runs the other way round.
fn mirrored_radially(curve: &Curve) -> Curve {
    let flip = |p: Point2| Point2 { x: p.x, y: -p.y };
    match curve {
        Curve::Line(s) => Curve::Line(Segment2 { from: flip(s.from), to: flip(s.to) }),
        Curve::Round(a) => Curve::Round(Arc2 {
            centre: flip(a.centre),
            radius: a.radius,
            start: Angle::radians(-a.start.to_radians()),
            sweep: match a.sweep {
                Sweep::Whole => Sweep::Whole,
                Sweep::Part(s) => Sweep::Part(Angle::radians(-s.to_radians())),
            },
        }),
        // The groove holds lines and arcs only; other kinds pass unchanged.
        Curve::Oval(_) | Curve::Spline(_) => curve.clone(),
    }
}

impl AugerSpec {
    /// The radial height of the flight.
    #[must_use]
    pub fn flight_height(&self) -> Length {
        Length::mm(((self.outer.mm - self.shaft.mm) * 0.5).max(0.0))
    }

    /// The lead per revolution: pitch times starts.
    #[must_use]
    pub fn lead(&self) -> Length {
        Length::mm(self.pitch.mm * f64::from(self.starts.max(1)))
    }

    /// The axial section of the flight, one closed counter-clockwise loop of lines and arcs: a rectangle of the
    /// thickness by the height, its two outer edges rounded. The bottom is sunk 5 per cent of the height into the
    /// shaft so the union with it is clean.
    #[must_use]
    pub fn flight_profile(&self) -> Vec<Curve> {
        let height = self.flight_height().mm;
        let thick = self.thickness.mm.max(SMALLEST);
        let radius = self.edge_radius.mm.max(0.0).min(thick * 0.49).min(height * 0.49);
        let (left, right) = (-thick / 2.0, thick / 2.0);
        let (bottom, top) = (-0.05 * height, height);
        if radius <= tol::SAME_POINT.mm {
            return vec![
                Curve::Line(Segment2 { from: Point2 { x: left, y: bottom }, to: Point2 { x: right, y: bottom } }),
                Curve::Line(Segment2 { from: Point2 { x: right, y: bottom }, to: Point2 { x: right, y: top } }),
                Curve::Line(Segment2 { from: Point2 { x: right, y: top }, to: Point2 { x: left, y: top } }),
                Curve::Line(Segment2 { from: Point2 { x: left, y: top }, to: Point2 { x: left, y: bottom } }),
            ];
        }
        let ccw = Winding::CounterClockwise;
        vec![
            Curve::Line(Segment2 { from: Point2 { x: left, y: bottom }, to: Point2 { x: right, y: bottom } }),
            Curve::Line(Segment2 { from: Point2 { x: right, y: bottom }, to: Point2 { x: right, y: top - radius } }),
            arc(ArcBy {
                from: Point2 { x: right, y: top - radius },
                to: Point2 { x: right - radius, y: top },
                centre: Point2 { x: right - radius, y: top - radius },
                turn: ccw,
            }),
            Curve::Line(Segment2 {
                from: Point2 { x: right - radius, y: top },
                to: Point2 { x: left + radius, y: top },
            }),
            arc(ArcBy {
                from: Point2 { x: left + radius, y: top },
                to: Point2 { x: left, y: top - radius },
                centre: Point2 { x: left + radius, y: top - radius },
                turn: ccw,
            }),
            Curve::Line(Segment2 { from: Point2 { x: left, y: top - radius }, to: Point2 { x: left, y: bottom } }),
        ]
    }
}
