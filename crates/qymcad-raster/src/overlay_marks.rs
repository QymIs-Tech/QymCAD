//! THE OVERLAYS IN THE PICTURE: the one layout of the overlays ([`lay_overlays`]) turned into the raster's primitives
//! in pixels. The one job owned here: a laid mark in logical points -> a primitive of the bands, a caption lettered by
//! the interface, and the marks a body may hide kept apart from those drawn over everything.

use std::sync::Arc;

use qymcad_view::ScreenPoint;

use crate::grid::PixelGrid;
use crate::ink::Ink;
use crate::marks::{Corner, DashRun, DiscFill, DiscMark, LettersMark, LineMark, LinePoint, Mark, ScreenTri};
use crate::{
    DiscShape, FrameInput, LaidMark, LayAsk, LetterAsk, Lettered, MarkDash, MarkPoint, MarksAsked, OverDepth,
    lay_overlays,
};

/// The primitives of the overlays of a frame, in the order of the list within each depth.
#[derive(Debug, Default)]
pub(crate) struct PixelMarks {
    /// The marks a body standing in front hides: drawn with the scene, before the ghosts' pane.
    pub(crate) hidden: Vec<Mark>,
    /// The marks over everything: drawn last.
    pub(crate) on_top: Vec<Mark>,
    /// How many overlays laid something.
    pub(crate) drawn: u32,
}

/// THE MARKS OF THE OVERLAYS of `input` over pixels laid by `grid`.
pub(crate) fn overlay_marks(input: &FrameInput<'_>, grid: PixelGrid) -> PixelMarks {
    let camera = input.camera;
    let ask = LayAsk {
        overlays: input.overlays,
        scene: input.scene,
        camera,
        palette: input.palette,
        px_per_point: grid.mean(),
        marks: MarksAsked::All,
    };
    let laid = lay_overlays(&ask);
    let pixel = |p: ScreenPoint| grid.pixel(camera, p);
    let scale = grid.mean();
    let mut out = PixelMarks { drawn: laid.drawn, ..PixelMarks::default() };
    for mark in &laid.marks {
        let made = match mark {
            LaidMark::Line(line) => {
                let end = |p: MarkPoint| {
                    let at = pixel(p.at);
                    LinePoint { x: at.x, y: at.y, z: p.depth }
                };
                let dash = match line.dash {
                    MarkDash::Solid => DashRun::Solid,
                    MarkDash::Dashed { length, start } => {
                        DashRun::Dashed { length: length * scale, start: start * scale }
                    }
                };
                Some(Mark::Line(LineMark {
                    from: end(line.from),
                    to: end(line.to),
                    ink: Ink::covering(line.colour, line.cover),
                    width: line.width * scale,
                    depth: line.depth,
                    dash,
                }))
            }
            LaidMark::Fill(fill) => {
                let ink = Ink::covering(fill.colour, fill.cover);
                let corner = |p: MarkPoint| {
                    let at = pixel(p.at);
                    Corner { x: at.x, y: at.y, z: p.depth, ink }
                };
                Some(Mark::Fill { tri: ScreenTri { corners: fill.corners.map(corner) }, depth: fill.depth })
            }
            LaidMark::Disc(disc) => {
                let at = pixel(disc.centre);
                let fill = match disc.shape {
                    DiscShape::Filled => DiscFill::Whole,
                    DiscShape::Ring { width } => DiscFill::Ring { width: width * scale },
                };
                let radius = disc.radius * scale;
                Some(Mark::Disc(DiscMark { x: at.x, y: at.y, radius, fill, ink: Ink::opaque(disc.colour) }))
            }
            LaidMark::Text(text) => {
                let ask =
                    LetterAsk { phrase: &text.phrase, lettered: text.lettered, role: text.role, px_per_point: scale };
                input.letters.letter(&ask).map(|letters| {
                    let centre = pixel(text.centre);
                    let size = letters.size();
                    let (left, top) = match text.lettered {
                        Lettered::Caption { .. } => {
                            (centre.x - 0.5 * f64::from(size.width), centre.y - 0.5 * f64::from(size.height))
                        }
                        Lettered::Words | Lettered::Number => (centre.x, centre.y - f64::from(size.height)),
                    };
                    let whole = |v: f64| {
                        i32::try_from(qymcad_value::grid_cell(v.round(), qymcad_value::CellSide::UNIT).unwrap_or(0))
                            .unwrap_or(0)
                    };
                    Mark::Letters(LettersMark {
                        left: whole(left),
                        top: whole(top),
                        letters: Arc::new(letters),
                        ink: Ink::opaque(text.colour),
                    })
                })
            }
        };
        if let Some(made) = made {
            match mark.depth() {
                OverDepth::Hidden => out.hidden.push(made),
                OverDepth::OnTop => out.on_top.push(made),
            }
        }
    }
    out
}
