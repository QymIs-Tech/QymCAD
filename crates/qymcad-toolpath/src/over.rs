//! The ways of a cutter kept off a part: whether a move of it goes into the part anywhere. The one job owned here: a
//! straight move, an arc and the pieces of a level read against the dropped cutter close enough that nothing deeper
//! than the tolerance is passed over - and whether a place stands over the part at all.

use qymcad_math::{Length, Point2, Point3, Span3};
use qymcad_value::{CountRange, Stride, steps_of};

use crate::ArcTo;
use crate::course::{Course, Helix};
use crate::piece::{Piece, turn_of};
use crate::surface::{Dropped, Leave, Rest, Surface, SurfaceRefusal};
use crate::sweep::{Bottom, CutterSwept};

/// The most places one move is read at: 100 m of way read every millimetre.
const MOST_PLACES: u32 = 100_000;

/// The radius of the needle a part is felt by, mm: a place is over the part where a needle this thin meets it.
const NEEDLE: Length = Length::mm(2e-3);

/// WHERE A PART LIES UNDER A PLACE: its silhouette seen from above, felt place by place.
pub(crate) struct Under<'a> {
    needle: Dropped<'a>,
}

impl<'a> Under<'a> {
    /// The silhouette of `surface`.
    ///
    /// # Errors
    ///
    /// The refusal of [`Dropped::new`]: never for a needle of a size.
    pub(crate) fn of(surface: &'a Surface) -> Result<Under<'a>, SurfaceRefusal> {
        let needle = CutterSwept { radius: NEEDLE, bottom: Bottom::Flat };
        Ok(Under { needle: Dropped::new(surface, needle, Leave::NONE)? })
    }

    /// Whether anything of the part lies under `at`.
    pub(crate) fn holds(&self, at: Point2) -> bool {
        self.needle.rest(at).is_some()
    }

    /// The box of the part.
    pub(crate) fn span(&self) -> Span3 {
        self.needle.surface().span()
    }
}

/// A dropped cutter with the tolerance its ways are read by.
#[derive(Clone, Copy)]
pub(crate) struct Over<'a> {
    dropped: &'a Dropped<'a>,
    tolerance: Length,
    /// Half of it.
    half: Length,
    /// How far apart a straight way is read.
    straight: f64,
    /// How far apart a turn is read at most: half of what may be missed is the form's, half the bow of the turn's own.
    turned: f64,
}

impl<'a> Over<'a> {
    /// The ways over `dropped`. Half of the tolerance is what a place read may stand in the part by, half what may be
    /// missed between two of them.
    pub(crate) fn new(dropped: &'a Dropped<'a>, tolerance: Length) -> Over<'a> {
        let half = Length::mm(tolerance.mm / 2.0);
        Over {
            dropped,
            tolerance,
            half,
            straight: dropped.apart(half),
            turned: dropped.apart(Length::mm(half.mm / 2.0)),
        }
    }

    /// How low the tip may stand at `at`; `None` off the part.
    pub(crate) fn height(&self, at: Point2) -> Option<f64> {
        self.dropped.rest(at).map(|rest| rest.z)
    }

    /// Where the cutter rests at `at`; `None` off the part.
    pub(crate) fn rest(&self, at: Point2) -> Option<Rest> {
        self.dropped.rest(at)
    }

    /// The part the cutter stands over.
    pub(crate) fn surface(&self) -> &'a Surface {
        self.dropped.surface()
    }

    /// The tolerance.
    pub(crate) fn tolerance(&self) -> Length {
        self.tolerance
    }

    /// WHETHER THE CUTTER GOES ALONG `course` with nothing of the part cut deeper than the tolerance.
    pub(crate) fn stays(&self, course: Course) -> bool {
        let range = CountRange { min: 1, max: MOST_PLACES };
        let Some(count) = steps_of(Stride { span: course.length(), step: self.step(course) }, range) else {
            return false;
        };
        (0..=count).all(|place| {
            let at = course.at(f64::from(place) / f64::from(count));
            self.dropped.stands(at, self.half)
        })
    }

    /// How far apart `course` is read. Between two places a turn bows off the straight way: read as one, a lead of a
    /// radius of 0.5 mm under a ball of 6 went 0.085 mm into a part at a tolerance of 0.05.
    fn step(&self, course: Course) -> f64 {
        let Course::Round(turn) = course else { return self.straight };
        let bow = self.half.mm / 2.0;
        let radius = turn.round().radius;
        // the half chord of that bow
        let half = (bow * (2.0 * radius - bow)).max(0.0).sqrt().max(bow);
        self.turned.min(2.0 * half)
    }

    /// Whether the cutter goes along every one of `pieces` at the level `z` so.
    pub(crate) fn level(&self, pieces: &[Piece], z: f64) -> bool {
        pieces.iter().all(|piece| course_of(*piece, z).is_some_and(|course| self.stays(course)))
    }
}

/// The path no lower than `floor`, a corner put in where it goes under.
pub(crate) fn held_over(path: &[Point3], floor: f64) -> Vec<Point3> {
    let mut out: Vec<Point3> = Vec::with_capacity(path.len());
    let mut before: Option<Point3> = None;
    for &here in path {
        if let Some(last) = before {
            let (low, high) = (last.z.min(here.z), last.z.max(here.z));
            if low < floor && high > floor {
                let met = last.lerp(here, (floor - last.z) / (here.z - last.z));
                out.push(Point3 { z: floor, ..met });
            }
        }
        out.push(Point3 { z: here.z.max(floor), ..here });
        before = Some(here);
    }
    out
}

/// The way of `piece` run at the level `z`; `None` never for a line or an arc.
fn course_of(piece: Piece, z: f64) -> Option<Course> {
    let from = Point3::at(piece.start(), z);
    let to = Point3::at(piece.end(), z);
    match piece {
        Piece::Line(_) => Some(Course::Straight { from, to }),
        Piece::Arc(arc) => Helix::new(from, &ArcTo { to, centre: arc.centre, turn: turn_of(arc) }).map(Course::Round),
    }
}
