//! THE CARD OF A CUTTER. The one job owned here: the fields of a cutter - its kind and the sizes of it, what it is made
//! of, which way its chips go, its own rates ([`crate::preset_card`]), its shank and lengths, where it is bought -
//! read off its record and put back into it.

use qymcad_curve2::thread::Hand;
use qymcad_math::{Angle, Length};
use qymcad_phrase::{Arg, Key, Phrase, key};
use qymcad_tool::{ItemCell, NameEmpty, NumberEmpty, ProfileLook, ProfilePart, ProfileRow};
use qymcad_toolpath::{
    Bought, BullNoseSize, ChipFlow, ConeSize, CutterMaterial, CutterShape, DrillSize, FaceMillSize, FlatEndMillSize,
    Holder, HolderStep, RecordName, RoundTipSize, TapSize, TaperedBallSize, ThreadMillForm, ThreadMillSize, ToolBody,
    ToolPiece, ToolRecord, TwistDrillSize,
};
use qymcad_value::{CountRange, NumberKind, Quantity, ValueSpec, ZeroRule, count_of};

use crate::card_fields::{
    CardPart, CardRecord, Choosable, FirstLibrary, Given, Holds, Numeric, Offered, Worded, field, word_cell,
};
use crate::holder_card::{NoSteps, StepsOn, step_changed, step_parts};
use crate::preset_card::{PRESET, preset_parts, presets_changed};
use crate::tool_parts::{MOST_LENGTH, bounded_spec, field_range, in_degrees};
use crate::tools::{GROUP, job_of};

/// The most flutes a cutter is given.
const MOST_FLUTES: u32 = 24;
/// The flutes a cutter that tells no length of them is given in another kind, in its diameters.
const FLUTES_OF_DIAMETER: f64 = 3.0;

/// The kinds of cutters.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Kind {
    FlatEnd,
    BallEnd,
    BullNose,
    TaperedBall,
    VBit,
    Chamfer,
    Drill,
    Spot,
    Tap,
    Reamer,
    Counterbore,
    ThreadMill,
    ThreadMillRows,
    FaceMill,
}

/// A choice of the code `code` read as `word`.
const fn choice(code: &'static str, word: Key) -> Choosable {
    Choosable { code, word }
}

const KINDS: [Offered<Kind>; 14] = [
    Offered::new(Kind::FlatEnd, choice("flat-end", key!("cam-cutter-flat-end"))),
    Offered::new(Kind::BallEnd, choice("ball-end", key!("cam-cutter-ball-end"))),
    Offered::new(Kind::BullNose, choice("bull-nose", key!("cam-cutter-bull-nose"))),
    Offered::new(Kind::TaperedBall, choice("tapered-ball", key!("cam-cutter-tapered-ball"))),
    Offered::new(Kind::FaceMill, choice("face-mill", key!("cam-cutter-face-mill"))),
    Offered::new(Kind::VBit, choice("v-bit", key!("cam-cutter-v-bit"))),
    Offered::new(Kind::Chamfer, choice("chamfer", key!("cam-cutter-chamfer"))),
    Offered::new(Kind::Drill, choice("drill", key!("cam-cutter-drill"))),
    Offered::new(Kind::Spot, choice("spot", key!("cam-cutter-spot"))),
    Offered::new(Kind::Tap, choice("tap", key!("cam-cutter-tap"))),
    Offered::new(Kind::Reamer, choice("reamer", key!("cam-cutter-reamer"))),
    Offered::new(Kind::Counterbore, choice("counterbore", key!("cam-cutter-counterbore"))),
    Offered::new(Kind::ThreadMill, choice("thread-mill", key!("cam-cutter-thread-mill"))),
    Offered::new(Kind::ThreadMillRows, choice("thread-mill-rows", key!("cam-cutter-thread-mill-rows"))),
];

const HANDS: [Offered<Hand>; 2] = [
    Offered::new(Hand::Right, choice("right", key!("cam-lib-hand-right"))),
    Offered::new(Hand::Left, choice("left", key!("cam-lib-hand-left"))),
];

/// What a cutter is made of.
pub(crate) const MADE_OF: [Offered<CutterMaterial>; 2] = [
    Offered::new(CutterMaterial::Carbide, choice("carbide", key!("cam-cutter-made-carbide"))),
    Offered::new(CutterMaterial::Hss, choice("hss", key!("cam-cutter-made-hss"))),
];

const CHIPS: [Offered<ChipFlow>; 4] = [
    Offered::new(ChipFlow::Up, choice("up", key!("cam-lib-chips-up"))),
    Offered::new(ChipFlow::Down, choice("down", key!("cam-lib-chips-down"))),
    Offered::new(ChipFlow::Compression, choice("compression", key!("cam-lib-chips-compression"))),
    Offered::new(ChipFlow::Straight, choice("straight", key!("cam-lib-chips-straight"))),
];

/// Every size of every kind, a size a kind has not at the value it is given when the cutter is made one that has it.
#[derive(Clone, Copy, Debug)]
struct Sizes {
    diameter: f64,
    flutes: u32,
    flute_length: f64,
    corner: f64,
    included: f64,
    tip: f64,
    point: f64,
    pitch: f64,
    rows: u32,
    hand: Hand,
    lead: f64,
    under_teeth: f64,
    ball: f64,
    taper: f64,
}

/// A size of a cutter.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Size {
    Diameter,
    Flutes,
    FluteLength,
    Corner,
    Included,
    Tip,
    Point,
    Pitch,
    Rows,
    Inserts,
    Lead,
    Depth,
    UnderTeeth,
    Ball,
    Taper,
}

/// The lead a face mill is given where it is made of another kind, deg: the common one.
const LEAD_DEGREES: f64 = 45.0;

/// The taper a tapered ball nose is given where it is made of another kind, deg on a side: the common one of a relief
/// cutter.
const TAPER_DEGREES: f64 = 5.0;

/// The steepest and the slightest taper a card takes, deg on a side.
const TAPERS: core::ops::RangeInclusive<f64> = 0.5..=45.0;

/// The most rows of teeth a thread mill is given.
const MOST_ROWS: u32 = 50;

impl Size {
    const ALL: [Size; 15] = [
        Size::Ball,
        Size::Taper,
        Size::Diameter,
        Size::Flutes,
        Size::Inserts,
        Size::Lead,
        Size::FluteLength,
        Size::Depth,
        Size::Corner,
        Size::Included,
        Size::Tip,
        Size::Point,
        Size::Pitch,
        Size::Rows,
        Size::UnderTeeth,
    ];

    /// Whether a cutter of `kind` has it.
    fn of(self, kind: Kind) -> bool {
        let cone = matches!(kind, Kind::VBit | Kind::Chamfer | Kind::Spot);
        let thread_mill = matches!(kind, Kind::ThreadMill | Kind::ThreadMillRows);
        let face = kind == Kind::FaceMill;
        match self {
            Size::Diameter => true,
            Size::Flutes => !face,
            Size::Inserts | Size::Lead | Size::Depth => face,
            Size::FluteLength => !cone && !face,
            Size::Corner => kind == Kind::BullNose,
            Size::Included => cone || thread_mill,
            Size::Tip => cone,
            Size::Point => kind == Kind::Drill,
            Size::Pitch => matches!(kind, Kind::Tap | Kind::ThreadMillRows),
            Size::Rows => kind == Kind::ThreadMillRows,
            Size::UnderTeeth => thread_mill,
            Size::Ball | Size::Taper => kind == Kind::TaperedBall,
        }
    }

    fn code(self) -> &'static str {
        match self {
            Size::Diameter => "diameter",
            Size::Flutes => "flutes",
            Size::FluteLength => "flute-length",
            Size::Corner => "corner",
            Size::Included => "included",
            Size::Tip => "tip",
            Size::Point => "point",
            Size::Pitch => "pitch",
            Size::Rows => "rows",
            Size::Inserts => "inserts",
            Size::Lead => "lead",
            Size::Depth => "depth",
            Size::UnderTeeth => "under-teeth",
            Size::Ball => "ball",
            Size::Taper => "taper",
        }
    }

    fn caption(self) -> Key {
        match self {
            Size::Diameter => key!("cam-lib-field-diameter"),
            Size::Flutes => key!("cam-lib-field-flutes"),
            Size::FluteLength => key!("cam-lib-field-flute-length"),
            Size::Corner => key!("cam-lib-field-corner"),
            Size::Included => key!("cam-lib-field-included"),
            Size::Tip => key!("cam-lib-field-tip"),
            Size::Point => key!("cam-lib-field-point"),
            Size::Pitch => key!("cam-lib-field-pitch"),
            Size::Rows => key!("cam-lib-field-rows"),
            Size::Inserts => key!("cam-lib-field-inserts"),
            Size::Lead => key!("cam-lib-field-lead"),
            Size::Depth => key!("cam-lib-field-depth"),
            Size::UnderTeeth => key!("cam-lib-field-under-teeth"),
            Size::Ball => key!("cam-lib-field-ball"),
            Size::Taper => key!("cam-lib-field-taper"),
        }
    }

    fn spec(self) -> ValueSpec {
        match self {
            Size::Diameter | Size::FluteLength | Size::Corner | Size::Pitch | Size::Depth | Size::Ball => {
                bounded_spec(Quantity::Length, MOST_LENGTH)
            }
            Size::Flutes | Size::Inserts => ValueSpec {
                quantity: Quantity::Count,
                range: field_range(1.0..=f64::from(MOST_FLUTES)),
                number: NumberKind::Whole,
                zero: ZeroRule::Refused,
            },
            Size::Rows => ValueSpec {
                quantity: Quantity::Count,
                range: field_range(1.0..=f64::from(MOST_ROWS)),
                number: NumberKind::Whole,
                zero: ZeroRule::Refused,
            },
            Size::Included | Size::Point => ValueSpec {
                quantity: Quantity::Angle,
                range: field_range(1.0..=179.0),
                number: NumberKind::Real,
                zero: ZeroRule::Refused,
            },
            Size::Tip | Size::UnderTeeth => {
                ValueSpec { zero: ZeroRule::Takes, range: field_range(0.0..=MOST_LENGTH), ..body_spec() }
            }
            Size::Taper => ValueSpec {
                quantity: Quantity::Angle,
                range: field_range(TAPERS),
                number: NumberKind::Real,
                zero: ZeroRule::Refused,
            },
            Size::Lead => ValueSpec {
                quantity: Quantity::Angle,
                range: field_range(FaceMillSize::LEAST_LEAD..=FaceMillSize::SQUARE_LEAD),
                number: NumberKind::Real,
                zero: ZeroRule::Refused,
            },
        }
    }
}

/// What a size of the body takes: a length past zero; one not known is a field left empty.
fn body_spec() -> ValueSpec {
    ValueSpec { zero: ZeroRule::Refused, ..bounded_spec(Quantity::Length, MOST_LENGTH) }
}

impl Sizes {
    /// The sizes of `shape`.
    fn of(shape: &CutterShape) -> Sizes {
        let diameter = shape.diameter().mm;
        let flute_length = shape.flute_length().map_or(diameter * FLUTES_OF_DIAMETER, |length| length.mm);
        let sizes = Sizes {
            diameter,
            flutes: shape.flutes(),
            flute_length,
            corner: diameter / 10.0,
            included: 90.0,
            tip: 0.0,
            point: 118.0,
            pitch: 1.0,
            rows: 3,
            hand: Hand::Right,
            lead: LEAD_DEGREES,
            under_teeth: 0.0,
            ball: diameter / 3.0,
            taper: TAPER_DEGREES,
        };
        match shape {
            CutterShape::FlatEnd(_)
            | CutterShape::BallEnd(_)
            | CutterShape::Reamer(_)
            | CutterShape::Counterbore(_) => sizes,
            CutterShape::BullNose(size) => Sizes { corner: size.corner.mm, ..sizes },
            CutterShape::TaperedBall(size) => Sizes { ball: size.ball.mm, taper: in_degrees(size.taper), ..sizes },
            CutterShape::VBit(size) | CutterShape::Chamfer(size) | CutterShape::Spot(size) => {
                Sizes { included: in_degrees(size.included), tip: size.tip.mm, ..sizes }
            }
            CutterShape::Drill(size) => Sizes { point: in_degrees(size.size.tip_angle), ..sizes },
            CutterShape::Tap(size) => Sizes { pitch: size.pitch.mm, hand: size.hand, ..sizes },
            CutterShape::ThreadMill(size) => {
                let sizes = Sizes { included: in_degrees(size.included), under_teeth: size.tip.mm, ..sizes };
                match size.form {
                    ThreadMillForm::SinglePoint => sizes,
                    ThreadMillForm::MultiForm { pitch, rows } => Sizes { pitch: pitch.mm, rows, ..sizes },
                }
            }
            CutterShape::FaceMill(size) => Sizes { lead: in_degrees(size.lead), ..sizes },
        }
    }

    fn read(&self, size: Size) -> f64 {
        match size {
            Size::Diameter => self.diameter,
            Size::Flutes | Size::Inserts => f64::from(self.flutes),
            Size::FluteLength | Size::Depth => self.flute_length,
            Size::Lead => self.lead,
            Size::Corner => self.corner,
            Size::Included => self.included,
            Size::Tip => self.tip,
            Size::Point => self.point,
            Size::Pitch => self.pitch,
            Size::Rows => f64::from(self.rows),
            Size::UnderTeeth => self.under_teeth,
            Size::Ball => self.ball,
            Size::Taper => self.taper,
        }
    }

    /// The sizes with `value` for `size`.
    fn put(self, size: Size, value: f64) -> Option<Sizes> {
        Some(match size {
            Size::Diameter => Sizes { diameter: value, ..self },
            Size::Flutes | Size::Inserts => {
                Sizes { flutes: count_of(value, CountRange { min: 1, max: MOST_FLUTES })?, ..self }
            }
            Size::FluteLength | Size::Depth => Sizes { flute_length: value, ..self },
            Size::Lead => Sizes { lead: value, ..self },
            Size::Corner => Sizes { corner: value, ..self },
            Size::Included => Sizes { included: value, ..self },
            Size::Tip => Sizes { tip: value, ..self },
            Size::UnderTeeth => Sizes { under_teeth: value, ..self },
            Size::Ball => Sizes { ball: value, ..self },
            Size::Taper => Sizes { taper: value, ..self },
            Size::Point => Sizes { point: value, ..self },
            Size::Pitch => Sizes { pitch: value, ..self },
            Size::Rows => Sizes { rows: count_of(value, CountRange { min: 1, max: MOST_ROWS })?, ..self },
        })
    }

    /// The cutter of `kind` of these sizes.
    fn shape(self, kind: Kind) -> CutterShape {
        let Sizes { flutes, .. } = self;
        let diameter = Length::mm(self.diameter);
        let flute_length = Length::mm(self.flute_length);
        let round = RoundTipSize { diameter, flutes, flute_length };
        let cone = ConeSize { diameter, included: Angle::degrees(self.included), tip: Length::mm(self.tip), flutes };
        match kind {
            Kind::FlatEnd => CutterShape::FlatEnd(FlatEndMillSize { diameter, flutes, flute_length }),
            Kind::BallEnd => CutterShape::BallEnd(round),
            Kind::BullNose => CutterShape::BullNose(BullNoseSize { size: round, corner: Length::mm(self.corner) }),
            Kind::TaperedBall => {
                let (ball, taper) = (Length::mm(self.ball), Angle::degrees(self.taper));
                CutterShape::TaperedBall(TaperedBallSize { ball, diameter, taper, flutes, flute_length })
            }
            Kind::VBit => CutterShape::VBit(cone),
            Kind::Chamfer => CutterShape::Chamfer(cone),
            Kind::Drill => {
                let size = TwistDrillSize { diameter, tip_angle: Angle::degrees(self.point), flute_length };
                CutterShape::Drill(DrillSize { size, flutes })
            }
            Kind::Spot => CutterShape::Spot(cone),
            Kind::Tap => {
                let pitch = Length::mm(self.pitch);
                CutterShape::Tap(TapSize { diameter, pitch, hand: self.hand, flute_length, flutes })
            }
            Kind::Reamer => CutterShape::Reamer(FlatEndMillSize { diameter, flutes, flute_length }),
            Kind::FaceMill => CutterShape::FaceMill(FaceMillSize {
                diameter,
                inserts: flutes,
                lead: Angle::degrees(self.lead),
                depth: flute_length,
            }),
            Kind::Counterbore => CutterShape::Counterbore(FlatEndMillSize { diameter, flutes, flute_length }),
            Kind::ThreadMill | Kind::ThreadMillRows => {
                let form = if kind == Kind::ThreadMillRows {
                    ThreadMillForm::MultiForm { pitch: Length::mm(self.pitch), rows: self.rows }
                } else {
                    ThreadMillForm::SinglePoint
                };
                let included = Angle::degrees(self.included);
                let tip = Length::mm(self.under_teeth);
                CutterShape::ThreadMill(ThreadMillSize { diameter, included, form, flute_length, flutes, tip })
            }
        }
    }
}

/// The kind of `shape`.
fn kind_of(shape: &CutterShape) -> Kind {
    match shape {
        CutterShape::FlatEnd(_) => Kind::FlatEnd,
        CutterShape::BallEnd(_) => Kind::BallEnd,
        CutterShape::BullNose(_) => Kind::BullNose,
        CutterShape::TaperedBall(_) => Kind::TaperedBall,
        CutterShape::VBit(_) => Kind::VBit,
        CutterShape::Chamfer(_) => Kind::Chamfer,
        CutterShape::Drill(_) => Kind::Drill,
        CutterShape::Spot(_) => Kind::Spot,
        CutterShape::Tap(_) => Kind::Tap,
        CutterShape::Reamer(_) => Kind::Reamer,
        CutterShape::Counterbore(_) => Kind::Counterbore,
        CutterShape::FaceMill(_) => Kind::FaceMill,
        CutterShape::ThreadMill(size) => match size.form {
            ThreadMillForm::SinglePoint => Kind::ThreadMill,
            ThreadMillForm::MultiForm { .. } => Kind::ThreadMillRows,
        },
    }
}

/// A size of the body: its field empty while it is not known.
fn body(size: Option<Length>) -> Holds {
    Holds::Number(Numeric { value: size.map(|size| size.mm), spec: body_spec(), empty: NumberEmpty::Unknown })
}

/// Where the steps of the holder of a cutter stand on its card: no step is no holder told.
const HOLDER_STEPS: StepsOn = StepsOn { prefix: "holder-", none: NoSteps::Taken };

/// The steps of the holder of `record`; none for no holder.
fn holder_steps(record: &ToolRecord) -> &[HolderStep] {
    record.holder.as_ref().map_or(&[], |holder| holder.steps.as_slice())
}

/// THE HOLDER OF `record` ON THE STEPS `steps`: its name kept, or the name of the cutter for a holder told first; no
/// holder where no step is left.
fn holder_on(record: &ToolRecord, steps: Vec<HolderStep>) -> Option<Holder> {
    if steps.is_empty() {
        return None;
    }
    let name = record.holder.as_ref().map_or_else(|| record.name.clone(), |holder| holder.name.clone());
    Some(Holder { name, steps })
}

/// A word of where it is bought.
fn word(text: &str) -> Holds {
    Holds::Text(Worded { text: text.to_owned(), empty: NameEmpty::Given })
}

/// How tall a cutter is drawn over its tip where neither its flutes nor its length are told, in diameters of its
/// widest: a cutter and a stretch of its shank, as a catalogue draws one.
const DRAWN_DIAMETERS: f64 = 4.0;

/// THE DRAWING OF THE CUTTER `tool` IN ITS HOLDER, the pieces the simulation draws and the check meets
/// ([`qymcad_toolpath::ToolReach::pieces`]): up to the top of its holder; with no holder, its shank up to its length or
/// its stick-out; with no stick-out told - so no shank - its flutes alone, as long as they are, else
/// [`DRAWN_DIAMETERS`] of its widest.
fn drawing(tool: &ToolRecord) -> CardPart {
    let reach = tool.reach();
    let ToolBody { length, stickout, .. } = tool.body;
    let held = reach.told_top().map(|top| top.mm);
    let shank = stickout.map(|stickout| length.unwrap_or(stickout).mm);
    let flutes = tool.shape.flute_length().map(|flutes| flutes.mm);
    let tall = held.or(shank).or(flutes).unwrap_or(reach.widest().mm * 2.0 * DRAWN_DIAMETERS);
    let parts = reach.pieces(Length::mm(tall)).into_iter().map(|drawn| ProfilePart {
        look: match drawn.piece {
            ToolPiece::Flutes => ProfileLook::Working,
            ToolPiece::Shank => ProfileLook::Plain,
            ToolPiece::Holder | ToolPiece::Spindle => ProfileLook::Holding,
        },
        outline: drawn.outline,
    });
    CardPart::Drawing(ProfileRow { parts: parts.collect() })
}

impl CardRecord for ToolRecord {
    const FIRST: FirstLibrary = FirstLibrary { id: "my-cutters", name: key!("cam-lib-my-cutters") };

    fn parts(&self) -> Vec<CardPart> {
        let kind = kind_of(&self.shape);
        let sizes = Sizes::of(&self.shape);
        let mut parts = vec![drawing(self), field("kind", key!("cam-lib-field-kind"), Offered::field(&KINDS, kind))];
        parts.extend(Size::ALL.into_iter().filter(|size| size.of(kind)).map(|size| {
            field(size.code(), size.caption(), Holds::Number(Numeric::known(sizes.read(size), size.spec())))
        }));
        parts.push(field("made-of", key!("cam-tool-card-made-of"), Offered::field(&MADE_OF, self.made_of)));
        if kind == Kind::FlatEnd {
            parts.push(field("chips", key!("cam-lib-field-chips"), Offered::field(&CHIPS, self.chips)));
        }
        if kind == Kind::Tap {
            parts.push(field("hand", key!("cam-lib-field-hand"), Offered::field(&HANDS, sizes.hand)));
        }
        parts.extend(preset_parts(self));
        let ToolBody { shank, length, stickout } = self.body;
        let Bought { maker, article, link, note } = &self.bought;
        parts.extend([
            CardPart::Title(Phrase::new(key!("cam-lib-body"))),
            field("shank", key!("cam-lib-field-shank"), body(shank)),
            field("length", key!("cam-lib-field-length"), body(length)),
            field("stickout", key!("cam-lib-field-stickout"), body(stickout)),
            CardPart::Title(Phrase::new(key!("cam-lib-field-holder"))),
        ]);
        parts.extend(step_parts(holder_steps(self), HOLDER_STEPS));
        parts.extend([
            CardPart::Title(Phrase::new(key!("cam-lib-bought"))),
            field("maker", key!("cam-lib-field-maker"), word(maker)),
            field("article", key!("cam-lib-field-article"), word(article)),
            field("link", key!("cam-lib-field-link"), word(link)),
            field("note", key!("cam-lib-field-note"), word(note)),
        ]);
        parts
    }

    fn changed(&self, field: &str, given: &Given) -> Option<ToolRecord> {
        let sizes = Sizes::of(&self.shape);
        let kind = kind_of(&self.shape);
        if let Some(size) = Size::ALL.into_iter().find(|size| size.code() == field) {
            let shape = sizes.put(size, given.number()?)?.shape(kind);
            return Some(ToolRecord { shape, ..self.clone() });
        }
        let known = || match given {
            Given::Number(value) => Some(Some(Length::mm(*value))),
            Given::Unknown => Some(None),
            Given::Text(_) | Given::Choice(_) | Given::Pressed => None,
        };
        let text = || given.text().map(str::to_owned);
        let mut record = self.clone();
        match field {
            "kind" => record.shape = sizes.shape(Offered::given(&KINDS, given)?),
            "made-of" => record.made_of = Offered::given(&MADE_OF, given)?,
            "chips" => record.chips = Offered::given(&CHIPS, given)?,
            "hand" => record.shape = Sizes { hand: Offered::given(&HANDS, given)?, ..sizes }.shape(kind),
            "shank" => record.body.shank = known()?,
            "length" => record.body.length = known()?,
            "stickout" => record.body.stickout = known()?,
            "maker" => record.bought.maker = text()?,
            "article" => record.bought.article = text()?,
            "link" => record.bought.link = text()?,
            "note" => record.bought.note = text()?,
            preset if preset.starts_with(PRESET) => record.presets = presets_changed(&self.presets, preset, given)?,
            _ => record.holder = holder_on(self, step_changed(holder_steps(self), HOLDER_STEPS, field, given)?),
        }
        Some(record)
    }

    fn name(&self) -> &RecordName {
        &self.name
    }

    fn named(&self, name: RecordName) -> ToolRecord {
        ToolRecord { name, ..self.clone() }
    }

    const HEADS: &'static [Key] =
        &[key!("cam-lib-head-kind"), key!("cam-lib-head-diameter"), key!("cam-lib-head-flutes")];

    fn cells(&self) -> Vec<ItemCell> {
        let reads = |arg| Phrase::new(key!("choice-named")).with("name", arg);
        let diameter = self.shape.rated_diameter().mm;
        let flutes = self.shape.flutes();
        vec![
            word_cell(Offered::word_of(&KINDS, kind_of(&self.shape))),
            ItemCell { words: reads(Arg::length(diameter)), hint: None, order: Some(diameter) },
            ItemCell {
                words: Phrase::new(key!("cam-lib-cell-flutes")).with("flutes", Arg::count(flutes)),
                hint: None,
                order: Some(f64::from(flutes)),
            },
        ]
    }

    fn also(&self) -> Option<Phrase> {
        let Bought { maker, article, note, .. } = &self.bought;
        let said: Vec<Arg> =
            [maker, article, note].into_iter().filter(|one| !one.is_empty()).cloned().map(Arg::Text).collect();
        (!said.is_empty()).then(|| Phrase::new(key!("choice-named")).with("name", Arg::List(said)))
    }

    fn taken_by(&self, tool: &str) -> Option<&'static str> {
        job_of(tool).filter(|job| self.shape.serves(*job)).map(|_| GROUP)
    }
}
