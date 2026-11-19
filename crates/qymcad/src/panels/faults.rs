//! THE FAULTS OF THE DOCUMENT in the window: the badges of the line of messages that count the errors and the warnings,
//! the window that lists every fault, and the road from a fault to its place.
//!
//! The list is the session's one memory of it ([`qymcad_session::Session::faults`]), read once a frame into the hand.
//! A click on the badges or on the words of a fault leads there: with one fault straight to its place, with more the
//! window opens - a list to choose from is a step one fault does not need. Going to a place is stepping into the
//! component whose tree shows the record, selecting it, and saying the fault on the line, where it is and what is
//! wrong: arriving somewhere without the words is arriving without knowing why.

use egui_phosphor::regular as ph;
use qymcad_doc::Nest;
use qymcad_doc::{AnyId, DocView, FaultPlace, ItemRef};
use qymcad_notice::{FaultRow, FaultSource, Notice};
use qymcad_ops::ContextPath;
use qymcad_phrase::{Arg, Phrase, Tone, key};
use qymcad_select::{Picked, SelectionChange, SelectionOp};
use qymcad_session::ContextChange;
use qymcad_shell::{Dialog, DialogId, DialogOutcome, Modality, PanelView};
use qymcad_ui::{NoticeSize, notice_job};

use super::dialogs::FAULTS;
use crate::ask::{Ask, Opening};
use crate::program::{Program, World};

/// The width of the window of faults, points.
const WINDOW_WIDTH: f32 = 420.0;
/// The tallest the list of the window grows before it scrolls, points.
const LIST_HEIGHT: f32 = 360.0;

/// WHERE A CLICK ON A FAULT LEADS.
enum Lead {
    /// To a record of the document: its component stepped into and the record selected.
    Record(AnyId),
    /// To the window of parameters: a parameter has no row in the tree.
    Parameters,
    /// Nowhere: the fault is about the document as a whole.
    Nowhere,
}

/// Where the fault of `row` sits.
fn lead_of(row: &FaultRow) -> Lead {
    match &row.source {
        FaultSource::Audit { place: FaultPlace::Record(id), .. } | FaultSource::Assembly { at: id } => {
            if let AnyId::Param(_) = id {
                Lead::Parameters
            } else {
                Lead::Record(*id)
            }
        }
        FaultSource::Audit { place: FaultPlace::Document, .. } => Lead::Nowhere,
        FaultSource::Node { node } => Lead::Record(AnyId::Node(*node)),
        FaultSource::Opened => Lead::Parameters,
        FaultSource::Value { key } => qymcad_doc::value_record(key).map_or(Lead::Parameters, Lead::Record),
    }
}

/// THE ROAD TO A RECORD: the component whose tree shows it stepped into, and its row selected - the requests a person
/// makes by hand, in that order, since stepping in lets the selection go. Empty when the document no longer holds it.
pub(crate) fn road_to(doc: DocView<'_>, id: AnyId) -> Vec<Ask> {
    let Some(place) = qymcad_doc::record_place(doc, id) else { return Vec::new() };
    let picked = Picked::whole(ItemRef::Record(place.shown));
    vec![
        Ask::Navigate(ContextChange::To(ContextPath::to_component(doc, place.home))),
        Ask::Select(SelectionChange::of(SelectionOp::Replace, vec![picked])),
    ]
}

/// The path of a fault in words, as the window of parameters writes a path ([`qymcad_doc::record_place`] joined by
/// [`super::params::path_words`]). Empty for a fault of the whole document.
fn path_of(world: &World, row: &FaultRow) -> String {
    let read = world.session.read();
    let doc = read.doc();
    let Lead::Record(id) = lead_of(row) else { return String::new() };
    qymcad_doc::record_place(doc, id)
        .map_or_else(String::new, |place| super::params::path_words(&world.words, doc, &place.path))
}

/// What the line says on arriving at a fault: where it is and what is wrong, in the tone of the fault.
fn said_on_arrival(world: &World, row: &FaultRow) -> Notice {
    let path = path_of(world, row);
    if path.is_empty() {
        return row.notice.clone();
    }
    let phrase = Phrase::new(key!("fault-said"))
        .with("where", Arg::Text(path))
        .with("what", Arg::Phrase(Box::new(row.notice.phrase.clone())));
    Notice { tone: row.notice.tone, phrase }
}

/// GO TO A FAULT: the road to its record and its words said, or the window of parameters for a parameter.
pub(crate) fn lead_to(world: &World, row: &FaultRow) -> Vec<Ask> {
    let mut asks = match lead_of(row) {
        Lead::Record(id) => road_to(world.session.read().doc(), id),
        Lead::Parameters => vec![Ask::Open(Opening::Params)],
        Lead::Nowhere => Vec::new(),
    };
    asks.push(Ask::Say(said_on_arrival(world, row)));
    asks
}

/// A CLICK ON THE BADGES OR ON THE WORDS OF A FAULT: with one fault it goes straight there, with more the window of
/// faults opens.
pub(crate) fn lead_to_faults(world: &World, faults: &[FaultRow]) -> Vec<Ask> {
    match faults {
        [] => Vec::new(),
        [one] => lead_to(world, one),
        _ => vec![Ask::Open(Opening::Faults)],
    }
}

/// THE FAULTS IN THE ORDER THE WINDOW SHOWS THEM: those of the context worked in first, then the rest, each group in
/// the order of the list (errors before warnings).
fn in_order<'r>(world: &World, faults: &'r [FaultRow]) -> Vec<&'r FaultRow> {
    let read = world.session.read();
    let doc = read.doc();
    let here = qymcad_ops::component_worked_in(doc, read.context());
    let at_hand = |row: &FaultRow| match lead_of(row) {
        Lead::Record(id) => qymcad_doc::record_place(doc, id)
            .is_some_and(|place| doc.components().within(Nest { inner: place.home, outer: here })),
        Lead::Parameters | Lead::Nowhere => false,
    };
    let mut rows: Vec<&FaultRow> = faults.iter().collect();
    rows.sort_by_key(|row| !at_hand(row));
    rows
}

/// Whether a tone marks a fault: a warning, a refusal or an error - the notices the list of faults holds.
pub(crate) fn is_fault(tone: Tone) -> bool {
    matches!(tone, Tone::Warning | Tone::Refusal | Tone::Error)
}

/// THE BADGES OF THE FAULTS on the line of messages, as the released line had two: the errors (a refusal of the
/// rebuild among them) and the warnings of the document, each with its count in the look of its tone; a kind with
/// none has no badge. They count what the document holds now, whatever the line last said. Answers whether one was
/// clicked.
pub(crate) fn badges(ui: &mut egui::Ui, world: &World, faults: &[FaultRow]) -> bool {
    let mut clicked = false;
    for badge in [Badge::Warnings, Badge::Errors] {
        let count = faults.iter().filter(|row| badge.counts(row.notice.tone)).count();
        if count == 0 {
            continue;
        }
        let n = Arg::count(count);
        let notice = Notice { tone: badge.tone(), phrase: Phrase::new(key!("faults-count")).with("n", n.clone()) };
        let job = notice_job(ui, &notice, NoticeSize::Line, &world.looks.palette, &world.words);
        let badge = ui
            .add(egui::Label::new(job).sense(egui::Sense::click()))
            .on_hover_cursor(egui::CursorIcon::PointingHand)
            .on_hover_text(world.words.say(&Phrase::new(badge.hint()).with("n", n)));
        clicked |= badge.clicked();
        ui.separator();
    }
    clicked
}

/// A BADGE OF THE LINE OF MESSAGES: the warnings, or the errors with the refusals of the rebuild among them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Badge {
    /// The warnings.
    Warnings,
    /// The errors and the refusals.
    Errors,
}

impl Badge {
    /// The tone the badge is drawn in.
    fn tone(self) -> Tone {
        match self {
            Badge::Warnings => Tone::Warning,
            Badge::Errors => Tone::Error,
        }
    }

    /// What the badge says under the pointer.
    fn hint(self) -> qymcad_phrase::Key {
        match self {
            Badge::Warnings => key!("faults-warnings-hint"),
            Badge::Errors => key!("faults-errors-hint"),
        }
    }

    /// Whether a fault of `tone` is counted by the badge.
    fn counts(self, tone: Tone) -> bool {
        match self {
            Badge::Warnings => tone == Tone::Warning,
            Badge::Errors => matches!(tone, Tone::Refusal | Tone::Error),
        }
    }
}

/// THE WINDOW OF ERRORS AND WARNINGS: a row is the mark of its tone, what is wrong and where; a click on the words or
/// on the path goes there.
#[derive(Default)]
pub(crate) struct FaultsWindow;

impl Dialog<Ask> for FaultsWindow {
    fn id(&self) -> DialogId {
        DialogId::new(FAULTS)
    }

    fn modality(&self) -> Modality {
        Modality::Modeless
    }

    fn title(&self, view: &dyn PanelView) -> String {
        super::titled(view, ph::LIST_CHECKS, key!("win-faults"))
    }

    fn size(&self) -> egui::Vec2 {
        egui::vec2(WINDOW_WIDTH, LIST_HEIGHT)
    }

    fn show(&mut self, ui: &mut egui::Ui, view: &dyn PanelView) -> DialogOutcome<Ask> {
        let Some(program) = Program::of(view) else { return DialogOutcome::Closed(Vec::new()) };
        let world = &program.world;
        let words = &world.words;
        let kept = world.session.read().faults();
        let faults = kept.as_slice();
        if faults.is_empty() {
            ui.label(egui::RichText::new(words.say_key(key!("faults-none"))).weak());
            return DialogOutcome::Open(Vec::new());
        }
        let hint = words.say_key(key!("faults-row-hint"));
        let mut chosen = None;
        let _list = egui::ScrollArea::vertical().max_height(LIST_HEIGHT).auto_shrink([false, true]).show(ui, |ui| {
            for row in in_order(world, faults) {
                // the row is one target: the words and the path both lead there
                let job = notice_job(ui, &row.notice, NoticeSize::Line, &world.looks.palette, words);
                let said = ui
                    .add(egui::Label::new(job).wrap().sense(egui::Sense::click()))
                    .on_hover_cursor(egui::CursorIcon::PointingHand)
                    .on_hover_text(hint.as_str());
                let path = path_of(world, row);
                let path_clicked = !path.is_empty()
                    && ui
                        .add(egui::Label::new(egui::RichText::new(path).small().weak()).sense(egui::Sense::click()))
                        .on_hover_cursor(egui::CursorIcon::PointingHand)
                        .on_hover_text(hint.as_str())
                        .clicked();
                if said.clicked() || path_clicked {
                    chosen = Some(row);
                }
                ui.separator();
            }
        });
        match chosen {
            Some(row) => DialogOutcome::Open(lead_to(world, row)),
            None => DialogOutcome::Open(Vec::new()),
        }
    }
}
