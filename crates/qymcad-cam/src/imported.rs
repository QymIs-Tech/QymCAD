//! A PART BROUGHT INTO THE CAM: where it came from, its fingerprint, where its copy is laid on the table and how far
//! it reaches there, and the side file of its copy. The one job owned here: the record of one part and the laying of
//! its copy - moved along the table and turned about its upright line by the person ([`ImportedPart::laid`]).

use qymcad_doc::{Name, SideName};
use qymcad_math::{Angle, AxisLine, Box2, Box3, Placement, Point2, Point3, Rotation3, Span3, Unit3, Vec3};
use serde::{Deserialize, Serialize};

use crate::{Fingerprint, PartCopyId, PartSource};

/// A part brought into the CAM.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ImportedPart {
    /// Where it came from.
    pub source: PartSource,
    /// The name of its component when it came, shown when the source is gone.
    pub name: Name,
    /// The fingerprint of the source when it was copied.
    pub print: Fingerprint,
    /// How many times it was brought in: 1 after the import, one more by every bringing in again. The side file of its
    /// copy is named by it ([`copy_name`]).
    pub imports: u32,
    /// Where its copy is laid in the world: where its part stood in the CAD when it was last brought in, moved by
    /// [`ImportedPart::laid_by`] and turned by [`ImportedPart::turned`] about its [`ImportedPart::middle`]. It stays there when the part moves in the CAD.
    pub placed: Placement,
    /// How far its copy reaches where it is laid: the box a setup's stock is grown from.
    pub extent: PartExtent,
    /// The convex outline of its copy seen from above, where it is laid: the stock of a setup turned on the table is
    /// grown from it. Empty for a part kept before it was taken: the corners of its box stand for it.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub outline: Vec<Point2>,
    /// How far its copy is laid from where its part stood in the CAD, so it lies on the table beside the parts brought
    /// in before it; nothing for one laid where it stood.
    #[serde(default = "nowhere", skip_serializing_if = "is_nowhere")]
    pub laid_by: Vec3,
    /// How far the person turned its copy about the upright line through its [`ImportedPart::middle`]; nothing for one laid
    /// as it stood. Brought in again, the copy is turned as far again.
    #[serde(default, skip_serializing_if = "is_unturned")]
    pub turned: Angle,
}

/// How a copy is laid again by the person: moved along the table and turned about the upright line through its
/// [`ImportedPart::middle`].
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Lay {
    /// How far it moves.
    pub by: Vec3,
    /// How far it turns, counterclockwise seen from above.
    pub turn: Angle,
}

impl Lay {
    /// Whether it leaves the copy where it lies: a move shorter than one point and a turn finer than parallel.
    #[must_use]
    pub fn is_still(self) -> bool {
        self.by.length() < qymcad_math::tol::SAME_POINT.mm
            && self.turn.signed().to_radians().abs() < qymcad_math::tol::PARALLEL.to_radians()
    }
}

/// Whether `turn` is the one a file does not say.
#[expect(clippy::trivially_copy_pass_by_ref, reason = "serde asks for a reference")]
fn is_unturned(turn: &Angle) -> bool {
    *turn == Angle::ZERO
}

/// The shift of a part laid where it stood in the CAD, which a file does not say.
fn nowhere() -> Vec3 {
    Vec3::ZERO
}

/// Whether `shift` is the one a file does not say.
fn is_nowhere(shift: &Vec3) -> bool {
    *shift == Vec3::ZERO
}

impl ImportedPart {
    /// THE POINTS OF THE WORLD ITS REACH IS MEASURED BY for parts turned by `turn` on the table: the corners of its box
    /// while they are not turned; its outline at its bottom and its top for parts turned, so a round part stays as
    /// wide as it is. `None` for a part never measured.
    pub(crate) fn reach(&self, turn: Angle) -> Option<Vec<Point3>> {
        let PartExtent::Measured(span) = self.extent else { return None };
        if turn == Angle::ZERO || self.outline.is_empty() {
            return Some(span.corners().to_vec());
        }
        let at = |z: f64| self.outline.iter().map(move |at| Point3 { x: at.x, y: at.y, z });
        Some(at(span.min.z).chain(at(span.max.z)).collect())
    }

    /// THE POINT IT IS LAID BY, which stays on the copy however it is turned: the middle of the box the copy had
    /// unturned, carried with it. The copy turns about the upright line through it and the fields of laying a part show
    /// where it stands, so a turn alone leaves it where it is and a turn back lays the copy as it was, whatever its
    /// outline. The middle of its box for a part kept with no outline, whose box turns about its own middle; the origin
    /// of its copy for a part never measured.
    #[must_use]
    pub fn middle(&self) -> Point3 {
        let PartExtent::Measured(span) = self.extent else { return Point3::ORIGIN + self.placed.shift };
        let centre = span.centre();
        // the outline turned back about the origin, its box's middle turned forward again: a turn about the origin and
        // a turn about the middle differ by a shift only, which a box carries along
        let back = Rotation3::about(Unit3::Z, Angle::radians(-self.turned.to_radians()));
        let unturned = self.outline.iter().map(|at| {
            let turned = back.apply(Vec3 { x: at.x, y: at.y, z: 0.0 });
            Point2 { x: turned.x, y: turned.y }
        });
        let Some(middle) = Box2::of_points(unturned).centre() else { return centre };
        let forward = Rotation3::about(Unit3::Z, self.turned).apply(Vec3 { x: middle.x, y: middle.y, z: 0.0 });
        Point3 { x: forward.x, y: forward.y, z: centre.z }
    }

    /// THE PART LAID AGAIN BY `lay`: its copy turned about the upright line through its middle, then moved;
    /// its box and its outline with it - the box of a turned part spans its outline turned, or the corners of its box
    /// turned for a part kept with none.
    #[must_use]
    pub fn laid(&self, lay: Lay) -> ImportedPart {
        let pivot = self.middle();
        let turn = Placement::about_line(AxisLine { origin: pivot, direction: Unit3::Z }, lay.turn);
        let moved = turn.then(Placement::shift(lay.by));
        let outline: Vec<Point2> = self
            .outline
            .iter()
            .map(|at| moved.point(Point3 { x: at.x, y: at.y, z: pivot.z }))
            .map(|at| Point2 { x: at.x, y: at.y })
            .collect();
        let extent = match self.extent {
            PartExtent::Measured(span) => PartExtent::Measured(turned_span(span, &outline, moved)),
            PartExtent::Unmeasured => PartExtent::Unmeasured,
        };
        ImportedPart {
            placed: self.placed.then(moved),
            extent,
            outline,
            laid_by: self.laid_by + lay.by,
            turned: Angle::radians(self.turned.to_radians() + lay.turn.to_radians()),
            ..self.clone()
        }
    }

    /// Whether its outline and the shift it is laid by are of numbers: what a file read must hold.
    pub(crate) fn laid_whole(&self) -> bool {
        self.outline.iter().all(|at| at.is_finite()) && self.laid_by.is_finite() && self.turned.to_radians().is_finite()
    }
}

/// How far a part reaches in the world where its copy is laid.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub enum PartExtent {
    /// The box of its copy laid at [`ImportedPart::placed`], taken when it was brought in.
    Measured(Span3),
    /// Kept by a file that measured no part: brought in again, it is measured.
    Unmeasured,
}

impl PartExtent {
    /// Whether it holds what a measure gives: a span of finite numbers, its corners in order. What a file read must
    /// hold.
    pub(crate) fn whole(self) -> bool {
        match self {
            PartExtent::Measured(span) => span.is_whole(),
            PartExtent::Unmeasured => true,
        }
    }
}

/// The name of the side file that holds the shape of the `imports`-th copy of `part`: a copy brought in again writes a
/// file of a new name, so the step before it, undone, finds its own copy where it left it. Digits, dashes and a dot:
/// a name by the rules of a side file for every id and count.
#[must_use]
pub fn copy_name(part: PartCopyId, imports: u32) -> Option<SideName> {
    SideName::new(&format!("part-{}-{imports}.brep", part.raw()))
}

/// The box of `span` laid by `moved`: the box of `outline` (already laid) at the bottom and the top of the corners of
/// `span` laid, where there is an outline; else the box of those corners.
fn turned_span(span: Span3, outline: &[Point2], moved: Placement) -> Span3 {
    let corners = Box3::Spanned(span).placed(moved);
    let laid = match corners {
        Box3::Spanned(laid) if !outline.is_empty() => {
            let at = |z: f64| outline.iter().map(move |at| Point3 { x: at.x, y: at.y, z });
            Box3::of_points(at(laid.min.z).chain(at(laid.max.z)))
        }
        Box3::Spanned(_) | Box3::Empty => corners,
    };
    match laid {
        Box3::Spanned(laid) => laid,
        Box3::Empty => span,
    }
}
