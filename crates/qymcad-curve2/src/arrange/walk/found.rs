//! WHAT THE WALKS OF A GRAPH FOUND ([`Found`]): the faces, the walks that made no contour and the circles left alone,
//! told by the places of the curves their walks began on; the same gone by a shift, or told by other tags.

use qymcad_math::{Point2, Vec2};

use super::{Contour, ContourRefusal, Walk};

/// A face walked and kept.
#[derive(Clone, Debug)]
pub(in crate::arrange) struct Face<T: Copy> {
    pub(in crate::arrange) contour: Contour<T>,
    /// The place of the curve its walk began on.
    pub(in crate::arrange) start: usize,
    /// The piece of the drawing it is a face of, by the least node of the piece.
    pub(in crate::arrange) component: usize,
    pub(in crate::arrange) area: f64,
    pub(in crate::arrange) sample: Point2,
}

/// WHAT THE WALKS OF THE GRAPH FOUND, before the outlines are given to the regions as holes: the regions and the
/// outlines in the order walked, each told by the curve its walk began on, the walks that made no contour, and the
/// circles left alone. A group of curves no other meets is walked by itself and its faces put among those of the
/// others by the curves their walks began on: the walks of the whole graph begin in the order of the curves.
#[derive(Clone, Debug)]
pub(in crate::arrange) struct Found<T: Copy> {
    pub(in crate::arrange) inner: Vec<Face<T>>,
    pub(in crate::arrange) outer: Vec<Face<T>>,
    pub(in crate::arrange) refused: Vec<Refused>,
    pub(in crate::arrange) alone: Vec<Alone<T>>,
    pub(super) walked: Vec<Walk<T>>,
}

/// The faces of several groups put together, as [`Found`] holds them: the faces of a drawing laid out group by group.
pub(in crate::arrange) struct Faced<T: Copy> {
    pub(in crate::arrange) inner: Vec<Face<T>>,
    pub(in crate::arrange) outer: Vec<Face<T>>,
    pub(in crate::arrange) refused: Vec<Refused>,
    pub(in crate::arrange) alone: Vec<Alone<T>>,
}

impl<T: Copy> Found<T> {
    /// The faces of a drawing laid out group by group, no walk kept as walked.
    pub(in crate::arrange) fn of_groups(faced: Faced<T>) -> Found<T> {
        let Faced { inner, outer, refused, alone } = faced;
        Found { inner, outer, refused, alone, walked: Vec::new() }
    }

    /// The faces carried by `by`, no walk kept as walked: a shift changes no way round, no area and no order.
    pub(in crate::arrange) fn shifted(&self, by: Vec2) -> Found<T> {
        let face = |f: &Face<T>| Face {
            contour: f.contour.carried(by),
            sample: f.sample + by,
            start: f.start,
            component: f.component,
            area: f.area,
        };
        let circle = |a: &Alone<T>| Alone { curve: a.curve, made: a.made.clone().map(|made| made.carried(by)) };
        Found {
            inner: self.inner.iter().map(face).collect(),
            outer: self.outer.iter().map(face).collect(),
            refused: self.refused.clone(),
            alone: self.alone.iter().map(circle).collect(),
            walked: Vec::new(),
        }
    }

    /// The same faces, every edge told by what `name` gives for its tag.
    pub(in crate::arrange) fn tagged<U: Copy>(&self, name: &dyn Fn(T) -> U) -> Found<U> {
        let face = |f: &Face<T>| Face {
            contour: f.contour.tagged(name),
            sample: f.sample,
            start: f.start,
            component: f.component,
            area: f.area,
        };
        let circle =
            |a: &Alone<T>| Alone { curve: a.curve, made: a.made.as_ref().map(|c| c.tagged(name)).map_err(|e| *e) };
        Found::of_groups(Faced {
            inner: self.inner.iter().map(face).collect(),
            outer: self.outer.iter().map(face).collect(),
            refused: self.refused.clone(),
            alone: self.alone.iter().map(circle).collect(),
        })
    }
}

/// A walk that made no contour, by the curve it began on.
#[derive(Clone, Debug)]
pub(in crate::arrange) struct Refused {
    pub(in crate::arrange) start: usize,
    pub(in crate::arrange) refusal: ContourRefusal,
}

/// A circle left out of the graph, by its place among the curves: a region by itself, or why it is none.
#[derive(Clone, Debug)]
pub(in crate::arrange) struct Alone<T: Copy> {
    pub(in crate::arrange) curve: usize,
    pub(in crate::arrange) made: Result<Contour<T>, ContourRefusal>,
}
