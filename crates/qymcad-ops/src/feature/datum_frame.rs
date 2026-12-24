//! Where a datum plane offset from a base stands: the base's frame moved by the offset to the side the base gives and
//! by the shift along the base's own axes, then tilted there about its X axis, about its Y axis as the first tilt left
//! it, and turned about its own normal - the point the plane stands at is the one the offset and the shift give,
//! whatever the tilts. Reported behaviour: a plane 10 over XY tilted 90 about X stood at y -10 on the table, turned
//! about the origin of the world, instead of at the height of 10. The one job owned here: [`offset_plane`] and the base
//! of a face ([`face_base`]), the one rule the rebuild places a datum plane by and a tool lays the handles of a datum
//! plane and the plane of a section of the view by, so a handle and a section stand where Enter puts the plane; and the
//! seat of a sketch on the plane ([`PlacedPlane::seat`]).

use qymcad_doc::BasePlane;
use qymcad_math::{Angle, Frame3, Placement, Plane, Point3, Rotation3, SeatRule, Unit3, Vec2, Vec3};

/// What a plane is offset from, as the frame it is laid on.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum OffsetFrom {
    /// A base plane: its own frame ([`BasePlane::frame`]), offset to the positive axis across it
    /// ([`BasePlane::across`]), which for XZ is against the frame's normal X x Z = -Y.
    World(BasePlane),
    /// A datum plane where it stands, or the frame of a flat face ([`face_base`]): offset along the frame's normal.
    Frame(Frame3),
    /// A base plane of a part, seen where the part stands: laid as [`OffsetFrom::World`] in the part's own frame, then
    /// carried by `placed`, so the side across it is the part's own.
    Seated {
        /// The base plane.
        plane: BasePlane,
        /// Where the part stands in the world.
        placed: Placement,
    },
}

/// The numbers a plane is laid off its base by.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct OffsetBy {
    /// How far to the side the base gives, mm.
    pub offset: f64,
    /// How far along the base's X and Y axes, mm.
    pub shift: Vec2,
    /// The tilt about the base's X axis.
    pub tilt_x: Angle,
    /// The tilt about the Y axis as the first tilt left it.
    pub tilt_y: Angle,
    /// The turn about the plane's own normal, last.
    pub turn: Angle,
}

/// A plane laid off its base ([`offset_plane`]), with the frames on the way: what a handle of each number turns about.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct OffsetLaid {
    /// The base's frame: its X and Y axes are what the shift goes along, its X axis what the first tilt turns about.
    pub base: Frame3,
    /// The base's frame moved by the offset and the shift and tilted, before the turn: its Y axis is what the second
    /// tilt turns about, its normal what the turn turns about.
    pub tilted: Frame3,
    /// The side the offset goes to: the base's normal, reversed for a base plane whose frame's normal points away from
    /// the axis across it.
    pub away: Unit3,
    /// The shift as a displacement of space, along the base's axes.
    pub shifted: Vec3,
    /// The plane laid: the tilted frame turned about its normal.
    pub frame: Frame3,
}

/// THE FRAME A DATUM PLANE OFFSET FROM A FLAT FACE IS LAID ON, in the space of the part the datum is of: `flat` is the
/// face there. Its origin is the foot of the zero of the part on the face, its axes by [`Frame3::from_normal`], so the
/// plane stays put while the outline of the face changes.
#[must_use]
pub fn face_base(flat: Plane) -> Frame3 {
    Frame3::from_normal(Plane { origin: flat.project(Point3::ORIGIN), ..flat }, Angle::ZERO)
}

/// The plane offset from `from` by `by`.
#[must_use]
pub fn offset_plane(from: OffsetFrom, by: OffsetBy) -> OffsetLaid {
    if let OffsetFrom::Seated { plane, placed } = from {
        let laid = offset_plane(OffsetFrom::World(plane), by);
        return OffsetLaid {
            base: laid.base.moved(placed),
            tilted: laid.tilted.moved(placed),
            away: placed.rotation.apply_unit(laid.away),
            shifted: placed.rotation.apply(laid.shifted),
            frame: laid.frame.moved(placed),
        };
    }
    let base = match from {
        OffsetFrom::World(plane) | OffsetFrom::Seated { plane, .. } => plane.frame(),
        OffsetFrom::Frame(frame) => frame,
    };
    // Reported behaviour: an offset of 100 from XZ was previewed on one side, and Enter put the plane on the other.
    let away = match from {
        OffsetFrom::World(plane) if base.normal().get().dot(plane.across().get()) < 0.0 => base.normal().reversed(),
        OffsetFrom::World(_) | OffsetFrom::Frame(_) | OffsetFrom::Seated { .. } => base.normal(),
    };
    let shifted = base.x.get() * by.shift.x + base.y.get() * by.shift.y;
    let at = base.origin + away.get() * by.offset + shifted;
    let first = Rotation3::about(base.x, by.tilt_x);
    let once = Frame3 { origin: at, x: base.x, y: first.apply_unit(base.y) };
    let second = Rotation3::about(once.y, by.tilt_y);
    let tilted = Frame3 { origin: at, x: second.apply_unit(once.x), y: once.y };
    let spun = Rotation3::about(tilted.normal(), by.turn);
    let frame = Frame3 { origin: at, x: spun.apply_unit(tilted.x), y: spun.apply_unit(tilted.y) };
    OffsetLaid { base, tilted, away, shifted, frame }
}

/// A datum plane where it stands, with how far the shift of it and of the planes it is offset from carried it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PlacedPlane {
    /// The plane, with its in-plane axes.
    pub frame: Frame3,
    /// How far what is drawn on the plane goes with the shifts: the sum of the shifts along the axes of their bases.
    pub carried: Vec3,
}

impl PlacedPlane {
    /// The plane moved by a placement.
    #[must_use]
    pub fn moved(self, by: Placement) -> PlacedPlane {
        PlacedPlane { frame: self.frame.moved(by), carried: by.rotation.apply(self.carried) }
    }

    /// THE FRAME A SKETCH ON THE PLANE IS LAID ON, seated by `rule`: the seat turned as the plane is turned
    /// ([`Frame3::seat_turned`]), its origin the foot of the zero of the part, carried with the plane - so what is
    /// drawn on a plane goes with the plane shifted along itself. THE door of the rebuild that places the sketch and of
    /// the tool that shows where its origin goes; the plane is in the frame of the part.
    #[must_use]
    pub fn seat(self, rule: SeatRule) -> Frame3 {
        let laid = self.frame.seat_turned(rule);
        Frame3 { origin: laid.plane().project(laid.origin + self.carried), ..laid }
    }
}
