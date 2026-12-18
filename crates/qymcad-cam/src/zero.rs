//! Where the work zero of a setup stands: at one of the 27 points of the box of its stock (corners, middles of edges
//! and
//! faces, the middle), or at a point picked on a part - a vertex, the centre of a round edge. And the one point of a
//! part kept in the frame of its copy ([`PartPoint`]), which the zero and the start of a contour both are. The one job
//! owned here: the kinds of a zero, how a file keeps them, and the point of a zero on a box.

use qymcad_math::{Point3, Span3};
use serde::{Deserialize, Serialize};

use crate::PartCopyId;

/// A POINT PICKED ON A PART, kept in the frame of its copy so it goes with the part wherever that is laid: the place a
/// contour begins nearest to, the zero of a setup picked on a part.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PartPoint {
    /// The part it was picked on.
    pub part: PartCopyId,
    /// Where, in the frame of its copy.
    pub at: Point3,
}

/// A place along one axis of the box of a stock.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Along {
    /// At its least: the left, the front, the bottom.
    Least,
    /// In its middle.
    Middle,
    /// At its most: the right, the back, the top.
    Most,
}

impl Along {
    /// Every place, the least first.
    pub const ALL: [Along; 3] = [Along::Least, Along::Middle, Along::Most];

    /// Where it stands between the ends of `ends`.
    fn on(self, ends: Ends) -> f64 {
        match self {
            Along::Least => ends.least,
            Along::Middle => f64::midpoint(ends.least, ends.most),
            Along::Most => ends.most,
        }
    }
}

/// The ends of a box along one axis.
#[derive(Clone, Copy)]
struct Ends {
    least: f64,
    most: f64,
}

/// A POINT OF THE BOX OF A STOCK: one of 27, by its place along each axis of the setup.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct BoxPoint {
    /// Along X: left, middle, right.
    pub x: Along,
    /// Along Y: front, middle, back.
    pub y: Along,
    /// Along Z: bottom, middle, top.
    pub z: Along,
}

impl BoxPoint {
    /// The front left corner of the top: the zero of a fresh setup, where a router's operator touches off.
    pub const DEFAULT: BoxPoint = BoxPoint { x: Along::Least, y: Along::Least, z: Along::Most };

    /// Every point of the box, X changing fastest, then Y, then Z: what a check walks over.
    pub fn all() -> impl Iterator<Item = BoxPoint> + Clone {
        Along::ALL.into_iter().flat_map(|z| {
            Along::ALL.into_iter().flat_map(move |y| Along::ALL.into_iter().map(move |x| BoxPoint { x, y, z }))
        })
    }

    /// The point on `stock`.
    #[must_use]
    pub fn on(self, stock: Span3) -> Point3 {
        Point3 {
            x: self.x.on(Ends { least: stock.min.x, most: stock.max.x }),
            y: self.y.on(Ends { least: stock.min.y, most: stock.max.y }),
            z: self.z.on(Ends { least: stock.min.z, most: stock.max.z }),
        }
    }
}

/// WHERE THE WORK ZERO OF A SETUP STANDS. Its axes are the setup's: one frame per setup.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(from = "ZeroStored", into = "ZeroStored")]
pub enum ZeroAt {
    /// A point of the box of the stock.
    Stock(BoxPoint),
    /// A point picked on a part: a vertex, the centre of a hole.
    Picked(PartPoint),
}

impl ZeroAt {
    /// The zero of a fresh setup.
    pub const DEFAULT: ZeroAt = ZeroAt::Stock(BoxPoint::DEFAULT);
}

/// A corner of the top of the stock, by the names a file of version 7 kept.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
enum TopCorner {
    FrontLeft,
    FrontRight,
    BackLeft,
    BackRight,
}

/// The zero as a file keeps it: the five points of the top by the names version 7 gave them, so a file of a setup
/// whose zero is one of them is written as it always was; the 22 others and a point picked by names of their own.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
enum ZeroStored {
    TopCorner(TopCorner),
    TopCentre,
    Stock(BoxPoint),
    Picked(PartPoint),
}

impl From<ZeroStored> for ZeroAt {
    fn from(stored: ZeroStored) -> ZeroAt {
        let top = |x, y| ZeroAt::Stock(BoxPoint { x, y, z: Along::Most });
        match stored {
            ZeroStored::TopCorner(TopCorner::FrontLeft) => top(Along::Least, Along::Least),
            ZeroStored::TopCorner(TopCorner::FrontRight) => top(Along::Most, Along::Least),
            ZeroStored::TopCorner(TopCorner::BackLeft) => top(Along::Least, Along::Most),
            ZeroStored::TopCorner(TopCorner::BackRight) => top(Along::Most, Along::Most),
            ZeroStored::TopCentre => top(Along::Middle, Along::Middle),
            ZeroStored::Stock(point) => ZeroAt::Stock(point),
            ZeroStored::Picked(point) => ZeroAt::Picked(point),
        }
    }
}

impl From<ZeroAt> for ZeroStored {
    fn from(zero: ZeroAt) -> ZeroStored {
        match zero {
            ZeroAt::Picked(picked) => ZeroStored::Picked(picked),
            ZeroAt::Stock(point) => old_top(point).unwrap_or(ZeroStored::Stock(point)),
        }
    }
}

/// The name version 7 gave `point`, for the five points of the top it named; `None` for the others.
fn old_top(point: BoxPoint) -> Option<ZeroStored> {
    let BoxPoint { x, y, z: Along::Most } = point else { return None };
    match x {
        Along::Least => match y {
            Along::Least => Some(ZeroStored::TopCorner(TopCorner::FrontLeft)),
            Along::Most => Some(ZeroStored::TopCorner(TopCorner::BackLeft)),
            Along::Middle => None,
        },
        Along::Most => match y {
            Along::Least => Some(ZeroStored::TopCorner(TopCorner::FrontRight)),
            Along::Most => Some(ZeroStored::TopCorner(TopCorner::BackRight)),
            Along::Middle => None,
        },
        Along::Middle => (y == Along::Middle).then_some(ZeroStored::TopCentre),
    }
}
