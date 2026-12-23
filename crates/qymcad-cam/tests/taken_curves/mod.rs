//! WHAT CURVES WERE TAKEN TOGETHER AND WHAT THEY WERE TAKEN FROM, read by the path of a contour and of a pocket of the
//! part of this test crate: a hole taken with its outline is cut on the other side and first, and curves of a face and
//! of a sketch of the same lines are cut alike.

use qymcad_cam::{
    CamRefusal, ContourRecord, CurvesFrom, CurvesTaken, OperationInput, OperationKind, OperationParts, PathInput,
    PocketRecord, SketchSource, contour_path, operation_path,
};
use qymcad_math::{Bits128, Length, Placement, Point2, tol};
use qymcad_toolpath::RunKind;

use super::{
    AgainstChain, ISLAND, OUTLINE, Square, Within, against, chain, mill, round_the_island, section_placed, setup_of,
    sides, top,
};

/// The cuts of the contour `record` of the part as it stands, each against the outline and the island.
fn cut_against(record: &ContourRecord) -> Vec<CutAgainst> {
    let placed = Placement::IDENTITY;
    let setup = setup_of(placed);
    let section = section_placed(placed);
    let parts = OperationParts::of(&section, &OperationKind::Contour(record.clone()));
    let path = contour_path(PathInput {
        contour: record,
        tool: &mill().with_diameter(Length::mm(1.0)),
        setup,
        parts: &parts,
        turn: qymcad_toolpath::SpindleTurn::Clockwise,
    });
    let runs = path.expect("the contour").drawn(tol::SAG_MIN);
    let cuts = runs.iter().filter(|run| run.kind == RunKind::Cut);
    cuts.flat_map(|run| run.points.iter())
        .map(|p| CutAgainst {
            outline: against(*p, OUTLINE, placed, setup.zero),
            island: against(*p, ISLAND, placed, setup.zero),
        })
        .collect()
}

/// Where a point of a cut stands against the two squares of the top.
struct CutAgainst {
    /// Against the outline.
    outline: AgainstChain,
    /// Against the square inside it.
    island: AgainstChain,
}

/// THE SIDE OF A LOOP IS ITS OWN WITHIN ONE TAKING AND THE ONE ASKED BETWEEN TWO: the outline and the square inside it
/// taken at once are the edges of one plate - outside is outside the outline and inside the hole, the hole cut first;
/// the same two taken apart are two pieces, each cut outside itself, the one standing inside the other first.
#[test]
fn a_loop_inside_another_is_cut_first_on_the_other_side_of_a_hole_and_on_the_side_asked_taken_apart() {
    let fine = mill().with_diameter(Length::mm(1.0));
    let inner = CurvesTaken { runs: vec![sides(ISLAND)], ..chain(top()) };
    let near = |at: &AgainstChain| at.off <= 0.5 + tol::SAG_MAX.mm;
    for wanted in [Within::Inside, Within::Outside] {
        let curves = match wanted {
            Within::Inside => vec![round_the_island()],
            Within::Outside => vec![chain(top()), inner.clone()],
        };
        let cuts = cut_against(&ContourRecord::of(curves, &fine));
        let of_outline: Vec<&CutAgainst> = cuts.iter().filter(|cut| near(&cut.outline)).collect();
        let of_inner: Vec<&CutAgainst> = cuts.iter().filter(|cut| near(&cut.island)).collect();
        assert!(!of_outline.is_empty() && !of_inner.is_empty(), "{wanted:?}: a loop is not cut");
        assert!(of_outline.iter().all(|cut| cut.outline.inside == Within::Outside), "{wanted:?}: the outline");
        assert!(of_inner.iter().all(|cut| cut.island.inside == wanted), "{wanted:?}: the square inside");
        let first = cuts.first().is_some_and(|cut| near(&cut.island));
        assert!(first, "{wanted:?}: the outline is cut before the square inside it");
    }
}

/// WHATEVER IS CUT STILL STANDS IN ITS STOCK: a piece drawn inside the hole of a plate is cut first, then the hole,
/// then the outline, in whatever order the three were taken - the outline cut first lets the plate loose, the hole
/// the piece.
#[test]
fn a_piece_inside_the_hole_of_a_plate_is_cut_before_the_hole_and_the_outline() {
    let fine = mill().with_diameter(Length::mm(1.0));
    let quarter = ISLAND.side / 4.0;
    let low = Point2 { x: ISLAND.low.x + 1.5 * quarter, y: ISLAND.low.y + 1.5 * quarter };
    let piece = Square { low, side: quarter };
    for order in [[OUTLINE, ISLAND, piece], [piece, OUTLINE, ISLAND], [ISLAND, piece, OUTLINE]] {
        let curves = CurvesTaken { runs: order.map(sides).to_vec(), ..chain(top()) };
        let cuts = cut_against(&ContourRecord::of(vec![curves], &fine));
        let near = |at: &AgainstChain| at.off <= 0.5 + tol::SAG_MAX.mm;
        let first = |of: &dyn Fn(&CutAgainst) -> bool| cuts.iter().position(of).expect("every loop is cut");
        let outline = first(&|cut| near(&cut.outline));
        let hole = first(&|cut| near(&cut.island));
        assert!(0 < hole && hole < outline, "{order:?}: the hole is cut at {hole}, the outline at {outline}");
    }
}

/// CURVES OF A FACE AND OF A SKETCH OF THE SAME LINES ARE CUT ALIKE, and those of a sketch outlive the copy: the path
/// of a contour and of a pocket is the same from either, and a part brought in again leaves the sketch's path
/// standing.
#[test]
fn a_path_is_the_same_whether_its_curves_were_taken_from_a_face_or_from_a_sketch() {
    let placed = Placement::IDENTITY;
    let fine = mill().with_diameter(Length::mm(1.0));
    let section = section_placed(placed);
    let source = SketchSource { sketch: ron::from_str("1").expect("an id"), picks: Vec::new(), print: Bits128::of(0) };
    let of_face = round_the_island();
    let of_sketch = CurvesTaken { from: CurvesFrom::Sketch(source), ..of_face.clone() };
    assert_eq!(of_sketch.as_of(7), of_sketch, "curves of a sketch lie on no copy");
    let kinds = |curves: &CurvesTaken| {
        let contour = OperationKind::Contour(ContourRecord::of(vec![curves.clone()], &fine));
        [contour, OperationKind::Pocket(PocketRecord::of(vec![curves.clone()], &fine))]
    };
    let path = |kind: &OperationKind| {
        let parts = OperationParts::of(&section, kind);
        operation_path(
            OperationInput {
                kind,
                tool: &fine,
                setup: setup_of(placed),
                parts: &parts,
                turn: qymcad_toolpath::SpindleTurn::Clockwise,
                found: qymcad_cam::StockFound::AsSetup,
            },
            &|| false,
        )
    };
    for (face, sketch) in kinds(&of_face).iter().zip(&kinds(&of_sketch)) {
        assert!(path(face).is_ok(), "GUARD: {:?}", path(face).err());
        assert_eq!(path(face), path(sketch), "{face:?}");
    }
    for old in kinds(&of_face.as_of(0)) {
        assert_eq!(path(&old).err(), Some(CamRefusal::ChainNotOfCopy), "curves of an earlier copy are cut");
    }
}
