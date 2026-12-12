//! THE FACE A WORK PLANE IS OFFSET FROM, picked in the view from the plane's card: "From a face" and "Pick another
//! face" put the window in waiting, the line of messages asking for a face; with nothing in hand a click on a face of a
//! body of the plane's part makes the plane offset from it, one step, said; a click elsewhere is a miss, said; Esc
//! gives the waiting up with nothing changed, said. The released card did the same (`set_plane_face`,
//! `make_offset_plane_from_face`, `vp-miss-face-only`, `in-plane-face-cancelled`), from a plane given outright too.
//!
//! The waiting holds only while the plane is the one thing picked, the document holds it and no tool is in hand: a
//! pick of anything else, another file, an undo that takes the plane away or a tool taken ends it, so a later click
//! never re-places a plane the person left.

use qymcad_doc::{AnyId, Id, ItemRef, PlaneRec};
use qymcad_notice::Notice;
use qymcad_phrase::{Phrase, Tone, key};
use qymcad_pick::{Hit, PickScope, WantKind, Wants};
use qymcad_tree::{DatumChange, PlaneChange};

use crate::ask::{Ask, PlaneFaceAsk};
use crate::program::Program;

/// The plane waiting for the face it is offset from, if one is: the plane asked for, while it is the one thing picked,
/// the document holds it and no tool is in hand.
pub(crate) fn waiting(program: &Program) -> Option<Id<PlaneRec>> {
    let plane = program.hand.plane_face?;
    let read = program.world.session.read();
    let picked = read.selection().items().iter().map(|picked| picked.item).eq([ItemRef::Record(AnyId::Plane(plane))]);
    let held = program.hand.tools.held().is_some();
    (picked && !held && read.doc().plane(plane).is_some()).then_some(plane)
}

/// The wait forgotten once it no longer holds (another pick, the plane gone, a tool taken): picking the plane again
/// later does not wait for a face nobody asked for.
pub(crate) fn forget_when_over(program: &mut Program) {
    if waiting(program).is_none() {
        program.hand.plane_face = None;
    }
}

/// What a click takes while a plane waits: a face of a body shown.
pub(crate) fn wants() -> Wants {
    Wants { kinds: vec![WantKind::Face], scope: PickScope::AnyVisible }
}

/// The words that ask for the face, said when the waiting starts.
pub(crate) fn asked() -> Notice {
    Notice { tone: Tone::Info, phrase: Phrase::new(key!("pp-pick-face-hint")) }
}

/// The words Esc says as it gives the waiting up.
pub(crate) fn given_up() -> Notice {
    Notice { tone: Tone::Info, phrase: Phrase::new(key!("in-plane-face-cancelled")) }
}

/// What a click on `hit` asks while `plane` waits: the plane offset from the face clicked, said, and the waiting over;
/// a miss said, the plane still waiting, for a click on anything but a face of a body of the plane's part (the rebuild
/// reads the face on the part's own body).
pub(crate) fn clicked(program: &Program, plane: Id<PlaneRec>, hit: Option<Hit>) -> Vec<Ask> {
    let read = program.world.session.read();
    let doc = read.doc();
    let own_part = qymcad_doc::node_holding(doc, AnyId::Plane(plane)).map(|node| node.part);
    // a face of a body of the CAD, of the plane's own part
    let on_own_part = |body: qymcad_doc::BodyRef| qymcad_doc::part_of_body(doc, body) == own_part;
    let miss = || vec![Ask::Say(Notice { tone: Tone::Refusal, phrase: Phrase::new(key!("vp-miss-face-only")) })];
    let Some(Hit::Face { item: _, face, at: _ }) = hit else { return miss() };
    let Some(body) = face.body().filter(|body| on_own_part(*body)) else { return miss() };
    let facts = read.facts();
    let seen = qymcad_ops::seen_face(doc, &facts, body, face.name());
    let change = DatumChange::Plane { plane, to: PlaneChange::Face(seen) };
    let mut asks: Vec<Ask> =
        qymcad_tree::datum_change(doc, read.derived(), &change).map(Ask::Operation).into_iter().collect();
    asks.push(Ask::PlaneFace(PlaneFaceAsk::Drop));
    asks.push(Ask::Say(Notice { tone: Tone::Info, phrase: Phrase::new(key!("plane-from-face-hint")) }));
    asks
}
