//! THE HEIGHTS OF AN OPERATION in the section "Heights" of its box: the clearance the cutter travels at between chains
//! and holes, the retract it rises to - the plane R of a drilling - the height a cut feeds from, the top of what it
//! cuts, measured from what is chosen, and where a drill returns between holes. The one job owned here: these fields
//! and choices, what a request asks by them read into the operation, the numbers shown while untyped, and the fields
//! set when an operation is reopened - written once for every tool that makes an operation.

use qymcad_cam::{CycleBack, FeedHeight, HeightAt, HeightFrom, OperationKind, TravelHeights};
use qymcad_doc::{Refusal, ValueInput};
use qymcad_math::Length;
use qymcad_phrase::{Key, Phrase, Said, Tone, key};
use qymcad_tool::kit::KitFault;
use qymcad_tool::{
    BoxRow, FieldDefault, FieldKey, FieldSet, ModeCase, ModeIs, Outcome, SectionRequest, SlotKey, ToolSpec, ToolState,
};
use qymcad_value::{Quantity, ValueSpec, ZeroRule};

use crate::card_fields::{Choosable, Offered};
use crate::cuts::{CutSaid, OperationAsked};
use crate::op_choice::OpChoice;
use crate::section::{told, typed};
use crate::tool_parts::{BoxField, bounded_spec, field_range, field_row, put_field, with_number};

/// The field of the clearance height.
pub(crate) const CLEARANCE: &str = "clearance-height";
/// The field of the retract height.
pub(crate) const RETRACT: &str = "retract-height";
/// The field of the height a cut feeds from.
const FEED_FROM: &str = "feed-height";
/// The field of how far the top of a cut stands over what it is measured from.
const TOP: &str = "top-height";

/// The highest a height is typed over the stock, mm: past the 600 of the Z travel of a large router.
const MOST_HEIGHT: f64 = 1000.0;
/// What the contract of a tool types into the clearance: another number than the 10 of a fresh operation.
const TYPICAL_CLEARANCE: f64 = 15.0;
/// What the contract of a tool types into the retract: another number than the 5 of a cut and the 2 of a drilling.
const TYPICAL_RETRACT: f64 = 3.0;
/// What the contract of a tool types into the feed height: under the retract it types and the 5 of a fresh cut.
const TYPICAL_FEED: f64 = 2.0;
/// What the contract of a tool types into the offset of the top: half a millimetre over the top of the stock.
const TYPICAL_TOP: f64 = 0.5;

/// WHAT THE TOP OF A CUT IS MEASURED FROM, the top of the stock until chosen.
pub(crate) const TOP_FROM: OpChoice<HeightFrom> = OpChoice {
    group: "top-from",
    caption: key!("cam-top-from"),
    all: &[
        Offered::new(HeightFrom::StockTop, Choosable { code: "stock-top", word: key!("cam-top-stock") }),
        Offered::new(HeightFrom::Chain, Choosable { code: "chain", word: key!("cam-top-chain") }),
        Offered::new(HeightFrom::Zero, Choosable { code: "zero", word: key!("cam-top-zero") }),
    ],
    usual: HeightFrom::StockTop,
};

/// WHERE A DRILL RETURNS BETWEEN HOLES, the clearance until chosen: nothing standing between the holes is met there.
const BACK: OpChoice<CycleBack> = OpChoice {
    group: "back",
    caption: key!("cam-drill-back"),
    all: &[
        Offered::new(CycleBack::Clearance, Choosable { code: "clearance", word: key!("cam-drill-back-clearance") }),
        Offered::new(CycleBack::Retract, Choosable { code: "retract", word: key!("cam-drill-back-retract") }),
    ],
    usual: CycleBack::Clearance,
};

/// WHICH HEIGHTS A TOOL ASKS beside the clearance and the retract.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum HeightsOf {
    /// A cut in levels: the height it feeds from and its top, measured from `top` until chosen.
    Cut {
        /// What the top of a fresh one is measured from.
        top: HeightFrom,
    },
    /// A cut whose top is no height of its own: the height it feeds from alone. Of a cone by its flanks the top is the
    /// plane of its curves, from which the depth of its point is told by the width; of rows over a surface and of a
    /// drawing laid on one, the surface.
    NoTop,
    /// A drilling: its retract is the plane R it feeds from, and it returns to it or to the clearance between holes.
    Cycle,
    /// Holes gone round on a helix: fed from the retract.
    Helix,
}

/// The top of a cut measured from `usual` until chosen.
fn top_from(usual: HeightFrom) -> OpChoice<HeightFrom> {
    OpChoice { usual, ..TOP_FROM }
}

/// Why the heights typed are not taken.
#[derive(Clone, Copy, Debug)]
enum HeightsSaid {
    /// The retract stands above the clearance: the cutter would travel lower than it feeds from.
    RetractAboveClearance,
}

impl Said for HeightsSaid {
    fn phrase(&self) -> Phrase {
        match self {
            HeightsSaid::RetractAboveClearance => Phrase::new(key!("cam-retract-above-clearance")),
        }
    }

    fn tone(&self) -> Tone {
        match self {
            HeightsSaid::RetractAboveClearance => Tone::Refusal,
        }
    }
}

/// THE FIELDS AND THE CHOICES OF THE HEIGHTS `of` PUT INTO THE BOX OF `spec`, the fields shown once `slot` is filled,
/// each showing what the operation has until typed ([`offered`]).
///
/// # Errors
///
/// A code of a field or of a choice is no code.
pub(crate) fn put_on(spec: &mut ToolSpec, slot: &SlotKey, of: HeightsOf) -> Result<(), KitFault> {
    let over = || bounded_spec(Quantity::Length, MOST_HEIGHT);
    let field = |spec: &mut ToolSpec, code: &'static str, caption: Key, value: ValueSpec| {
        put_field(spec, slot, BoxField { code, caption, value, default: FieldDefault::Offered, when: None })
    };
    let retract = match of {
        HeightsOf::Cycle => key!("cam-retract-plane"),
        HeightsOf::Cut { .. } | HeightsOf::NoTop | HeightsOf::Helix => key!("cam-retract-height"),
    };
    field(spec, CLEARANCE, key!("cam-clearance-height"), over())?;
    field(spec, RETRACT, retract, over())?;
    match of {
        HeightsOf::Cut { top } => {
            field(spec, FEED_FROM, key!("cam-feed-height"), over())?;
            spec.modes.push(top_from(top).spec()?);
            // over what it is measured from or under it
            let either = ValueSpec { range: field_range(-MOST_HEIGHT..=MOST_HEIGHT), zero: ZeroRule::Takes, ..over() };
            field(spec, TOP, key!("cam-top-offset"), either)
        }
        HeightsOf::NoTop => field(spec, FEED_FROM, key!("cam-feed-height"), over()),
        HeightsOf::Cycle => {
            spec.modes.push(BACK.spec()?);
            Ok(())
        }
        HeightsOf::Helix => Ok(()),
    }
}

/// THE ROWS OF THE HEIGHTS in the box of the tool of `spec`, from the highest down, what the top is measured from over
/// how far it stands from there; of what the tool has not, nothing. A row each: on the row of the choice the
/// offset makes the box 358 points wide, which fits beside its arrow on neither side of a view of 650.
pub(crate) fn rows(spec: &ToolSpec) -> Vec<BoxRow> {
    let rows = [
        field_row(spec, CLEARANCE),
        field_row(spec, RETRACT),
        field_row(spec, FEED_FROM),
        TOP_FROM.row(spec),
        field_row(spec, TOP),
        BACK.row(spec),
    ];
    rows.into_iter().flatten().collect()
}

/// Whether `key` is one of the fields of the heights: what the section "Heights" holds.
pub(crate) fn holds(key: &FieldKey) -> bool {
    matches!(key.as_str(), CLEARANCE | RETRACT | FEED_FROM | TOP)
}

/// `state` OF A FRESH TAKE of a tool of the heights `of`, its choices of the heights the usual ones: a top measured
/// from the curves of the last cut or a return under the clamps of another part is never taken over unseen.
pub(crate) fn afresh(state: ToolState, of: HeightsOf) -> ToolState {
    match of {
        HeightsOf::Cut { top } => TOP_FROM.put(state, top),
        HeightsOf::Cycle => BACK.put(state, CycleBack::Clearance),
        HeightsOf::NoTop | HeightsOf::Helix => state,
    }
}

/// What is chosen of the heights, as a request carries it.
pub(crate) fn chosen(state: &ToolState) -> impl Iterator<Item = ModeIs> {
    TOP_FROM.chosen(state).into_iter().chain(BACK.chosen(state))
}

/// What the contract of a tool of the heights `of` chooses, each making what `made` says.
///
/// # Errors
///
/// A code is no code.
pub(crate) fn cases(of: HeightsOf, made: &Outcome) -> Result<Vec<ModeCase>, KitFault> {
    match of {
        HeightsOf::Cut { .. } => TOP_FROM.cases(made),
        HeightsOf::Cycle => BACK.cases(made),
        HeightsOf::NoTop | HeightsOf::Helix => Ok(Vec::new()),
    }
}

/// `state` with the heights of `kind` in their fields and its choices made: what the reopening of an operation opens
/// on. A cut fed from its retract keeps that field untyped, so it goes on following the retract.
pub(crate) fn reopened(state: ToolState, kind: &OperationKind) -> ToolState {
    let travel = kind.travel();
    let mut state = with_number(with_number(state, CLEARANCE, travel.clearance.mm), RETRACT, travel.retract.mm);
    if let Some(FeedHeight::At(feed)) = kind.feed_height() {
        state = with_number(state, FEED_FROM, feed.offset.mm);
    }
    if let Some(top) = kind.top() {
        state = with_number(TOP_FROM.put(state, top.from), TOP, top.offset.mm);
    }
    if let OperationKind::Drill(record) = kind {
        state = BACK.put(state, record.back);
    }
    state
}

/// The heights of `kind` as its fields show them while untyped.
pub(crate) fn offered(kind: &OperationKind) -> impl Iterator<Item = FieldSet> {
    let travel = kind.travel();
    let set = |code: &str, height: Length| {
        FieldKey::new(code).ok().map(|field| FieldSet { field, input: ValueInput::Literal(height.mm) })
    };
    let feed = kind.feed_height().and_then(|feed| {
        let height = match feed {
            FeedHeight::Retract => travel.retract,
            FeedHeight::At(height) => height.offset,
        };
        set(FEED_FROM, height)
    });
    let top = kind.top().and_then(|top| set(TOP, top.offset));
    [set(CLEARANCE, travel.clearance), set(RETRACT, travel.retract), feed, top].into_iter().flatten()
}

/// What the contract of a tool types into the field `key`, if it is one of the heights.
pub(crate) fn typical(key: &FieldKey) -> Option<f64> {
    match key.as_str() {
        CLEARANCE => Some(TYPICAL_CLEARANCE),
        RETRACT => Some(TYPICAL_RETRACT),
        FEED_FROM => Some(TYPICAL_FEED),
        TOP => Some(TYPICAL_TOP),
        _ => None,
    }
}

/// `asked` WITH THE HEIGHTS `request` ASKS, each untyped one as the operation has it: the clearance, the retract and
/// the feed height over the top of the stock, the top from what is chosen, the return of a drilling. The path says why
/// a feed height out of its order is not taken.
///
/// # Errors
///
/// A height is typed as a formula over names, or the retract stands above the clearance.
pub(crate) fn raised(asked: OperationAsked, request: &SectionRequest) -> Result<OperationAsked, Refusal> {
    let height = |code: &str| -> Result<Option<Length>, Refusal> {
        Ok(typed(request, code, &CutSaid::NotNumber)?.map(Length::mm))
    };
    let own = asked.kind.travel();
    let clearance = height(CLEARANCE)?.unwrap_or(own.clearance);
    let retract = height(RETRACT)?.unwrap_or(own.retract);
    if retract.mm > clearance.mm {
        return Err(told(&HeightsSaid::RetractAboveClearance));
    }
    let mut kind = asked.kind;
    kind.set_travel(TravelHeights { clearance, retract });
    if let Some(top) = kind.top_mut() {
        let offset = height(TOP)?.unwrap_or(top.offset);
        *top = HeightAt { from: top_from(top.from).asked(request), offset };
    }
    if let Some(offset) = height(FEED_FROM)?
        && let Some(feed) = kind.feed_height_mut()
    {
        *feed = FeedHeight::At(HeightAt { from: HeightFrom::StockTop, offset });
    }
    if let OperationKind::Drill(record) = &mut kind {
        record.back = BACK.asked(request);
    }
    Ok(OperationAsked { kind, ..asked })
}
