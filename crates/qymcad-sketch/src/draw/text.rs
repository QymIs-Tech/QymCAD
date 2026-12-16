//! The text tool: the words typed in its field, then a click places them, their glyph outlines geometry of the sketch;
//! by its mode, a note instead, words that stand on the sheet and are no geometry. A text is placed once and the tool
//! is put down; a double click on a text or a note reopens it with its words and its height. The one job owned here:
//! the words of a sketch, traced in a face and placed.
//!
//! Words that are empty or only spaces are refused, and so are words the face has no glyphs for, the face named: a
//! box on the sheet is not a word. The outlines are traced once for a height of 1 mm; the text keeps them and its
//! height scales them where it stands.
//!
//! The face is named in the field of the font: a family of the machine's shelf, or a font file chosen by the button of
//! the bar (its path lands in the same field). Left as the tool starts, it is the face the shelf offers when none was
//! chosen ([`qymcad_fonts::FontShelf::fallback`]), the face bundled with the program on a machine with no fonts; the
//! plate says which face the text is written in. A text keeps the face it was traced from ([`FontRef`]) and a text
//! reopened is traced again in its own face, not in the one in hand: measured, a label written in Liberation Sans
//! came back in Cantarell, 1.201 wide for its height against 1.379. A text whose face is no longer on the machine is
//! left as it is and its words are refused, the face named, unless another face is chosen for it: Enter says so and
//! keeps the tool, the refusal standing at the field of the font. A text whose face was never recorded was written in
//! the bundled face. The field of the font lists the families of the machine, narrowed by what is typed in it.

use qymcad_fonts::PLAIN_STYLE;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, PoisonError};

use qymcad_curve2::text::{TextRefusal, TextSpec, label};
use qymcad_doc::{AnyId, FontRef, GlyphLoop, Id, Refusal, RefusalPlace, SketchItemKind, SketchRec};
use qymcad_fonts::{FontFace, FontRefusal, FontShelf, FontSource};
use qymcad_math::{Angle, Length, Point2};
use qymcad_notice::Notice;
use qymcad_ops::{NoteBy, OpRequest, SetNote, SetText, Shape, SketchOp, TextBy};
use qymcad_phrase::{Arg, MessageKey, Phrase, Said, Tone, key};
use qymcad_pick::{Hit, SketchHit, SketchKind, WantKind};
use qymcad_tool::{
    AfterApply, BoxLayout, BoxOption, BoxRow, BoxSection, Condition, Derived, Draft, DraftRefusal, Drawing,
    FieldAnchor, FieldDefault, FieldEntry, FieldKey, FieldOrigin, FieldSpec, FieldValue, FileKinds, FileWanted, Finish,
    FrameHooks, HitAnswer, InputRef, Lays, Lit, NameReach, Naming, OpField, Pick, PressAnswer, PressKey, PressSpec,
    Reopens, Shown, SketchReopen, SlotKey, SlotSpec, SwitchIs, SwitchKey, SwitchLook, SwitchSpec, ToolRead, ToolSpec,
    ToolState, Wanted, WordsList,
};

use super::frame::{
    DrawKinds, DrawParts, DrawSaid, ShapeRule, drawing_spec, head, named, point_slot, sketch_or_value, tool_id,
    waiting_on_first,
};
use super::sizes::{read_references, step, steps_draft, touched};
use super::snap;
use crate::common::{Referable, lock_switched, place_in, said, told};
use crate::names::SketchTool;
use qymcad_tool::kit::KitFault;
use qymcad_tool::kit::builtin;

/// The height of a fresh text, in millimetres: what a new window offered before any use.
const FIRST_TEXT_HEIGHT: f64 = 10.0;

/// The height the outlines of a text are traced for, in millimetres: the text keeps them at this height and its own
/// height scales them where it stands.
const TRACED_HEIGHT: f64 = 1.0;

/// The face the tool writes with and its bytes.
struct Writing {
    /// The face.
    face: FontFace,
    /// Its bytes.
    bytes: Arc<[u8]>,
}

impl Writing {
    /// What a text traced in the face keeps of it: its family, its file and its place in the file; nothing for the
    /// face bundled with the program, which every machine has.
    fn recorded(&self) -> Option<FontRef> {
        match &self.face.source {
            FontSource::File { path } => Some(FontRef {
                family: self.face.family.clone(),
                path: path.to_string_lossy().into_owned(),
                face: self.face.index,
            }),
            FontSource::Bundled => None,
        }
    }
}

/// Words traced: their outlines and the face they were traced from.
#[derive(Clone)]
struct Traced {
    outlines: Vec<GlyphLoop>,
    font: Option<FontRef>,
}

/// The text tool.
pub(super) struct TextRule {
    spec: ToolSpec,
    kinds: DrawKinds,
    note: SwitchKey,
    at: SlotKey,
    words: FieldKey,
    height: Referable,
    font: FieldKey,
    font_file: PressKey,
    /// The words traced last, kept while the words and the face are the same: the preview follows the pointer every
    /// frame and asks for the outlines every frame, which a text of fifty letters in a variable font (its strokes
    /// joined glyph by glyph) took two seconds to trace.
    last: Mutex<Option<KeptTrace>>,
}

/// Words traced, with what they were traced from.
struct KeptTrace {
    /// The words.
    words: String,
    /// The bytes of the font, as the shelf of fonts shares them.
    bytes: Arc<[u8]>,
    /// The face within the file.
    face: u32,
    /// What came of them.
    traced: Traced,
}

/// The slot of the place of a text, wanting the labels of the sketch too, so a click on one reaches the tool as that
/// label and not as the place the snap put it.
fn on_labels(mut slot: SlotSpec) -> SlotSpec {
    slot.wants.kinds.push(WantKind::Sketch(SketchKind::Text));
    slot
}

impl TextRule {
    /// The tool, its names checked.
    pub(super) fn new(kinds: DrawKinds) -> Result<TextRule, KitFault> {
        let note = named("note", SwitchKey::new)?;
        let at = named("at", SlotKey::new)?;
        let words = named("words", FieldKey::new)?;
        let height = Referable::of("height").map_err(KitFault::from)?;
        let font = named("font", FieldKey::new)?;
        let font_file = named("font-file", PressKey::new)?;
        let not_note =
            Shown::When(Condition::Not(Box::new(Condition::Switch(SwitchIs { key: note.clone(), is: Lit::On }))));
        let words_field = |key: FieldKey, caption, shown| FieldSpec {
            key,
            caption: MessageKey::Builtin(caption),
            value: FieldValue::Words,
            default: FieldDefault::Derived,
            anchor: FieldAnchor::InBox,
            naming: Naming::Plain,
            shown,
        };
        let parts = DrawParts {
            id: tool_id(SketchTool::Text)?,
            head: head(SketchTool::Text)?,
            drawing: Drawing { lays: Lays::EachShape, finish: Finish::Placed },
            modes: Vec::new(),
            slots: vec![on_labels(point_slot(at.clone(), key!("sk-text-click-to-place"), Shown::Always))],
            fields: vec![
                words_field(words.clone(), key!("tool-text"), Shown::Always),
                words_field(font.clone(), key!("box-font"), not_note.clone()),
                FieldSpec {
                    key: height.field.clone(),
                    caption: MessageKey::Builtin(key!("sk-height")),
                    value: FieldValue::Op(OpField::SketchItem(SketchItemKind::TextHeight)),
                    default: FieldDefault::Kept { first: FIRST_TEXT_HEIGHT },
                    anchor: FieldAnchor::InBox,
                    naming: Naming::Nameable(NameReach::Number),
                    shown: not_note.clone(),
                },
            ],
            after_apply: AfterApply::PutDown,
            product: sketch_or_value()?,
            reopens: vec![Reopens::SketchItem(SketchReopen::Text), Reopens::SketchItem(SketchReopen::Note)],
        };
        let mut spec = drawing_spec(parts, &kinds);
        spec.presses = vec![PressSpec {
            key: font_file.clone(),
            word: MessageKey::Builtin(key!("font-from-file")),
            face: qymcad_tool::PressFace::Words,
            shown: not_note,
            hint: Some(MessageKey::Builtin(key!("opt-pick-font"))),
        }];
        // the words and the face first, as the fields stand; the height last, with its "ref." from the first take; a
        // note a tick in the box under them, as the released box of a text laid them
        spec.switches.push(SwitchSpec { shown: Shown::Always, ..height.spec() });
        spec.switches.push(SwitchSpec {
            look: SwitchLook::Tick,
            key: note.clone(),
            word: builtin(key!("opt-note")),
            default: Lit::Off,
            shown: Shown::Always,
            hint: Some(builtin(key!("opt-text-as-note"))),
        });
        let note_row = BoxRow::bare().option(BoxOption::Switch(note.clone()));
        spec.layout = BoxLayout { sections: vec![BoxSection::plain(vec![height.row(), note_row])], foot: Vec::new() };
        Ok(TextRule { spec, kinds, note, at, words, height, font, font_file, last: Mutex::new(None) })
    }

    /// Whether the tool places a note.
    fn notes(&self, state: &ToolState) -> bool {
        state.lit(&self.note) == Lit::On
    }

    /// The face the field of the font names: the face offered when none is chosen, named by its family or left empty;
    /// a face of the shelf by its whole name, "family style"; a family of the shelf (its plain face, else its first); a
    /// family the words typed begin; a font file by its path.
    ///
    /// # Errors
    ///
    /// The refusal of a name that is no family and no font file that reads.
    fn named_face(&self, state: &ToolState, read: &ToolRead<'_>) -> Result<FontFace, Refusal> {
        let machine = read.fonts.shelf();
        let fallback = machine.fallback();
        let asked = state.entry(&self.font).map(|entry| entry.text.trim().to_owned()).unwrap_or_default();
        if asked.is_empty() || asked.eq_ignore_ascii_case(&fallback.family) {
            return Ok(fallback);
        }
        let lower = asked.to_lowercase();
        // a face named whole, "family style", as the window of the fonts writes a face that is not its family's plain
        // one
        let whole = |face: &&FontFace| format!("{} {}", face.family, face.style).to_lowercase() == lower;
        let family = |face: &&FontFace| face.family.to_lowercase() == lower;
        let begun = |face: &&FontFace| face.family.to_lowercase().starts_with(&lower);
        let found = machine
            .faces()
            .iter()
            .find(whole)
            .or_else(|| machine.faces().iter().filter(family).find(|face| face.style == PLAIN_STYLE))
            .or_else(|| machine.faces().iter().find(family))
            .or_else(|| machine.faces().iter().find(begun));
        if let Some(face) = found {
            return Ok(face.clone());
        }
        let faces = read.fonts.faces_of_file(Path::new(&asked)).map_err(|refusal| said(refusal.phrase()))?;
        faces.into_iter().next().ok_or_else(|| said(FontRefusal::NotAFont { path: PathBuf::from(asked) }.phrase()))
    }

    /// The field a text that cannot be traced is refused at: the font when its face cannot be found or read (a reopened
    /// text whose face is gone, until another face is chosen), else the words the face cannot write.
    fn at_fault(&self, state: &ToolState, read: &ToolRead<'_>) -> FieldKey {
        match self.writing(state, read) {
            Ok(_) => self.words.clone(),
            Err(_) => self.font.clone(),
        }
    }

    /// The draft of a text that cannot be traced: refused, standing at the field at fault ([`TextRule::at_fault`]), so
    /// Enter says why and keeps the tool.
    fn refused(&self, state: &ToolState, read: &ToolRead<'_>, refusal: Refusal) -> Draft {
        Draft::Refused(DraftRefusal { refusal, at: InputRef::Field(self.at_fault(state, read)) })
    }

    /// The families of the faces of the machine, each once, in the shelf's order: the list of the field of the font.
    fn families(read: &ToolRead<'_>) -> Vec<String> {
        let mut families: Vec<String> = Vec::new();
        for face in read.fonts.shelf().faces() {
            if !families.contains(&face.family) {
                families.push(face.family.clone());
            }
        }
        families
    }

    /// The face a text recorded, found again on the machine: on the shelf by its file and its place in the file, else
    /// read from its file; the bundled face for a text that recorded none.
    ///
    /// # Errors
    ///
    /// The face is no longer on the machine: the text is left as it is, the face named.
    fn own_face(recorded: Option<&FontRef>, read: &ToolRead<'_>) -> Result<FontFace, Refusal> {
        let Some(recorded) = recorded else { return Ok(bundled()) };
        let path = PathBuf::from(&recorded.path);
        let file = FontSource::File { path: path.clone() };
        let on_shelf =
            read.fonts.shelf().faces().iter().find(|face| face.source == file && face.index == recorded.face).cloned();
        let gone = || said(Phrase::new(key!("sk-text-font-gone")).with("name", Arg::Text(recorded.family.clone())));
        match on_shelf {
            Some(face) => Ok(face),
            None => read
                .fonts
                .faces_of_file(&path)
                .map_err(|_| gone())?
                .into_iter()
                .find(|face| face.index == recorded.face)
                .ok_or_else(gone),
        }
    }

    /// The face the text of `state` is written with: a text reopened whose font field is untouched keeps its own
    /// face; any other is written in the face the field names.
    ///
    /// # Errors
    ///
    /// The face cannot be found or read.
    fn writing(&self, state: &ToolState, read: &ToolRead<'_>) -> Result<Writing, Refusal> {
        let face = match state.editing.record() {
            Some(AnyId::Text(text)) if !touched(state, &self.font) => {
                let recorded = read
                    .doc
                    .sketch_of(AnyId::Text(text))
                    .and_then(|sketch| read.doc.sketch(sketch))
                    .and_then(|sketch| sketch.texts.get(text))
                    .and_then(|rec| rec.font.clone());
                TextRule::own_face(recorded.as_ref(), read)?
            }
            Some(_) | None => self.named_face(state, read)?,
        };
        let bytes = read.fonts.bytes(&face).map_err(|refusal| said(refusal.phrase()))?;
        Ok(Writing { face, bytes })
    }

    /// The outlines of `words` traced in the face of `state` for a height of 1 mm at the origin of the text, one loop
    /// of a glyph each, with the face they were traced from; or the refusal of words the face cannot write, the face
    /// named, or of a face that cannot be found.
    fn traced(&self, state: &ToolState, read: &ToolRead<'_>, words: &str) -> Result<Traced, Refusal> {
        let writing = self.writing(state, read)?;
        let mut last = self.last.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(kept) = last.as_ref().filter(|kept| {
            kept.words == words && kept.face == writing.face.index && Arc::ptr_eq(&kept.bytes, &writing.bytes)
        }) {
            return Ok(kept.traced.clone());
        }
        let traced = TextRule::trace(&writing, words)?;
        *last = Some(KeptTrace {
            words: words.to_owned(),
            bytes: Arc::clone(&writing.bytes),
            face: writing.face.index,
            traced: traced.clone(),
        });
        Ok(traced)
    }

    /// The outlines of `words` traced in the face of `writing`, as [`TextRule::traced`] answers them.
    fn trace(writing: &Writing, words: &str) -> Result<Traced, Refusal> {
        let spec = TextSpec {
            font: &writing.bytes,
            face: writing.face.index,
            text: words,
            height: Length::mm(TRACED_HEIGHT),
            origin: Point2::ORIGIN,
        };
        match label(&spec) {
            Ok(loops) => Ok(Traced {
                outlines: loops
                    .into_iter()
                    .filter_map(|laid| {
                        Some(GlyphLoop { character: u32::try_from(laid.character).ok()?, curves: laid.curves })
                    })
                    .collect(),
                font: writing.recorded(),
            }),
            Err(TextRefusal::MissingGlyph { character: _ }) => {
                Err(DrawSaid::NoLetters { font: writing.face.family.clone() }.refusal())
            }
            Err(error @ TextRefusal::FontUnreadable) => Err(said(error.phrase())),
        }
    }
}

/// The face bundled with the program: the face a shelf of no faces offers.
fn bundled() -> FontFace {
    FontShelf::from_faces(Vec::new()).fallback()
}

impl FrameHooks for TextRule {
    /// The "ref." of the height switched on locks it at the number it stands at.
    fn switched(&self, state: &ToolState, switch: &SwitchIs, read: &ToolRead<'_>) -> Option<ToolState> {
        lock_switched(&[&self.height], &self.spec, state, switch, read)
    }
}

impl ShapeRule for TextRule {
    fn frame(&self) -> Option<&dyn FrameHooks> {
        Some(self)
    }

    fn spec(&self) -> &ToolSpec {
        &self.spec
    }

    fn kinds(&self) -> &DrawKinds {
        &self.kinds
    }

    fn draft(&self, state: &ToolState, read: &ToolRead<'_>, sketch: Id<SketchRec>) -> Draft {
        let Some(at) = place_in(state, &self.at) else { return waiting_on_first(&self.spec) };
        let Some(words) = state.words(&self.words) else { return Draft::Waiting(Wanted::Field(self.words.clone())) };
        if self.notes(state) {
            // a note is drawn in the window's face: a letter it has no glyph for is not taken, as released
            if window_lacks(words, read) {
                return self.refused(state, read, DrawSaid::NoteNoLetters.refusal());
            }
            return self.kinds.draw(sketch, Shape::Note(NoteBy { at, content: words.to_owned() }), state, read);
        }
        let Some(height) = state.input(&self.height.field).cloned() else {
            return Draft::Waiting(Wanted::Field(self.height.field.clone()));
        };
        let traced = match self.traced(state, read, words) {
            Ok(traced) => traced,
            Err(refusal) => return self.refused(state, read, refusal),
        };
        let text = TextBy {
            at,
            content: words.to_owned(),
            height,
            turn: Angle::ZERO,
            outlines: traced.outlines,
            font: traced.font,
        };
        self.kinds.draw(sketch, Shape::Text(text), state, read)
    }

    /// The click that places refuses words that are empty, words the face cannot write, a face that cannot be found,
    /// and for a note a letter the window cannot draw.
    fn hit(&self, state: &ToolState, pick: &Pick, read: &ToolRead<'_>) -> HitAnswer {
        let Some(words) = state.words(&self.words) else {
            return HitAnswer::Refuse(DrawSaid::TextWithoutWords.refusal());
        };
        // A CLICK ON A LABEL STANDING THERE LAYS NOTHING: the next thing a person does to mend a label is a double
        // click on it, and each click of it laid a label of its own over it
        if !self.notes(state) && matches!(pick.on, Hit::Sketch { hit: SketchHit::Text(_), .. }) {
            return HitAnswer::Refuse(Refusal::informed(Phrase::new(key!("sk-text-on-label")), RefusalPlace::Whole));
        }
        if !self.notes(state)
            && let Err(refusal) = self.traced(state, read, words)
        {
            return HitAnswer::Refuse(refusal);
        }
        if self.notes(state) && window_lacks(words, read) {
            return HitAnswer::Refuse(DrawSaid::NoteNoLetters.refusal());
        }
        let value = snap::sheet_value(pick, read, self.kinds.snapping(state));
        snap::fill_point(&self.spec, state, value)
    }

    /// The button of the bar asks for a font file: its path lands in the field of the font.
    fn pressed(&self, _state: &ToolState, press: &PressKey, _read: &ToolRead<'_>) -> PressAnswer {
        if *press != self.font_file {
            return PressAnswer::Pass;
        }
        PressAnswer::ChooseFile(FileWanted { into: self.font.clone(), kinds: FileKinds::Fonts })
    }

    /// The plate names the face the text is written in, or why none can be; the field of the font lists the families
    /// of the machine.
    fn derive(&self, state: &ToolState, read: &ToolRead<'_>) -> Derived {
        if self.notes(state) {
            // a note laid anew says so
            let said_done =
                (state.editing == qymcad_tool::Editing::New).then(|| told(Phrase::new(key!("sk-note-added"))));
            return Derived { said_done, ..Derived::default() };
        }
        let says = match self.writing(state, read) {
            Ok(writing) => Notice {
                tone: Tone::Info,
                phrase: Phrase::new(key!("pk-font-is")).with("name", Arg::Text(writing.face.family)),
            },
            Err(refusal) => Notice::of(&refusal),
        };
        let lists = vec![WordsList {
            field: self.font.clone(),
            items: TextRule::families(read).into_iter().map(qymcad_phrase::DisplayName::Given).collect(),
        }];
        Derived { says: vec![says], lists, ..Derived::default() }
    }

    /// The field of the font names the face the shelf offers, when nothing names one yet.
    fn started(&self, mut state: ToolState, read: &ToolRead<'_>) -> ToolState {
        let unnamed = state.entry(&self.font).is_none_or(|entry| entry.text.trim().is_empty());
        if unnamed {
            let offered = read.fonts.shelf().fallback().family;
            state.fields.insert(self.font.clone(), FieldEntry::words(&offered, FieldOrigin::Default));
        }
        state
    }

    /// The words and the face of the box left stay for the next click, which places them as a new text.
    fn left(&self, was: &ToolState) -> BTreeMap<FieldKey, FieldEntry> {
        [&self.words, &self.font]
            .into_iter()
            .filter_map(|field| {
                let entry = was.entry(field)?;
                Some((field.clone(), FieldEntry::words(&entry.text, FieldOrigin::Default)))
            })
            .collect()
    }

    fn edits(&self, item: AnyId, read: &ToolRead<'_>) -> Option<AnyId> {
        (matches!(item, AnyId::Text(_) | AnyId::Note(_)) && read.doc.holds(item)).then_some(item)
    }

    /// Its words, and whether it is a text or a note; the family of the face a text was written in; the height of a
    /// text is a value it keeps.
    fn read_sizes(&self, record: AnyId, read: &ToolRead<'_>, state: &mut ToolState) {
        let Some(sketch) = read.doc.sketch_of(record).and_then(|id| read.doc.sketch(id)) else { return };
        let words = if let AnyId::Text(text) = record {
            let rec = sketch.texts.get(text);
            if let Some(rec) = rec {
                let family = rec.font.as_ref().map_or_else(|| bundled().family, |font| font.family.clone());
                state.fields.insert(self.font.clone(), FieldEntry::words(&family, FieldOrigin::Reopened));
            }
            rec.map(|rec| rec.text.clone())
        } else if let AnyId::Note(note) = record {
            let _was = state.switches.insert(self.note.clone(), Lit::On);
            sketch.notes.get(note).map(|rec| rec.text.clone())
        } else {
            None
        };
        if let Some(words) = words {
            state.fields.insert(self.words.clone(), FieldEntry::words(&words, FieldOrigin::Reopened));
        }
        read_references(&self.spec, read, state, &[&self.height]);
    }

    /// The words written anew or the face changed, traced again, and the height set, as one step. A text whose face
    /// is gone is left as it is, whatever was changed, until another face is chosen for it: its draft is refused at the
    /// field of the font, the face named, so Enter says so.
    fn resize(&self, state: &ToolState, read: &ToolRead<'_>, record: AnyId) -> Draft {
        let waiting = Draft::Waiting(Wanted::Field(self.words.clone()));
        let Some(sketch) = read.doc.sketch_of(record) else { return waiting };
        if matches!(record, AnyId::Text(_))
            && let Err(refusal) = self.writing(state, read)
        {
            return Draft::Refused(DraftRefusal { refusal, at: InputRef::Field(self.font.clone()) });
        }
        let mut steps = Vec::new();
        let rewritten = touched(state, &self.words) || touched(state, &self.font);
        if rewritten && let Some(content) = state.words(&self.words) {
            let request = if let AnyId::Note(note) = record {
                SketchOp::SetNote(SetNote { sketch, note, content: content.to_owned() })
            } else if let AnyId::Text(text) = record {
                let traced = match self.traced(state, read, content) {
                    Ok(traced) => traced,
                    Err(refusal) => return self.refused(state, read, refusal),
                };
                SketchOp::SetText(SetText {
                    sketch,
                    text,
                    content: content.to_owned(),
                    outlines: traced.outlines,
                    font: traced.font,
                    height: None,
                })
            } else {
                return Draft::Waiting(Wanted::Field(self.words.clone()));
            };
            steps.push(step(&self.words, OpRequest::Sketch(request)));
        }
        steps.extend(super::sizes::item_steps(&self.height, &self.spec, state, read));
        steps_draft(steps, &self.words)
    }
}

/// Whether `words` hold a letter the window's face has no glyph for: a note is drawn in it, not traced, and such a
/// letter would stand as a box on the sheet, so it is not taken, as released.
fn window_lacks(words: &str, read: &ToolRead<'_>) -> bool {
    words.chars().any(|letter| !read.fonts.window_draws(letter))
}
