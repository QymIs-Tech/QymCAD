//! THE PLANE A DRAWING BROUGHT IN LANDS ON: a DXF or an SVG read waits on the session for the plane its sketch lies on
//! ([`PendingQuestion::Seat`]); with nothing in hand a click in the view on a base plane, a datum plane or a face
//! answers it, the sketch made there in the component worked in, and Esc lets the drawing go. The released window put
//! the program in the same state (`arm_sketch_import`: tools put down, the line of messages asking for a plane), took
//! the plane of the click (`place_pending_import`), said a miss (`vp-miss-place-import`) and let the drawing go on Esc
//! (`in-import-cancelled`).

use qymcad_doc::{AnyId, ComponentRec, Id, SketchPlane};
use qymcad_notice::Notice;
use qymcad_phrase::{Phrase, Tone, key};
use qymcad_pick::{Hit, PickScope, PlaneRef, WantKind, Wants};
use qymcad_session::{PendingAnswer, PendingQuestion, SeatAnswer};

use crate::ask::Ask;
use crate::program::Program;

/// Whether a drawing read waits for the plane it lands on.
pub(crate) fn waits(program: &Program) -> bool {
    program.world.session.read().pending().is_some_and(|pending| pending.question() == PendingQuestion::Seat)
}

/// What a click takes while a drawing waits: a base plane, a datum plane, a face of a body shown.
pub(crate) fn wants() -> Wants {
    Wants { kinds: vec![WantKind::Plane, WantKind::DatumPlane, WantKind::Face], scope: PickScope::AnyVisible }
}

/// What a click on `hit` asks while a drawing waits: the drawing landed on the plane or the face clicked, or the miss
/// said and the drawing still waiting.
pub(crate) fn clicked(program: &Program, hit: Option<Hit>) -> Vec<Ask> {
    match hit.and_then(|hit| seat_of(program, hit)) {
        Some(answer) => vec![Ask::Landing(PendingAnswer::Seat(answer))],
        None => vec![Ask::Say(Notice { tone: Tone::Refusal, phrase: Phrase::new(key!("vp-miss-place-import")) })],
    }
}

/// The plane a hit names and the component the sketch belongs to: the component worked in, the face of one of its
/// bodies its own face, a face of another component a face designed in context.
fn seat_of(program: &Program, hit: Hit) -> Option<SeatAnswer> {
    let read = program.world.session.read();
    let doc = read.doc();
    let part: Id<ComponentRec> = qymcad_ops::component_worked_in(doc, read.context());
    let plane = match hit {
        Hit::Plane { plane: PlaneRef::Base(base), at: _ } => SketchPlane::World(base),
        Hit::Plane { plane: PlaneRef::Datum(plane), at: _ } => SketchPlane::Datum(plane),
        Hit::Face { item: _, face, at: _ } => {
            // a face of what a workbench lays carries no sketch
            let body = face.body()?;
            let facts = read.facts();
            SketchPlane::Face { body, face: qymcad_ops::seen_face(doc, &facts, body, face.name()) }
        }
        Hit::Edge { .. }
        | Hit::Corner { .. }
        | Hit::Body { .. }
        | Hit::Axis { .. }
        | Hit::DatumPoint { .. }
        | Hit::Sketch { .. }
        | Hit::Contour { .. }
        | Hit::Glyph { .. }
        | Hit::Handle { .. }
        | Hit::Row { .. }
        | Hit::Place { .. } => return None,
    };
    Some(SeatAnswer { seat: qymcad_ops::seat_on(doc, &plane, part), part })
}

/// The sketch a drawing landed as, among what a step made.
pub(crate) fn landed_sketch(made: &[AnyId]) -> Option<Id<qymcad_doc::SketchRec>> {
    made.iter().find_map(|id| if let AnyId::Sketch(sketch) = id { Some(*sketch) } else { None })
}
