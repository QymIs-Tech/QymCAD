//! THE QUESTION WHEN AN OPERATION LEAVES A SKETCH OR A DATUM WITHOUT ITS SUPPORT: the face or the plane a sketch stood
//! on, the face, edge or vertex a datum stood on, is gone after a step the person made, so it stands where it stood
//! last, marked. The person is asked once what to do with it: lay it by a datum plane where it stands (a sketch seated
//! on a new plane, a datum given by numbers there), leave it standing where it is, or pick its support again. A sketch
//! and a datum are out of the history of features: the question never offers an order.
//!
//! The session notes which sketches and datums stood without support before an operation ([`Session::run`]); when the
//! rebuild of that step lands, one that lost its support by it raises [`Dialog::SeatLost`]. An undo, a redo and an
//! opening note nothing, so they raise no question. The one job owned here: when the question is raised and dropped.

use std::collections::BTreeSet;

use qymcad_doc::{DatumRec, DocRev, DocView, FeatureKind, Id, Node, SketchRec};
use qymcad_rebuild::{Derived, NodeNote};

use crate::Session;
use crate::files::Dialog;

/// THE QUESTION ABOUT SKETCHES AND DATUMS WHOSE SUPPORT A STEP TOOK AWAY.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SeatLostQuestion {
    /// The sketches that lost their support by the step, in the order of the document.
    pub sketches: Vec<Id<SketchRec>>,
    /// The nodes of the datums that lost their support by the step, in the order of the document.
    pub datums: Vec<Id<Node>>,
}

/// What an operation left to compare once its rebuild lands.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct SeatWatch {
    /// The revision the operation made.
    rev: DocRev,
    /// The nodes of the sketches and datums that stood without their support before it.
    lost: BTreeSet<Id<Node>>,
}

/// The nodes of the sketches and datums `derived` marks as standing without their support ([`NodeNote::SeatLost`]).
fn lost_seats(view: DocView<'_>, derived: &Derived) -> BTreeSet<Id<Node>> {
    view.timeline()
        .in_order()
        .filter(|node| matches!(node.kind, FeatureKind::Sketch(_)) || DatumRec::held_by(&node.kind).is_some())
        .filter(|node| derived.node(node.id).is_some_and(|built| built.notes.contains(&NodeNote::SeatLost)))
        .map(|node| node.id)
        .collect()
}

impl Session {
    /// Notes, for the step that made `rev`, which sketches stood without support before it; a step made while an
    /// earlier one waits for its rebuild keeps the earlier list, so a support lost by either is asked about.
    pub(crate) fn watch_seats(&mut self, before: DocView<'_>, rev: DocRev) {
        let lost = match self.seat_watch.take() {
            Some(watch) => watch.lost,
            None => lost_seats(before, &self.host.derived),
        };
        self.seat_watch = Some(SeatWatch { rev, lost });
    }

    /// After the rebuild of a step landed: the sketches that lost their support by it are asked about.
    pub(crate) fn ask_seats(&mut self) {
        let Some(watch) = &self.seat_watch else { return };
        if self.host.derived.for_doc() != Some(watch.rev) {
            return;
        }
        let view = self.host.history.head().view();
        let now = lost_seats(view, &self.host.derived);
        let fresh: Vec<Id<Node>> = view
            .timeline()
            .order()
            .iter()
            .copied()
            .filter(|node| now.contains(node) && !watch.lost.contains(node))
            .collect();
        self.seat_watch = None;
        let sketch_of = |node: &Id<Node>| match view.node(*node).map(|n| &n.kind) {
            Some(FeatureKind::Sketch(sketch)) => Some(*sketch),
            Some(_) | None => None,
        };
        let sketches: Vec<Id<SketchRec>> = fresh.iter().filter_map(sketch_of).collect();
        let datums: Vec<Id<Node>> = fresh.iter().copied().filter(|node| sketch_of(node).is_none()).collect();
        if fresh.is_empty() {
            return;
        }
        self.dialogs.retain(|dialog| !matches!(dialog, Dialog::SeatLost(_)));
        self.dialogs.push(Dialog::SeatLost(SeatLostQuestion { sketches, datums }));
    }

    /// THE QUESTION ABOUT SKETCHES AND DATUMS WITHOUT SUPPORT waiting for the person, if any: what the window shows and
    /// answers.
    #[must_use]
    pub fn seat_lost(&self) -> Option<SeatLostQuestion> {
        self.dialogs.iter().find_map(|dialog| match dialog {
            Dialog::SeatLost(question) => Some(question.clone()),
            Dialog::Unsaved(_) | Dialog::Recovery(_) => None,
        })
    }

    /// THE QUESTION ABOUT SKETCHES AND DATUMS WITHOUT SUPPORT ANSWERED: it is dropped. What the answer does - a plane
    /// laid, the support picked again - is an operation or a tool of its own, asked by the window.
    pub fn seats_answered(&mut self) {
        self.dialogs.retain(|dialog| !matches!(dialog, Dialog::SeatLost(_)));
    }
}
