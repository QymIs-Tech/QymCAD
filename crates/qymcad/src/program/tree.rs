//! THE TREE'S REQUESTS, answered: the rename of a row in place (which row the field stands on; the field and what is
//! typed are the tree panel's) and the delete of what is selected, asked first.
//!
//! A delete names what goes and what is built on it before anything goes: the question ([`dialogs::DELETE`]) is
//! answered by deleting alone (what is built on it stays, red with its reason) or with what is built on it, or by
//! nothing. The records are deleted by the one request the operations name for them
//! ([`qymcad_ops::delete_request`]), one step of the history for the whole selection. The geometry of the open sketch
//! is deleted at once, as the sketch's own delete does: a drawing is redrawn, not repaired.

use qymcad_doc::{AnyId, ItemRef};
use qymcad_notice::{Notice, Source};
use qymcad_ops::{Cascade, DeleteItems, OpRequest, SketchItems, SketchOp};
use qymcad_phrase::Tone;
use qymcad_session::OpOutcome;
use qymcad_shell::{DialogId, ShellRequest};
use qymcad_tool::WorkbenchId;

use super::Program;
use super::tool::Holding;
use crate::ask::{DeleteAsk, PlaneFaceAsk, RenameAsk};
use crate::panels::dialogs;

impl Program {
    /// THE RENAME OF A ROW: F2 or the row's menu opens the field on the selected record; on the record already being
    /// renamed it changes nothing, so what was typed stays. Nothing selected opens nothing, and neither does the root:
    /// it is the document itself, named by the word of the interface, and a name typed for it is not offered.
    pub(crate) fn rename(&mut self, ask: RenameAsk) {
        match ask {
            RenameAsk::Start => {
                self.hand.renaming = crate::panels::tree::renamed_of(&self.world).or(self.hand.renaming);
            }
            RenameAsk::End => self.hand.renaming = None,
        }
    }

    /// A WORK PLANE WAITS FOR ITS FACE, or stops waiting: the line of messages asks for the face when it starts.
    pub(crate) fn plane_face(&mut self, ask: PlaneFaceAsk) {
        match ask {
            PlaneFaceAsk::Wait(plane) => {
                self.hand.plane_face = Some(plane);
                self.say(crate::panels::plane_face::asked(), Source::Window);
            }
            PlaneFaceAsk::Drop => self.hand.plane_face = None,
            PlaneFaceAsk::GiveUp => {
                self.hand.plane_face = None;
                self.say(crate::panels::plane_face::given_up(), Source::Window);
            }
        }
    }

    /// THE DELETE OF WHAT IS SELECTED: asked first, then one step.
    pub(crate) fn delete(&mut self, ask: DeleteAsk) {
        let cascade = match ask {
            DeleteAsk::Ask => {
                self.ask_delete();
                return;
            }
            DeleteAsk::Cancel => {
                self.hand.deleting.clear();
                self.hand.shell_asks.push(ShellRequest::Close(DialogId::new(dialogs::DELETE)));
                return;
            }
            DeleteAsk::Alone => Cascade::Alone,
            DeleteAsk::WithDependents => Cascade::WithDependents,
        };
        let asked = std::mem::take(&mut self.hand.deleting);
        self.hand.shell_asks.push(ShellRequest::Close(DialogId::new(dialogs::DELETE)));
        let doomed =
            crate::panels::tree::seen::with_input(&self.world, |input| qymcad_tree::deletion(input, &asked).doomed);
        let request = qymcad_ops::delete_request(self.world.session.read().doc(), &doomed, cascade);
        if let Some(request) = request {
            self.operation(&request);
        }
    }

    /// The question put, about the records and bodies of the selection a delete takes; the geometry of the open sketch
    /// goes at once. With nothing to delete nothing is asked. In an add-on only its own records go, at once, as it asks
    /// ([`qymcad_tool::Workbench::laid_deleted`]): nothing of the CAD is deleted from it.
    fn ask_delete(&mut self) {
        if let Some(add_on) = self.world.add_on.clone() {
            return self.delete_laid(&add_on);
        }
        let read = self.world.session.read();
        let doc = read.doc();
        let picked: Vec<AnyId> = read
            .selection()
            .items()
            .iter()
            .filter_map(|picked| if let ItemRef::Record(id) = picked.item { Some(id) } else { None })
            .collect();
        let records: Vec<ItemRef> = picked
            .iter()
            .copied()
            .filter(|id| *id != AnyId::Component(doc.root()))
            .map(ItemRef::Record)
            .filter(|item| qymcad_ops::delete_request(doc, &[*item], Cascade::Alone).is_some())
            .collect();
        // a body is asked about only when no record of the selection is, and never while a sketch is open, as the
        // released delete took the records picked first and left the bodies alone in a sketch
        let doomed: Vec<ItemRef> = if records.is_empty() && self.world.sketch().is_none() {
            read.selection()
                .items()
                .iter()
                .map(|picked| picked.item)
                .filter(|item| matches!(item, ItemRef::Body(_)))
                .collect()
        } else {
            records
        };
        let drawn = self.world.sketch().map(|sketch| DeleteItems { sketch, items: sketch_items(&picked) });
        if let Some(drawn) = drawn.filter(|drawn| !items_empty(&drawn.items)) {
            // what went is said once, in the words of every delete of a sketch
            let said = Notice { tone: Tone::Info, phrase: qymcad_ops::deleted_said(&drawn.items) };
            if let OpOutcome::Done { .. } = self.operation_answered(&OpRequest::Sketch(SketchOp::DeleteItems(drawn))) {
                self.say(said, Source::Document);
            }
            return;
        }
        self.ask_delete_of(doomed);
    }

    /// The records of `add_on` selected, deleted as it asks.
    fn delete_laid(&mut self, add_on: &WorkbenchId) {
        let world = &self.world;
        let asks = world.with_bench(&Holding::default(), |view| world.registry.laid_deleted(add_on, view));
        self.bench_asks(asks);
    }

    /// THE ONE QUESTION before a delete, about `doomed`: every door of a delete (the key, the menu of a row, a button
    /// of a card) ends here. With nothing to delete nothing is asked.
    pub(crate) fn ask_delete_of(&mut self, doomed: Vec<ItemRef>) {
        if doomed.is_empty() {
            return;
        }
        self.hand.deleting = doomed;
        self.hand.shell_asks.push(ShellRequest::Open(DialogId::new(dialogs::DELETE)));
    }
}

/// The items of a sketch among `picked`.
fn sketch_items(picked: &[AnyId]) -> SketchItems {
    let mut items = SketchItems {
        points: Vec::new(),
        entities: Vec::new(),
        constraints: Vec::new(),
        texts: Vec::new(),
        notes: Vec::new(),
    };
    for id in picked {
        match *id {
            AnyId::SketchPoint(point) => items.points.push(point),
            AnyId::Entity(entity) => items.entities.push(entity),
            AnyId::Constraint(constraint) => items.constraints.push(constraint),
            AnyId::Text(text) => items.texts.push(text),
            AnyId::Note(note) => items.notes.push(note),
            AnyId::Param(_)
            | AnyId::Sketch(_)
            | AnyId::Figure(_)
            | AnyId::Pattern(_)
            | AnyId::Projection(_)
            | AnyId::Offset(_)
            | AnyId::Contour(_)
            | AnyId::Node(_)
            | AnyId::Plane(_)
            | AnyId::Point(_)
            | AnyId::Axis(_)
            | AnyId::Component(_)
            | AnyId::Connector(_)
            | AnyId::Joint(_)
            | AnyId::Mate(_)
            | AnyId::Relation(_)
            | AnyId::CompPattern(_)
            | AnyId::ExternalRef(_)
            | AnyId::Source(_)
            | AnyId::FreeContour(_) => {}
        }
    }
    items
}

/// Whether no item is named.
fn items_empty(items: &SketchItems) -> bool {
    items.points.is_empty()
        && items.entities.is_empty()
        && items.constraints.is_empty()
        && items.texts.is_empty()
        && items.notes.is_empty()
}
