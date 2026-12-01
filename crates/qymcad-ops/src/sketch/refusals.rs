//! The refusals of the sketch family, one function each: a catalogue key, its arguments and the place it is about.
//! The check ([`super::check`]) and the writes that find the same fact refuse through these, so a refusal reads alike
//! wherever it is found.

use qymcad_curve2::OffsetRefusal;
use qymcad_doc::{
    AnyId, EntityRec, Id, InputSlot, PatternRec, Refusal, RefusalCode, RefusalPlace, SketchPointRec, SketchRec,
    StructureRefusal,
};
use qymcad_phrase::{Arg, Phrase, Said, key};
use qymcad_value::Code;

use crate::operation::said;
use crate::{ArcBy, CircleBy, MirrorAbout};

/// The place of an input of the request. Every code this family names is a literal of the code grammar, so the
/// request as a whole is never the answer for a code written here.
pub(super) fn input(code: &'static str) -> RefusalPlace {
    Code::fixed(code).map_or(RefusalPlace::Whole, |code| RefusalPlace::Input(InputSlot { code }))
}

/// A shape of no size: its points fall together, or lie on one line where a circle is asked.
pub(super) fn no_size() -> Refusal {
    said(Phrase::new(key!("sketch-shape-no-size")), RefusalPlace::Whole)
}

/// A circle the clicks give no size, in the released words of its way of drawing (`sketch_tool_click`): three points
/// on one line give no circle through them; any other way is a shape of no size.
pub(super) fn circle_no_size(by: &CircleBy) -> Refusal {
    match by {
        CircleBy::ThreePoints { .. } => said(Phrase::new(key!("sk-points-collinear-circle")), RefusalPlace::Whole),
        CircleBy::Centre { .. } | CircleBy::Touching { .. } => no_size(),
    }
}

/// An arc the clicks give no size, in the released words of its way of drawing (`sketch_tool_click`): three points on
/// one line give no arc through them, an end on the tangent line no arc going on smoothly; an arc about a centre is a
/// shape of no size.
pub(super) fn arc_no_size(by: &ArcBy) -> Refusal {
    match by {
        ArcBy::ThreePoints { .. } => said(Phrase::new(key!("sk-points-collinear-arc")), RefusalPlace::Whole),
        ArcBy::Tangent { .. } => said(Phrase::new(key!("sk-arc-end-on-tangent")), RefusalPlace::Whole),
        ArcBy::Centre { .. } => no_size(),
    }
}

/// A pattern of more instances than the program lays.
pub(super) fn pattern_too_large(pattern: Option<Id<PatternRec>>, total: usize) -> Refusal {
    let count = Arg::count(total);
    let at = pattern.map_or(input("count"), |p| RefusalPlace::Record(AnyId::Pattern(p)));
    said(Phrase::new(key!("sketch-pattern-too-large")).with("count", count), at)
}

/// A mirror about something that gives no line.
pub(super) fn mirror_about(about: MirrorAbout) -> Refusal {
    let at = match about {
        MirrorAbout::Line(line) => RefusalPlace::Record(AnyId::Entity(line)),
        MirrorAbout::Axis(_) => input("axis"),
        MirrorAbout::Point(point) => RefusalPlace::Record(AnyId::SketchPoint(point)),
    };
    said(Phrase::new(key!("sketch-mirror-no-axis")), at)
}

/// A row of a linear pattern measured from what is not a line of the sketch.
pub(super) fn pattern_direction(line: Id<EntityRec>) -> Refusal {
    said(Phrase::new(key!("sketch-pattern-no-direction")), RefusalPlace::Record(AnyId::Entity(line)))
}

/// A pattern along a path whose curves make no single chain of the sketch.
pub(super) fn pattern_path() -> Refusal {
    said(Phrase::new(key!("sketch-pattern-no-path")), input("path"))
}

/// A corner asked where two curves do not end at one point.
pub(super) fn not_a_corner_at(point: Option<Id<SketchPointRec>>) -> Refusal {
    said(Phrase::new(key!("sketch-corner-not-two-curves")), at_point(point))
}

/// Picked curves whose only pair joins along one straight: a joint of 180 deg has no corner to round or bevel.
pub(super) fn straight_joint(point: Id<SketchPointRec>) -> Refusal {
    said(Phrase::new(key!("sketch-corner-straight-joint")), RefusalPlace::Record(AnyId::SketchPoint(point)))
}

/// A rounding or a bevel that does not fit its corner: the whole set is refused, placed at the corner where it has a
/// point (a corner at a crossing has none until it is cut).
pub(super) fn corner_does_not_fit(point: Option<Id<SketchPointRec>>) -> Refusal {
    said(Phrase::new(key!("sketch-corner-does-not-fit")), at_point(point))
}

/// The place of a refusal at a sketch point where there is one, else the whole sketch.
fn at_point(point: Option<Id<SketchPointRec>>) -> RefusalPlace {
    point.map_or(RefusalPlace::Whole, |p| RefusalPlace::Record(AnyId::SketchPoint(p)))
}

/// The size of a corner asked of a curve that is no rounding or bevel.
pub(super) fn not_a_corner() -> Refusal {
    said(Phrase::new(key!("sketch-not-a-corner")), RefusalPlace::Whole)
}

/// A size asked of a figure of another kind.
pub(super) fn figure_size() -> Refusal {
    said(Phrase::new(key!("sketch-figure-size-kind")), RefusalPlace::Whole)
}

/// Two curves that do not cross.
pub(super) fn no_crossing() -> Refusal {
    said(Phrase::new(key!("sketch-no-crossing")), RefusalPlace::Whole)
}

/// A curve whose way on meets nothing.
pub(super) fn no_meeting() -> Refusal {
    said(Phrase::new(key!("sketch-extend-meets-nothing")), RefusalPlace::Whole)
}

/// An end shared with another curve, which an extension would tear away.
pub(super) fn end_joined(point: Id<SketchPointRec>) -> Refusal {
    said(Phrase::new(key!("sketch-extend-end-joined")), RefusalPlace::Record(AnyId::SketchPoint(point)))
}

/// A break at the end of a curve, which cuts nothing.
pub(super) fn break_at_end() -> Refusal {
    said(Phrase::new(key!("sketch-break-at-end")), input("at"))
}

/// An offset the curves cannot be laid at (an inward offset past a radius above all).
pub(super) fn offset(refused: OffsetRefusal) -> Refusal {
    Refusal::said(refused.phrase(), input("distance"))
}

/// A point of the sketch's frame, which nothing moves and nothing deletes.
pub(super) fn frame_point(point: Id<SketchPointRec>) -> Refusal {
    said(Phrase::new(key!("sketch-frame-point")), RefusalPlace::Record(AnyId::SketchPoint(point)))
}

/// A request that names nothing to work on.
pub(super) fn nothing_chosen() -> Refusal {
    said(Phrase::new(key!("sketch-nothing-chosen")), RefusalPlace::Whole)
}

/// A constraint the sketch holds already.
pub(super) fn redundant() -> Refusal {
    said(Phrase::new(key!("sketch-constraint-redundant")), input("constraint"))
}

/// A constraint that argues with what holds.
pub(super) fn conflicts() -> Refusal {
    said(Phrase::new(key!("sketch-constraint-conflicts")), input("constraint"))
}

/// Points placed where the ties of the sketch do not let them stand: a centre a tie holds on an axis, an end a tie
/// holds on a line.
pub(super) fn placed_against_ties() -> Refusal {
    said(Phrase::new(key!("sk-place-held")), RefusalPlace::Whole)
}

/// A constraint met only by shrinking a curve to nothing.
pub(super) fn shrinks() -> Refusal {
    said(Phrase::new(key!("sk-constraint-shrinks")), input("constraint"))
}

/// A dimension kind asked as a constraint.
pub(super) fn measures() -> Refusal {
    said(Phrase::new(key!("sketch-constraint-measures")), input("constraint"))
}

/// A dimension on a body edge whose edge lays no curve, or more than one, in the sketch's plane.
pub(super) fn edge_no_curve() -> Refusal {
    said(Phrase::new(key!("sketch-dimension-edge-no-curve")), RefusalPlace::Whole)
}

/// A kind that measures nothing asked as a dimension.
pub(super) fn measures_nothing() -> Refusal {
    said(Phrase::new(key!("sketch-dimension-measures-nothing")), input("constraint"))
}

/// A constraint that is no dimension, where a dimension is asked.
pub(super) fn not_a_dimension(constraint: Id<qymcad_doc::ConstraintRec>) -> Refusal {
    said(Phrase::new(key!("sketch-not-a-dimension")), RefusalPlace::Record(AnyId::Constraint(constraint)))
}

/// A constraint that ties a point to itself.
pub(super) fn same_point() -> Refusal {
    said(Phrase::new(key!("sketch-constraint-same-point")), input("constraint"))
}

/// A text with no letters.
pub(super) fn text_empty() -> Refusal {
    said(Phrase::new(key!("sketch-text-empty")), input("text"))
}

/// A note with no letters.
pub(super) fn note_empty() -> Refusal {
    said(Phrase::new(key!("sketch-note-empty")), input("text"))
}

/// A chain or a spline of fewer than two points.
pub(super) fn too_few_points() -> Refusal {
    said(Phrase::new(key!("sketch-too-few-points")), RefusalPlace::Whole)
}

/// A name left blank.
pub(super) fn name_empty(sketch: Id<SketchRec>) -> Refusal {
    said(Phrase::new(key!("name-empty")), RefusalPlace::Record(AnyId::Sketch(sketch)))
}

/// A name another sketch of the part shows already.
pub(super) fn name_taken_here(sketch: Id<SketchRec>, name: &str) -> Refusal {
    let phrase = Phrase::new(key!("name-taken-here")).with("name", Arg::Text(name.to_owned()));
    said(phrase, RefusalPlace::Record(AnyId::Sketch(sketch)))
}

/// A face of another component asked as a face of the sketch's own part, or the other way round.
pub(super) fn seat_owner(foreign: Foreign) -> Refusal {
    let phrase = match foreign {
        Foreign::Asked => Phrase::new(key!("sketch-seat-face-of-own-part")),
        Foreign::NotAsked => Phrase::new(key!("sketch-seat-face-of-other-part")),
    };
    said(phrase, input("seat"))
}

/// The refusal of a datum plane of another part as the seat of a sketch: a sketch stands on a plane of its own part,
/// and on another part only on a face read through a reference.
pub(super) fn seat_plane_of_other_part() -> Refusal {
    said(Phrase::new(key!("sketch-seat-plane-of-other-part")), input("seat"))
}

/// Whether a face was asked as a face of another component.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Foreign {
    /// It was, and it is the sketch's own part's.
    Asked,
    /// It was not, and it is another component's.
    NotAsked,
}

/// A plane the sketch would read before it is built.
pub(super) fn reads_later() -> Refusal {
    Refusal { cause: RefusalCode::Structure(StructureRefusal::OrderBreaksInputs), at: input("seat") }
}

/// A lay of the projections of a sketch where the derived data gives no edge that a curve of theirs does not hold
/// already: they were laid, or nothing is built for them yet.
pub(super) fn nothing_to_lay(sketch: Id<SketchRec>) -> Refusal {
    said(Phrase::new(key!("sketch-projections-nothing-to-lay")), RefusalPlace::Record(AnyId::Sketch(sketch)))
}

/// A scale by a factor that is not above zero.
pub(super) fn scale_factor() -> Refusal {
    said(Phrase::new(key!("sketch-scale-factor")), input("factor"))
}

/// A name found by place that the sketch does not hold.
pub(super) fn rebind_unknown() -> Refusal {
    said(Phrase::new(key!("sketch-rebind-unknown")), RefusalPlace::Whole)
}

/// A circle touching other than two curves.
pub(super) fn touching_two() -> Refusal {
    said(Phrase::new(key!("sketch-circle-touches-two")), input("curves"))
}

/// An arc drawn on from a point that is no end of its curve.
pub(super) fn not_an_end() -> Refusal {
    said(Phrase::new(key!("sketch-arc-not-at-end")), input("at"))
}
