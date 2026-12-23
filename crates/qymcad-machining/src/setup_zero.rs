//! THE ZERO OF THE TOOL "SET UP": the 27 points of the box of the stock laid as balls on the view, a click on one
//! putting the zero there; the point picked on a copy; the reading of either into a [`qymcad_cam::ZeroAt`]. The one job
//! owned here: where the zero of a setup being made stands and how the person puts it.

use qymcad_cam::{Along, BoxPoint, Margins, PartPoint, SetupLaid, ZeroAt, ZeroHeight};
use qymcad_doc::{ItemRef, Refusal, TopoKind};
use qymcad_math::{Point3, Span3, Unit3};
use qymcad_phrase::key;
use qymcad_select::Picked;
use qymcad_tool::kit::{KitFault, builtin, choice};
use qymcad_tool::{
    Aim, ChoiceKey, Condition, Drives, HandleClick, HandleItem, HandleKey, HandleKind, HandlePlace, HandleRate,
    HandleSpec, ModeChoice, ModeGroup, ModeIs, ModeKey, Outcome, SectionRequest, SequenceCase, SequenceOutcome, Shown,
    SlotValue, SpacePoint, ToolState,
};

use crate::chain::{ChainRead, copy_drawn};
use crate::laid::copy_of;
use crate::named::{chosen_in, picks_in};
use crate::section::told;
use crate::setup_stock::{Offer, StockRead, StockSaid, group_of};
use crate::tool_parts::ChoiceOf;

/// The slot of the point the zero is picked at on a part.
pub(crate) const ZERO_POINT: &str = "zero-point";
/// The code of the choice of the zero picked on a part.
pub(crate) const ON_PART: &str = "on-part";
/// The code of the choice of the zero on a point of the box of the stock.
pub(crate) const ON_STOCK: &str = "on-stock";
/// The mode group of the point of the box of the stock the zero stands at: never on the bar, set by a click on a ball.
pub(crate) const BOX_POINT: &str = "zero-box-point";

/// The code of a point of the box by its place along X, Y and Z: the key of its ball and its choice alike.
pub(crate) fn point_code(point: BoxPoint) -> String {
    let along = |place: Along| match place {
        Along::Least => "least",
        Along::Middle => "middle",
        Along::Most => "most",
    };
    format!("zero-{}-{}-{}", along(point.x), along(point.y), along(point.z))
}

/// The point of the box whose code is `code`.
fn point_of(code: &str) -> Option<BoxPoint> {
    BoxPoint::all().find(|point| point_code(*point) == code)
}

/// The word of a place across the stock, by its place along X and along Y.
fn plan_word(point: BoxPoint) -> qymcad_phrase::Key {
    match point.y {
        Along::Least => match point.x {
            Along::Least => key!("cam-zero-front-left"),
            Along::Middle => key!("cam-zero-front"),
            Along::Most => key!("cam-zero-front-right"),
        },
        Along::Middle => match point.x {
            Along::Least => key!("cam-zero-left"),
            Along::Middle => key!("cam-zero-centre"),
            Along::Most => key!("cam-zero-right"),
        },
        Along::Most => match point.x {
            Along::Least => key!("cam-zero-back-left"),
            Along::Middle => key!("cam-zero-back"),
            Along::Most => key!("cam-zero-back-right"),
        },
    }
}

/// The word of a height of the zero on the stock.
fn height_word(z: Along) -> qymcad_phrase::Key {
    match z {
        Along::Most => key!("cam-zero-top"),
        Along::Middle => key!("cam-zero-middle"),
        Along::Least => key!("cam-zero-bottom"),
    }
}

/// THE WORDS OF THE PLACE OF THE ZERO `zero`, as a sheet says it: its place across the stock and its height, or on a
/// part.
pub(crate) fn zero_words(zero: ZeroAt) -> Vec<qymcad_phrase::Key> {
    match zero {
        ZeroAt::Stock(point) => vec![plan_word(point), height_word(point.z)],
        ZeroAt::Picked(_) => vec![key!("cam-zero-on-part")],
    }
}

/// The condition "the zero is picked on a part".
pub(crate) fn zero_on_part() -> Result<Condition, KitFault> {
    Ok(Condition::Mode(ModeIs { group: ModeKey::new(crate::setups::ZERO)?, choice: ChoiceKey::new(ON_PART)? }))
}

/// THE GROUP OF THE POINT OF THE BOX OF THE STOCK THE ZERO STANDS AT: never on the bar, set by a click on a ball; the
/// usual point first.
///
/// # Errors
///
/// A code is no code: a fault of this crate's own data.
pub(crate) fn point_group() -> Result<ModeGroup, KitFault> {
    let usual = std::iter::once(BoxPoint::DEFAULT);
    let points = usual
        .chain(BoxPoint::all().filter(|point| *point != BoxPoint::DEFAULT))
        .map(|point| Ok(choice(&ChoiceKey::new(&point_code(point))?, builtin(plan_word(point)))))
        .collect::<Result<Vec<ModeChoice>, KitFault>>()?;
    Ok(ModeGroup {
        shown: Shown::When(Condition::Any(Vec::new())),
        ..ModeGroup::plain(ModeKey::new(BOX_POINT)?, points, ChoiceKey::new(&point_code(BoxPoint::DEFAULT))?)
    })
}

/// The mode group of where the tools are touched off for their Z zero after a facing.
pub(crate) const ZERO_HEIGHT: &str = "zero-height";
/// The code of the zero as set, for every cut.
const AS_SET: &str = "as-set";
/// The code of the zero on the faced floor for the cuts after a facing.
const ON_FACED: &str = "on-faced";

/// THE GROUP OF WHERE THE TOOLS ARE TOUCHED OFF after a facing: the zero as set, or on the faced floor.
///
/// # Errors
///
/// A code is no code: a fault of this crate's own data.
pub(crate) fn height_group() -> Result<ModeGroup, KitFault> {
    let offers = [
        Offer { code: AS_SET, word: key!("cam-zero-height-as-set") },
        Offer { code: ON_FACED, word: key!("cam-zero-height-on-faced") },
    ];
    group_of(ZERO_HEIGHT, key!("cam-setup-zero-height"), &offers)
}

/// The code of the choice of `height`.
fn height_code(height: ZeroHeight) -> &'static str {
    match height {
        ZeroHeight::AsSet => AS_SET,
        ZeroHeight::OnFaced => ON_FACED,
    }
}

/// The choice of the bar that puts back `height`.
pub(crate) fn height_chosen(height: ZeroHeight) -> ChoiceOf {
    ChoiceOf::of(ZERO_HEIGHT, height_code(height))
}

/// WHERE `request` ASKS THE TOOLS TOUCHED OFF after a facing, `was` where it does not say.
pub(crate) fn height_asked(request: &SectionRequest, was: ZeroHeight) -> ZeroHeight {
    match chosen_in(&request.choices, ZERO_HEIGHT).map(|chosen| chosen.choice.as_str()) {
        Some(ON_FACED) => ZeroHeight::OnFaced,
        Some(AS_SET) => ZeroHeight::AsSet,
        Some(_) | None => was,
    }
}

/// THE 27 BALLS of the points of the box of the stock: one handle each, only clicked.
///
/// # Errors
///
/// A code is no code: a fault of this crate's own data.
pub(crate) fn ball_specs() -> Result<Vec<HandleSpec>, KitFault> {
    BoxPoint::all()
        .map(|point| Ok(HandleSpec::of_command(&HandleKey::new(&point_code(point))?, HandleKind::Dot, Drives::Clicked)))
        .collect()
}

/// WHERE THE BALLS STAND: at the 27 points of the box of the stock of `laid`, in the world, while the zero is on the
/// stock; none while it is on a part, where a click on the copy names the point.
pub(crate) fn balls_placed(zero: ZeroAt, laid: SetupLaid) -> Vec<HandlePlace> {
    let ZeroAt::Stock(_) = zero else { return Vec::new() };
    BoxPoint::all()
        .filter_map(|point| {
            Some(HandlePlace {
                handle: HandleKey::new(&point_code(point)).ok()?,
                at: laid.frame.point(point.on(laid.block)),
                // a ball points nowhere: it is given the axis of the spindle
                dir: laid.frame.rotation.apply_unit(Unit3::Z),
                rate: HandleRate::AsDragged,
                item: HandleItem::Whole,
            })
        })
        .collect()
}

/// A BALL CLICKED: the zero on the stock at its point, `None` for a click on a handle that is no ball.
pub(crate) fn ball_clicked(state: &ToolState, click: &HandleClick) -> Option<ToolState> {
    let point = point_of(click.handle.as_str())?;
    let mut state = state.clone();
    state.modes.insert(ModeKey::new(BOX_POINT).ok()?, ChoiceKey::new(&point_code(point)).ok()?);
    state.modes.insert(ModeKey::new(crate::setups::ZERO).ok()?, ChoiceKey::new(ON_STOCK).ok()?);
    Some(state)
}

/// The choices of the bar that put back the zero `zero`: on the stock at its point, or on a part.
pub(crate) fn zero_chosen(zero: ZeroAt) -> Vec<ModeIs> {
    let mode = |group: &str, choice: &str| {
        Some(ModeIs { group: ModeKey::new(group).ok()?, choice: ChoiceKey::new(choice).ok()? })
    };
    match zero {
        ZeroAt::Stock(point) => {
            [mode(crate::setups::ZERO, ON_STOCK), mode(BOX_POINT, &point_code(point))].into_iter().flatten().collect()
        }
        ZeroAt::Picked(_) => mode(crate::setups::ZERO, ON_PART).into_iter().collect(),
    }
}

/// THE ZERO A REQUEST ASKS: on the stock at the point of the box a ball named, or at the point picked on a part; what
/// the request does not name as `was` holds it.
///
/// # Errors
///
/// The point picked is on no copy of the section.
pub(crate) fn zero_asked(read: StockRead<'_>) -> Result<ZeroAt, Refusal> {
    let was = read.was.zero;
    match read.chosen(crate::setups::ZERO) {
        Some(ON_PART) => match picks_in(read.request, ZERO_POINT).into_iter().next() {
            Some(value) => {
                part_point(&value, read.chain).map(ZeroAt::Picked).ok_or_else(|| told(&StockSaid::ZeroNotPoint))
            }
            None => match was {
                ZeroAt::Picked(point) => Ok(ZeroAt::Picked(point)),
                ZeroAt::Stock(_) => Err(told(&StockSaid::ZeroNotPoint)),
            },
        },
        Some(ON_STOCK) => {
            let was_point = match was {
                ZeroAt::Stock(point) => point,
                ZeroAt::Picked(_) => BoxPoint::DEFAULT,
            };
            Ok(ZeroAt::Stock(read.chosen(BOX_POINT).and_then(point_of).unwrap_or(was_point)))
        }
        // no choice, or a code of no choice of the group, asks nothing of the zero
        Some(_) | None => Ok(was),
    }
}

/// THE POINT `value` PICKS ON A COPY, in the frame of the copy: a vertex where it stands, the centre of a round edge (a
/// hole), the end of another edge nearest the click, the point clicked on a face - a vertex and a face by the point the
/// click names. `None` for a point on no copy of the section.
pub(crate) fn part_point(value: &SlotValue, read: ChainRead<'_>) -> Option<PartPoint> {
    let SlotValue::Space(SpacePoint { at, on: Some(Picked { item: ItemRef::Laid(laid), sub }), .. }) = value else {
        return None;
    };
    let part = copy_of(*laid, read.own)?;
    let entry = read.section.parts().find(|entry| entry.id == part)?;
    let clicked = entry.part.placed.inverse().point(*at);
    let on_element = sub.and_then(|sub| {
        let drawn = copy_drawn(entry, read).ok()?;
        match sub.kind() {
            TopoKind::Edge => {
                let edge = drawn.built.edge_named(&sub.name())?;
                if edge.is_circular() {
                    return Some(edge.axis().origin);
                }
                let nearer =
                    if clicked.distance(edge.start) <= clicked.distance(edge.end) { edge.start } else { edge.end };
                Some(nearer)
            }
            // a vertex is clicked where it stands, and a face where the pointer meets it
            TopoKind::Vertex | TopoKind::Face => None,
        }
    });
    Some(PartPoint { part, at: on_element.unwrap_or(clicked) })
}

/// The stock the contract's block is offered, in the world: [`qymcad_tool::kit::BLOCK`] grown by the margins of a
/// fresh setup ([`Margins::DEFAULT`]).
fn contract_stock() -> Span3 {
    let block = qymcad_tool::kit::BLOCK;
    let margins = Margins::DEFAULT;
    let side = margins.side().mm;
    Span3 {
        min: Point3 { x: -side, y: -side, z: -margins.bottom().mm },
        max: Point3 { x: block.width + side, y: block.depth + side, z: block.height + margins.top().mm },
    }
}

/// THE CASES OF THE CONTRACT OF THE BALLS: for every point of the box, the top of the block clicked to pick the part,
/// then the ball of that point - each makes the setup, `made`. The contract counts the records; the point the zero
/// stands at is measured by the window probe `every_ball_of_the_box_of_the_stock_clicked_puts_the_zero_on_its_point`.
///
/// # Errors
///
/// A code is no code: a fault of this crate's own data.
pub(crate) fn ball_sequences(made: &Outcome) -> Result<Vec<SequenceCase>, KitFault> {
    BoxPoint::all()
        .map(|point| {
            let ball = Aim::Handle { handle: HandleKey::new(&point_code(point))?, near: point.on(contract_stock()) };
            Ok(SequenceCase {
                fixture: None,
                mode: None,
                switch: None,
                clicks: vec![Aim::Face(crate::setup_tool::CLEAR_OF_BALLS), ball],
                outcome: SequenceOutcome::Builds(made.clone()),
            })
        })
        .collect()
}
