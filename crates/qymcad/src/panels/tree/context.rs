//! THE FIELD THAT BRINGS A COMPONENT INTO THE CONTEXT: under the heading "In context" of a part worked in context, a
//! field to type a name in and the components of the whole project that hold it under it - any part or sub-assembly
//! of another assembly ([`qymcad_ops::context_candidates`]); one clicked is brought in, shown around the part and
//! listed under the heading. Reported behaviour: in context only the parts of the part's own assembly could be shown,
//! so a boolean of two parts of different sub-assemblies could not be made.

use egui_phosphor::regular as ph;
use qymcad_doc::{AnyId, ComponentRec, ContextMember, DocView, Id, Membership, display_name};
use qymcad_ops::{AssemblyOp, OpRequest};
use qymcad_phrase::{Arg, Phrase, key};
use qymcad_words::{Query, Words};

use crate::ask::Ask;

/// The most components the list under the field shows; the rest are counted. Eight rows stand within a panel of the
/// tree at its least height without a scroll.
const LIST_MOST: usize = 8;

/// The narrowest the field is drawn, points: a field narrower cannot be aimed at.
const FIELD_LEAST: f32 = 80.0;

/// The field: what is typed in it.
#[derive(Default)]
pub(super) struct ContextField {
    typed: String,
}

/// A component offered under the field.
struct Offer {
    component: Id<ComponentRec>,
    /// Its name and the assembly it stands in, said.
    said: String,
}

impl ContextField {
    /// The field and, while something is typed, the components that hold it; the ask that brings one clicked in.
    pub(super) fn show(
        &mut self,
        ui: &mut egui::Ui,
        doc: DocView<'_>,
        words: &Words,
        part: Id<ComponentRec>,
    ) -> Option<Ask> {
        let _row = ui.horizontal(|ui| {
            ui.label(ph::PLUS_CIRCLE);
            let width = ui.available_width().max(FIELD_LEAST);
            let hint = words.say_key(key!("tree-context-find"));
            let _field = ui.add(
                egui::TextEdit::singleline(&mut self.typed)
                    .id(egui::Id::new("tree-context-find"))
                    .hint_text(hint)
                    .desired_width(width),
            );
        });
        let query = Query::new(&self.typed)?;
        let offers: Vec<Offer> = qymcad_ops::context_candidates(doc, part)
            .into_iter()
            .filter(|component| words.matches_name(&query, &display_name(&doc, AnyId::Component(*component))).is_some())
            .map(|component| Offer { component, said: said(doc, words, component) })
            .collect();
        let mut asked = None;
        for offer in offers.iter().take(LIST_MOST) {
            if ui.selectable_label(false, &offer.said).clicked() {
                let member = ContextMember { part, other: offer.component, membership: Membership::Added };
                asked = Some(Ask::Operation(OpRequest::Assembly(AssemblyOp::ContextMember(member))));
            }
        }
        let more = offers.len().saturating_sub(LIST_MOST);
        if more > 0 {
            let phrase = Phrase::new(key!("words-list-more")).with("n", Arg::count(more));
            ui.label(egui::RichText::new(words.say(&phrase)).small().weak());
        }
        if offers.is_empty() {
            ui.label(egui::RichText::new(words.say_key(key!("tree-context-none"))).small().weak());
        }
        if asked.is_some() {
            self.typed.clear();
        }
        asked
    }
}

/// A component as the list says it: its name and the assembly it stands in.
fn said(doc: DocView<'_>, words: &Words, component: Id<ComponentRec>) -> String {
    let name = words.name(&display_name(&doc, AnyId::Component(component)));
    let holder = doc.component(component).and_then(|c| c.parent);
    match holder {
        Some(holder) => {
            let phrase = Phrase::new(key!("tree-context-offer"))
                .with("name", Arg::Text(name))
                .with("assembly", Arg::Text(words.name(&display_name(&doc, AnyId::Component(holder)))));
            words.say(&phrase)
        }
        None => name,
    }
}
