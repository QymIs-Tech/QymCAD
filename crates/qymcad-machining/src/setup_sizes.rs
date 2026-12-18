//! THE FIELDS OF THE STOCK OF THE TOOL "SET UP" beside its two margins: the margin under the bottom, the sizes of a
//! box of its own and the height of the parts in it, the diameter and the length of a round bar - each at an arrow on
//! the face of the stock it drives, shown while its kind of stock is chosen, offered as the stock drafted measures
//! while it is not typed. The one job owned here: those fields, their arrows and their numbers.

use qymcad_cam::{BarAxis, BarSizes, FixedBox, Setup, SetupLaid, Stock, StockForm};
use qymcad_doc::ValueInput;
use qymcad_math::{Point3, Span3, Unit3};
use qymcad_phrase::key;
use qymcad_tool::kit::{KitFault, builtin};
use qymcad_tool::{
    Condition, Drives, FieldAnchor, FieldDefault, FieldKey, FieldSet, FieldSpec, FieldValue, HandleItem, HandleKey,
    HandleKind, HandlePlace, HandleRate, HandleSpec, Naming, Shown, ToolRead, ToolState, usual,
};
use qymcad_value::{NumberKind, Quantity, ValueSpec, ZeroRule};

use crate::setup_stock::{BOTTOM, DIAMETER, LENGTH, SIZE_X, SIZE_Y, SIZE_Z, StockKind, UNDER};
use crate::tool_parts::{field_range, kept};

/// How far in from the front of the top of the stock the arrow of a size along Z stands, as a share of its depth: the
/// arrow of the top margin stands a quarter in from the back.
const TOP_ARROW_IN: f64 = 0.25;

/// The arrow on the bottom of the stock that drives the bottom margin.
const BOTTOM_ARROW: &str = "bottom-arrow";
/// The arrows of a box of its own sizes: on its right face, its back face and its top.
const SIZE_X_ARROW: &str = "size-x-arrow";
/// On its back face.
const SIZE_Y_ARROW: &str = "size-y-arrow";
/// On its top.
const SIZE_Z_ARROW: &str = "size-z-arrow";
/// The arrow on the bottom of a box of its own that drives how high the parts stand in it.
const UNDER_ARROW: &str = "under-arrow";
/// The arrow across a round bar that drives its diameter.
const DIAMETER_ARROW: &str = "diameter-arrow";
/// The arrow at the end of a round bar that drives its length.
const LENGTH_ARROW: &str = "length-arrow";

/// A field of the stock beside the two margins and the arrow it stands at.
struct Sized {
    field: FieldKey,
    arrow: HandleKey,
    of: &'static SizedOf,
}

/// What a field of the stock is: its code and that of its arrow, where the arrow stands, its caption, the kinds of
/// stock it is shown with and the least number it takes.
struct SizedOf {
    what: What,
    field: &'static str,
    arrow: &'static str,
    at: SizeAt,
    caption: qymcad_phrase::Key,
    kinds: &'static [StockKind],
    least: Least,
}

/// What a field of the stock holds.
#[derive(Clone, Copy)]
enum What {
    /// The margin under the bottom.
    BottomMargin,
    /// The size of a box of its own along X.
    SizeX,
    /// Along Y.
    SizeY,
    /// Along Z.
    SizeZ,
    /// How far the bottom of the parts stands over the bottom of a box of its own.
    Under,
    /// The diameter of a bar.
    Diameter,
    /// The length of a bar.
    Length,
}

/// The least number a field of the stock takes.
#[derive(Clone, Copy)]
enum Least {
    /// Zero: a margin, a height of the parts over the bottom.
    Zero,
    /// Over zero: a size.
    OverZero,
}

/// The fields of the stock beside the two margins, in the order of the box of the tool.
const SIZED: [SizedOf; 7] = [
    SizedOf {
        what: What::BottomMargin,
        field: BOTTOM,
        arrow: BOTTOM_ARROW,
        at: SizeAt::Bottom,
        caption: key!("cam-setup-bottom"),
        kinds: &[StockKind::AroundParts, StockKind::Bar],
        least: Least::Zero,
    },
    SizedOf {
        what: What::SizeX,
        field: SIZE_X,
        arrow: SIZE_X_ARROW,
        at: SizeAt::Right,
        caption: key!("cam-stock-size-x"),
        kinds: &[StockKind::Box],
        least: Least::OverZero,
    },
    SizedOf {
        what: What::SizeY,
        field: SIZE_Y,
        arrow: SIZE_Y_ARROW,
        at: SizeAt::Back,
        caption: key!("cam-stock-size-y"),
        kinds: &[StockKind::Box],
        least: Least::OverZero,
    },
    SizedOf {
        what: What::SizeZ,
        field: SIZE_Z,
        arrow: SIZE_Z_ARROW,
        at: SizeAt::Top,
        caption: key!("cam-stock-size-z"),
        kinds: &[StockKind::Box],
        least: Least::OverZero,
    },
    SizedOf {
        what: What::Under,
        field: UNDER,
        arrow: UNDER_ARROW,
        at: SizeAt::Bottom,
        caption: key!("cam-stock-under"),
        kinds: &[StockKind::Box],
        least: Least::Zero,
    },
    SizedOf {
        what: What::Diameter,
        field: DIAMETER,
        arrow: DIAMETER_ARROW,
        at: SizeAt::Right,
        caption: key!("cam-stock-diameter"),
        kinds: &[StockKind::Bar],
        least: Least::OverZero,
    },
    SizedOf {
        what: What::Length,
        field: LENGTH,
        arrow: LENGTH_ARROW,
        at: SizeAt::Top,
        caption: key!("cam-stock-length"),
        kinds: &[StockKind::Bar],
        least: Least::OverZero,
    },
];

/// The spec of a field of the stock: a length to [`FixedBox::MOST`], from zero or over it.
fn size_spec(least: Least) -> ValueSpec {
    let zero = match least {
        Least::Zero => ZeroRule::Takes,
        Least::OverZero => ZeroRule::Refused,
    };
    ValueSpec {
        quantity: Quantity::Length,
        range: field_range(0.0..=FixedBox::MOST.mm),
        number: NumberKind::Real,
        zero,
    }
}

/// Where the arrow of a field of the stock stands on its box.
#[derive(Clone, Copy)]
enum SizeAt {
    /// On the middle of the face toward +X.
    Right,
    /// On the middle of the face toward +Y.
    Back,
    /// On the top, at the front quarter: clear of the arrow of the top margin.
    Top,
    /// On the middle of the bottom, pointing down.
    Bottom,
}

/// The condition "the parts are picked and the stock is of one of `kinds`".
pub(crate) fn shown_with(filled: &Condition, kinds: &[StockKind]) -> Result<Shown, KitFault> {
    let chosen = kinds.iter().map(|kind| kind.chosen()).collect::<Result<Vec<Condition>, KitFault>>()?;
    Ok(Shown::When(Condition::All(vec![filled.clone(), Condition::Any(chosen)])))
}

/// THE FIELDS OF THE STOCK of the tool and their arrows.
pub(crate) struct StockFields {
    sized: Vec<Sized>,
}

impl StockFields {
    /// The fields.
    ///
    /// # Errors
    ///
    /// A code is no code: a fault of this crate's own data.
    pub(crate) fn new() -> Result<StockFields, KitFault> {
        let sized = SIZED
            .iter()
            .map(|of| Ok(Sized { field: FieldKey::new(of.field)?, arrow: HandleKey::new(of.arrow)?, of }))
            .collect::<Result<Vec<Sized>, KitFault>>()?;
        Ok(StockFields { sized })
    }

    /// The specs of the fields, each at its arrow, shown once `filled` holds and its kind of stock is chosen.
    ///
    /// # Errors
    ///
    /// A code is no code.
    pub(crate) fn fields(&self, filled: &Condition) -> Result<Vec<FieldSpec>, KitFault> {
        self.sized
            .iter()
            .map(|one| {
                Ok(FieldSpec {
                    key: one.field.clone(),
                    caption: builtin(one.of.caption),
                    value: FieldValue::Own(size_spec(one.of.least)),
                    default: FieldDefault::Derived,
                    anchor: FieldAnchor::AtHandle(one.arrow.clone()),
                    naming: Naming::Plain,
                    shown: shown_with(filled, one.of.kinds)?,
                })
            })
            .collect()
    }

    /// The specs of their arrows, each driving its field.
    pub(crate) fn handles(&self) -> impl Iterator<Item = HandleSpec> + '_ {
        self.sized
            .iter()
            .map(|one| HandleSpec::of_command(&one.arrow, HandleKind::Arrow, Drives::Field(one.field.clone())))
    }

    /// The numbers typed or kept in `state`, as a request carries them: a size not typed is the one the parts grown
    /// by the first margins take, which the section works out.
    pub(crate) fn values(&self, state: &ToolState, read: &ToolRead<'_>) -> Vec<FieldSet> {
        let number = |one: &Sized| usual::field_number(state, &one.field, read);
        let set =
            |one: &Sized| number(one).map(|n| FieldSet { field: one.field.clone(), input: ValueInput::Literal(n) });
        self.sized.iter().filter_map(set).collect()
    }

    /// WHERE THE ARROWS OF THE FIELDS OF `kind` STAND on the stock `laid`: each on the face it drives, pointing out.
    pub(crate) fn placed(&self, kind: StockKind, laid: SetupLaid) -> Vec<HandlePlace> {
        let block = laid.block;
        let shown = |one: &&Sized| one.of.kinds.contains(&kind);
        let place = |one: &Sized| {
            let arrow = arrow_at(one.of.at, block);
            HandlePlace {
                handle: one.arrow.clone(),
                at: laid.frame.point(arrow.at),
                dir: laid.frame.rotation.apply_unit(arrow.dir),
                rate: HandleRate::AsDragged,
                item: HandleItem::Whole,
            }
        };
        self.sized.iter().filter(shown).map(place).collect()
    }

    /// THE NUMBERS THE FIELDS OFFER while they are not typed: those the stock `laid` of `setup` measures.
    pub(crate) fn defaults(&self, setup: &Setup, laid: SetupLaid) -> Vec<FieldSet> {
        let size = laid.block.max - laid.block.min;
        let offered = |what: What| -> f64 {
            match what {
                What::BottomMargin => setup.stock.margins().map_or(0.0, |margins| margins.bottom().mm),
                What::SizeX => size.x,
                What::SizeY => size.y,
                What::SizeZ => size.z,
                What::Under => match setup.stock {
                    Stock::Box(fixed) => fixed.parts_at().over_bottom.mm,
                    Stock::AroundParts(_) | Stock::Bar(_) | Stock::Body(_) | Stock::Rest(_) => 0.0,
                },
                What::Diameter => match laid.form {
                    StockForm::Bar(BarAxis::Z) => size.x,
                    StockForm::Bar(BarAxis::X | BarAxis::Y)
                    | StockForm::Block
                    | StockForm::Body(_)
                    | StockForm::Rest(_) => size.z,
                },
                What::Length => match laid.form {
                    StockForm::Bar(BarAxis::X) => size.x,
                    StockForm::Bar(BarAxis::Y) => size.y,
                    StockForm::Bar(BarAxis::Z) | StockForm::Block | StockForm::Body(_) | StockForm::Rest(_) => size.z,
                },
            }
        };
        let set = |one: &Sized| FieldSet { field: one.field.clone(), input: ValueInput::Literal(offered(one.of.what)) };
        self.sized.iter().map(set).collect()
    }

    /// `state` of a setup reopened with the numbers its stock was given kept in their fields: a box of its own by its
    /// sizes, a bar of its own by its diameter and length, the margin under the bottom.
    pub(crate) fn reopened(&self, state: &mut ToolState, setup: &Setup) {
        let kept_number = |what: What| -> Option<f64> {
            let margins = setup.stock.margins();
            match setup.stock {
                Stock::Box(fixed) => match what {
                    What::SizeX => Some(fixed.sizes().x.mm),
                    What::SizeY => Some(fixed.sizes().y.mm),
                    What::SizeZ => Some(fixed.sizes().z.mm),
                    What::Under => Some(fixed.parts_at().over_bottom.mm),
                    What::BottomMargin | What::Diameter | What::Length => None,
                },
                Stock::Bar(bar) => match bar.sizes() {
                    BarSizes::Own(own) => match what {
                        What::Diameter => Some(own.diameter.mm),
                        What::Length => Some(own.length.mm),
                        What::BottomMargin | What::SizeX | What::SizeY | What::SizeZ | What::Under => None,
                    },
                    BarSizes::Around(_) => margin_of(margins, what),
                },
                Stock::AroundParts(_) | Stock::Body(_) | Stock::Rest(_) => margin_of(margins, what),
            }
        };
        for one in &self.sized {
            if let Some(number) = kept_number(one.of.what) {
                state.fields.insert(one.field.clone(), kept(number));
            }
        }
    }
}

/// The margin under the bottom of `margins` for the field of `what` that holds it.
fn margin_of(margins: Option<qymcad_cam::Margins>, what: What) -> Option<f64> {
    match what {
        What::BottomMargin => margins.map(|margins| margins.bottom().mm),
        What::SizeX | What::SizeY | What::SizeZ | What::Under | What::Diameter | What::Length => None,
    }
}

/// Where an arrow stands on a box and which way it points, in the axes of the setup.
struct ArrowAt {
    at: Point3,
    dir: Unit3,
}

/// The arrow standing `at` on the box `block`.
fn arrow_at(at: SizeAt, block: Span3) -> ArrowAt {
    let middle = block.centre();
    match at {
        SizeAt::Right => ArrowAt { at: Point3 { x: block.max.x, ..middle }, dir: Unit3::X },
        SizeAt::Back => ArrowAt { at: Point3 { y: block.max.y, ..middle }, dir: Unit3::Y },
        SizeAt::Top => {
            let y = block.min.y + (block.max.y - block.min.y) * TOP_ARROW_IN;
            ArrowAt { at: Point3 { y, z: block.max.z, ..middle }, dir: Unit3::Z }
        }
        SizeAt::Bottom => ArrowAt { at: Point3 { z: block.min.z, ..middle }, dir: Unit3::Z.reversed() },
    }
}
