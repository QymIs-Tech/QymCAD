//! THE FIELD THAT BRINGS A COMPONENT INTO THE CONTEXT: under the heading "In context" of a part worked in context, a
//! field to type a name in and the components of the whole project that hold it under it - any part or sub-assembly
//! of another assembly ([`qymcad_ops::context_candidates`]), listed as every list under a field lists
//! ([`qymcad_ui::names_under`]); one clicked is brought in, shown around the part and listed under the heading.
//! Reported behaviour: in context only the parts of the part's own assembly could be shown, so a boolean of two parts
//! of different sub-assemblies could not be made.

use egui_phosphor::regular as ph;
use qymcad_doc::{AnyId, ComponentRec, ContextMember, DocView, Id, Membership, display_name};
use qymcad_ops::{AssemblyOp, OpRequest};
use qymcad_phrase::{Arg, DisplayName, Phrase, key};
use qymcad_ui::NamedRow;
use qymcad_words::{Query, Words};

use crate::ask::Ask;

/// The narrowest the field is drawn, points: a field narrower cannot be aimed at.
const FIELD_LEAST: f32 = 80.0;

/// The field: what is typed in it.
#[derive(Default)]
pub(super) struct ContextField {
    typed: String,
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
            let field = ui.add(
                egui::TextEdit::singleline(&mut self.typed)
                    .id(egui::Id::new("tree-context-find"))
                    .hint_text(hint.clone())
                    .desired_width(width),
            );
            // the field is named by its hint, as the search over the tree is, so a reader of the screen finds it
            field.widget_info(|| {
                let mut info = egui::WidgetInfo::text_edit(true, self.typed.as_str(), self.typed.as_str(), &hint);
                info.label = Some(hint.clone());
                info
            });
        });
        // nothing typed lists nothing: the field is for a name known
        let _query = Query::new(&self.typed)?;
        let candidates = qymcad_ops::context_candidates(doc, part);
        let names: Vec<DisplayName> =
            candidates.iter().map(|component| display_name(&doc, AnyId::Component(*component))).collect();
        let rows: Vec<NamedRow<'_>> = candidates
            .iter()
            .zip(&names)
            .map(|(component, name)| NamedRow { name, label: said(doc, words, *component) })
            .collect();
        let listed = qymcad_ui::names_under(ui, &rows, &self.typed, words);
        let asked = listed.pressed.and_then(|at| candidates.get(at)).map(|other| {
            let member = ContextMember { part, other: *other, membership: Membership::Added };
            Ask::Operation(OpRequest::Assembly(AssemblyOp::ContextMember(member)))
        });
        if listed.found == 0 {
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
