//! The rims of contours a click may take: the one rule the pick on the sheet of an open sketch and the pick in space
//! share. The one job owned here: of the contours of one sketch near the pointer, which rims count.

/// A contour of one sketch near the pointer: what it is, how far its rim runs from the pointer when within reach, and
/// whether the pointer stands inside it.
pub(crate) struct ContourNear<T> {
    /// What a click on it takes.
    pub(crate) item: T,
    /// How far its rim runs from the pointer, when within the reach of a curve.
    pub(crate) rim: Option<f64>,
    /// Whether the pointer stands inside it.
    pub(crate) inside: Inside,
}

/// Whether the pointer stands inside a contour.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Inside {
    /// It stands inside.
    In,
    /// It stands outside.
    Out,
}

/// A rim a click may take: how far it runs from the pointer, and what it takes.
pub(crate) struct RimTaken<T> {
    /// How far the rim runs from the pointer.
    pub(crate) off: f64,
    /// What a click on it takes.
    pub(crate) item: T,
}

/// THE RIMS A CLICK MAY TAKE among the contours `near` of one sketch: inside any of them, only the rims of those the
/// pointer stands inside - a click inside a ring near its hole takes the ring, not the hole - else every rim within
/// reach. With no rim taken, the region the pointer stands in is the smallest contour around it. Reported behaviour: a
/// click inside a ring near its hole took the hole.
pub(crate) fn rims_taken<T: Copy>(near: &[ContourNear<T>]) -> Vec<RimTaken<T>> {
    let inside_any = near.iter().any(|contour| contour.inside == Inside::In);
    near.iter()
        .filter(|contour| contour.inside == Inside::In || !inside_any)
        .filter_map(|contour| contour.rim.map(|off| RimTaken { off, item: contour.item }))
        .collect()
}
