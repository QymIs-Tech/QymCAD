//! The regions a set of plane curves encloses: THE regions door of the program ([`regions`]).
//!
//! The curves are met pairwise by [`Curve::meet`] (only pairs whose boxes meet, found by a sweep along X), each curve
//! is cut at its meetings into exact pieces between welded nodes ([`crate::weld::Grid`]), and the faces of the planar
//! graph are walked: at every node the walk takes the edge with the smallest clockwise turn from the way back, so a
//! face lies on the left of its walk; inner faces come out counter-clockwise, the outside of each connected piece of
//! the drawing clockwise. Where two edges leave a node along one tangent (a line touching an arc, two arcs touching),
//! the curvature decides which lies farther left. A region keeps the exact pieces of the curves it is bounded by, each
//! with the tag of its curve, and the pieces of one curve that follow one another round it are joined back into one
//! edge.
//!
//! A region holds the outlines of the pieces of the drawing that stand inside it as its holes, so a square with a
//! circle in it is two regions: the square with a round hole, and the disc.

mod boxes;
mod cut;
mod kept;
mod walk;
mod worked;

pub(crate) use boxes::typical_side;
pub use boxes::{BoxGrid, BoxPair, meeting_boxes};
pub use cut::reach_boxes;
pub use kept::KeptArrangement;

use qymcad_math::{Box2, Length, Point2, Vec2, tol};
use qymcad_phrase::{Phrase, Said, Tone, key};

use crate::weld::WeldRefusal;
use crate::{Contour, ContourRefusal, Curve, Ends2, Map2, Span};

/// A curve given to the arrangement, with the tag its pieces carry into the regions.
#[derive(Clone, Debug, PartialEq)]
pub struct TaggedCurve<T> {
    /// The curve.
    pub curve: Curve,
    /// What the caller knows it by (a sketch entity id).
    pub tag: T,
}

/// A region of the plane bounded by pieces of the curves.
#[derive(Clone, Debug, PartialEq)]
pub struct Region<T: Copy> {
    /// The boundary, counter-clockwise.
    pub outer: Contour<T>,
    /// The outlines of the pieces of the drawing that stand inside this region and touch nothing of its boundary,
    /// each counter-clockwise: what the region has to leave out to be the area between them.
    pub holes: Vec<Contour<T>>,
}

impl<T: Copy> Region<T> {
    /// True when `p` lies in the region: inside its outer loop and inside none of its holes ([`Contour::contains`]).
    #[must_use]
    pub fn contains(&self, p: Point2) -> bool {
        self.outer.contains(p) && !self.holes.iter().any(|hole| hole.contains(p))
    }

    /// THE RUNS OF THE LINE OF HEIGHT `y` IN THE REGION, from the lowest X on: [`Region::contains`] holds a place of
    /// the line exactly where `from <= x < to` of one of them ([`Contour::runs_at`]).
    #[must_use]
    pub fn runs_at(&self, y: f64) -> Vec<Span> {
        let mut cuts: Vec<Span> = self.holes.iter().flat_map(|hole| hole.runs_at(y)).collect();
        cuts.sort_by(|one, other| one.from.total_cmp(&other.from));
        // the holes of one region may overlap: joined, their runs end in the order they begin
        let mut joined: Vec<Span> = Vec::with_capacity(cuts.len());
        for cut in cuts {
            match joined.last_mut().filter(|last| cut.from <= last.to) {
                Some(last) => last.to = last.to.max(cut.to),
                None => joined.push(cut),
            }
        }
        let mut runs = Vec::new();
        for run in self.outer.runs_at(y) {
            let mut from = run.from;
            let first = joined.partition_point(|cut| cut.to <= run.from);
            for cut in joined.iter().skip(first).take_while(|cut| cut.from < run.to) {
                if from < cut.from {
                    runs.push(Span { from, to: cut.from });
                }
                from = cut.to;
            }
            if from < run.to {
                runs.push(Span { from, to: run.to });
            }
        }
        runs
    }

    /// HOW FAR `p` STANDS FROM THE WALLS of the region: the nearest of its outer loop and its holes
    /// ([`Contour::distance_to`]); `None` for a region of no edge.
    #[must_use]
    pub fn distance_to(&self, p: Point2) -> Option<f64> {
        std::iter::once(&self.outer).chain(self.holes.iter()).filter_map(|wall| wall.distance_to(p)).reduce(f64::min)
    }

    /// THE AREA OF THE REGION: that of its outer loop less those of its holes ([`Contour::signed_area`]).
    #[must_use]
    pub fn area(&self) -> f64 {
        self.outer.signed_area().abs() - self.holes.iter().map(|hole| hole.signed_area().abs()).sum::<f64>()
    }

    /// The region carried by `map`, every wall of it ([`Contour::transformed`]).
    #[must_use]
    pub fn transformed(&self, map: Map2) -> Region<T> {
        let holes = self.holes.iter().map(|hole| hole.transformed(map)).collect();
        Region { outer: self.outer.transformed(map), holes }
    }

    /// The region with no tags on its edges ([`Contour::untagged`]).
    #[must_use]
    pub fn untagged(&self) -> Region<()> {
        Region { outer: self.outer.untagged(), holes: self.holes.iter().map(Contour::untagged).collect() }
    }
}

/// What [`regions`] found.
#[derive(Clone, Debug, PartialEq)]
pub struct Regions<T: Copy> {
    /// Every region: the smallest faces the curves enclose, each with its holes.
    pub list: Vec<Region<T>>,
    /// The region each lies directly inside, both by their places in [`Regions::list`]: the one of whose holes the
    /// outline of its piece of the drawing is. `None` for a region in no other.
    pub inside: Vec<Option<usize>>,
    /// The outline of every connected piece of the drawing that encloses any area, counter-clockwise: the regions
    /// lying inside it touch it from within. A curve that bounds nothing (an open chain) has no outline.
    pub outlines: Vec<Contour<T>>,
    /// The curves left out, each with the reason.
    pub left: Vec<LeftCurve>,
    /// The curves, by their place in the list given, every piece of which lies on a piece of a curve before them:
    /// drawn again on top of others, they bound nothing by themselves and are no open chain either.
    pub covered: Vec<usize>,
    /// The walks that made no contour. Every walk joins its pieces by construction; an entry here is a fault of the
    /// arrangement, kept so it reaches the person instead of a region vanishing.
    pub refused: Vec<ContourRefusal>,
}

impl<T: Copy> Regions<T> {
    /// The regions with every edge told by what `name` gives for its tag.
    #[must_use]
    pub fn tagged<U: Copy>(&self, name: &dyn Fn(T) -> U) -> Regions<U> {
        let region = |r: &Region<T>| Region {
            outer: r.outer.tagged(name),
            holes: r.holes.iter().map(|hole| hole.tagged(name)).collect(),
        };
        Regions {
            list: self.list.iter().map(region).collect(),
            inside: self.inside.clone(),
            outlines: self.outlines.iter().map(|outline| outline.tagged(name)).collect(),
            left: self.left.clone(),
            covered: self.covered.clone(),
            refused: self.refused.clone(),
        }
    }

    /// The regions of a drawing gone whole by `by`, to the rounding of a sum: a shift changes no way round, no order
    /// and no region a hole stands in.
    #[must_use]
    pub(crate) fn carried(&self, by: Vec2) -> Regions<T> {
        let region = |r: &Region<T>| Region {
            outer: r.outer.carried(by),
            holes: r.holes.iter().map(|hole| hole.carried(by)).collect(),
        };
        Regions {
            list: self.list.iter().map(region).collect(),
            inside: self.inside.clone(),
            outlines: self.outlines.iter().map(|outline| outline.carried(by)).collect(),
            left: self.left.clone(),
            covered: self.covered.clone(),
            refused: self.refused.clone(),
        }
    }
}

/// A curve the arrangement left out.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LeftCurve {
    /// The place of the curve in the list given.
    pub index: usize,
    /// Why it was left out.
    pub reason: LeftReason,
}

/// Why a curve was left out of the arrangement.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum LeftReason {
    /// A number of the curve is not finite, or a size is zero.
    NotFinite,
    /// A point of the curve lies past `tol::MAX_COORD`.
    OutOfRange,
    /// The whole curve is shorter than the weld distance: it is one point.
    TooSmall,
    /// A point of the curve could not be welded.
    Weld {
        /// The refusal of the weld.
        refusal: WeldRefusal,
    },
}

/// THE REGIONS `curves` ENCLOSE, with points closer than `tolerance` taken as one node. A tolerance below `tol::WELD`
/// or not a finite number is taken as `tol::WELD`, the distance the ends a solve meant to coincide meet within. Curves
/// that touch within `tol::touch_for_radius` meet ([`Curve::meet`]), and a spline crossing itself is cut there
/// ([`Curve::meet_itself`]).
///
/// A region is a face of area above `tolerance` times its length (thinner than the weld everywhere is no region). A
/// piece of a curve hanging into a region (a line from its boundary that ends inside) is not part of its contour; a
/// bridge from the boundary to an island stays, run out and back.
#[must_use]
pub fn regions<T: Copy>(curves: &[TaggedCurve<T>], tolerance: Length) -> Regions<T> {
    regions_laid(curves, tolerance, Pieces::Joined)
}

/// How the boundary of a region is made of the pieces its curves are cut into.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Pieces {
    /// Every run of pieces along one curve joined back into one edge: a region has one edge for each stretch of a
    /// curve along it.
    Joined,
    /// A line, an arc or a circle keeps a piece between every two places something meets it, each an edge of its own (a
    /// face of its own when the region is built into a body); the runs along an ellipse or a spline are joined. A
    /// circle met at fewer than two places (alone, or touched at one) is a region by itself, outside the graph: it is
    /// no hole of the region round it and cuts nothing of it, while the curve touching it is still cut where it does.
    AtMeetings,
}

/// The weld an arrangement reads: `tolerance`, or the weld of the program where it is finer or no number.
fn weld_of(tolerance: Length) -> Length {
    if tolerance.mm.is_finite() && tolerance.mm >= tol::WELD.mm { tolerance } else { tol::WELD }
}

/// THE REGIONS `curves` ENCLOSE as [`regions`] finds them, their boundaries made of pieces as `pieces` says.
#[must_use]
pub fn regions_laid<T: Copy>(curves: &[TaggedCurve<T>], tolerance: Length, pieces: Pieces) -> Regions<T> {
    arranged(curves, Arranging { tolerance, pieces, record: walk::Record::Regions }).regions
}

/// THE REGIONS `curves` ENCLOSE AND EVERY WALK ROUND THE FACES of the graph they were found from, as walked: the walks
/// that made a region, and those that made none - the outline of a piece of the drawing, the walk out along a chain
/// that encloses nothing and back. A caller that lays a part of a drawing in a window reads the walks to tell where a
/// region may run on past the window. `tolerance` and `pieces` as [`regions_laid`] takes them.
#[must_use]
pub fn walked<T: Copy>(curves: &[TaggedCurve<T>], tolerance: Length, pieces: Pieces) -> Walked<T> {
    arranged(curves, Arranging { tolerance, pieces, record: walk::Record::Walks })
}

/// How the curves are arranged: the weld, the pieces they are laid in, and whether the walks are kept.
#[derive(Clone, Copy)]
struct Arranging {
    tolerance: Length,
    pieces: Pieces,
    record: walk::Record,
}

/// The regions `curves` enclose and, when `how` keeps them, every walk round the faces of their graph.
fn arranged<T: Copy>(curves: &[TaggedCurve<T>], how: Arranging) -> Walked<T> {
    let tolerance = weld_of(how.tolerance);
    let pieces = how.pieces;
    let mut left = Vec::new();
    let cutting = cut::Cutting {
        tolerance,
        laid: pieces,
        touch: cut::Touch::OfTheCurves,
        threads: None,
        pairs: cut::Pairs::OfTheBoxes,
    };
    let graph = cut::cut(curves, cutting, &mut left, &mut worked::Worked::default());
    let faces = walk::faces(&graph, curves, tolerance, pieces, how.record);
    Walked {
        regions: Regions {
            list: faces.regions,
            inside: faces.inside,
            outlines: faces.outlines,
            left,
            covered: graph.covered,
            refused: faces.refused,
        },
        walks: faces.walks,
    }
}

/// What [`walked`] found.
#[derive(Clone, Debug, PartialEq)]
pub struct Walked<T: Copy> {
    /// The regions, as [`regions_laid`] finds them.
    pub regions: Regions<T>,
    /// Every closed walk of the graph, the circles left out of it each a walk of its own.
    pub walks: Vec<Walk<T>>,
}

/// A closed walk round a face of the graph of the curves, as walked.
#[derive(Clone, Debug, PartialEq)]
pub struct Walk<T> {
    /// The pieces along it, in the order walked; a piece of a chain the walk goes out along and back is there twice.
    pub steps: Vec<Step<T>>,
    /// The box of its pieces.
    pub bounds: Box2,
    /// The place in [`Regions::list`] of the region it made, if it made one.
    pub region: Option<usize>,
}

/// A piece of a curve as a walk goes along it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Step<T> {
    /// The tag of its curve.
    pub tag: T,
    /// Its ends in the way the walk goes; `None` for a whole closed curve.
    pub ends: Option<Ends2>,
}

/// THE CURVES TIED TO `seeds` (places in `curves`) in the arrangement [`regions`] makes of `curves`, the places
/// ascending, the seeds among them: what may meet a curve of the group, closed over the group. The regions of the
/// curves of a group are the regions of the whole drawing those curves bound, but for the holes other groups make in
/// them: a drag that moves a few curves finds the regions again from their group alone. `tolerance` as [`regions`]
/// takes it.
#[must_use]
pub fn tied<T: Copy>(curves: &[TaggedCurve<T>], seeds: &[usize], tolerance: Length) -> Vec<usize> {
    let tolerance = weld_of(tolerance);
    cut::tied(curves, seeds, tolerance)
}

impl Said for LeftReason {
    fn phrase(&self) -> Phrase {
        match self {
            LeftReason::NotFinite => Phrase::new(key!("curve-region-curve-not-finite")),
            LeftReason::OutOfRange => Phrase::new(key!("curve-region-curve-out-of-range")),
            LeftReason::TooSmall => Phrase::new(key!("curve-region-curve-too-small")),
            LeftReason::Weld { refusal } => refusal.phrase(),
        }
    }

    fn tone(&self) -> Tone {
        match self {
            LeftReason::NotFinite | LeftReason::OutOfRange | LeftReason::TooSmall => Tone::Warning,
            LeftReason::Weld { refusal } => refusal.tone(),
        }
    }
}
