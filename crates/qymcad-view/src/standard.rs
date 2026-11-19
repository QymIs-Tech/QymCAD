//! THE named table of standard views: the six faces, the twelve edges and the eight corners of the view cube, and the
//! home view, which is one of the corners. The one job owned here: where the eye stands for a named view.
//!
//! A view is named by the direction from the model to the eye; its angles follow from that direction by one rule
//! ([`orbit_of`]), so the cube, the home button, the menu and a check all turn the view the same way. Front looks along
//! +Y (the eye on -Y), so a sketch on the XY plane has the same top in 2D and 3D.

use qymcad_math::{Angle, Unit3, Vec3};
use qymcad_phrase::{Key, key};

use crate::Orbit;

/// One of the twelve edges of the cube: a view at 45 deg between two faces.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[expect(missing_docs, reason = "each edge is named by the two faces it joins")]
pub enum CubeEdge {
    FrontTop,
    FrontBottom,
    FrontLeft,
    FrontRight,
    BackTop,
    BackBottom,
    BackLeft,
    BackRight,
    LeftTop,
    LeftBottom,
    RightTop,
    RightBottom,
}

/// One of the eight corners of the cube: an isometric view.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[expect(missing_docs, reason = "each corner is named by the three faces it joins")]
pub enum Octant {
    FrontRightTop,
    FrontLeftTop,
    BackRightTop,
    BackLeftTop,
    FrontRightBottom,
    FrontLeftBottom,
    BackRightBottom,
    BackLeftBottom,
}

/// A standard view.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum StandardView {
    /// From -Y.
    Front,
    /// From +Y.
    Back,
    /// From +Z.
    Top,
    /// From -Z.
    Bottom,
    /// From -X.
    Left,
    /// From +X.
    Right,
    /// From between two faces.
    Edge(CubeEdge),
    /// From a corner: isometric.
    Corner(Octant),
    /// The view a document opens with and the home button returns to: the front-right-top corner.
    Home,
}

/// The step along each axis from the model to the eye: -1, 0 or +1.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Signs {
    pub(crate) x: i8,
    pub(crate) y: i8,
    pub(crate) z: i8,
}

const FRONT: Signs = Signs { x: 0, y: -1, z: 0 };
const BACK: Signs = Signs { x: 0, y: 1, z: 0 };
const TOP: Signs = Signs { x: 0, y: 0, z: 1 };
const BOTTOM: Signs = Signs { x: 0, y: 0, z: -1 };
const LEFT: Signs = Signs { x: -1, y: 0, z: 0 };
const RIGHT: Signs = Signs { x: 1, y: 0, z: 0 };

impl Signs {
    /// The sum of two steps.
    pub(crate) const fn and(self, other: Signs) -> Signs {
        Signs { x: self.x + other.x, y: self.y + other.y, z: self.z + other.z }
    }

    /// The direction, of length one.
    pub(crate) fn unit(self) -> Unit3 {
        Vec3 { x: f64::from(self.x), y: f64::from(self.y), z: f64::from(self.z) }.unit().unwrap_or(Unit3::Z)
    }
}

impl CubeEdge {
    /// Every edge.
    pub const ALL: [CubeEdge; 12] = [
        CubeEdge::FrontTop,
        CubeEdge::FrontBottom,
        CubeEdge::FrontLeft,
        CubeEdge::FrontRight,
        CubeEdge::BackTop,
        CubeEdge::BackBottom,
        CubeEdge::BackLeft,
        CubeEdge::BackRight,
        CubeEdge::LeftTop,
        CubeEdge::LeftBottom,
        CubeEdge::RightTop,
        CubeEdge::RightBottom,
    ];

    const fn signs(self) -> Signs {
        match self {
            CubeEdge::FrontTop => FRONT.and(TOP),
            CubeEdge::FrontBottom => FRONT.and(BOTTOM),
            CubeEdge::FrontLeft => FRONT.and(LEFT),
            CubeEdge::FrontRight => FRONT.and(RIGHT),
            CubeEdge::BackTop => BACK.and(TOP),
            CubeEdge::BackBottom => BACK.and(BOTTOM),
            CubeEdge::BackLeft => BACK.and(LEFT),
            CubeEdge::BackRight => BACK.and(RIGHT),
            CubeEdge::LeftTop => LEFT.and(TOP),
            CubeEdge::LeftBottom => LEFT.and(BOTTOM),
            CubeEdge::RightTop => RIGHT.and(TOP),
            CubeEdge::RightBottom => RIGHT.and(BOTTOM),
        }
    }
}

impl Octant {
    /// Every corner.
    pub const ALL: [Octant; 8] = [
        Octant::FrontRightTop,
        Octant::FrontLeftTop,
        Octant::BackRightTop,
        Octant::BackLeftTop,
        Octant::FrontRightBottom,
        Octant::FrontLeftBottom,
        Octant::BackRightBottom,
        Octant::BackLeftBottom,
    ];

    const fn signs(self) -> Signs {
        match self {
            Octant::FrontRightTop => FRONT.and(RIGHT).and(TOP),
            Octant::FrontLeftTop => FRONT.and(LEFT).and(TOP),
            Octant::BackRightTop => BACK.and(RIGHT).and(TOP),
            Octant::BackLeftTop => BACK.and(LEFT).and(TOP),
            Octant::FrontRightBottom => FRONT.and(RIGHT).and(BOTTOM),
            Octant::FrontLeftBottom => FRONT.and(LEFT).and(BOTTOM),
            Octant::BackRightBottom => BACK.and(RIGHT).and(BOTTOM),
            Octant::BackLeftBottom => BACK.and(LEFT).and(BOTTOM),
        }
    }
}

impl StandardView {
    /// The six faces.
    pub const FACES: [StandardView; 6] = [
        StandardView::Front,
        StandardView::Back,
        StandardView::Top,
        StandardView::Bottom,
        StandardView::Left,
        StandardView::Right,
    ];

    /// The home view's own place in the table.
    pub const HOME_IS: StandardView = StandardView::Corner(Octant::FrontRightTop);

    pub(crate) const fn signs(self) -> Signs {
        match self {
            StandardView::Front => FRONT,
            StandardView::Back => BACK,
            StandardView::Top => TOP,
            StandardView::Bottom => BOTTOM,
            StandardView::Left => LEFT,
            StandardView::Right => RIGHT,
            StandardView::Edge(edge) => edge.signs(),
            StandardView::Corner(octant) => octant.signs(),
            StandardView::Home => Octant::FrontRightTop.signs(),
        }
    }

    /// The view whose direction steps by `signs`; `None` for no step at all.
    pub(crate) fn of_signs(signs: Signs) -> Option<StandardView> {
        let faces = StandardView::FACES.into_iter();
        let edges = CubeEdge::ALL.into_iter().map(StandardView::Edge);
        let corners = Octant::ALL.into_iter().map(StandardView::Corner);
        faces.chain(edges).chain(corners).find(|view| view.signs() == signs)
    }

    /// The direction from the model to the eye.
    #[must_use]
    pub fn direction(self) -> Unit3 {
        self.signs().unit()
    }

    /// The catalogue key of the view's name: the caption of a face of the cube, the words of the status line.
    #[must_use]
    pub const fn key(self) -> Key {
        match self {
            StandardView::Front => key!("view-front"),
            StandardView::Back => key!("view-back"),
            StandardView::Top => key!("view-top"),
            StandardView::Bottom => key!("view-bottom"),
            StandardView::Left => key!("view-left"),
            StandardView::Right => key!("view-right"),
            StandardView::Home => key!("view-home"),
            StandardView::Edge(_) => key!("view-edge"),
            StandardView::Corner(_) => key!("view-corner"),
        }
    }
}

/// THE angles of a standard view: the eye on the view's direction, no tilt. Yaw is the direction's angle about Z from
/// +X, pitch its angle above the XY plane. Home is the front-right-top corner (yaw -45 deg, pitch asin(1/sqrt 3)),
/// the one isometric of the program.
#[must_use]
pub fn orbit_of(view: StandardView) -> Orbit {
    orbit_towards(view.direction())
}

/// The angles of an eye on `direction` from the centre, no tilt.
#[must_use]
pub fn orbit_towards(direction: Unit3) -> Orbit {
    let d = direction.get();
    Orbit { yaw: Angle::radians(d.y.atan2(d.x)), pitch: Angle::radians(d.z.clamp(-1.0, 1.0).asin()), roll: Angle::ZERO }
}
