//! The notes of the open sketch, laid once on its sheet and both drawn and hit from that one value. The one job owned
//! here: where the words of a note stand on the screen and the box a click, a double click or a press takes it by.
//!
//! A note is a remark of the person's, no geometry: its words stand to the right of and above its place, in the colour
//! of a note, in the colour of a selection while it is selected. The released sheet wrote them at their place by their
//! bottom left corner and took a note by a rough box about the words, from 2 px left of the place to 8 px a letter
//! right of it and from 17 px above it to 3 px below (`note_at`); the box here is that box, and the words are drawn as
//! the released sheet drew them, at 14 px by their bottom left corner on the place (`Overlay::words`), inside it.

use qymcad_doc::{AnyId, Id, ItemRef, NoteRec, SketchRec};
use qymcad_pick::{ElementId, ElementRole, HitLayout, HitShape, LayoutElement, LayoutId, Reach, Showing};
use qymcad_raster::{Anchor, DrawLayout, Overlay, OverlayRole};
use qymcad_select::Picked;
use qymcad_view::{ScreenPoint, ScreenRect, ScreenVec, Sheet};

/// The number of the layout of the notes of the sketch among the layouts drawn over the view: the tool's handles are 1,
/// the badges 2, the dimensions 3.
pub const NOTES: LayoutId = LayoutId { number: 4 };

/// How far the box of a note reaches left of its place, logical points.
const LEFT: f64 = 2.0;
/// How far the box of a note reaches above its place, logical points: the height of a line of 14 px letters.
const ABOVE: f64 = 17.0;
/// How far the box of a note reaches below its place, logical points.
const BELOW: f64 = 3.0;
/// The width the box gives each letter of a note, logical points; a note of no letters is one letter wide.
const LETTER: f64 = 8.0;

/// One note laid: the box it is taken by and how its words are drawn.
#[derive(Clone, Debug, PartialEq)]
struct LaidNote {
    words: String,
    at: ScreenPoint,
    role: OverlayRole,
}

/// THE NOTES of the open sketch laid on its sheet: the value the pick hits ([`HitLayout`]) and the painters draw
/// ([`DrawLayout`]).
#[derive(Clone, Debug, PartialEq)]
pub struct SketchNotes {
    notes: Vec<LaidNote>,
    elements: Vec<LayoutElement>,
}

impl SketchNotes {
    /// The notes of `sketch` laid on `sheet`, a note in `picked` in the colour of a selection.
    #[must_use]
    pub fn lay(sketch: &SketchRec, picked: &[Picked], sheet: &Sheet) -> SketchNotes {
        let mut notes = Vec::new();
        let mut elements = Vec::new();
        for note in sketch.notes.iter() {
            let at = sheet.project(note.at);
            let rect = note_box(at, &note.text);
            let role = if selected(picked, note.id) { OverlayRole::Selected } else { OverlayRole::Note };
            elements.push(LayoutElement {
                id: ElementId { number: qymcad_value::count32(elements.len()) },
                shape: HitShape::Box(rect),
                reach: Reach::Label,
                shown: Showing::Shown,
                role: ElementRole::Note(note.id),
            });
            notes.push(LaidNote { words: note.text.clone(), at, role });
        }
        SketchNotes { notes, elements }
    }
}

/// The box a note standing at `at` on the screen is taken by.
fn note_box(at: ScreenPoint, words: &str) -> ScreenRect {
    let letters = words.chars().count().max(1);
    let width = LETTER * qymcad_value::real(letters);
    ScreenRect { min: at.moved(ScreenVec { x: -LEFT, y: -ABOVE }), max: at.moved(ScreenVec { x: width, y: BELOW }) }
}

/// Whether the selection holds `note` whole.
fn selected(picked: &[Picked], note: Id<NoteRec>) -> bool {
    picked.iter().any(|p| p.item == ItemRef::Record(AnyId::Note(note)) && p.sub.is_none())
}

impl HitLayout for SketchNotes {
    fn id(&self) -> LayoutId {
        NOTES
    }

    fn elements(&self) -> &[LayoutElement] {
        &self.elements
    }
}

impl DrawLayout for SketchNotes {
    /// The words of every note, as typed, by their bottom left corner on the place of the note.
    fn marks(&self) -> Vec<Overlay> {
        self.notes.iter().map(|note| Overlay::words(Anchor::Screen(note.at), &note.words, note.role)).collect()
    }
}
