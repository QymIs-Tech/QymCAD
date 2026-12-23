//! The stock round what a contour cuts outside: its outline from above, the passes aside that take it off, and the thin
//! walls left of it where a contour is cut one kerf wide. The one job owned here: how far the stock stands round the
//! outlines of a contour.

use qymcad_curve2::{Closure, Contour};
use qymcad_math::{Angle, Box2, Length, Point2, Span2, Vec2, tol};
use qymcad_toolpath::{Aside, InputRefusal, Side, StockOutline};

use crate::path::{SidesAsked, contour_laid};
use crate::{BarAxis, CamRefusal, CamTool, ContourRecord, OperationInput, OperationKind, SetupLaid, StockForm};

/// How many places of the edge of a stock are asked how far they stand from the outlines cut: of a bar 100 mm across
/// one every 0.6 mm, of a sheet 1000 mm long one every 8.
const PLACES: u16 = 512;

/// The outline from above of the stock of `setup`, in the plane of the cut: the circle of a bar standing up, else the
/// box of the stock - of a body and of a rest what holds them, as no more of them is known here.
fn outline_of(setup: SetupLaid) -> StockOutline {
    match setup.form {
        StockForm::Bar(BarAxis::Z) => StockOutline::Round {
            centre: setup.block.centre().flat(),
            radius: Length::mm(BarAxis::Z.size_in(setup.block).diameter.mm / 2.0),
        },
        StockForm::Bar(BarAxis::X | BarAxis::Y) | StockForm::Block | StockForm::Body(_) | StockForm::Rest(_) => {
            StockOutline::Square(Span2 { min: setup.block.min.flat(), max: setup.block.max.flat() })
        }
    }
}

/// The passes aside of `contour` cut with `tool` in `setup`; `None` for a contour cut along its walls alone.
///
/// # Errors
///
/// The refusal of the cutter and of the stepover.
pub(crate) fn passes_of(
    contour: &ContourRecord,
    tool: &CamTool,
    setup: SetupLaid,
) -> Result<Option<Aside>, InputRefusal> {
    let stepover = contour.stepover_aside(tool.mill()?)?;
    Ok(stepover.map(|stepover| Aside { stock: outline_of(setup), stepover }))
}

/// HOW THICK THE THIN WALLS ARE THAT A CONTOUR CUT ONE KERF WIDE LEAVES OF ITS STOCK: where the kerf breaks through
/// the edge of the stock, what is left between two such places tapers to nothing, and stands loose, thinner than the
/// cutter is wide. The thickness of the thickest; `None` where the kerf stays in the stock all round, clears it all
/// round or leaves pieces as thick as the cutter, for a contour with passes aside, and for any other operation. The
/// stock is read where its outline from above is its own: of a block and of a bar.
///
/// # Errors
///
/// The refusal of the curves laid in their setup and of the values of the record.
pub fn thin_walls_left(input: OperationInput<'_>) -> Result<Option<Length>, CamRefusal> {
    let OperationInput { kind, tool, setup, parts, .. } = input;
    let OperationKind::Contour(contour) = kind else { return Ok(None) };
    match setup.form {
        StockForm::Block | StockForm::Bar(_) if contour.aside.is_none() => {}
        StockForm::Block | StockForm::Bar(_) | StockForm::Body(_) | StockForm::Rest(_) => return Ok(None),
    }
    let mill = tool.mill().map_err(|value| CamRefusal::Value { value })?;
    let wide = mill.diameter().length().mm;
    let kerf = wide + contour.stock_to_leave.mm + contour.finish.map_or(0.0, |finish| finish.mm);
    let laid = contour_laid(SidesAsked { curves: &contour.curves, side: contour.side }, setup, parts)?;
    let round = |one: &Contour<u32>| one.closure() == Closure::Closed;
    let outside = laid.chains.iter().filter(|one| one.side == Side::Outside && round(&one.chain));
    let outside: Vec<&Contour<u32>> = outside.map(|one| &one.chain).collect();
    let stock = outline_of(setup);
    if !outside.iter().any(|one| breaks_out(one, kerf, stock)) {
        return Ok(None);
    }
    let left = edge_of(stock).into_iter().filter_map(|p| {
        let off = outside.iter().filter_map(|one| one.distance_to(p)).reduce(f64::min)?;
        Some(off - kerf)
    });
    let left: Vec<f64> = left.collect();
    let breaks = left.iter().any(|thick| *thick <= 0.0);
    let thickest = left.into_iter().fold(0.0, f64::max);
    Ok((breaks && thickest > tol::HELD.mm && thickest < wide).then_some(Length::mm(thickest)))
}

/// Whether the kerf `kerf` wide round `outline` may reach past the edge of `stock`: the box of the outline alone, asked
/// before every place of the edge is.
fn breaks_out(outline: &Contour<u32>, kerf: f64, stock: StockOutline) -> bool {
    let Box2::Spanned(Span2 { min, max }) = outline.bounds() else { return false };
    match stock {
        StockOutline::Square(edge) => {
            min.x - kerf <= edge.min.x
                || min.y - kerf <= edge.min.y
                || max.x + kerf >= edge.max.x
                || max.y + kerf >= edge.max.y
        }
        StockOutline::Round { centre, radius } => {
            let across = (centre.x - min.x).max(max.x - centre.x);
            let along = (centre.y - min.y).max(max.y - centre.y);
            across.hypot(along) + kerf >= radius.mm
        }
    }
}

/// The places of the edge of `stock` asked, evenly round it.
fn edge_of(stock: StockOutline) -> Vec<Point2> {
    match stock {
        StockOutline::Round { centre, radius } => (0..PLACES)
            .map(|place| {
                let at = Angle::radians(std::f64::consts::TAU * f64::from(place) / f64::from(PLACES));
                centre + Vec2 { x: radius.mm * at.cos(), y: radius.mm * at.sin() }
            })
            .collect(),
        StockOutline::Square(Span2 { min, max }) => {
            let corners = [min, Point2 { x: max.x, y: min.y }, max, Point2 { x: min.x, y: max.y }];
            let sides = corners.iter().zip(corners.iter().cycle().skip(1));
            let a_side = PLACES / 4;
            sides
                .flat_map(|(from, to)| {
                    (0..a_side).map(move |place| from.lerp(*to, f64::from(place) / f64::from(a_side)))
                })
                .collect()
        }
    }
}
