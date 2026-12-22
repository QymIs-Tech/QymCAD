//! A PART BROUGHT INTO THE CAM: where it came from, its fingerprint, where its copy is laid on the table and how far
//! it reaches there, and the side file of its copy. The one job owned here: the record of one part and the laying of
//! its copy - moved along the table and turned about its upright line by the person ([`ImportedPart::laid`]).

use qymcad_doc::{Name, SideName};
use qymcad_math::{Angle, AxisLine, Box2, Box3, Frame3, Placement, Point2, Point3, Rotation3, Span3, Unit3, Vec3, tol};
use serde::{Deserialize, Serialize};

use crate::{BarAxis, Fingerprint, PartCopyId, PartSource};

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
    /// Where its copy is laid in the world: where its part stood in the CAD when it was last brought in, tipped by
    /// [`ImportedPart::tipped`], moved by [`ImportedPart::laid_by`] and turned by [`ImportedPart::turned`] about its
    /// [`ImportedPart::middle`]. It stays there when the part moves in the CAD.
    pub placed: Placement,
    /// How far its copy reaches where it is laid: the box a setup's stock is grown from.
    pub extent: PartExtent,
    /// The convex outline of its copy seen from above, where it is laid: the stock of a setup turned on the table is
    /// grown from it. Empty for a part kept before it was taken: the corners of its box stand for it.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub outline: Vec<Point2>,
    /// The convex outlines of its copy seen along its own axes, however it is laid: a round bar standing or lying round
    /// it is measured by them. Empty for a part kept before they were taken: its outline from above and its box stand
    /// for them.
    #[serde(default, skip_serializing_if = "OwnOutlines::is_empty")]
    pub sides: OwnOutlines,
    /// How far its copy is laid from where its part stood in the CAD, so it lies on the table beside the parts brought
    /// in before it; nothing for one laid where it stood.
    #[serde(default = "nowhere", skip_serializing_if = "is_nowhere")]
    pub laid_by: Vec3,
    /// How far the person turned its copy about the upright line through its [`ImportedPart::middle`]; nothing for one
    /// laid as it stood. Brought in again, the copy is turned as far again.
    #[serde(default, skip_serializing_if = "is_unturned")]
    pub turned: Angle,
    /// How far the person tipped its copy over before its [`ImportedPart::turned`] - a cylinder laid on its side to be
    /// clamped in a vise -, the copy resting on the table after it; nothing for one standing as in the CAD. Brought in
    /// again, the copy is tipped as far again.
    #[serde(default = "untipped", skip_serializing_if = "is_untipped")]
    pub tipped: Rotation3,
}

/// THE CONVEX OUTLINES OF A COPY SEEN ALONG ITS OWN AXES, each in the plane across its axis ([`BarAxis::across`] of the
/// frame of the copy).
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct OwnOutlines {
    z: Vec<Point2>,
    x: Vec<Point2>,
    y: Vec<Point2>,
}

impl OwnOutlines {
    /// The outlines `seen` in the plane across each axis of the copy, told in the frame of the copy.
    #[must_use]
    pub fn of(mut seen: impl FnMut(Frame3) -> Vec<Point2>) -> OwnOutlines {
        let mut along = |axis: BarAxis| seen(axis.across());
        OwnOutlines { z: along(BarAxis::Z), x: along(BarAxis::X), y: along(BarAxis::Y) }
    }

    /// The outline seen along `axis`.
    fn along(&self, axis: BarAxis) -> &[Point2] {
        match axis {
            BarAxis::Z => &self.z,
            BarAxis::X => &self.x,
            BarAxis::Y => &self.y,
        }
    }

    /// Whether none was taken, which a file does not write.
    fn is_empty(&self) -> bool {
        BarAxis::ALL.into_iter().all(|axis| self.along(axis).is_empty())
    }
}

/// How a copy is laid again by the person: tipped over about its [`ImportedPart::middle`], moved along the table and
/// turned about the upright line through its middle.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Lay {
    /// How far it moves.
    pub by: Vec3,
    /// How far it turns, counterclockwise seen from above.
    pub turn: Angle,
    /// How far it is tipped over, before the turn: about the axes X and Y of the table, so it rests on the table on
    /// another side.
    pub tip: Rotation3,
}

impl Lay {
    /// Whether it leaves the copy where it lies: a move shorter than one point and a turn finer than parallel.
    #[must_use]
    pub fn is_still(self) -> bool {
        self.by.length() < tol::SAME_POINT.mm
            && self.turn.signed().to_radians().abs() < tol::PARALLEL.to_radians()
            && self.tip.vector().length() < tol::PARALLEL.to_radians()
    }
}

/// Whether `turn` is the one a file does not say.
#[expect(clippy::trivially_copy_pass_by_ref, reason = "serde asks for a reference")]
fn is_unturned(turn: &Angle) -> bool {
    *turn == Angle::ZERO
}

/// The tip of a part standing as in the CAD, which a file does not say.
fn untipped() -> Rotation3 {
    Rotation3::IDENTITY
}

/// Whether `tip` is the one a file does not say.
fn is_untipped(tip: &Rotation3) -> bool {
    tip.is_identity()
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
        match self.extent {
            PartExtent::Measured(span) if turn == Angle::ZERO => Some(span.corners().to_vec()),
            PartExtent::Measured(_) | PartExtent::Unmeasured => self.prism(),
        }
    }

    /// THE POINTS OF THE WORLD NOTHING OF ITS COPY REACHES PAST ACROSS `axis`, a direction of the world: its outline seen
    /// along one of its own axes where `axis` runs along it, its outline from above where `axis` stands upright, else
    /// the prism of that outline, which holds the copy and is wider. `None` for a part never measured.
    pub(crate) fn seen_along(&self, axis: Unit3) -> Option<Vec<Point3>> {
        let PartExtent::Measured(span) = self.extent else { return None };
        // the same way as far as the copy is big: seen that much askew no point of it is off by more than a body holds,
        // where the normal of a face it was set down on is no exact direction
        let same = |other: Unit3| other.get().cross(axis.get()).length() * span.min.distance(span.max) <= tol::HELD.mm;
        let own = BarAxis::ALL.into_iter().find(|own| same(self.placed.rotation.apply_unit(own.across().normal())));
        let sides =
            own.map(|own| self.sides.along(own).iter().map(move |at| self.placed.point(own.across().lift(*at))));
        match sides {
            Some(sides) if sides.len() > 0 => Some(sides.collect()),
            _ if same(Unit3::Z) && !self.outline.is_empty() => {
                Some(self.outline.iter().map(|at| Frame3::WORLD.lift(*at)).collect())
            }
            Some(_) | None => self.prism(),
        }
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

    /// THE PART LAID AGAIN BY `lay` with nothing known of its shape but its outline and its box
    /// ([`ImportedPart::laid_drawn`] of no point): tipped over, it is held by the prism of its outline.
    #[must_use]
    pub fn laid(&self, lay: Lay) -> ImportedPart {
        self.laid_drawn(lay, &[])
    }

    /// THE PART LAID AGAIN BY `lay`: its copy tipped over about its middle, turned about the upright line through
    /// it, then moved; its box and its outline with it - the box of a turned part spans its outline turned, or the
    /// corners of its box turned for a part kept with none. A copy tipped over rests on the table: its bottom stays as
    /// low as it was, its middle goes where `lay` moves it, and its box and its outline are those of `drawn` - the
    /// points of the copy in its own frame - laid, seen from above. Given no point they are those of the prism of its
    /// outline, which holds the copy and is larger than a wedge or a cone: such a copy would stand over the table by
    /// what the prism has more.
    #[must_use]
    pub fn laid_drawn(&self, lay: Lay, drawn: &[Point3]) -> ImportedPart {
        let pivot = self.middle();
        let turn = Placement::about_line(AxisLine { origin: pivot, direction: Unit3::Z }, lay.turn);
        let along = turn.then(Placement::shift(lay.by));
        if lay.tip.is_identity() && drawn.is_empty() {
            return self.moved(lay, along, self.reach_along(along, pivot));
        }
        let points = self.points_of(drawn);
        let moved = self.tipped_by(lay.tip, pivot, &points).then(along);
        let reach = self.points_reach(&points, moved);
        let laid = self.moved(lay, moved, reach).with_sides_of(drawn);
        // the box of a copy tipped over has another middle: it is brought to where the copy was asked to stand
        let off = pivot + lay.by - laid.middle();
        laid.shifted(Vec3 { z: 0.0, ..off })
    }

    /// The part with the outlines of its copy along its own axes taken from `drawn`, the points of the copy in its own
    /// frame, where a file kept it without them; as it is given no point.
    fn with_sides_of(self, drawn: &[Point3]) -> ImportedPart {
        if drawn.is_empty() || !self.sides.is_empty() {
            return self;
        }
        let seen = |plane: Frame3| qymcad_math::hull(drawn.iter().map(|at| plane.project(*at)));
        ImportedPart { sides: OwnOutlines::of(seen), ..self }
    }

    /// The part carried by `moved`, reaching as `reach`, its turns and its shift those `lay` gives it more.
    fn moved(&self, lay: Lay, moved: Placement, reach: Reach) -> ImportedPart {
        // the turn already given is carried through the tip, so the copy stays the turn of its tip: turned, then tipped
        let around = Rotation3::about(Unit3::Z, self.turned);
        let tip = around.inverse().after(lay.tip).after(around).after(self.tipped);
        ImportedPart {
            placed: self.placed.then(moved),
            extent: reach.extent,
            outline: reach.outline,
            laid_by: self.laid_by + lay.by,
            turned: Angle::radians(self.turned.to_radians() + lay.turn.to_radians()),
            tipped: tip,
            ..self.clone()
        }
    }

    /// The part with its copy, its box and its outline shifted by `by`, how far it is laid by left as it is.
    fn shifted(self, by: Vec3) -> ImportedPart {
        let extent = match self.extent {
            PartExtent::Measured(span) => PartExtent::Measured(span.shifted(by)),
            PartExtent::Unmeasured => PartExtent::Unmeasured,
        };
        let outline = self.outline.iter().map(|at| Point2 { x: at.x + by.x, y: at.y + by.y }).collect();
        ImportedPart { placed: self.placed.then(Placement::shift(by)), extent, outline, ..self }
    }

    /// The outline and the box of the copy moved by `along`, a turn about the upright line through `pivot` and a shift.
    fn reach_along(&self, along: Placement, pivot: Point3) -> Reach {
        let outline: Vec<Point2> =
            self.outline.iter().map(|at| along.point(Point3 { x: at.x, y: at.y, z: pivot.z }).flat()).collect();
        let extent = match self.extent {
            PartExtent::Measured(span) => PartExtent::Measured(turned_span(span, &outline, along)),
            PartExtent::Unmeasured => PartExtent::Unmeasured,
        };
        Reach { outline, extent }
    }

    /// THE TIP OF A [`Lay`] THAT LEAVES THE COPY TIPPED AS `asked` ([`ImportedPart::tipped`]), whatever it is tipped
    /// now: the tip from now to `asked`, told about the axes of the table, the copy turned as it is.
    #[must_use]
    pub fn tip_to(&self, asked: Rotation3) -> Rotation3 {
        let around = Rotation3::about(Unit3::Z, self.turned);
        around.after(asked).after(self.tipped.inverse()).after(around.inverse())
    }

    /// The placement that tips the copy by `tip` about `pivot`, then lifts or lowers it so the lowest of `points`,
    /// which hold it where it lies, comes to where its bottom was: it rests on the table.
    fn tipped_by(&self, tip: Rotation3, pivot: Point3, points: &[Point3]) -> Placement {
        let about = Placement::shift(Point3::ORIGIN - pivot)
            .then(Placement { rotation: tip, shift: Vec3::ZERO })
            .then(Placement::shift(pivot - Point3::ORIGIN));
        if points.is_empty() {
            return about;
        }
        let low = |placed: Placement| points.iter().map(|at| placed.point(*at).z).fold(f64::INFINITY, f64::min);
        let bottom = match self.extent {
            PartExtent::Measured(span) => span.min.z,
            PartExtent::Unmeasured => low(Placement::IDENTITY),
        };
        about.then(Placement::shift(Vec3 { x: 0.0, y: 0.0, z: bottom - low(about) }))
    }

    /// The points that hold the copy where it lies: `drawn`, told in its own frame, laid; the prism of its outline
    /// where none is given; none for a part never measured.
    fn points_of(&self, drawn: &[Point3]) -> Vec<Point3> {
        if drawn.is_empty() {
            return self.prism().unwrap_or_default();
        }
        drawn.iter().map(|at| self.placed.point(*at)).collect()
    }

    /// The points of the prism of its outline from its bottom to its top, or the corners of its box with no outline:
    /// what holds its copy; `None` for a part never measured.
    fn prism(&self) -> Option<Vec<Point3>> {
        let PartExtent::Measured(span) = self.extent else { return None };
        if self.outline.is_empty() {
            return Some(span.corners().to_vec());
        }
        let at = |z: f64| self.outline.iter().map(move |at| Point3 { x: at.x, y: at.y, z });
        Some(at(span.min.z).chain(at(span.max.z)).collect())
    }

    /// The outline and the box of the copy laid by `moved`: the `points` that held it laid, seen from above and boxed.
    fn points_reach(&self, points: &[Point3], moved: Placement) -> Reach {
        let laid: Vec<Point3> = points.iter().map(|at| moved.point(*at)).collect();
        let outline = qymcad_math::hull(laid.iter().map(|at| at.flat()));
        let extent = match Box3::of_points(laid) {
            Box3::Spanned(span) => PartExtent::Measured(span),
            Box3::Empty => self.extent,
        };
        Reach { outline, extent }
    }

    /// WHETHER ITS PART STANDS TURNED OTHERWISE IN THE CAD NOW, at `now`, than its copy was laid from: a component
    /// turned in the assembly keeps its shape and its recipe, yet brought in again its copy lies as the part stands
    /// now. The tip and the turn the person gave the copy on the table are kept either way, so they are left out.
    #[must_use]
    pub fn turned_in_cad(&self, now: Rotation3) -> bool {
        // the copy lies tipped, then turned by the person after the part's own turn in the CAD: its turn in the CAD
        // is those undone
        let by_hand = Rotation3::about(Unit3::Z, self.turned).after(self.tipped);
        let was = by_hand.inverse().after(self.placed.rotation);
        !was.inverse().after(now).is_identity()
    }

    /// Whether its outline, the shift it is laid by, its turn and its tip are of numbers: what a file read must hold.
    pub(crate) fn laid_whole(&self) -> bool {
        let sides = BarAxis::ALL.into_iter().flat_map(|axis| self.sides.along(axis));
        self.outline.iter().chain(sides).all(|at| at.is_finite())
            && self.laid_by.is_finite()
            && self.turned.to_radians().is_finite()
            && self.tipped.vector().is_finite()
    }
}

/// How far a copy laid again reaches: its outline seen from above and its box.
struct Reach {
    outline: Vec<Point2>,
    extent: PartExtent,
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
