//! THE value field of the program: one text field for a number or a formula, used by the bar of a tool, the box at
//! the geometry, a panel and a dialog alike.
//!
//! The field is pure. It reads what the document holds ([`FieldContext::stored`]), asks the caller's judge about the
//! text ([`FieldContext::judge`], which the caller answers through the document's own check), and returns what the
//! person did ([`FieldEvent`]); it never writes anything. Its state between frames is a value the caller owns
//! ([`FieldState`]), not a record in the toolkit's memory under a global id, so two fields never share a state by an
//! id that happens to match, and a check reads the state it drove.
//!
//! What a person meets:
//! - focusing the field selects what it holds, so typing replaces it;
//! - Enter, Tab and a click elsewhere commit; Escape gives back what the document holds;
//! - a text the judge refuses is not committed: the text stays as typed, the caret stays in the field, and the reason
//!   is written under it in words;
//! - under a formula the number it comes to is written once, with the unit of its quantity;
//! - while a name is typed, the values a formula may read are offered (Ctrl+Space opens the list on demand):
//!   eight rows, the arrows choose, Enter or Tab puts the chosen name in place of the word at the caret and keeps the
//!   rest of the formula, a first Escape closes the list and a second one gives the text back.

mod caret;
mod list;

pub(crate) use list::Pressed;

use std::ops::ControlFlow;

use egui::{Id, Response, RichText, Ui};
use qymcad_doc::{DocView, DriverRow, Refusal};
use qymcad_notice::Notice;
use qymcad_phrase::{Arg, Phrase, key};
use qymcad_scheme::Palette;
use qymcad_value::{Formula, Quantity};
use qymcad_words::Words;

use crate::voice::{NoticeSize, say};
use caret::Caret;
pub use list::LIST_MAX_ROWS;

/// The state of one value field between frames. The caller keeps it beside what the field edits and hands it back
/// after every event ([`FieldState::follow`]); the field itself only reads it.
#[derive(Clone, Debug, PartialEq)]
pub struct FieldState {
    id: Id,
    edit: Option<Editing>,
}

/// A field being edited: the person is in it.
#[derive(Clone, Debug, PartialEq)]
struct Editing {
    /// The text as typed.
    text: String,
    /// What the document held when the edit began.
    base: String,
    /// Whether the person has typed since the edit began.
    typed: Typed,
    /// The selection in the text.
    caret: Caret,
    /// The completion list.
    list: ListState,
}

/// Whether the person has typed into a field since it was focused.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Typed {
    /// Not yet: the text is what the document held.
    Not,
    /// Yes.
    Yes,
}

/// The completion list of a field.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ListState {
    /// Not shown.
    Closed,
    /// Shown, with the row Enter would take.
    Open(ListRow),
}

/// The row of an open list that Enter or Tab takes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ListRow {
    /// The first row, not reached by the arrows. When it is the word typed in full, Enter is left to the field and
    /// commits: a second Enter for a name typed whole would be a key pressed for nothing.
    First,
    /// A row reached by the arrows, counted from 0: a choice, which Enter inserts.
    Chosen(usize),
}

impl FieldState {
    /// The state of a field not being edited. `id` names the field's widget; it must be unique among the widgets on
    /// screen, which a caller makes by deriving it from the place the field is drawn in.
    #[must_use]
    pub fn new(id: Id) -> FieldState {
        FieldState { id, edit: None }
    }

    /// The id of the field's widget.
    #[must_use]
    pub fn id(&self) -> Id {
        self.id
    }

    /// The text as typed while the field is edited; none while it shows what the document holds.
    #[must_use]
    pub fn editing(&self) -> Option<&str> {
        self.edit.as_ref().map(|edit| edit.text.as_str())
    }

    /// The text the person typed, while the field is edited and a key was typed in it; none while it only holds the
    /// focus or shows what the document holds.
    #[must_use]
    pub fn typed(&self) -> Option<&str> {
        self.edit.as_ref().filter(|edit| edit.typed == Typed::Yes).map(|edit| edit.text.as_str())
    }

    /// Where the caret stands while the field is edited, in characters from the start.
    #[must_use]
    pub fn caret(&self) -> Option<usize> {
        self.edit.as_ref().map(|edit| edit.caret.head)
    }

    /// The completion list.
    #[must_use]
    pub fn list(&self) -> ListState {
        self.edit.as_ref().map_or(ListState::Closed, |edit| edit.list)
    }

    /// Takes an event of the field: typing replaces the state, a commit or a cancel ends the edit.
    pub fn follow(&mut self, event: &FieldEvent) {
        match event {
            FieldEvent::None => {}
            FieldEvent::Typing(next) => self.clone_from(next),
            FieldEvent::Commit(_) | FieldEvent::Cancel | FieldEvent::Escaped => self.edit = None,
        }
    }

    /// The text the field shows: as typed while edited, what the document holds otherwise.
    fn shown<'a>(&'a self, stored: &'a str) -> &'a str {
        self.editing().unwrap_or(stored)
    }
}

impl Editing {
    /// The edit that begins when the field takes the focus: the text as the document holds it, all of it selected.
    fn begin(text: &str) -> Editing {
        Editing {
            text: text.to_owned(),
            base: text.to_owned(),
            typed: Typed::Not,
            caret: Caret::all(text),
            list: ListState::Closed,
        }
    }

    /// A value set from elsewhere reaches a field nobody has typed into: a pick that sizes the tool must not be written
    /// back over by the text the field took when it was focused. What a person typed is never replaced.
    fn yield_to(&mut self, stored: &str) {
        if self.typed == Typed::Not && self.base != stored {
            *self = Editing::begin(stored);
        }
    }
}

/// What the person did to a field in a frame.
#[derive(Clone, Debug, PartialEq)]
pub enum FieldEvent {
    /// Nothing that changes the state.
    None,
    /// The text, the caret, the focus or the list changed; the new state.
    Typing(FieldState),
    /// The edit is committed with this text, already judged and taken. The caller writes it through its door.
    Commit(String),
    /// The edit ended and what the document holds stands: the field left with nothing typed.
    Cancel,
    /// The edit ended by Escape and what the document holds stands.
    Escaped,
}

/// Whether a field takes the keyboard when it is drawn.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Focus {
    /// It takes the keyboard on a frame it is not being edited, selecting what it holds: the first field of a tool on
    /// the frame the tool opens.
    Takes,
    /// It waits for a click or Tab.
    Waits,
}

/// What the judge says about a text: the caller's answer through the document's own check, the same check Apply runs.
#[derive(Clone, Debug, PartialEq)]
pub enum Judged {
    /// Taken; the number it comes to.
    Number(f64),
    /// Taken, with no number to show (a name, an empty text where empty means "none").
    Taken,
    /// Not taken, and why.
    Refused(Refused),
}

/// THE RESULT OF A FORMULA a field of a box row comes to, kept for the row to say under itself.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct ComesTo {
    /// The words: "= 30.12 mm".
    pub(crate) said: String,
}

/// The id the result of a formula is kept under, beside the refusal of the same field.
pub(crate) const COMES_TO: &str = "comes-to";

/// Why a text is not taken: the words said under its field, and what they say under the pointer past themselves.
#[derive(Clone, Debug, PartialEq)]
pub struct Refused {
    /// The words, in the tone of a refusal.
    pub notice: Notice,
    /// What the words say under the pointer ([`Refusal::hint`]).
    pub hint: Option<Phrase>,
}

impl Judged {
    /// The judgement of the check of a value written ([`qymcad_ops::value_checked`]): its number, or its refusal in
    /// words.
    #[must_use]
    pub fn of_check(check: Result<f64, Refusal>) -> Judged {
        match check {
            Ok(number) => Judged::Number(number),
            Err(refusal) => Judged::of_refusal(&refusal),
        }
    }

    /// A refusal of the document: its words, and what it says under the pointer.
    #[must_use]
    pub fn of_refusal(refusal: &Refusal) -> Judged {
        Judged::Refused(Refused { notice: Notice::of(refusal), hint: refusal.hint() })
    }

    /// Refused in these words, with nothing past them.
    #[must_use]
    pub fn refused(notice: Notice) -> Judged {
        Judged::Refused(Refused { notice, hint: None })
    }
}

/// The values a formula may read, offered while a name is typed.
#[derive(Clone, Copy)]
pub struct Drivers<'a> {
    /// The named values of the document ([`qymcad_doc::drivers`]), computed once per revision.
    pub rows: &'a [DriverRow],
    /// The document the rows were computed from: the records on a value's path are named by its one door
    /// ([`qymcad_doc::display_name`]), so a joint made rigid and switched to revolute is called a revolute here too.
    pub view: DocView<'a>,
}

/// Whether a field offers value names while a name is typed.
#[derive(Clone, Copy)]
pub enum Completion<'a> {
    /// A formula field: the names are offered.
    Offered(Drivers<'a>),
    /// A field of a name or of a number with no names to read: nothing is offered, and Enter is never taken by a list.
    Not,
}

/// What a field is drawn from.
pub struct FieldContext<'a> {
    /// What the document holds, as text: shown while the field is not edited, given back by Escape.
    pub stored: &'a str,
    /// The judge of a text, asked as it is typed and before a commit.
    pub judge: &'a dyn Fn(&str) -> Judged,
    /// Whether value names are offered.
    pub completion: Completion<'a>,
    /// Whether the field takes the keyboard when drawn.
    pub focus: Focus,
    /// The width of the text box, in points.
    pub width: f32,
    /// The example shown in the empty field.
    pub hint: &'a Phrase,
    /// What the number measures: the digits and the unit of the caption under a formula.
    pub quantity: Quantity,
    /// The words of the person's language.
    pub words: &'a Words,
    /// The colours of the scheme.
    pub palette: &'a Palette,
    /// Where the words of a refusal of the field stand.
    pub said: SaidAt,
}

/// WHERE THE WORDS OF A REFUSAL OF A FIELD STAND: under the field, or handed to its row, which says them on a line of
/// its own under the whole row - in a box at the geometry the column of a field is narrow, and its words wrapped in it
/// a word a line. Reported behaviour: the error of a field of a box was squeezed under it, unreadable.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SaidAt {
    /// Under the field.
    UnderField,
    /// Under the row: the refusal kept in the data of the frame under this id, for the row to say.
    UnderRow(Id),
}

/// Draws the value field and answers what the person did. The caller hands the event back to its state
/// ([`FieldState::follow`]) and, on [`FieldEvent::Commit`], writes the text through the door of what the field edits.
pub fn expr_field(ui: &mut Ui, field: &FieldState, ctx: &FieldContext<'_>) -> FieldEvent {
    ui.vertical(|ui| frame(ui, field, ctx)).inner
}

/// One frame of the field: keys, the text box, the list, the end of the edit, the caption.
fn frame(ui: &mut Ui, field: &FieldState, ctx: &FieldContext<'_>) -> FieldEvent {
    let id = field.id;
    let mut next = field.clone();
    // what the document holds, as stored: a length in millimetres, an angle in degrees
    let stored = ctx.stored.to_owned();
    if let Some(edit) = &mut next.edit {
        edit.yield_to(&stored);
    }
    let keys = match read_keys(ui, &mut next, &stored, ctx) {
        ControlFlow::Continue(keys) => keys,
        ControlFlow::Break(event) => return event,
    };
    let was_editing = next.edit.is_some();
    if ctx.focus == Focus::Takes && !was_editing {
        ui.memory_mut(|memory| memory.request_focus(id));
    }
    let response = edit_box(ui, &mut next, &stored, ctx);
    offer_list(ui, &mut next, response.rect, keys.take, ctx);

    let focused = ui.memory(|memory| memory.has_focus(id));
    if focused {
        list::hold_keys(ui, id, next.list());
    }
    if was_editing
        && !focused
        && let Some(event) = leave(ui, &mut next, &stored, ctx)
    {
        caption(ui, &Shown::of(&next, &stored, response.rect), ctx);
        return event;
    }
    caption(ui, &Shown::of(&next, &stored, response.rect), ctx);
    if next == *field { FieldEvent::None } else { FieldEvent::Typing(next) }
}

/// The keys the field takes before its text box: the first Escape closes an open list, the next ends the edit (the
/// box drawn as the edit ends); the arrows move the row of the list.
fn read_keys(
    ui: &mut Ui,
    next: &mut FieldState,
    stored: &str,
    ctx: &FieldContext<'_>,
) -> ControlFlow<FieldEvent, list::Keys> {
    let id = next.id;
    let keys = match (&next.edit, ctx.completion) {
        (Some(edit), Completion::Offered(drivers)) => list::keys(ui, id, edit, &drivers),
        (Some(_), Completion::Not) => list::keys_without_list(ui),
        (None, Completion::Offered(_) | Completion::Not) => list::Keys::NONE,
    };
    if let (Some(edit), Pressed::Yes) = (&mut next.edit, keys.escape) {
        // The first Escape closes an open list and the field stays; with the list closed Escape cancels the edit.
        match edit.list {
            ListState::Open(_) => edit.list = ListState::Closed,
            ListState::Closed => return ControlFlow::Break(cancel(ui, next, stored, ctx)),
        }
    }
    if let (Some(edit), Completion::Offered(drivers)) = (&mut next.edit, ctx.completion) {
        list::move_row(edit, &keys, &drivers);
    }
    ControlFlow::Continue(keys)
}

/// The text box drawn with what the field shows; the focus taken begins an edit with the text selected, else the edit
/// follows the box.
fn edit_box(ui: &mut Ui, next: &mut FieldState, stored: &str, ctx: &FieldContext<'_>) -> Response {
    let id = next.id;
    let mut text = next.shown(stored).to_owned();
    if let Some(edit) = &next.edit {
        caret::store(ui.ctx(), id, edit.caret);
    }
    let response = text_box(ui, id, &mut text, ctx);
    let caret_now = caret::load(ui.ctx(), id, &text);
    if response.has_focus() && next.edit.is_none() {
        // Focusing selects what the field holds, so what is typed stands instead of it.
        let begun = Editing::begin(&text);
        caret::store(ui.ctx(), id, begun.caret);
        next.edit = Some(begun);
    } else if let Some(edit) = &mut next.edit {
        let changed = if response.changed() { Typed::Yes } else { Typed::Not };
        follow_box(edit, text, caret_now, changed, ctx.completion);
    }
    response
}

/// The list of names under the box while a formula is typed; a click on a row gives the focus back to the field.
fn offer_list(ui: &mut Ui, next: &mut FieldState, field: egui::Rect, take: Pressed, ctx: &FieldContext<'_>) {
    let id = next.id;
    let mut picked = list::Picked::Nothing;
    if let (Some(edit), Completion::Offered(drivers)) = (&mut next.edit, ctx.completion) {
        picked = list::show(ui, edit, &list::Around { id, field, take, drivers, ctx });
    }
    if let list::Picked::Name = picked {
        // A click on a row takes the focus from the field while the formula is still being written: it goes back.
        ui.memory_mut(|memory| memory.request_focus(id));
    }
}

/// The state of an edited field after the text box was drawn: the text and caret as the box left them, the list
/// opened by typing a name and closed by typing anything else.
fn follow_box(edit: &mut Editing, text: String, caret: Caret, changed: Typed, completion: Completion<'_>) {
    edit.caret = caret;
    if changed == Typed::Yes {
        edit.text = text;
        edit.typed = Typed::Yes;
        // The list opens on typing, not on focus: one click into a field must not cover the geometry with a list
        // nobody asked for. A word that cannot start a name (a number) has no name to be finished into: `a_len*2`
        // typed and Enter pressed once put the first name in place of the `2`.
        edit.list = match completion {
            Completion::Offered(_) if !list::word_at(&edit.text, edit.caret).is_empty() => {
                ListState::Open(ListRow::First)
            }
            Completion::Offered(_) | Completion::Not => ListState::Closed,
        };
    }
}

/// The end of an edit by Escape: the document's text stands, as the person reads it, and the field lets the keyboard
/// go.
fn cancel(ui: &mut Ui, next: &mut FieldState, stored: &str, ctx: &FieldContext<'_>) -> FieldEvent {
    next.edit = None;
    ui.memory_mut(|memory| memory.surrender_focus(next.id));
    let mut text = stored.to_owned();
    let shown = text_box(ui, next.id, &mut text, ctx);
    caption(ui, &Shown { text: stored, judged: Judging::Stored, rect: shown.rect }, ctx);
    FieldEvent::Escaped
}

/// The focus left an edited field (Enter, Tab, a click elsewhere): commit what was typed when the judge takes it; keep
/// the text and give the focus back when it does not. A refusal that dropped the text would leave the person not
/// knowing who erased it. `stored` is what the document holds as the person reads it: the same text typed again
/// changes nothing.
fn leave(ui: &Ui, next: &mut FieldState, stored: &str, ctx: &FieldContext<'_>) -> Option<FieldEvent> {
    let edit = next.edit.as_ref()?;
    if edit.typed == Typed::Not || edit.text.trim() == stored.trim() {
        next.edit = None;
        return Some(FieldEvent::Cancel);
    }
    let typed = edit.text.trim().to_owned();
    match (ctx.judge)(&typed) {
        Judged::Number(_) | Judged::Taken => {
            next.edit = None;
            Some(FieldEvent::Commit(typed))
        }
        Judged::Refused(_) => {
            ui.memory_mut(|memory| memory.request_focus(next.id));
            None
        }
    }
}

/// The text box itself. Its width is given with its size: inside a grid a requested width is ignored and the box
/// collapses to 32 points (measured in the parameters table).
fn text_box(ui: &mut Ui, id: Id, text: &mut String, ctx: &FieldContext<'_>) -> Response {
    let height = ui.spacing().interact_size.y;
    let hint = ctx.words.say(ctx.hint);
    ui.add_sized(egui::vec2(ctx.width, height), egui::TextEdit::singleline(text).id(id).hint_text(hint))
}

/// The text a field shows, which text the judge reads for it, and where its box stands.
struct Shown<'a> {
    text: &'a str,
    judged: Judging,
    rect: egui::Rect,
}

/// Which text the judge of a field reads.
#[derive(Clone, Copy)]
enum Judging {
    /// What the document holds, as it is stored: the field shows it as it is.
    Stored,
    /// What the person typed, as a commit would store it.
    Typed,
}

impl<'a> Shown<'a> {
    /// What a field shows in its state: the text as typed while edited, what the document holds otherwise.
    fn of(field: &'a FieldState, stored: &'a str, rect: egui::Rect) -> Shown<'a> {
        let judged = if field.editing().is_some() { Judging::Typed } else { Judging::Stored };
        Shown { text: field.shown(stored), judged, rect }
    }
}

/// The width of the frame a refused text box is drawn in, points: over the box's own outline, so it reads at a glance.
const REFUSED_FRAME: f32 = 1.5;

/// What the text comes to, written once under the field: the number of a formula with its unit, or the reason a
/// text is refused, in words, the box framed in the colour of a refusal. A plain number needs no caption: it is its
/// own number.
fn caption(ui: &mut Ui, shown: &Shown<'_>, ctx: &FieldContext<'_>) {
    let text = shown.text.trim();
    if text.is_empty() {
        return;
    }
    // the judge reads the text as the document holds it, or what a commit would store
    let judged = match shown.judged {
        Judging::Stored => ctx.stored.trim().to_owned(),
        Judging::Typed => text.to_owned(),
    };
    match (ctx.judge)(&judged) {
        Judged::Number(value) => {
            let plain = Formula::parse(text).ok().and_then(|formula| formula.as_literal()).is_some();
            if !plain {
                let said = ctx.words.say(&comes_to(ctx.words, ctx.quantity, value));
                match ctx.said {
                    SaidAt::UnderField => {
                        let _comes_to = ui.label(RichText::new(said).small().weak());
                    }
                    // under a row of a box the result is said on a line of its own under the row, as a refusal is: in
                    // the field's column it made the value a line taller and the row rode it up past its name.
                    // Reported behaviour: the result of a formula drawn grey under the input pushed the input up
                    // while the driver stayed in place.
                    SaidAt::UnderRow(id) => {
                        ui.data_mut(|data| data.insert_temp(id.with(COMES_TO), ComesTo { said }));
                    }
                }
            }
        }
        Judged::Taken => {}
        Judged::Refused(refused) => {
            let marked =
                Marked { notice: &refused.notice, hint: refused.hint.as_ref(), palette: ctx.palette, words: ctx.words };
            match ctx.said {
                SaidAt::UnderField => mark_refused(ui, shown.rect, &marked),
                SaidAt::UnderRow(id) => {
                    frame_refused(ui, shown.rect, &marked);
                    ui.data_mut(|data| data.insert_temp(id, refused));
                }
            }
        }
    }
}

/// A refusal marked at a field of text: the field framed in the colour of its tone, the words under it.
pub(crate) struct Marked<'a> {
    /// The refusal.
    pub(crate) notice: &'a Notice,
    /// What its words say under the pointer past themselves.
    pub(crate) hint: Option<&'a Phrase>,
    /// The colours of the scheme.
    pub(crate) palette: &'a Palette,
    /// The words the notice is read in.
    pub(crate) words: &'a Words,
}

/// Marks a refusal at the field standing at `rect`: the field framed, the words under it.
pub(crate) fn mark_refused(ui: &mut Ui, rect: egui::Rect, marked: &Marked<'_>) {
    frame_refused(ui, rect, marked);
    let said = say(ui, marked.notice, NoticeSize::Small, marked.palette, marked.words);
    if let Some(hint) = marked.hint {
        let _hint = said.on_hover_text(marked.words.say(hint));
    }
}

/// Frames the field standing at `rect` in the colour of the refusal's tone: the one look of a field refused, the
/// value's and the name's.
pub(crate) fn frame_refused(ui: &Ui, rect: egui::Rect, marked: &Marked<'_>) {
    let colour = crate::look::tone_colour_in(marked.notice.tone, marked.palette, ui);
    let stroke = egui::Stroke::new(REFUSED_FRAME, colour);
    let _framed = ui.painter().rect_stroke(rect.expand(1.0), 2.0, stroke, egui::StrokeKind::Outside);
}

/// The phrase of the number a formula comes to, as the one display of a number shows a value of the field's quantity
/// (digits alone: the unit stands beside the field already), "= 30.12" for 10*3+0.12345 in the width of a rectangle.
fn comes_to(words: &Words, quantity: Quantity, value: f64) -> Phrase {
    Phrase::new(key!("field-comes-to"))
        .with("value", Arg::Text(words.digits(quantity, value)))
        .with("unit", Arg::Text(String::new()))
}
