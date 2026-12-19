//! THE SETUP SHEET OF A SETUP, for the operator at the machine: the sheet as data ([`qymcad_cam::CamSection::sheet`])
//! said in the person's words and written as one printable page ([`qymcad_io::write_page`]) with two pictures of the
//! setup on its table - from the corner of the home view and from above - its stock and its paths marked as the view
//! marks them. The one job owned here: a setup made the file of its sheet, written beside its programs.
//!
//! The heavy parts are not done on the window's thread: the paths are the values the plan already derived
//! ([`crate::path_view::path_seen`]); the pictures are drawn by the program off it ([`BenchView::picture`]). While one
//! of them is not there the sheet says so and is not written; once all are, it is a page of words and two pictures.

use qymcad_cam::{CamSection, SetupId, SetupSheet, SheetAsk, SheetOperation, SheetPath, SheetTool, StandsOut};
use qymcad_doc::Refusal;
use qymcad_io::{CellAlign, Page, PageBlock, PageCell, PageFact, PagePicture, PageTable, PngBytes, write_page};
use qymcad_math::{Fnv128, Placement};
use qymcad_phrase::{Arg, Key, LengthArg, Measure, Phrase, Precision, Said, ShownWords, Tone, UnitWritten, key};
use qymcad_raster::{Framing, OverlayList, PixelSize};
use qymcad_tool::{BenchFile, BenchView, LaidPictureAsk, LaidPictureSeen};
use qymcad_view::StandardView;

use crate::derived::Seen;
use crate::kept::OwnSection;
use crate::kit::{KitAt, KitFrom, machine_of, rapid_rates};
use crate::marks::{MachineRates, ShapeRead, StockShape, offset_said, stock_shape, stock_veil};
use crate::named::{name_of_setup, operation_name, worked_named};
use crate::path_view::{PathFound, path_seen};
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

/// Why a sheet is not written yet, beyond what the section, the paths and the kit say.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum SheetSaid {
    /// The path of an operation is still being computed.
    PathsComputing,
    /// A picture is still being drawn.
    PictureDrawing,
    /// A picture was not drawn.
    PictureRefused {
        /// Why.
        why: Phrase,
    },
}

impl Said for SheetSaid {
    fn phrase(&self) -> Phrase {
        match self {
            SheetSaid::PathsComputing => Phrase::new(key!("cam-sheet-paths-computing")),
            SheetSaid::PictureDrawing => Phrase::new(key!("cam-sheet-picture-drawing")),
            SheetSaid::PictureRefused { why } => {
                Phrase::new(key!("cam-sheet-picture-refused")).with("why", Arg::Phrase(Box::new(why.clone())))
            }
        }
    }

    fn tone(&self) -> Tone {
        match self {
            SheetSaid::PathsComputing | SheetSaid::PictureDrawing => Tone::Info,
            SheetSaid::PictureRefused { .. } => Tone::Refusal,
        }
    }
}

/// THE FILE OF THE SHEET OF `setup`, named by the setup, or why not yet.
///
/// # Errors
///
/// A path being computed or refused (named by its operation), a picture being drawn or refused, the rapids of the
/// machine that do not read, what [`CamSection::sheet`] refuses.
pub(crate) fn sheet_file(
    view: &BenchView<'_>,
    own: &OwnSection,
    section: &CamSection,
    setup: SetupId,
) -> Result<BenchFile, Refusal> {
    let lost = LostRead { section, sides: KitFrom::of_view(view, own).sides, facts: view.facts };
    let found = paths_of(lost, setup)?;
    let paths: Vec<SheetPath<'_>> =
        found.iter().map(|one| SheetPath { operation: one.operation, path: &one.found.path }).collect();
    let at = KitAt { setup, from: KitFrom::of_view(view, own) };
    let rates = rapid_rates(machine_of(section, at).as_ref())?.rates;
    let sheet = section.sheet(SheetAsk { setup, paths: &paths, rates }).map_err(|refusal| told(&refusal))?;
    let pictures = pictures_of(&Drawn { view, own, section, sheet: &sheet, found: &found })?;
    let name = name_of_setup(section, setup).unwrap_or_else(|| Phrase::new(key!("cam-sheet-setup")));
    let title = view.words.say(&Phrase::new(key!("cam-sheet-title")).with("setup", Arg::Phrase(Box::new(name))));
    let saying = Saying { sheet: &sheet, section, words: view.words, offset: offset_said(section, at) };
    let page = page_of(&saying, title.clone(), pictures);
    Ok(BenchFile {
        stem: qymcad_home::safe_file_stem(&title),
        extension: "html".to_owned(),
        kind: key!("cam-sheet-file"),
        bytes: write_page(&page),
    })
}

/// The path of an operation, as the plan derived it.
struct FoundPath {
    operation: qymcad_cam::OperationId,
    found: std::sync::Arc<PathFound>,
}

/// THE PATHS OF THE OPERATIONS WORKED OF `setup`, as the plan derived them.
///
/// # Errors
///
/// One still being computed; one refused, named by its operation.
fn paths_of(lost: LostRead<'_>, setup: SetupId) -> Result<Vec<FoundPath>, Refusal> {
    let mut found = Vec::new();
    for named in worked_named(lost.section, setup) {
        match path_seen(named.entry.op, lost.section, lost.facts) {
            Seen::Ready(path) => found.push(FoundPath { operation: named.entry.id, found: path }),
            Seen::Waiting => return Err(told(&SheetSaid::PathsComputing)),
            Seen::Refused(why) => {
                let notice = qymcad_phrase::Notice { tone: Tone::Refusal, phrase: lost.refused_said(named.entry, why) };
                return Err(told(&crate::row_state::said_in_setup(named.name, notice)));
            }
        }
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
/// stock veiled and its paths drawn as the view draws them.
///
/// # Errors
///
/// A picture being drawn or refused, the stock that does not measure.
fn pictures_of(drawn: &Drawn<'_>) -> Result<Vec<PagePicture>, Refusal> {
    let Drawn { view, own, section, sheet, found } = *drawn;
    let setup =
        section.setup(sheet.setup).ok_or_else(|| told(&qymcad_cam::CamRefusal::NoSuchSetup { setup: sheet.setup }))?;
    let measured = section.measured(setup).map_err(|refusal| told(&refusal))?;
    let laid = crate::laid::setup_laid(view, own, section, sheet.setup);
    let frame = laid.stand.map_or(Placement::IDENTITY, |stand| stand.frame);
    let read = ShapeRead { held: section, from: KitFrom::of_view(view, own), facts: view.facts };
    let shape = stock_shape(setup, read, &mut MachineRates::default());
    // a picture made while the stock is still being made would be kept with its box
    if matches!(shape, StockShape::Waiting) {
        return Err(told(&SheetSaid::PictureDrawing));
    }
    let mut marks = stock_veil(measured, &shape);
    marks.extend(found.iter().flat_map(|one| one.found.runs.iter().cloned()));
    let overlays = OverlayList { items: marks };
    let mut pictures = Vec::new();
    for sight in SIGHTS {
        let mut hash = Fnv128::new();
        hash.bytes(b"machining-sheet-picture");
        hash.bytes(&view.key.bits().to_le_bytes());
        hash.bytes(&sheet.setup.raw().to_le_bytes());
        hash.bytes(&[u8::from(sight.view == StandardView::Top)]);
        let ask = LaidPictureAsk {
            key: hash.value(),
            laid: laid.clone(),
            overlays: overlays.clone(),
            framing: Framing { frame, view: sight.view },
            size: PICTURE,
        };
        let picture = match view.picture(&ask) {
            LaidPictureSeen::Ready(picture) => picture,
            LaidPictureSeen::Waiting => return Err(told(&SheetSaid::PictureDrawing)),
            LaidPictureSeen::Refused(why) => return Err(told(&SheetSaid::PictureRefused { why })),
        };
        let png = picture.png().map_err(|refused| told(&SheetSaid::PictureRefused { why: refused.phrase() }))?;
        pictures
            .push(PagePicture { png: PngBytes { bytes: png }, caption: view.words.say(&Phrase::new(sight.caption)) });
    }
    Ok(pictures)
}

/// What the words of a sheet are said from.
struct Saying<'a> {
    sheet: &'a SetupSheet,
    section: &'a CamSection,
    words: &'a dyn ShownWords,
    /// What the offset of the setup is called ("G54").
    offset: Phrase,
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

/// THE PAGE OF A SHEET: the head, the stock, the zero and the pictures, the operations with what is done by hand
/// before them, the tools, what is done by hand after the last operation, and a line for the operator's mark.
fn page_of(saying: &Saying<'_>, title: String, pictures: Vec<PagePicture>) -> Page {
    let sheet = saying.sheet;
    let mut blocks = vec![PageBlock::Facts(head_facts(saying))];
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
    }
    blocks.push(PageBlock::Heading(saying.word(key!("cam-sheet-tools"))));
    blocks.push(PageBlock::Table(tools_table(saying)));
    blocks.extend(sheet.tools.iter().filter_map(|tool| short_note(saying, tool)));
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

/// The facts of the head: the number of operations and of tools, the times.
fn head_facts(saying: &Saying<'_>) -> Vec<PageFact> {
    let sheet = saying.sheet;
    let count = |n: usize| saying.say(&Phrase::new(key!("cam-sheet-count")).with("count", Arg::count(n)));
    vec![
        fact(saying, key!("cam-sheet-operation-count"), count(sheet.operations.len())),
        fact(saying, key!("cam-sheet-tool-count"), count(sheet.tools.len())),
        fact(saying, key!("cam-sheet-time-total"), saying.time(sheet.totals.total())),
        fact(saying, key!("cam-sheet-time-cutting"), saying.time(sheet.totals.feed + sheet.totals.pause)),
        fact(saying, key!("cam-sheet-time-rapids"), saying.time(sheet.totals.air)),
        fact(saying, key!("cam-sheet-time-not-counted"), saying.word(key!("cam-cell-time-hint"))),
    ]
}

/// The facts of the stock and the zero.
fn stock_facts(saying: &Saying<'_>) -> Vec<PageFact> {
    let sheet = saying.sheet;
    let size = sheet.stock.size;
    let across = |mm: f64| Arg::Length(LengthArg { mm, unit: UnitWritten::Left });
    let sizes = Phrase::new(key!("cam-sheet-size"))
        .with("x", across(size.length.mm))
        .with("y", across(size.width.mm))
        .with("z", Arg::Length(LengthArg { mm: size.height.mm, unit: UnitWritten::After }));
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
        fact(saying, key!("cam-sheet-offset"), saying.say(&saying.offset)),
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
