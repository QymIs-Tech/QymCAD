//! What the probes of the paths over a surface share: parts laid as triangles over a grid, the cutters, and the two
//! oracles - how deep a cutter on its path goes into the part, and how high a ridge it leaves on it.

use proptest::prelude::*;
use qymcad_math::{Angle, Length, Point2, Point3, Vec3};
use qymcad_mesh::Triangle3;
use qymcad_toolpath::{
    BullNoseSize, ConeSize, CutterShape, CutterSwept, Dropped, Heights, HeightsSpec, MoveKind, RoundTipSize, Surface,
    Sweep3, TaperedBallSize, Toolpath,
};

/// A part seen from above: its height at every place of a rectangle about the origin.
#[derive(Clone, Copy, Debug)]
pub(crate) enum Relief {
    /// A plane through the origin rising by `x` and `y` for every mm.
    Lean { x: f64, y: f64 },
    /// Waves `high` from trough to crest, `long` from crest to crest, along both axes.
    Waves { high: f64, long: f64 },
    /// A dome of the radius `radius` standing `high` over a floor.
    Dome { radius: f64, high: f64 },
}

impl Relief {
    /// Half the side of the square it covers, mm.
    pub(crate) const HALF: f64 = 10.0;
    /// The triangles along a side.
    const GRID: u32 = 40;

    pub(crate) fn height(self, at: Point2) -> f64 {
        match self {
            Relief::Lean { x, y } => at.x * x + at.y * y,
            Relief::Waves { high, long } => {
                let turn = std::f64::consts::TAU / long;
                0.25 * high * ((at.x * turn).sin() + (at.y * turn).cos())
            }
            Relief::Dome { radius, high } => {
                let over = radius * radius - at.distance(Point2::ORIGIN).powi(2);
                (over.max(0.0).sqrt() - (radius - high)).max(0.0)
            }
        }
    }

    pub(crate) fn surface(self) -> Surface {
        Surface::of(&self.triangles()).expect("a part of triangles")
    }

    pub(crate) fn triangles(self) -> Vec<Triangle3> {
        let step = 2.0 * Relief::HALF / f64::from(Relief::GRID);
        let corner = |x: u32, y: u32| {
            let at = Point2 { x: f64::from(x) * step - Relief::HALF, y: f64::from(y) * step - Relief::HALF };
            Point3::at(at, self.height(at))
        };
        let mut out = Vec::new();
        for x in 0..Relief::GRID {
            for y in 0..Relief::GRID {
                let (a, b, c, d) = (corner(x, y), corner(x + 1, y), corner(x + 1, y + 1), corner(x, y + 1));
                out.extend([Triangle3 { corners: [a, b, c] }, Triangle3 { corners: [a, c, d] }]);
            }
        }
        out
    }
}

/// Any relief, its waves at least `shortest` long.
pub(crate) fn any_relief(shortest: f64) -> impl Strategy<Value = Relief> {
    prop_oneof![
        (-1.5..1.5f64, -1.5..1.5f64).prop_map(|(x, y)| Relief::Lean { x, y }),
        (0.5..3.0f64, shortest..20.0f64).prop_map(|(high, long)| Relief::Waves { high, long }),
        (9.0..14.0f64, 1.0..4.0f64).prop_map(|(radius, high)| Relief::Dome { radius, high }),
    ]
}

pub(crate) fn ball(diameter: f64) -> CutterShape {
    CutterShape::BallEnd(tip(diameter))
}

fn tip(diameter: f64) -> RoundTipSize {
    RoundTipSize { diameter: Length::mm(diameter), flutes: 2, flute_length: Length::mm(20.0) }
}

pub(crate) fn bull(diameter: f64, corner: Length) -> CutterShape {
    CutterShape::BullNose(BullNoseSize { size: tip(diameter), corner })
}

pub(crate) fn tapered(ball: f64, taper: Angle) -> CutterShape {
    CutterShape::TaperedBall(TaperedBallSize {
        ball: Length::mm(ball),
        diameter: Length::mm(ball + 3.0),
        taper,
        flutes: 2,
        flute_length: Length::mm(20.0),
    })
}

pub(crate) fn vee(included: f64) -> CutterShape {
    CutterShape::VBit(ConeSize {
        diameter: Length::mm(3.0),
        included: Angle::degrees(included),
        tip: Length::mm(0.0),
        flutes: 2,
    })
}

/// Heights far over every part of the probes, the bottom far under them.
pub(crate) fn heights() -> Heights {
    Heights::new(HeightsSpec { clearance: 60.0, retract: 50.0, top: 49.0, bottom: -100.0 }).expect("in order")
}

/// THE FIRST ORACLE: whether the cutter with its tip at `tip`, moved whole by at most `slack`, touches the part or
/// stands over it.
pub(crate) fn clear(over: &Dropped<'_>, tip: Point3, slack: f64) -> bool {
    let round = (0..12).map(|step| qymcad_math::Vec2::at_heading(Angle::degrees(f64::from(step) * 30.0)));
    let moved = [0.35, 0.7, 0.95].map(|share| (share * slack, slack * (1.0f64 - share * share).sqrt()));
    let still = over.rest(tip.flat()).is_none_or(|rest| tip.z >= rest.z - slack);
    still
        || round.into_iter().any(|way| {
            moved.iter().any(|&(aside, up)| over.rest(tip.flat() + way * aside).is_none_or(|rest| tip.z + up >= rest.z))
        })
}

/// The cutter swept along every cut of `path`.
pub(crate) fn sweeps(path: &Toolpath, form: CutterSwept) -> Vec<Sweep3> {
    let cuts = path.legs().filter(|leg| matches!(leg.step.kind(), MoveKind::Cut | MoveKind::LeadIn));
    cuts.filter_map(|leg| leg.course()).map(|course| Sweep3::new(course, form)).collect()
}

/// THE SECOND ORACLE: how much is left over the place `touch` of the part square to it, `up` its normal, mm; `most` for
/// that much or more.
pub(crate) fn left_over(sweeps: &[Sweep3], place: Point3, up: Vec3, most: f64) -> f64 {
    let taken = |left: f64| {
        let at = place + up * left;
        sweeps.iter().any(|sweep| {
            sweep.bounds().meets(qymcad_math::Box2::of_points([at.flat()]))
                && sweep.lowest_over(at.flat()).is_some_and(|low| low <= at.z)
        })
    };
    let (mut low, mut high) = (0.0, most);
    if !taken(most) {
        return most;
    }
    for _ in 0..14 {
        let middle = f64::midpoint(low, high);
        if taken(middle) { high = middle } else { low = middle }
    }
    high
}
