//! Where a datum plane offset from a base stands: the base's frame moved by the offset to the side the base gives,
//! then tilted there about its X axis, about its Y axis as the first tilt left it, and turned about its own normal -
//! the point the plane stands at is the offset point whatever the tilts. Reported behaviour: a plane 10 over XY tilted
//! 90 about X stood at y -10 on the table, turned about the origin of the world, instead of at the height of 10. The
//! one job owned here: [`offset_plane`], the one rule the rebuild places a datum plane by and a tool lays the handles
//! of a datum plane and the plane of a section of the view by, so a handle and a section stand where Enter puts the
//! plane.

use qymcad_doc::BasePlane;
use qymcad_math::{Angle, Frame3, Placement, Rotation3, Unit3};

/// What a plane is offset from, as the frame it is laid on.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum OffsetFrom {
    /// A base plane: its own frame ([`BasePlane::frame`]), offset to the positive axis across it
    /// ([`BasePlane::across`]), which for XZ is against the frame's normal X x Z = -Y.
    World(BasePlane),
    /// A datum plane where it stands, or a flat face where it stood when last built: offset along the frame's normal.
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
    /// The base's frame: its X axis is what the first tilt turns about.
    pub base: Frame3,
    /// The base's frame moved by the offset and tilted, before the turn: its Y axis is what the second tilt turns
    /// about, its normal what the turn turns about.
    pub tilted: Frame3,
    /// The side the offset goes to: the base's normal, reversed for a base plane whose frame's normal points away from
    /// the axis across it.
    pub away: Unit3,
    /// The plane laid: the tilted frame turned about its normal.
    pub frame: Frame3,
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
    let at = base.origin + away.get() * by.offset;
    let first = Rotation3::about(base.x, by.tilt_x);
    let once = Frame3 { origin: at, x: base.x, y: first.apply_unit(base.y) };
    let second = Rotation3::about(once.y, by.tilt_y);
    let tilted = Frame3 { origin: at, x: second.apply_unit(once.x), y: once.y };
    let spun = Rotation3::about(tilted.normal(), by.turn);
    let frame = Frame3 { origin: at, x: spun.apply_unit(tilted.x), y: spun.apply_unit(tilted.y) };
    OffsetLaid { base, tilted, away, frame }
}
