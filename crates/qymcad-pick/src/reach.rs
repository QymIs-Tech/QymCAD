//! How far from a thing the pointer still takes it. The one job owned here: the radius of a pick, by the role of what
//! is aimed at and the precision the person chose.
//!
//! Between roles the radii differ on purpose: a point takes a pixel and is aimed at by eye, a line runs across the
//! screen and is caught across, a corner among several edges is a sector named by where the cursor stands. Within a
//! role there is one number. Reported behaviour: one vertex was caught from 8, 9, 10, 13 and 18 px by six functions,
//! an edge from 7, 8 and 10 px by seven, and nobody could say why. The base numbers are the medians of those radii, so
//! most places keep their behaviour and only the outliers move.

use qymcad_settings::PickPrecision;

/// A distance on the screen, in logical points.
#[derive(Clone, Copy, Debug, PartialEq, PartialOrd)]
pub struct Px {
    /// Logical points.
    pub points: f64,
}

/// What the pointer aims at, which decides how far from it the pointer still takes it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Reach {
    /// A point, a vertex, a centre, the middle of a line, a quadrant: a target of one pixel, aimed at by eye. Hover,
    /// click and the start of a drag of a point all read this one role: a drag that took points from 8 px while the
    /// hover lit them from 10 px panned the view under a point the person saw lit.
    Point,
    /// A line, an arc, an edge, the rim of a contour, the line of a dimension: an extended target, caught across.
    Curve,
    /// The drawn box of a text: a caption, a badge, a note, a text of the sketch. Taken anywhere on the box and this
    /// far around it.
    Label,
    /// A guide: an axis of the sketch. Narrow, but it runs across the whole sheet.
    Guide,
    /// A point with several edges in it: the cursor standing near it says which of the corners there is meant. A
    /// coarser act than catching the point - the cursor names a sector rather than hitting a mark - so at the reach of
    /// a point the choice stopped exactly where the click caught the point and could not be moved.
    Corner,
    /// The pull of the cursor towards a place while drawing. Too wide and it steals the freedom to place a point near
    /// a node, too narrow and the snap is useless.
    Snap,
    /// A handle of a command or a gizmo: an arrow, the ball at its tip, a ring.
    Handle,
    /// A glyph standing for a thing at a point: the badge of a joint.
    Glyph,
}

impl Reach {
    /// Every role, for the tables that must cover them all.
    pub const ALL: [Reach; 8] = [
        Reach::Point,
        Reach::Curve,
        Reach::Label,
        Reach::Guide,
        Reach::Corner,
        Reach::Snap,
        Reach::Handle,
        Reach::Glyph,
    ];

    /// The radius at the normal precision.
    ///
    /// - Point 10: the median of 8, 9, 9, 10, 11, 13 and 18 px.
    /// - Curve 8: the median of 7, 7, 8, 8, 8, 8, 8, 10 and 10 px.
    /// - Label 4 px around the drawn box: 12 px from the middle of a badge some 16 px wide is about 4 px past its edge,
    ///   and a caption took 2 px past its box; the box itself is taken whole.
    /// - Guide 6 px.
    /// - Corner 36 px: three times the reach of a point and then some. A second corner radius of 30 px stood beside it
    ///   and the hover and the tracking of one corner disagreed; there is one now.
    /// - Snap 9 px.
    /// - Handle 13 px: the median of the handle radii 9, 10, 10, 13, 13, 14 and 14 px (command arrows, gizmo rings and
    ///   arrows, joint handles, arrow tips).
    /// - Glyph 11 px from the middle of a joint badge.
    fn base(self) -> Px {
        let points = match self {
            Reach::Point => 10.0,
            Reach::Curve => 8.0,
            Reach::Label => 4.0,
            Reach::Guide => 6.0,
            Reach::Corner => 36.0,
            Reach::Snap => 9.0,
            Reach::Handle => 13.0,
            Reach::Glyph => 11.0,
        };
        Px { points }
    }
}

/// The radii of every role at the person's precision.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ReachTable {
    /// How far from things the person wants the pointer to take them.
    pub precision: PickPrecision,
}

impl ReachTable {
    /// The radius for `reach`. One multiplier for every role: a person says "this is too small for me", not "too
    /// small on edges". Coarse is for touch screens and 4K, where everything is half the size in the viewer's pixels.
    #[must_use]
    pub fn px(&self, reach: Reach) -> Px {
        let factor = match self.precision {
            PickPrecision::Fine => 0.7,
            PickPrecision::Normal => 1.0,
            PickPrecision::Coarse => 1.5,
        };
        Px { points: reach.base().points * factor }
    }
}
