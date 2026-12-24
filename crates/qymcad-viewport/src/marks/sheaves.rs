//! THE MARKS OF THE SKETCHES IN SHEAVES: the lines, the centre lines and the middles of a few curves, the dots of a few
//! points, each a display list of its own, taken from the laying before while what they were laid from stands. The one
//! job owned here: which marks of a sketch a frame lays again.
//!
//! A drag that writes its frames makes a scene of every one of them, and all but a few of its curves are the curves of
//! the frame before. Laid in one list, a drawing of 3 236 curves and 4 593 points was laid whole, and written whole to
//! the card, for one point led.

use std::sync::Arc;

use qymcad_curve2::Map2;
use qymcad_math::work::{WorkKind, did};
use qymcad_math::{Frame3, Length};
use qymcad_raster::OverlayList;
use qymcad_scene::{SceneCurve, SceneSketch, SceneText};

use super::at_rest::{MiddleLook, PointMark, middle_look, middle_mark, point_mark};
use super::{CurvesOf, LineLook, Marking, PointsDrawn, RestOf, centre_lines, curve_look, letter_line, on_sheet};

/// How many curves or points one sheaf holds: a drawing of 3 236 curves is 51 lists of lines, few for a card to draw
/// one after another, and a curve led lays 64 again.
const SHEAF: usize = 64;

/// THE SHEAVES OF THE LAYING BEFORE, held by who lays the marks of the scene frame after frame
/// ([`super::SceneMarks::lay`]).
#[derive(Debug, Default)]
pub struct KeptSheaves {
    pub(super) sketches: KeptOf,
    pub(super) open: KeptOf,
    pub(super) carried: KeptOf,
}

/// The sheaves of one of the lists of the scene, in the order they were laid.
#[derive(Debug, Default)]
pub(super) struct KeptOf {
    curves: Vec<CurveSheaf>,
    points: Vec<PointSheaf>,
    texts: Vec<TextSheaf>,
}

/// The marks of a few curves and what they were laid from.
#[derive(Clone, Debug)]
struct CurveSheaf {
    frame: Frame3,
    sag: Length,
    curves: Vec<SceneCurve>,
    looks: Vec<CurveLook>,
    lines: Arc<OverlayList>,
    /// The lines through the centres; `None` where they are not laid with the curves ([`Marking::lays_centres`]).
    centres: Option<Arc<OverlayList>>,
    middles: Arc<OverlayList>,
}

/// How one curve is drawn: its line, and the dot at the middle of an arc of the sketch open, in the colour of how
/// defined it is.
#[derive(Clone, Copy, Debug, PartialEq)]
struct CurveLook {
    line: LineLook,
    middle: MiddleLook,
}

/// The marks of a few points and what they were laid from: a point not drawn has none.
#[derive(Clone, Debug)]
struct PointSheaf {
    of: Vec<Option<PointMark>>,
    marks: Arc<OverlayList>,
}

/// The outlines of the letters of a sketch and what they were laid from.
#[derive(Clone, Debug)]
struct TextSheaf {
    frame: Frame3,
    sag: Length,
    texts: Vec<SceneText>,
    looks: Vec<LineLook>,
    marks: Arc<OverlayList>,
}

/// The lists of the marks of some curves, one list of each kind for every sheaf.
pub(super) struct CurveLists {
    pub(super) lines: Vec<Arc<OverlayList>>,
    pub(super) centres: Vec<Arc<OverlayList>>,
    pub(super) middles: Vec<Arc<OverlayList>>,
}

/// The lists of a laying, taken from the laying before where they stand.
pub(super) struct Sheaves<'k> {
    kept: &'k mut KeptOf,
    /// The sheaves of the laying before not yet passed.
    before: KeptOf,
    laid: Vec<Arc<OverlayList>>,
}

impl<'k> Sheaves<'k> {
    /// A laying over the sheaves `kept` of the one before.
    pub(super) fn over(kept: &'k mut KeptOf) -> Sheaves<'k> {
        let mut before = std::mem::take(kept);
        // taken one after another from the end: the first sheaf laid is the first asked
        before.curves.reverse();
        before.points.reverse();
        before.texts.reverse();
        Sheaves { kept, before, laid: Vec::new() }
    }

    /// `lists` drawn after those before; an empty one is left out.
    pub(super) fn push(&mut self, lists: impl IntoIterator<Item = Arc<OverlayList>>) {
        self.laid.extend(lists.into_iter().filter(|list| !list.items.is_empty()));
    }

    /// The lists laid, in the order they are drawn.
    pub(super) fn laid(self) -> Vec<Arc<OverlayList>> {
        self.laid
    }

    /// The marks of `curves` of `sketch`: the sheaves in their order, each as it was laid before while its curves and
    /// their looks stand.
    pub(super) fn of_curves(
        &mut self,
        sketch: &SceneSketch,
        curves: &[&SceneCurve],
        marking: &Marking<'_>,
    ) -> CurveLists {
        let mut lists = CurveLists { lines: Vec::new(), centres: Vec::new(), middles: Vec::new() };
        for some in curves.chunks(SHEAF) {
            let looks: Vec<CurveLook> = some.iter().map(|curve| look_of(sketch, curve, marking)).collect();
            let stands = self.before.curves.pop().filter(|was| {
                was.frame == sketch.frame
                    && was.sag == marking.sag
                    && was.centres.is_some() == marking.lays_centres()
                    && was.looks == looks
                    && was.curves.iter().eq(some.iter().copied())
            });
            let sheaf = stands.unwrap_or_else(|| CurveSheaf::lay(CurvesOf { sketch, curves: some }, looks, marking));
            lists.lines.push(Arc::clone(&sheaf.lines));
            lists.centres.extend(sheaf.centres.clone());
            lists.middles.push(Arc::clone(&sheaf.middles));
            self.kept.curves.push(sheaf);
        }
        lists
    }

    /// The marks of the points of `sketch` at rest, as [`Sheaves::of_curves`] answers those of its curves.
    pub(super) fn of_points(&mut self, sketch: &SceneSketch, marking: &Marking<'_>) -> Vec<Arc<OverlayList>> {
        let mut lists = Vec::new();
        for some in sketch.points.chunks(SHEAF) {
            let of: Vec<Option<PointMark>> = some.iter().map(|point| point_mark(sketch, point, marking)).collect();
            let stands = self.before.points.pop().filter(|was| was.of == of);
            let sheaf = stands.unwrap_or_else(|| {
                let items = of.iter().flatten().map(|mark| mark.overlay()).collect();
                PointSheaf { of, marks: Arc::new(OverlayList { items }) }
            });
            lists.push(Arc::clone(&sheaf.marks));
            self.kept.points.push(sheaf);
        }
        lists
    }

    /// The outlines of the letters of the texts of `sketch`, as they were laid before while they stand.
    pub(super) fn of_texts(&mut self, sketch: &SceneSketch, marking: &Marking<'_>) -> Arc<OverlayList> {
        let rest = RestOf::view(marking.view).letters;
        let looks: Vec<LineLook> =
            sketch.texts.iter().map(|text| letter_line(text.usage, sketch.look.paint, rest)).collect();
        let stands = self.before.texts.pop().filter(|was| {
            was.frame == sketch.frame && was.sag == marking.sag && was.looks == looks && was.texts == sketch.texts
        });
        let sheaf = stands.unwrap_or_else(|| {
            let outlines = sketch.texts.iter().zip(&looks).flat_map(|(text, look)| {
                text.outlines
                    .iter()
                    .map(|outline| on_sheet(sketch, &outline.polyline(marking.sag), look.role, look.stroke))
            });
            let marks = Arc::new(OverlayList { items: outlines.collect() });
            TextSheaf { frame: sketch.frame, sag: marking.sag, texts: sketch.texts.clone(), looks, marks }
        });
        let marks = Arc::clone(&sheaf.marks);
        self.kept.texts.push(sheaf);
        marks
    }
}

/// How `curve` of `sketch` is drawn at rest.
fn look_of(sketch: &SceneSketch, curve: &SceneCurve, marking: &Marking<'_>) -> CurveLook {
    let middle = match marking.drawn {
        PointsDrawn::Drawn => middle_look(curve, marking),
        PointsDrawn::Hidden => MiddleLook::NotDrawn,
    };
    CurveLook { line: curve_look(sketch, curve, marking), middle }
}

impl CurveSheaf {
    /// The marks of `of`, each curve drawn as `looks` has it.
    fn lay(of: CurvesOf<'_>, looks: Vec<CurveLook>, marking: &Marking<'_>) -> CurveSheaf {
        let CurvesOf { sketch, curves } = of;
        did(WorkKind::CurveDrawn, curves.len());
        let mut lines = OverlayList::new();
        let mut middles = OverlayList::new();
        for (curve, look) in curves.iter().zip(&looks) {
            let LineLook { role, stroke } = look.line;
            lines.items.push(on_sheet(sketch, &curve.curve.polyline(marking.sag), role, stroke));
            middles.items.extend(middle_mark(sketch, curve, look.middle));
        }
        let centres = marking.lays_centres().then(|| {
            let mut centres = OverlayList::new();
            centre_lines(of, Map2::IDENTITY, &mut centres);
            Arc::new(centres)
        });
        CurveSheaf {
            frame: sketch.frame,
            sag: marking.sag,
            curves: curves.iter().map(|curve| (*curve).clone()).collect(),
            looks,
            lines: Arc::new(lines),
            centres,
            middles: Arc::new(middles),
        }
    }
}
