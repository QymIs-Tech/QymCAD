//! THE SETUP SHEET OF A SETUP, for the operator at the machine: the sheet as data ([`qymcad_cam::CamSection::sheet`])
//! said in the person's words and written as one printable page ([`qymcad_io::write_page`]) with two pictures of the
//! setup on its table - from the corner of the home view and from above - its stock, its zero with the axes and the
//! offset that holds it, and its paths marked as the view marks them. The one job owned here: a setup made the file of
//! its sheet, written beside its programs.
//!
//! The heavy parts are not done on the window's thread: the paths are the values the plan already derived
//! ([`crate::path_view::Paths::seen`]); the pictures are drawn by the program off it ([`BenchView::picture`]). While
//! one of them is not there the sheet answers how many of its parts stand ([`SheetNot::Drawing`]); once all do, it is a
//! page of words and two pictures.

use qymcad_cam::{
    CamSection, ProgramFile, SetupId, SetupKit, SetupLaid, SetupSheet, SheetAsk, SheetOperation, SheetPath, SheetTool,
    StandsOut,
};
use qymcad_doc::Refusal;
use qymcad_home::UnixSecs;
use qymcad_io::{CellAlign, Page, PageBlock, PageCell, PageFact, PagePicture, PageTable, PngBytes, write_page};
use qymcad_math::{Fnv128, Placement, Vec3};
use qymcad_phrase::{
    Arg, DisplayName, Key, LengthArg, Measure, Phrase, Precision, Said, ShownWords, Tone, UnitWritten, key,
};
use qymcad_post::Controller;
use qymcad_raster::{Framing, Overlay, OverlayList, PixelSize};
use qymcad_tool::{BenchFile, BenchView, LaidPictureAsk, LaidPictureSeen};
use qymcad_view::StandardView;

use crate::derived::Seen;
use crate::kept::OwnSection;
use crate::kit::{KitAt, KitFrom, controller_of, machine_of, rapid_rates};
use crate::marks::{MachineRates, ShapeRead, StockShape, offset_said, stock_shape, stock_veil, zero_marks};
use crate::named::{name_of_setup, operation_name, operation_names, worked_named};
use crate::output::file_stem;
use crate::path_view::{PathFound, Paths};
use crate::picked::PathLook;
use crate::row_state::LostRead;
use crate::section::told;
use crate::simulate_tool::clock;

/// The size of a picture of a sheet, pixels: two side by side fill the width of an A4 page printed at 150 dpi
/// (180 mm between the margins is 1063 pixels: two of 520 and the gap between them).
const PICTURE: PixelSize = PixelSize { width: 520, height: 390 };

/// The two pictures of a sheet: the view each is looked from and the words under it.
const SIGHTS: [Sight; 2] = [
    Sight { view: StandardView::Home, caption: key!("cam-sheet-picture-corner") },
    Sight { view: StandardView::Top, caption: key!("cam-sheet-picture-top") },
];

/// One picture of a sheet: whence it is looked at and what is written under it.
#[derive(Clone, Copy)]
struct Sight {
    view: StandardView,
    caption: Key,
}

/// Why a sheet is not written, beyond what the section, the paths and the kit say.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum SheetSaid {
    /// A picture was not drawn.
    PictureRefused {
        /// Why.
        why: Phrase,
    },
    /// The sheet of another setup is still being drawn: one waits at a time.
    Busy {
        /// How far that one stands.
        drawn: SheetDrawn,
    },
}

impl Said for SheetSaid {
    fn phrase(&self) -> Phrase {
        match self {
            SheetSaid::PictureRefused { why } => {
                Phrase::new(key!("cam-sheet-picture-refused")).with("why", Arg::Phrase(Box::new(why.clone())))
            }
            SheetSaid::Busy { drawn } => Phrase::new(key!("cam-sheet-busy"))
                .with("done", Arg::count(drawn.done))
                .with("of", Arg::count(drawn.of)),
        }
    }

    fn tone(&self) -> Tone {
        match self {
            SheetSaid::PictureRefused { .. } | SheetSaid::Busy { .. } => Tone::Refusal,
        }
    }
}

/// Why the file of a sheet is not there.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum SheetNot {
    /// Its paths and pictures are still being made: how many of them stand.
    Drawing {
        /// How far it stands.
        drawn: SheetDrawn,
    },
    /// It is refused, in words.
    Refused {
        /// Why.
        refusal: Refusal,
    },
}

impl Said for SheetNot {
    fn phrase(&self) -> Phrase {
        match self {
            SheetNot::Drawing { .. } => Phrase::new(key!("cam-sheet-waits")),
            SheetNot::Refused { refusal } => refusal.phrase(),
        }
    }

    fn tone(&self) -> Tone {
        match self {
            SheetNot::Drawing { .. } => Tone::Info,
            SheetNot::Refused { refusal } => refusal.tone(),
        }
    }
}

impl From<Refusal> for SheetNot {
    fn from(refusal: Refusal) -> SheetNot {
        SheetNot::Refused { refusal }
    }
}

/// How many of the parts of a sheet stand: the paths of its operations and its two pictures.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct SheetDrawn {
    /// The parts that stand.
    pub(crate) done: u32,
    /// All its parts.
    pub(crate) of: u32,
}

/// A picture of a sheet drawn, kept by the key it was asked under: the program hands a picture drawn once, so one
/// drawn while the other is still being drawn is kept until both stand.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct DrawnPicture {
    key: u128,
    picture: PagePicture,
}

/// A sheet kept waiting: of which setup, how far it stands, and the pictures of it drawn so far.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct SheetWait {
    /// The setup.
    pub(crate) setup: SetupId,
    /// How far it stood when it was last made.
    pub(crate) drawn: SheetDrawn,
    /// The pictures drawn so far.
    pub(crate) pictures: Vec<DrawnPicture>,
}

/// The sheet asked: of which setup, and the pictures of it drawn so far, which the sheet adds to.
pub(crate) struct SheetOf<'a> {
    /// The setup.
    pub(crate) setup: SetupId,
    /// The pictures drawn so far.
    pub(crate) drawn: &'a mut Vec<DrawnPicture>,
}

/// THE FILE OF THE SHEET `of` ASKS, named by the setup, or how far it stands, or why not.
///
/// # Errors
///
/// [`SheetNot::Drawing`] while a path is computed or a picture drawn; [`SheetNot::Refused`] for a path refused (named
/// by its operation), a picture refused, the rapids of the machine that do not read, what [`CamSection::sheet`]
/// refuses.
pub(crate) fn sheet_file(
    view: &BenchView<'_>,
    own: &OwnSection,
    section: &CamSection,
    of: SheetOf<'_>,
) -> Result<BenchFile, SheetNot> {
    let SheetOf { setup, drawn } = of;
    let lost = LostRead { section, sides: KitFrom::of_view(view, own).sides, facts: view.facts };
    let found =
        paths_of(lost, &own.paths_of(crate::setup_bodies::BodiesOf { held: section, sides: lost.sides }), setup)?;
    let paths: Vec<SheetPath<'_>> =
        found.iter().map(|one| SheetPath { operation: one.operation, path: &one.found.path }).collect();
    let at = KitAt { setup, from: KitFrom::of_view(view, own) };
    let machine = machine_of(section, at);
    let rates = rapid_rates(machine.as_deref())?.rates;
    let change = machine.as_deref().and_then(qymcad_post::Machine::change_time);
    let sheet = section.sheet(SheetAsk { setup, paths: &paths, rates, change }).map_err(|refusal| told(&refusal))?;
    let pictures = pictures_of(&Drawn { view, own, section, sheet: &sheet, found: &found }, drawn)?;
    let name = name_of_setup(section, setup).unwrap_or_else(|| Phrase::new(key!("cam-sheet-setup")));
    let title = view.words.say(&Phrase::new(key!("cam-sheet-title")).with("setup", Arg::Phrase(Box::new(name))));
    let change = machine.as_deref().map(qymcad_post::Machine::tool_change);
    let controller = controller_of(section, at).ok();
    let programs =
        controller.as_deref().map(|controller| programs_said(view, own, section, Written { setup, controller }));
    let head = Head {
        project: view.file.and_then(std::path::Path::file_name).map(|name| name.to_string_lossy().into_owned()),
        machine: machine.as_deref().map(qymcad_post::Machine::shown),
        controller: controller.as_deref().map(|controller| controller.name().to_owned()),
        programs: programs.unwrap_or_default(),
        day: UnixSecs::now().local_date(),
    };
    let saying = Saying { sheet: &sheet, section, words: view.words, offset: offset_said(section, at), change, head };
    let page = page_of(&saying, title.clone(), pictures);
    Ok(BenchFile {
        stem: qymcad_home::safe_file_stem(&title),
        extension: "html".to_owned(),
        kind: key!("cam-sheet-file"),
        bytes: write_page(&page),
    })
}

/// A setup and the controller its programs are written for.
#[derive(Clone, Copy)]
struct Written<'a> {
    setup: SetupId,
    controller: &'a Controller,
}

/// WHAT THE OPERATOR CALLS THE PROGRAMS OF A SETUP BY, in the order they are written: their numbers as the files carry
/// them ([`Controller::number_word`]), the names of their files for a controller that writes no number.
fn programs_said(view: &BenchView<'_>, own: &OwnSection, section: &CamSection, of: Written<'_>) -> Vec<String> {
    let plans = own.programs_of(section);
    let files = plans.iter().filter(|plan| plan.setup == of.setup).flat_map(|plan| &plan.files);
    let shown = operation_names(section);
    let by_name = |file: &ProgramFile| {
        let named = crate::output::cut_name(shown.get(&file.operation)?.clone(), file.cut);
        let stem = file_stem(of.controller, file.place, &view.words.say(&named));
        Some(stem.with_extension(of.controller.extension()))
    };
    files.filter_map(|file| of.controller.number_word(file.number?).or_else(|| by_name(file))).collect()
}

/// The path of an operation, as the plan derived it.
struct FoundPath {
    operation: qymcad_cam::OperationId,
    found: std::sync::Arc<PathFound>,
}

/// The count of the parts of a sheet of `paths` paths: they and its pictures.
fn parts_of(paths: usize) -> u32 {
    qymcad_value::count32(paths).saturating_add(qymcad_value::count32(SIGHTS.len()))
}

/// THE PATHS OF THE OPERATIONS WORKED OF `setup`, as the plan derived them.
///
/// # Errors
///
/// [`SheetNot::Drawing`] with the paths that stand while one is computed; one refused, named by its operation.
fn paths_of(lost: LostRead<'_>, paths: &Paths<'_>, setup: SetupId) -> Result<Vec<FoundPath>, SheetNot> {
    let worked: Vec<_> = worked_named(lost.section, setup).collect();
    let all = worked.len();
    let mut found = Vec::new();
    let mut waiting = false;
    for named in worked {
        match paths.seen(named.entry, lost.facts) {
            Seen::Ready(path) => found.push(FoundPath { operation: named.entry.id, found: path }),
            Seen::Waiting => waiting = true,
            Seen::Refused(why) => {
                let notice = qymcad_phrase::Notice { tone: Tone::Refusal, phrase: lost.refused_said(named.entry, why) };
                return Err(SheetNot::Refused { refusal: told(&crate::row_state::said_in_setup(named.name, notice)) });
            }
        }
    }
    if waiting {
        let drawn = SheetDrawn { done: qymcad_value::count32(found.len()), of: parts_of(all) };
        return Err(SheetNot::Drawing { drawn });
    }
    Ok(found)
}

/// What the pictures of a sheet are drawn of.
struct Drawn<'a> {
    view: &'a BenchView<'a>,
    own: &'a OwnSection,
    section: &'a CamSection,
    sheet: &'a SetupSheet,
    found: &'a [FoundPath],
}

/// THE TWO PICTURES OF THE SHEET: the setup alone on its table, from the corner of the home view and from above, its
/// stock veiled, its zero marked and its paths drawn as the view draws them.
///
/// # Errors
///
/// [`SheetNot::Drawing`] while the stock is made or a picture drawn; a picture refused, the stock that does not
/// measure.
fn pictures_of(drawn: &Drawn<'_>, kept: &mut Vec<DrawnPicture>) -> Result<Vec<PagePicture>, SheetNot> {
    let Drawn { view, own, section, sheet, found } = *drawn;
    let offset = offset_said(section, KitAt { setup: sheet.setup, from: KitFrom::of_view(view, own) });
    let captioned = Captioned { setup: sheet.setup, offset: view.words.say(&offset) };
    let sighted: Vec<Sighted> =
        SIGHTS.iter().map(|sight| Sighted { sight: *sight, key: sight_key(view, &captioned, *sight) }).collect();
    // a picture of what stood before an edit is asked under another key: it is let go
    kept.retain(|held| sighted.iter().any(|one| one.key == held.key));
    let drawing = |kept: &[DrawnPicture]| {
        let done = qymcad_value::count32(found.len()).saturating_add(qymcad_value::count32(kept.len()));
        SheetNot::Drawing { drawn: SheetDrawn { done, of: parts_of(found.len()) } }
    };
    let missing: Vec<Sighted> =
        sighted.iter().copied().filter(|one| !kept.iter().any(|held| held.key == one.key)).collect();
    if !missing.is_empty() {
        // the stock and the paths are laid out for the pictures not drawn yet alone
        let Some(scene) = scene_of(drawn)? else { return Err(drawing(kept)) };
        for one in missing {
            if let Some(picture) = one_sight(view, &scene, one)? {
                kept.push(DrawnPicture { key: one.key, picture });
            }
        }
    }
    let pictures: Vec<PagePicture> = sighted
        .iter()
        .filter_map(|one| kept.iter().find(|held| held.key == one.key))
        .map(|held| held.picture.clone())
        .collect();
    if pictures.len() < SIGHTS.len() {
        return Err(drawing(kept));
    }
    Ok(pictures)
}

/// The setup a picture shows and the words of its offset, written by its zero: they are of the controller, which a
/// setup of no machine reads off the shelf.
struct Captioned {
    setup: SetupId,
    offset: String,
}

/// The key a picture of the sheet of `of` from `sight` is asked under: what the view shows, whence, the language its
/// captions are read in and the words of its offset.
fn sight_key(view: &BenchView<'_>, of: &Captioned, sight: Sight) -> u128 {
    let mut hash = Fnv128::new();
    hash.bytes(b"machining-sheet-picture");
    hash.bytes(&view.key.bits().to_le_bytes());
    hash.bytes(&of.setup.raw().to_le_bytes());
    hash.bytes(of.offset.as_bytes());
    hash.bytes(&[u8::from(sight.view == StandardView::Top)]);
    hash.bytes(view.words.say(&Phrase::new(sight.caption)).as_bytes());
    hash.value()
}

/// What every picture of a sheet shows: the setup laid alone, its frame, where its zero stands and what the offset
/// that holds it is called, the stock veiled and the paths drawn.
struct Scene {
    laid: qymcad_tool::BenchLaid,
    frame: Placement,
    measured: SetupLaid,
    offset: Phrase,
    overlays: OverlayList,
}

/// A picture asked: whence, and under which key.
#[derive(Clone, Copy)]
struct Sighted {
    sight: Sight,
    key: u128,
}

/// THE SCENE OF THE PICTURES of the sheet `drawn` names; `None` while its stock is still being made - a picture made
/// then would keep the box of the stock.
///
/// # Errors
///
/// The setup gone, the stock that does not measure.
fn scene_of(drawn: &Drawn<'_>) -> Result<Option<Scene>, SheetNot> {
    let Drawn { view, own, section, sheet, found } = *drawn;
    let setup =
        section.setup(sheet.setup).ok_or_else(|| told(&qymcad_cam::CamRefusal::NoSuchSetup { setup: sheet.setup }))?;
    let measured = section.measured(setup).map_err(|refusal| told(&refusal))?;
    let read = ShapeRead { held: section, from: KitFrom::of_view(view, own), facts: view.facts };
    let shape = stock_shape(setup, read, &mut MachineRates::default());
    if matches!(shape, StockShape::Waiting) {
        return Ok(None);
    }
    let laid = crate::laid::setup_laid(view, own, section, sheet.setup);
    let frame = laid.stand.map_or(Placement::IDENTITY, |stand| stand.frame);
    let mut marks = stock_veil(measured, &shape);
    marks.extend(found.iter().map(|one| Overlay::Kept(one.found.runs.looking(PathLook::Bright))));
    let offset = offset_said(section, KitAt { setup: sheet.setup, from: KitFrom::of_view(view, own) });
    Ok(Some(Scene { laid, frame, measured, offset, overlays: OverlayList { items: marks } }))
}

/// THE PICTURE OF `scene` from `sighted`, with the words under it; `None` while it is drawn.
///
/// # Errors
///
/// The picture refused, or its bytes not made.
fn one_sight(view: &BenchView<'_>, scene: &Scene, sighted: Sighted) -> Result<Option<PagePicture>, SheetNot> {
    let Sighted { sight, key } = sighted;
    let framing = Framing { frame: scene.frame, view: sight.view };
    let mut overlays = scene.overlays.clone();
    // the arrows of a zero run as each picture is looked from
    overlays.items.extend(zero_marks(&framing.camera(PICTURE), scene.measured, scene.offset.clone()));
    let ask = LaidPictureAsk { key, laid: scene.laid.clone(), overlays, framing, size: PICTURE };
    let picture = match view.picture(&ask) {
        LaidPictureSeen::Ready(picture) => picture,
        LaidPictureSeen::Waiting => return Ok(None),
        LaidPictureSeen::Refused(why) => return Err(told(&SheetSaid::PictureRefused { why }).into()),
    };
    let png = picture.png().map_err(|refused| told(&SheetSaid::PictureRefused { why: refused.phrase() }))?;
    Ok(Some(PagePicture { png: PngBytes { bytes: png }, caption: view.words.say(&Phrase::new(sight.caption)) }))
}

/// What a sheet is written for: what its head names beside the counts and the times.
struct Head {
    /// The file of the project, without its folder.
    project: Option<String>,
    /// The machine as it is shown; `None` for a setup of no machine and for a copy that does not read.
    machine: Option<DisplayName>,
    /// The controller; `None` for one that does not read.
    controller: Option<String>,
    /// What the operator calls its programs by ([`programs_said`]).
    programs: Vec<String>,
    /// The day it is written, `YYYY-MM-DD`: two sheets of one state written on one day are the same bytes.
    day: String,
}

/// What the words of a sheet are said from.
struct Saying<'a> {
    sheet: &'a SetupSheet,
    section: &'a CamSection,
    words: &'a dyn ShownWords,
    /// What the offset of the setup is called ("G54").
    offset: Phrase,
    /// How its machine changes a tool; `None` for a setup of no machine.
    change: Option<qymcad_post::ToolChange>,
    /// What it is written for.
    head: Head,
}

impl Saying<'_> {
    /// `phrase` said.
    fn say(&self, phrase: &Phrase) -> String {
        self.words.say(phrase)
    }

    /// The words of `key` alone.
    fn word(&self, key: Key) -> String {
        self.words.say(&Phrase::new(key))
    }

    /// A length said with its unit.
    fn length(&self, mm: f64) -> String {
        let length = Arg::Length(LengthArg { mm, unit: UnitWritten::After });
        self.say(&Phrase::new(key!("cam-sheet-length")).with("value", length))
    }

    /// A time said as the plan says it.
    fn time(&self, seconds: f64) -> String {
        self.say(&Phrase::new(key!("cam-cell-time")).with("time", clock(seconds)))
    }

    /// A whole number said under `key`, as `{ $value }`.
    fn whole(&self, key: Key, value: f64) -> String {
        self.say(&Phrase::new(key).with("value", Arg::Number(Measure { value, precision: Precision::Whole })))
    }
}

/// THE PAGE OF A SHEET: what it is written for, the counts and the times, the stock, the zero and the pictures, the
/// operations with what is done by hand before them, the tools, what is done by hand after the last operation, and a
/// line for the operator's mark.
fn page_of(saying: &Saying<'_>, title: String, pictures: Vec<PagePicture>) -> Page {
    let sheet = saying.sheet;
    let mut blocks = vec![PageBlock::Facts(written_for(saying)), PageBlock::Facts(work_facts(saying))];
    blocks.push(PageBlock::Heading(saying.word(key!("cam-sheet-stock-zero"))));
    blocks.push(PageBlock::Facts(stock_facts(saying)));
    blocks.push(PageBlock::Pictures(pictures));
    blocks.push(PageBlock::Heading(saying.word(key!("cam-sheet-operations"))));
    blocks.push(PageBlock::Table(operations_table(saying)));
    // the steps done by hand, each under the number of the operation it comes before, as the program says them
    for (number, op) in (1_u32..).zip(&sheet.operations) {
        for words in &op.before {
            let phrase = Phrase::new(key!("cam-sheet-before"))
                .with("number", Arg::count(number))
                .with("words", Arg::Text(words.as_str().to_owned()));
            blocks.push(PageBlock::Note(saying.say(&phrase)));
        }
        let touched = crate::op_zero::told_on_sheet(op.touch, number);
        blocks.extend(touched.map(|said| PageBlock::Note(saying.say(&said))));
    }
    blocks.push(PageBlock::Heading(saying.word(key!("cam-sheet-tools"))));
    blocks.push(PageBlock::Table(tools_table(saying)));
    blocks.extend(sheet.tools.iter().filter_map(|tool| short_note(saying, tool)));
    match saying.change {
        Some(qymcad_post::ToolChange::ByHand) => {
            blocks.push(PageBlock::Note(saying.word(key!("cam-sheet-change-by-hand"))));
        }
        Some(qymcad_post::ToolChange::Changer { .. }) | None => {}
    }
    for words in &sheet.after {
        let phrase = Phrase::new(key!("cam-after-this")).with("words", Arg::Text(words.as_str().to_owned()));
        blocks.push(PageBlock::Note(saying.say(&phrase)));
    }
    blocks.push(PageBlock::Signature(saying.word(key!("cam-sheet-checked-by"))));
    Page { title, language: saying.word(key!("cam-sheet-language")), blocks }
}

/// A fact of a page: the words of `name` and `value`.
fn fact(saying: &Saying<'_>, name: Key, value: String) -> PageFact {
    PageFact { name: saying.word(name), value }
}

/// Whether the setup of the sheet is written for no machine, not for one whose copy does not read.
fn of_no_machine(saying: &Saying<'_>) -> bool {
    matches!(saying.section.kit_in(saying.sheet.setup).kit, SetupKit::Unbound { .. })
}

/// The changes of the cutter of the sheet in words: none; how many and how long all of them take; or how many, and why
/// the whole time holds none of them - no machine is chosen, or the one chosen does not say how long a change takes.
fn changes_said(saying: &Saying<'_>) -> String {
    let changes = saying.sheet.changes;
    let phrase = if changes.count == 0 {
        Phrase::new(key!("cam-sheet-count"))
    } else if let Some(seconds) = changes.seconds() {
        Phrase::new(key!("cam-sheet-changes-told")).with("time", clock(seconds))
    } else if of_no_machine(saying) {
        Phrase::new(key!("cam-sheet-changes-no-machine"))
    } else {
        Phrase::new(key!("cam-sheet-changes-untold"))
    };
    saying.say(&phrase.with("count", Arg::count(changes.count)))
}

/// The facts of what the sheet is written for: the project, the machine, its controller, the work offset, the programs
/// and the day.
fn written_for(saying: &Saying<'_>) -> Vec<PageFact> {
    let head = &saying.head;
    let none = of_no_machine(saying).then(|| saying.word(key!("cam-machine-none")));
    let machine = head.machine.as_ref().map(|name| saying.words.name(name)).or(none);
    let mut facts = Vec::new();
    facts.extend(head.project.as_ref().map(|project| fact(saying, key!("cam-sheet-project"), project.clone())));
    facts.extend(machine.map(|machine| fact(saying, key!("cam-sheet-machine"), machine)));
    facts.extend(head.controller.as_ref().map(|name| fact(saying, key!("cam-sheet-controller"), name.clone())));
    facts.push(fact(saying, key!("cam-sheet-offset"), saying.say(&saying.offset)));
    if !head.programs.is_empty() {
        facts.push(fact(saying, key!("cam-sheet-programs"), head.programs.join(", ")));
    }
    facts.push(fact(saying, key!("cam-sheet-day"), head.day.clone()));
    facts
}

/// The facts of the work: the number of operations and of tools, the times.
fn work_facts(saying: &Saying<'_>) -> Vec<PageFact> {
    let sheet = saying.sheet;
    let count = |n: usize| saying.say(&Phrase::new(key!("cam-sheet-count")).with("count", Arg::count(n)));
    vec![
        fact(saying, key!("cam-sheet-operation-count"), count(sheet.operations.len())),
        fact(saying, key!("cam-sheet-tool-count"), count(sheet.tools.len())),
        fact(saying, key!("cam-sheet-time-total"), saying.time(sheet.cycle())),
        fact(saying, key!("cam-sheet-time-cutting"), saying.time(sheet.totals.feed + sheet.totals.pause)),
        fact(saying, key!("cam-sheet-time-rapids"), saying.time(sheet.totals.air)),
        fact(saying, key!("cam-sheet-time-changes"), changes_said(saying)),
        fact(saying, key!("cam-sheet-time-not-counted"), saying.word(key!("cam-sheet-not-counted"))),
    ]
}

/// The facts of the stock and the zero.
fn stock_facts(saying: &Saying<'_>) -> Vec<PageFact> {
    let sheet = saying.sheet;
    let size = sheet.stock.size;
    let sizes = crate::sides::sides_said(Vec3 { x: size.length.mm, y: size.width.mm, z: size.height.mm });
    let material = sheet.stock.material.as_ref().map_or_else(
        || saying.word(key!("cam-sheet-material-none")),
        |material| saying.words.name(&qymcad_tooling::shown_material(&material.record, &material.from.key)),
    );
    let zero: Vec<String> =
        crate::setup_zero::zero_words(sheet.zero.at).into_iter().map(|key| saying.word(key)).collect();
    let face_side = match sheet.zero.side {
        qymcad_cam::SetupSide::Top => key!("cam-sheet-side-top"),
        qymcad_cam::SetupSide::Bottom => key!("cam-sheet-side-bottom"),
        qymcad_cam::SetupSide::OnFace(_) => key!("cam-sheet-side-face"),
    };
    let kind = crate::setup_stock::StockKind::of(sheet.stock.stock).word();
    vec![
        fact(saying, key!("cam-sheet-stock-kind"), saying.word(kind)),
        fact(saying, key!("cam-sheet-stock-size"), saying.say(&sizes)),
        fact(saying, key!("cam-sheet-material"), material),
        fact(saying, key!("cam-sheet-zero"), zero.join(", ")),
        fact(saying, key!("cam-sheet-side"), saying.word(face_side)),
    ]
}

/// The table of the operations in the order they are cut.
fn operations_table(saying: &Saying<'_>) -> PageTable {
    let head = [
        key!("cam-sheet-col-number"),
        key!("cam-sheet-col-operation"),
        key!("cam-sheet-col-tool"),
        key!("cam-sheet-col-spindle"),
        key!("cam-sheet-col-feed"),
        key!("cam-sheet-col-plunge"),
        key!("cam-sheet-col-bottom"),
        key!("cam-sheet-col-coolant"),
        key!("cam-sheet-col-time"),
    ];
    let rows = (1_u32..).zip(&saying.sheet.operations).map(|(number, op)| operation_row(saying, number, op)).collect();
    PageTable { head: head.iter().map(|key| saying.word(*key)).collect(), rows }
}

/// The row of `op`, cut `number`-th.
fn operation_row(saying: &Saying<'_>, number: u32, op: &SheetOperation) -> Vec<PageCell> {
    let words = |text: String| PageCell { text, align: CellAlign::Words };
    let figures = |text: String| PageCell { text, align: CellAlign::Number };
    let name =
        saying.section.operation(op.id).map_or_else(String::new, |held| saying.say(&operation_name(op.place, held)));
    let coolant = crate::op_coolant::COOLANT.word_of(op.coolant).map_or_else(String::new, |key| saying.word(key));
    vec![
        figures(number.to_string()),
        words(name),
        words(saying.say(&crate::plan::tool_words(op.tool.number.get(), op.tool.diameter.length()))),
        figures(saying.whole(key!("cam-sheet-rpm"), op.tool.spindle.rpm())),
        figures(saying.whole(key!("cam-sheet-feed"), op.feeds.cut.mm_per_min())),
        figures(saying.whole(key!("cam-sheet-feed"), op.feeds.plunge.mm_per_min())),
        figures(saying.length(op.heights.bottom.mm)),
        words(coolant),
        figures(saying.time(op.times.total())),
    ]
}

/// The table of the tools in the order of their first use.
fn tools_table(saying: &Saying<'_>) -> PageTable {
    let head = [
        key!("cam-sheet-col-tool-number"),
        key!("cam-sheet-col-cutter"),
        key!("cam-sheet-col-reach"),
        key!("cam-sheet-col-stickout"),
        key!("cam-sheet-col-operations"),
        key!("cam-sheet-col-time"),
    ];
    let rows = saying.sheet.tools.iter().map(|tool| tool_row(saying, tool)).collect();
    PageTable { head: head.iter().map(|key| saying.word(*key)).collect(), rows }
}

/// The row of `tool`.
fn tool_row(saying: &Saying<'_>, tool: &SheetTool) -> Vec<PageCell> {
    let words = |text: String| PageCell { text, align: CellAlign::Words };
    let figures = |text: String| PageCell { text, align: CellAlign::Number };
    let stickout = match tool.stands_out {
        StandsOut::Untold => saying.word(key!("cam-sheet-stickout-untold")),
        StandsOut::Enough { told } | StandsOut::Short { told } => saying.length(told.mm),
    };
    let numbers: Vec<String> = tool
        .operations
        .iter()
        .filter_map(|id| (1_u32..).zip(&saying.sheet.operations).find(|(_, op)| op.id == *id))
        .map(|(number, _)| number.to_string())
        .collect();
    vec![
        words(saying.say(&Phrase::new(key!("cam-sheet-tool-number")).with("number", Arg::count(tool.number)))),
        words(saying.words.name(&qymcad_tooling::shown_tool(&tool.record))),
        figures(saying.length(tool.reach.mm)),
        figures(stickout),
        words(numbers.join(", ")),
        figures(saying.time(tool.times.total())),
    ]
}

/// The note under the tools of one that stands out too little; `None` for any other.
fn short_note(saying: &Saying<'_>, tool: &SheetTool) -> Option<PageBlock> {
    let StandsOut::Short { told } = tool.stands_out else { return None };
    let phrase = Phrase::new(key!("cam-sheet-stickout-short"))
        .with("number", Arg::count(tool.number))
        .with("told", Arg::Length(LengthArg { mm: told.mm, unit: UnitWritten::After }))
        .with("reach", Arg::Length(LengthArg { mm: tool.reach.mm, unit: UnitWritten::After }));
    Some(PageBlock::Note(saying.say(&phrase)))
}
