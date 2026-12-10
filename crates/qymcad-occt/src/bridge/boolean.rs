//! Whole shapes combined, copied, placed and split: the boolean, the pattern, the mirror, the move, the scale, the
//! split by a plane and one solid taken. Wraps the entries of `boolean.cpp`.

#![expect(unsafe_code, reason = "the boolean entries of `crate::ffi`, called with requests that live for the call")]

use qymcad_kernel_port::{ImageNames, Joining, MirrorKeeps, PatternJoins, SolidIndex};
use qymcad_math::{Placement, Plane};

use crate::ffi::{
    Code, QymBooleanAsk, QymGatherAsk, QymImageNames, QymJoining, QymMirrorAsk, QymMirrorKeeps, QymMoveAsk,
    QymPatternAsk, QymPatternJoins, QymPlaneAsk, QymScaleAsk, QymShape, QymSlice, QymTakeSolidAsk, qym_build_boolean,
    qym_build_gather, qym_build_mirror, qym_build_move, qym_build_pattern, qym_build_scale, qym_build_split_body,
    qym_build_take_solid,
};

use super::handles::shape_out;
use super::status::Refused;
use super::{Context, Shape, placement_record, plane_record};

/// Two shapes and how the tool meets the base.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Combined<'a> {
    /// The base: it gives every label.
    pub(crate) base: &'a Shape,
    /// The tool: it gives its Named and Role labels.
    pub(crate) tool: &'a Shape,
    /// How the tool meets the base.
    pub(crate) joining: Joining,
}

/// A boolean of two shapes.
pub(crate) fn boolean(cx: &Context, combined: Combined<'_>) -> Result<Shape, Refused> {
    let Combined { base, tool, joining } = combined;
    let joining = match joining {
        Joining::Add => QymJoining::Add,
        Joining::Cut => QymJoining::Cut,
        Joining::Intersect => QymJoining::Intersect,
    };
    let ask = QymBooleanAsk { base: base.ptr(), tool: tool.ptr(), joining: Code::of(joining) };
    shape_out("boolean/build", |out| {
        // SAFETY: the request and the shapes it points to live for the call; `out` points at a local.
        unsafe { qym_build_boolean(cx.record(), &raw const ask, out) }
    })
}

/// Copies of `source` placed by `copies` (the identity first) and united by one fuse; copy `k > 0` labelled
/// `Instance` `index = k` after the names of its faces.
pub(crate) fn pattern(
    cx: &Context,
    source: &Shape,
    copies: &[Placement],
    joins: PatternJoins,
) -> Result<Shape, Refused> {
    let records: Vec<_> = copies.iter().map(|p| placement_record(*p)).collect();
    let joins = Code::of(match joins {
        PatternJoins::United => QymPatternJoins::United,
        PatternJoins::Apart => QymPatternJoins::Apart,
    });
    let ask = QymPatternAsk { source: source.ptr(), copies: QymSlice::of(&records), joins };
    shape_out("pattern/build", |out| {
        // SAFETY: the request, the list and the shape it points to live for the call; `out` points at a local.
        unsafe { qym_build_pattern(cx.record(), &raw const ask, out) }
    })
}

/// How a mirror is asked.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Mirrored {
    /// The plane.
    pub(crate) plane: Plane,
    /// What is kept.
    pub(crate) keeps: MirrorKeeps,
    /// How the image is labelled.
    pub(crate) image: ImageNames,
}

/// A mirror of `source`.
pub(crate) fn mirror(cx: &Context, source: &Shape, mirrored: Mirrored) -> Result<Shape, Refused> {
    let ask = QymMirrorAsk {
        source: source.ptr(),
        plane: plane_record(mirrored.plane),
        keeps: Code::of(match mirrored.keeps {
            MirrorKeeps::Image => QymMirrorKeeps::Image,
            MirrorKeeps::Both => QymMirrorKeeps::Both,
        }),
        image: Code::of(match mirrored.image {
            ImageNames::Source => QymImageNames::Source,
            ImageNames::Instance => QymImageNames::Instance,
        }),
    };
    shape_out("mirror/build", |out| {
        // SAFETY: the request and the shape it points to live for the call; `out` points at a local.
        unsafe { qym_build_mirror(cx.record(), &raw const ask, out) }
    })
}

/// The labels a moved body carries: its own, or those of a copy of a pattern.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum MovedLabels {
    /// Its own labels, as they are.
    Kept,
    /// The labels copy `k` of a pattern of the same placements gets (from 1): its faces named as that instance after
    /// the faces they copy, as `qym_build_pattern` names them.
    Instance(u32),
}

/// `source` moved rigidly, with the labels asked.
pub(crate) fn moved(cx: &Context, source: &Shape, by: Placement, labels: MovedLabels) -> Result<Shape, Refused> {
    let kept = QymMoveAsk {
        source: source.ptr(),
        by: placement_record(by),
        image: Code::of(QymImageNames::Source),
        instance: 0,
    };
    let ask = match labels {
        MovedLabels::Kept => kept,
        MovedLabels::Instance(copy) => QymMoveAsk { image: Code::of(QymImageNames::Instance), instance: copy, ..kept },
    };
    shape_out("move/build", |out| {
        // SAFETY: the request and the shape it points to live for the call; `out` points at a local.
        unsafe { qym_build_move(cx.record(), &raw const ask, out) }
    })
}

/// THE BODIES SET SIDE BY SIDE in one compound, not united, every label kept: the bodies of a part a clone of it
/// repeats, moved or mirrored as one and parted into a body each.
pub(crate) fn gather(cx: &Context, bodies: &[&Shape]) -> Result<Shape, Refused> {
    let pointers: Vec<*const QymShape> = bodies.iter().map(|body| body.ptr()).collect();
    let ask = QymGatherAsk { bodies: QymSlice::of(&pointers) };
    shape_out("gather/build", |out| {
        // SAFETY: the request, the list of bodies and the shapes it points to live for the call; `out` points at a
        // local.
        unsafe { qym_build_gather(cx.record(), &raw const ask, out) }
    })
}

/// `source` scaled about the origin by `factor`, labels kept.
pub(crate) fn scaled(cx: &Context, source: &Shape, factor: f64) -> Result<Shape, Refused> {
    let ask = QymScaleAsk { source: source.ptr(), factor };
    shape_out("import/scale", |out| {
        // SAFETY: the request and the shape it points to live for the call; `out` points at a local.
        unsafe { qym_build_scale(cx.record(), &raw const ask, out) }
    })
}

/// `source` split by `plane` into one shape of several solids, back to front along the normal; the sections
/// `CutSection`.
pub(crate) fn split_body(cx: &Context, source: &Shape, plane: Plane) -> Result<Shape, Refused> {
    let ask = QymPlaneAsk { shape: source.ptr(), plane: plane_record(plane) };
    shape_out("split-body/build", |out| {
        // SAFETY: the request and the shape it points to live for the call; `out` points at a local.
        unsafe { qym_build_split_body(cx.record(), &raw const ask, out) }
    })
}

/// One solid of `source` as a shape of its own, labels kept.
pub(crate) fn take_solid(cx: &Context, source: &Shape, solid: SolidIndex) -> Result<Shape, Refused> {
    let ask = QymTakeSolidAsk { source: source.ptr(), solid: solid.index };
    shape_out("take-solid/build", |out| {
        // SAFETY: the request and the shape it points to live for the call; `out` points at a local.
        unsafe { qym_build_take_solid(cx.record(), &raw const ask, out) }
    })
}
