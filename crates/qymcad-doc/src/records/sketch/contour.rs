//! The contours of a sketch as records with stable ids. A node of the timeline refers to a profile by these ids, never
//! by a place in a list, so a contour keeps its id while the curves around it are edited.
//!
//! A contour record holds what keeps its identity: the curves its boundary is made of (its provenance, matched against
//! the regions found after the next edit), the contour it lies inside (its nesting), whether it closes, and where its
//! region stands ([`RegionMark`]). Its exact geometry is derived from the curves by `qymcad_curve2::arrange::regions`
//! and is not stored. Provenance and nesting live in the one record, so removing a contour removes both with it; a
//! child whose parent is gone is caught by the audit. A loop of a text is a contour too ([`GlyphOf`]): the letters of
//! a text reach profiles as regions.
//!
//! One set of curves can bound several regions: a chord cuts a circle into two pieces, each bounded by the circle and
//! the chord; two crossing circles make a lens and two crescents of the same two curves. The curves alone then do not
//! say which region a contour is, and the mark does: the region of the set standing nearest it. The mark is taken from
//! the middle of the box of the regions of the set, not from the origin of the sketch, so the curves moved together
//! carry their marks with them.

use std::collections::{BTreeMap, BTreeSet};

use qymcad_curve2::arrange::Region;
use qymcad_math::{Box2, Point2, Span2, Vec2};

use super::{Deserialize, EntityRec, Id, Serialize, TextRec};

/// A contour of a sketch.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ContourRec {
    /// The id, stable across edits of the sketch.
    pub id: Id<ContourRec>,
    /// The curves its boundary is cut from, in order along it. A curve cut by its neighbours gives several pieces;
    /// each piece names the curve it came from.
    pub boundary: Vec<Id<EntityRec>>,
    /// The contour it lies directly inside; `None` for an outermost one. Each selected contour is its own region: the
    /// area inside it minus its direct children.
    pub parent: Option<Id<ContourRec>>,
    /// Whether it closes.
    pub closure: ContourClosure,
    /// The loop of a text this contour is, `None` for a contour of curves. A text is one record whose letters are
    /// geometry, not curves of the sketch, so the contour of a letter names its loop instead of curves and its
    /// [`ContourRec::boundary`] is empty.
    pub glyph: Option<GlyphOf>,
    /// Where its region stood when the contour was last found: what tells it from the other regions cut from the same
    /// curves ([`ContourRec::region_in`]). `None` for an open contour, the contour of a letter, a region no other is cut
    /// from the same curves as, and a record that never had one; such a contour takes the first region of its curves.
    #[serde(default)]
    pub mark: Option<RegionMark>,
    /// Where its region stood when it was last found: the box of its outer loop, in sketch units, kept while the contour
    /// waits for its region. A region drawn again in place of a profile deleted takes the id only where it meets this
    /// box; elsewhere it is another profile, and what read the old one stays red, its profile lost. `None` for an open
    /// contour, the contour of a letter and a record that never had one.
    #[serde(default)]
    pub place: Option<Span2>,
}

/// Where a region stands among the regions cut from the same curves: the centre of its area, from the middle of the box
/// of those regions, and its area. Of the regions one set of curves bounds, a contour is the one whose mark stands
/// nearest its own ([`RegionMark::apart`]).
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct RegionMark {
    /// The centre of the area of the region's outer loop, from the middle of the box of the outer loops of every region
    /// cut from the same curves, in sketch units.
    pub offset: Vec2,
    /// The area inside the region's outer loop, in mm^2, never negative.
    pub area: f64,
}

impl RegionMark {
    /// The mark of every region of `list`, by place: each from the middle of the box of the regions of `list` cut from
    /// the same curves as it. `None` for a region alone in being cut from its curves, which they name without a mark,
    /// and for a region of no area.
    #[must_use]
    pub fn of_all(list: &[Region<Id<EntityRec>>]) -> Vec<Option<RegionMark>> {
        let mut sets: BTreeMap<BTreeSet<Id<EntityRec>>, SetBox> = BTreeMap::new();
        for region in list {
            let held = sets.entry(curves_of(region)).or_insert(SetBox { regions: 0, span: Box2::Empty });
            held.regions += 1;
            held.span = grown(held.span, region);
        }
        list.iter()
            .map(|r| {
                let set = sets.get(&curves_of(r)).filter(|set| set.regions > 1)?;
                RegionMark::from_middle(r, middle(set.span)?)
            })
            .collect()
    }

    /// The mark of `region` among `set`, the regions cut from the same curves as it, `region` among them.
    #[must_use]
    pub fn among(region: &Region<Id<EntityRec>>, set: &[&Region<Id<EntityRec>>]) -> Option<RegionMark> {
        let span = set.iter().fold(Box2::Empty, |held, r| grown(held, r));
        RegionMark::from_middle(region, middle(span)?)
    }

    /// The mark of `region` from `middle`.
    fn from_middle(region: &Region<Id<EntityRec>>, middle: Point2) -> Option<RegionMark> {
        let centre = region.outer.centroid()?;
        Some(RegionMark { offset: centre - middle, area: region.outer.signed_area().abs() })
    }

    /// How far apart two marks stand, in mm: the distance between the centres plus the side of a square of the
    /// difference of the areas. The released program matched the loops of one set of curves by this measure, so a
    /// region keeps its contour through an edit that moves or resizes it, as long as it stays nearer its old place
    /// than its neighbours do.
    #[must_use]
    pub fn apart(&self, other: &RegionMark) -> f64 {
        (self.offset - other.offset).length() + (self.area - other.area).abs().sqrt()
    }
}

/// A loop of the outlines of a text, as a contour names it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct GlyphOf {
    /// The text.
    pub text: Id<TextRec>,
    /// The place of the loop among the text's outlines ([`crate::TextRec::outlines`]): a letter such as `i` has two
    /// outer loops, so the character alone does not name one.
    pub outline: u32,
}

/// Whether a contour closes.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum ContourClosure {
    /// The end of the last piece is not the start of the first: a path, not a region.
    Open,
    /// It encloses a region.
    Closed,
}

/// What a record asks of a contour of a sketch it reads ([`crate::SketchRec::contour_use`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ContourAsked {
    /// A region - a profile, a section: the contour must close.
    Region,
    /// A run of curves end to end - a path: open or closed.
    Run,
}

/// WHAT BECAME OF A CONTOUR a record reads ([`crate::SketchRec::contour_use`], [`crate::DocView::contour_use`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ContourUse {
    /// It can still be what the record asks of it.
    Usable,
    /// Its sketch still holds it, but it cannot be what the record asks any more.
    Lost {
        /// Why.
        why: LostWhy,
    },
    /// No sketch holds it.
    Gone,
}

/// Why a contour a sketch still holds is lost to a record ([`ContourUse::Lost`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LostWhy {
    /// It waits for its region: its curves, or its text, are gone ([`ContourRec::waits`]).
    Waits,
    /// A curve of its boundary is turned into a construction aid, or no curve of the sketch any more.
    NotDrawn,
    /// A region is asked and it does not close.
    Opens,
    /// The loop of a letter whose text is a construction aid, or whose text holds that loop no more.
    Letter,
}

impl qymcad_phrase::Said for LostWhy {
    /// The words of a contour lost, by why: what a refusal of a feature reading it says, in the rebuild and in a check.
    fn phrase(&self) -> qymcad_phrase::Phrase {
        let words = match self {
            LostWhy::Waits => qymcad_phrase::key!("contour-lost-waits"),
            LostWhy::NotDrawn => qymcad_phrase::key!("contour-lost-not-drawn"),
            LostWhy::Opens => qymcad_phrase::key!("contour-lost-opens"),
            LostWhy::Letter => qymcad_phrase::key!("contour-lost-letter"),
        };
        qymcad_phrase::Phrase::new(words)
    }

    fn tone(&self) -> qymcad_phrase::Tone {
        qymcad_phrase::Tone::Refusal
    }
}

/// The regions cut from one set of curves: how many, and the box of their outer loops.
struct SetBox {
    regions: usize,
    span: Box2,
}

/// The curves the outer loop of `region` is cut from.
pub(crate) fn curves_of(region: &Region<Id<EntityRec>>) -> BTreeSet<Id<EntityRec>> {
    region.outer.edges().iter().map(|e| e.tag).collect()
}

/// The box holding `held` and the outer loop of `region`.
fn grown(held: Box2, region: &Region<Id<EntityRec>>) -> Box2 {
    match region.outer.bounds() {
        Box2::Empty => held,
        Box2::Spanned(span) => held.with(span.min).with(span.max),
    }
}

/// The middle of a box; `None` for an empty one.
fn middle(span: Box2) -> Option<Point2> {
    match span {
        Box2::Empty => None,
        Box2::Spanned(span) => {
            Some(Point2 { x: f64::midpoint(span.min.x, span.max.x), y: f64::midpoint(span.min.y, span.max.y) })
        }
    }
}
