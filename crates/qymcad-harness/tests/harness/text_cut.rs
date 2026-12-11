//! A CUT THROUGH A TEXT OF A VARIABLE FONT TAKES EXACTLY ITS LETTERS: the private sample `fonts_extrude_bug.qcad` holds
//! a block and a cut through the text "123 -+" written in a variable font, whose glyphs keep their strokes one over the
//! other (the two bars of the "+", the four strokes of the "1"). Opened, the document rebuilds every node, and the cut
//! takes out of the block the area the letters cover - the strokes of each joined, as the font fills them - times its
//! depth in the block, no more and no less. Reported behaviour: the cut took some strokes and not others and broke the
//! body.

use qymcad_curve2::boolean2::{Op, Operands, apply};
use qymcad_curve2::text::{TextPlace, placed_loop};
use qymcad_curve2::{Contour, TaggedEdge};
use qymcad_doc::{Combine, FeatureKind, ValueInput};
use qymcad_rebuild::{BodyKey, NodeOutcome};

use crate::start;

/// How far the volume taken may stand from the letters' area times the depth: a hundredth of it, the display meshes
/// the volumes are read off laying a curve as chords.
const VOLUME_SHARE: f64 = 0.01;

/// The area the text covers, each character's loops joined as the font fills them; the loops of a character that
/// do not cross another (a counter) are left to the union, which a text of "123 -+" holds none of.
fn letters_area(text: &qymcad_doc::TextRec) -> f64 {
    let ValueInput::Literal(height) = *text.height.input() else { panic!("GUARD: the height of the text is a number") };
    let place = TextPlace { height: qymcad_math::Length::mm(height), turn: text.turn, at: text.at };
    let characters: std::collections::BTreeSet<u32> = text.outlines.iter().map(|outline| outline.character).collect();
    let mut area = 0.0;
    for character in characters {
        let loops: Vec<Contour<()>> = text
            .outlines
            .iter()
            .filter(|outline| outline.character == character)
            .filter_map(|outline| {
                let edges = placed_loop(&outline.curves, place).into_iter().map(|curve| TaggedEdge { curve, tag: () });
                Contour::new(edges.collect()).ok()
            })
            .collect();
        area += apply(Operands { first: &loops, second: &[] }, Op::Union).iter().map(Contour::signed_area).sum::<f64>();
    }
    area
}

#[test]
fn a_cut_through_a_text_of_a_variable_font_takes_exactly_its_letters() {
    let Some(path) = crate::private_samples::sample("fonts_extrude_bug.qcad") else { return };
    let mut driver = start("text-cut-variable-font");
    driver.open(&path).expect("the sample opens");
    driver.settle().expect("the rebuild lands");
    let seen = driver
        .harness()
        .read(|read| {
            let doc = read.doc();
            let derived = read.derived();
            let failed: Vec<String> = derived
                .nodes()
                .iter()
                .filter(|(_, made)| !matches!(made.outcome, NodeOutcome::Built))
                .map(|(node, made)| format!("{node:?}: {:?}", made.outcome))
                .collect();
            let prisms: Vec<_> =
                doc.timeline().in_order().filter(|n| matches!(n.kind, FeatureKind::Prism(_))).collect();
            let of = |cut: bool| {
                prisms
                    .iter()
                    .find(|n| matches!(&n.kind, FeatureKind::Prism(p) if matches!(p.combine, Combine::Cut(_)) == cut))
            };
            let volume = |node: Option<&&qymcad_doc::Node>| {
                node.and_then(|n| derived.body(BodyKey::own(n.id))).map(|body| body.built.mesh().volume())
            };
            let block = of(false).and_then(|n| derived.body(BodyKey::own(n.id))).and_then(|body| {
                match body.built.mesh().bounds() {
                    qymcad_math::Box3::Spanned(span) => Some(span),
                    qymcad_math::Box3::Empty => None,
                }
            });
            let area: f64 = doc.sketches().iter().flat_map(|s| s.texts.iter()).map(letters_area).sum();
            Seen { failed, before: volume(of(false)), after: volume(of(true)), block, area }
        })
        .expect("the program runs");
    driver.quit();
    assert!(seen.failed.is_empty(), "every node is built: {:?}", seen.failed);
    let before = seen.before.expect("GUARD: the block is built");
    let after = seen.after.expect("GUARD: the cut is built");
    let block = seen.block.expect("GUARD: the block has a box");
    let depth = (block.max.z - block.min.z).min(CUT_DEPTH);
    let wanted = seen.area * depth;
    let taken = before - after;
    assert!(
        (taken - wanted).abs() <= VOLUME_SHARE * wanted,
        "the cut took {taken:.1} mm^3, the letters cover {:.1} mm^2 over {depth} mm: {wanted:.1} mm^3",
        seen.area
    );
}

/// How deep the cut of the sample reaches: 10 mm, as its record says.
const CUT_DEPTH: f64 = 10.0;

/// What the document came to.
struct Seen {
    failed: Vec<String>,
    before: Option<f64>,
    after: Option<f64>,
    block: Option<qymcad_math::Span3>,
    area: f64,
}
