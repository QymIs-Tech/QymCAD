//! The marks lit over the scene: what the pointer is over and what is picked, drawn in the colours of their lighting.

use std::collections::HashSet;

use qymcad_scene::SketchPointRole;

use super::{
    AXIS_REACH_MM, Anchor, AnyId, Arc, AxisRef, CONTOUR_HOVER_LINE, Cover, Dash, DatumShape, EdgeKey, EntityRec,
    EntityUse, GlyphPiece, GlyphShape, HOVERED_SKETCH_LINE, HitShape, Id, ItemRef, LIT_DOT, LIT_LINE, LineLook,
    OverDepth, Overlay, OverlayList, OverlayRole, PlaneRef, Point2, Point3, SELECTED_AXIS_LINE, SELECTED_SKETCH_LINE,
    Scene, SceneSketch, ScreenPoint, ScreenVec, SheetAxis, SketchHit, SketchPointRec, Space, Stroke, SubRef, VeilLook,
    closed_outline, dot, lit_plane, on_sheet, plane_sheet, sketch_stroke, snap, square,
};

/// What lights, and in what meaning.
pub(super) struct Lit<'a> {
    pub(super) scene: &'a Scene,
    pub(super) role: OverlayRole,
    /// The sag the curves are drawn with, as the view draws them.
    pub(super) sag: qymcad_math::Length,
}

impl Lit<'_> {
    pub(super) fn line(&self, points: Vec<Point3>) -> Overlay {
        Overlay::Lines {
            space: Space::World,
            points: points.into(),
            role: self.role,
            stroke: Stroke { width: LIT_LINE, dash: Dash::Solid, depth: OverDepth::OnTop },
        }
    }

    pub(super) fn faces(&self, item: ItemRef, face: SubRef) -> Option<Overlay> {
        self.faces_named(item, &[face.name()])
    }

    pub(super) fn faces_named(&self, item: ItemRef, names: &[qymcad_doc::NameId]) -> Option<Overlay> {
        self.scene.item(item)?;
        Some(Overlay::Faces { item, faces: names.to_vec(), role: self.role, cover: Cover::Tinted })
    }

    pub(super) fn body(&self, item: ItemRef) -> Option<Overlay> {
        let shown = self.scene.item_drawn_for(item)?;
        let faces = shown.built().faces().iter().map(|f| f.name).collect();
        Some(Overlay::Faces { item: shown.item(), faces, role: self.role, cover: Cover::Tinted })
    }

    pub(super) fn edge(&self, item: ItemRef, edge: SubRef) -> Option<Overlay> {
        self.edge_named(item, edge.name())
    }

    pub(super) fn edge_named(&self, item: ItemRef, name: qymcad_doc::NameId) -> Option<Overlay> {
        let shown = self.scene.edge(EdgeKey { item, name })?;
        Some(self.line(shown.points().to_vec()))
    }

    pub(super) fn vertex(&self, item: ItemRef, vertex: SubRef) -> Option<Overlay> {
        let shown = self.scene.item(item)?;
        let at = shown.vertices().find(|v| v.name == vertex.name())?.at;
        Some(dot(at, self.role, LIT_DOT))
    }

    pub(super) fn datum(&self, item: ItemRef) -> Option<Overlay> {
        let datum = self.scene.datums().iter().find(|d| d.item == item)?;
        Some(match datum.shape {
            DatumShape::Square(drawn) => square(&drawn, self.role, LIT_LINE),
            DatumShape::Piece(piece) => self.line(vec![piece.from, piece.to]),
            DatumShape::Dot(at) => dot(at, self.role, LIT_DOT),
        })
    }

    /// A datum plane selected, by its row of the tree or in the view, or held by a tool as its record: filled over the
    /// bodies in the colour of a plane with its outline in the colour of the selection, so it is found inside a body at
    /// a glance and reads apart from a sketch selected, which is lines alone, and from a face selected, whose fill is
    /// of the selection.
    pub(super) fn plane_selected(&self, plane: Id<qymcad_doc::PlaneRec>) -> Vec<Overlay> {
        let Some(drawn) = self.datum_square(plane) else { return Vec::new() };
        let look = VeilLook {
            fill: OverlayRole::PlaneFill,
            cover: Cover::Plane,
            outline: self.role,
            width: SELECTED_SKETCH_LINE,
        };
        plane_sheet(drawn.corners(), look)
    }

    /// A plane under the pointer of a pick, filled as [`lit_plane`] lays it.
    pub(super) fn plane(&self, plane: PlaneRef) -> Vec<Overlay> {
        match plane {
            PlaneRef::Base(base) => self
                .scene
                .base_planes()
                .iter()
                .find(|p| p.plane == base)
                .map(|shown| lit_plane(&shown.square, self.role))
                .unwrap_or_default(),
            PlaneRef::Datum(id) => self.datum_square(id).map(|drawn| lit_plane(&drawn, self.role)).unwrap_or_default(),
        }
    }

    /// The square the datum plane `plane` is drawn as; `None` for one not shown.
    fn datum_square(&self, plane: Id<qymcad_doc::PlaneRec>) -> Option<super::DrawnSquare> {
        let item = ItemRef::Record(AnyId::Plane(plane));
        match self.scene.datums().iter().find(|d| d.item == item)?.shape {
            DatumShape::Square(drawn) => Some(drawn),
            DatumShape::Piece(_) | DatumShape::Dot(_) => None,
        }
    }

    pub(super) fn axis(&self, axis: AxisRef) -> Option<Overlay> {
        match axis {
            AxisRef::Datum(id) => self.datum(ItemRef::Record(AnyId::Axis(id))),
            AxisRef::Edge(sub) => self.edge(sub.of().item(), sub),
            AxisRef::FaceAxis(sub) => self.faces(sub.of().item(), sub),
        }
    }

    /// Every line of `sketch` - its curves, construction dashed, and the letters of its texts, solid as they are drawn
    /// at rest ([`letter_line`]) - in this meaning at the width of a sketch under the pointer, over everything.
    pub(super) fn whole_sketch(&self, sketch: &SceneSketch, list: &mut OverlayList) {
        let stroke = |usage: EntityUse| Stroke {
            width: HOVERED_SKETCH_LINE,
            dash: match usage {
                EntityUse::Geometry => Dash::Solid,
                EntityUse::Construction => Dash::Dashed { length: qymcad_raster::CONSTRUCTION_DASH },
            },
            depth: OverDepth::OnTop,
        };
        for curve in &sketch.curves {
            list.items.push(on_sheet(sketch, &curve.curve.polyline(self.sag), self.role, stroke(curve.usage)));
        }
        let letters = sketch_stroke(HOVERED_SKETCH_LINE);
        for text in &sketch.texts {
            for outline in &text.outlines {
                list.items.push(on_sheet(sketch, &outline.polyline(self.sag), self.role, letters));
            }
        }
    }

    /// An axis of a sheet held in the selection as the guide of its frame: the line of the axis across the view, in the
    /// meaning lit, bolder than the axis at rest.
    pub(super) fn axis_of_guide(&self, guide: Id<SketchPointRec>) -> Option<Overlay> {
        self.scene.sketches().iter().find_map(|sketch| {
            let axis = if sketch.guides.x == guide {
                SheetAxis::X
            } else if sketch.guides.y == guide {
                SheetAxis::Y
            } else {
                return None;
            };
            Some(self.axis_line(sketch, axis, SELECTED_AXIS_LINE))
        })
    }

    /// The line of an axis of a sheet across the view, `width` wide, in the meaning lit.
    pub(super) fn axis_line(&self, sketch: &SceneSketch, axis: SheetAxis, width: f64) -> Overlay {
        let way = match axis {
            SheetAxis::X => Point2 { x: AXIS_REACH_MM, y: 0.0 },
            SheetAxis::Y => Point2 { x: 0.0, y: AXIS_REACH_MM },
        };
        let stroke = Stroke { width, dash: Dash::Solid, depth: OverDepth::OnTop };
        on_sheet(sketch, &[Point2 { x: -way.x, y: -way.y }, way], self.role, stroke)
    }

    /// THE POINTS A LIT CURVE STANDS ON (its ends, centre, middle), dotted in the meaning of the light: a curve under
    /// the pointer or selected shows its points whatever hides them at rest. A point of `dotted` is dotted already and
    /// is left out; the ones dotted are put into it.
    pub(super) fn curve_points(
        &self,
        sketch: &SceneSketch,
        curve: Id<EntityRec>,
        dotted: &mut HashSet<Id<SketchPointRec>>,
    ) -> Vec<Overlay> {
        let Some(shown) = sketch.curve(curve) else { return Vec::new() };
        shown
            .points
            .iter()
            .filter_map(|id| sketch.point(*id))
            .filter(|point| point.role == SketchPointRole::Drawn && dotted.insert(point.id))
            .map(|point| dot(sketch.lift(point.at), self.role, LIT_DOT))
            .collect()
    }

    pub(super) fn sketch(&self, sketch: &SceneSketch, hit: SketchHit) -> Option<Overlay> {
        let lit_line = Stroke { width: LIT_LINE, dash: Dash::Solid, depth: OverDepth::OnTop };
        match hit {
            SketchHit::Point(id) => {
                let point = sketch.point(id)?;
                Some(dot(sketch.lift(point.at), self.role, LIT_DOT))
            }
            SketchHit::Curve { curve, .. } | SketchHit::SizeCaption(curve) => {
                let shown = sketch.curve(curve)?;
                Some(on_sheet(sketch, &shown.curve.polyline(self.sag), self.role, lit_line))
            }
            SketchHit::Midpoint { at, .. } => Some(snap::middle_mark(sketch.lift(at))),
            SketchHit::Quadrant { at, .. } | SketchHit::Crossing { at, .. } | SketchHit::GridNode { at } => {
                Some(dot(sketch.lift(at), self.role, LIT_DOT))
            }
            SketchHit::Text(id) => {
                let text = sketch.texts.iter().find(|t| t.id == id)?;
                let corners = text.bounds.corners();
                let round: Vec<Point2> = corners.iter().chain(corners.first()).copied().collect();
                Some(on_sheet(sketch, &round, self.role, lit_line))
            }
            SketchHit::Note(_) | SketchHit::Dimension(_) | SketchHit::Badge(_) | SketchHit::Handle { .. } => None,
            // an axis under the pointer lights along its line, as a curve does. Reported behaviour: the axes did not
            // light on hover
            SketchHit::Axis(axis) => Some(self.axis_line(sketch, axis, LIT_LINE)),
        }
    }

    /// A contour lit: under the pointer in the colour of a contour hovered, selected in the colour of a sketch
    /// selected, each a little bolder than a line at rest; in any other meaning in that meaning at the width of what
    /// lights. The profile a command picked is the command's own input and is drawn by it.
    pub(super) fn contour(&self, sketch: &SceneSketch, contour: Id<qymcad_doc::ContourRec>) -> Option<Overlay> {
        let shown = sketch.contours.iter().find(|c| c.id == contour)?;
        let lit = |role: OverlayRole, width: f64| LineLook {
            role,
            stroke: Stroke { width, dash: Dash::Solid, depth: OverDepth::OnTop },
        };
        let look = if self.role == OverlayRole::Highlight {
            lit(OverlayRole::ContourHover, CONTOUR_HOVER_LINE)
        } else if self.role == OverlayRole::Selected {
            lit(OverlayRole::SketchSelected, SELECTED_SKETCH_LINE)
        } else {
            lit(self.role, LIT_LINE)
        };
        Some(on_sheet(sketch, &closed_outline(shown, self.sag), look.role, look.stroke))
    }

    /// A WHOLE SKETCH LIT: every curve it shows, as each curve of it is lit when selected ([`Lit::record`]) - a
    /// sketch selected by its row of the tree, or taken by a tool.
    pub(super) fn sketch_whole(&self, sketch: Id<qymcad_doc::SketchRec>) -> Vec<Overlay> {
        self.scene
            .sketches()
            .iter()
            .filter(|shown| shown.sketch == sketch)
            .flat_map(|shown| shown.curves.iter().filter_map(|curve| self.record(AnyId::Entity(curve.entity))))
            .collect()
    }

    pub(super) fn record(&self, id: AnyId) -> Option<Overlay> {
        // a point, a curve and a text light in the sketch that shows them alone
        let in_sketch = |hit: SketchHit| self.scene.sketches().iter().find_map(|s| self.sketch(s, hit));
        match id {
            AnyId::Axis(_) | AnyId::Point(_) => self.datum(ItemRef::Record(id)),
            AnyId::SketchPoint(p) => in_sketch(SketchHit::Point(p)).or_else(|| self.axis_of_guide(p)),
            AnyId::Entity(curve) => in_sketch(SketchHit::Curve { curve, at: Point2::ORIGIN }),
            AnyId::Text(t) => in_sketch(SketchHit::Text(t)),
            AnyId::Contour(c) => self.scene.sketches().iter().find_map(|s| self.contour(s, c)),
            // a datum plane is a fill and an outline ([`Lit::plane_selected`])
            AnyId::Plane(_)
            | AnyId::Param(_)
            | AnyId::Sketch(_)
            | AnyId::Constraint(_)
            | AnyId::Note(_)
            | AnyId::Figure(_)
            | AnyId::Pattern(_)
            | AnyId::Projection(_)
            | AnyId::Offset(_)
            | AnyId::Node(_)
            | AnyId::Component(_)
            | AnyId::Connector(_)
            | AnyId::Joint(_)
            | AnyId::Mate(_)
            | AnyId::Relation(_)
            | AnyId::CompPattern(_)
            | AnyId::ExternalRef(_)
            | AnyId::Source(_)
            | AnyId::FreeContour(_) => None,
        }
    }

    /// The shape of a layout element, lit.
    pub(super) fn shape(&self, shape: &HitShape) -> Overlay {
        let stroke = Stroke { width: LIT_LINE, dash: Dash::Solid, depth: OverDepth::OnTop };
        let lines = |points: Vec<ScreenPoint>| Overlay::ScreenLines { points, role: self.role, stroke };
        match shape {
            HitShape::Dot(at) => {
                let glyph = GlyphShape { pieces: vec![GlyphPiece::Disc { centre: ScreenVec::ZERO, radius: LIT_DOT }] };
                Overlay::Glyph { at: Anchor::Screen(*at), glyph: Arc::new(glyph), role: self.role }
            }
            HitShape::Segment(segment) => lines(vec![segment.from, segment.to]),
            HitShape::Polyline(points) => lines(points.clone()),
            HitShape::Box(r) => lines(vec![
                r.min,
                ScreenPoint { x: r.max.x, y: r.min.y },
                r.max,
                ScreenPoint { x: r.min.x, y: r.max.y },
                r.min,
            ]),
            HitShape::Label(label) => {
                let (sin, cos) = label.turn.to_radians().sin_cos();
                let half = ScreenVec { x: 0.5 * label.size.x.abs(), y: 0.5 * label.size.y.abs() };
                let corner = |sx: f64, sy: f64| {
                    let x = sx * half.x;
                    let y = sy * half.y;
                    label.centre.moved(ScreenVec { x: x * cos - y * sin, y: x * sin + y * cos })
                };
                lines(vec![
                    corner(-1.0, -1.0),
                    corner(1.0, -1.0),
                    corner(1.0, 1.0),
                    corner(-1.0, 1.0),
                    corner(-1.0, -1.0),
                ])
            }
        }
    }
}
