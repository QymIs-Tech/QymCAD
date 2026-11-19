//! THE PROPERTIES OF THE DOCUMENT: title, author, version and comment, each changed through the one door of the
//! document, and what the program knows of it by itself. How finely bodies are drawn is a setting of the program.

use egui_phosphor::regular as ph;
use qymcad_ops::{DocOp, MetaChange, OpRequest};
use qymcad_phrase::{Arg, Key, Phrase, key};
use qymcad_shell::{Dialog, DialogId, DialogOutcome, Modality, PanelView};
use qymcad_words::Words;

use super::dialogs::DOC_PROPS;
use crate::ask::Ask;
use crate::program::Program;

/// The width of a property's name, points: the fields of the four stand in one column.
const NAME_WIDTH: f32 = 46.0;
/// The width of a one-line property, points.
const FIELD_WIDTH: f32 = 280.0;
/// The lines of the comment.
const COMMENT_ROWS: usize = 4;

/// The windows of this module.
pub(crate) fn all() -> Vec<Box<dyn Dialog<Ask>>> {
    vec![Box::new(DocProps { typed: None })]
}

/// THE PROPERTIES OF THE DOCUMENT. The four texts are typed into a copy and written when a field is left, as one
/// change: a letter per undo step would make undo useless.
struct DocProps {
    /// What is typed, taken from the document when the window opens.
    typed: Option<MetaChange>,
}

impl Dialog<Ask> for DocProps {
    fn id(&self) -> DialogId {
        DialogId::new(DOC_PROPS)
    }

    fn modality(&self) -> Modality {
        Modality::Modeless
    }

    fn title(&self, view: &dyn PanelView) -> String {
        super::titled(view, ph::FILE_TEXT, key!("doc-props-title"))
    }

    fn size(&self) -> egui::Vec2 {
        egui::vec2(420.0, 300.0)
    }

    fn show(&mut self, ui: &mut egui::Ui, view: &dyn PanelView) -> DialogOutcome<Ask> {
        let Some(program) = Program::of(view) else { return DialogOutcome::Closed(Vec::new()) };
        let world = &program.world;
        let words = &world.words;
        let read = world.session.read();
        let doc = read.doc();
        let meta = doc.meta();
        let stored = MetaChange {
            title: meta.title.clone(),
            author: meta.author.clone(),
            version: meta.version.clone(),
            comment: meta.comment.clone(),
        };
        let typed = self.typed.get_or_insert_with(|| stored.clone());
        let mut left = false;
        let lines = [
            Line { name: key!("doc-props-name"), text: &mut typed.title },
            Line { name: key!("doc-props-author"), text: &mut typed.author },
            Line { name: key!("doc-props-version"), text: &mut typed.version },
        ];
        for Line { name, text } in lines {
            let _line = ui.horizontal(|ui| {
                let _name = ui.add_sized([NAME_WIDTH, 18.0], egui::Label::new(words.say_key(name)));
                left |= ui.add(egui::TextEdit::singleline(text).desired_width(FIELD_WIDTH)).lost_focus();
            });
        }
        ui.label(words.say_key(key!("doc-props-comment")));
        let comment = egui::TextEdit::multiline(&mut typed.comment).desired_rows(COMMENT_ROWS);
        left |= ui.add(comment.desired_width(f32::INFINITY)).lost_focus();
        let mut asks = Vec::new();
        if left && *typed != stored {
            asks.push(Ask::Operation(OpRequest::Doc(DocOp::SetMeta(typed.clone()))));
        }
        ui.separator();
        // THE FACTS THE PROGRAM KNOWS BY ITSELF, read and not edited, as the released window listed them: when the
        // document was started, how many components and standing bodies it holds, its file and the build that wrote it
        let facts = facts_of(read, words);
        for fact in facts {
            ui.label(egui::RichText::new(fact).small().weak());
        }
        DialogOutcome::Open(asks)
    }
}

/// A one-line property: its name and the text typed.
struct Line<'a> {
    name: Key,
    text: &'a mut String,
}

/// The lines of what the program knows of the document by itself, in the released order: started (or not saved yet),
/// the components and the bodies, the file, the build that wrote it. The bodies counted are the ones that stand, as the
/// tree lists them: the released window counted every body made, the ones a later operation consumed too, so a block
/// with one fillet read as two bodies.
fn facts_of(read: qymcad_session::SessionView<'_>, words: &Words) -> Vec<String> {
    let doc = read.doc();
    let file = read.file();
    let started = match doc.meta().created {
        Some(created) => {
            let when = qymcad_home::UnixSecs(u64::try_from(created.unix_seconds).unwrap_or(0)).iso8601();
            words.say(&Phrase::new(key!("doc-props-created")).with("when", Arg::Text(when)))
        }
        None => words.say_key(key!("doc-props-not-saved-yet")),
    };
    let bodies = qymcad_tree::Facts::of(read.derived()).bodies.len();
    let counts = Phrase::new(key!("doc-props-counts"))
        .with("parts", Arg::count(doc.components().store().len()))
        .with("bodies", Arg::count(bodies));
    let mut lines = vec![started, words.say(&counts)];
    if let Some(path) = &file.path {
        lines.push(words.say(&Phrase::new(key!("doc-props-path")).with("path", Arg::path(path))));
    }
    if let Some(by) = &file.saved_by {
        lines.push(words.say(&Phrase::new(key!("doc-props-saved-by")).with("build", Arg::Text(by.build.clone()))));
    }
    lines
}
