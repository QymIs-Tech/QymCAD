//! The walks of a sketch and of the items inside it. Every point, curve and constraint a sketch item ties is part of
//! its structure; the plane, the embedded source and the body geometry a projection follows are inputs.

use super::{
    ConstraintRec, ContourRec, EntityRec, FigureRec, NoteRec, OffsetRec, PatternRec, ProjectionRec, SketchPointRec,
    SketchRec, TextRec, Walk, Walker, walk_body, walk_input, walk_own, walk_part, walk_store,
};

use super::topo::{edge_name, topo};
use crate::records::{
    ArcPoints, ConstraintKind, CurveRef, Dimension, EdgeEnd, EllipseFrame, EllipseSpan, EntityKind, FigureShape,
    GlyphOf, LinePoints, LinearPattern, MirrorAbout, OffsetCut, PatternKind, PointImage, PolygonFrame, ProjectedCurve,
    ProjectionSource, RectAnchor, RectCorners, RectDiagonals, RectFrame, RectSides, RowFrom, SketchFrame, SketchPlane,
    SplineNode,
};

impl Walk for SketchRec {
    fn walk(&mut self, w: &mut dyn Walker) {
        let SketchRec {
            id,
            name: _,
            plane,
            frame,
            source,
            points: _,
            entities: _,
            constraints: _,
            figures: _,
            patterns: _,
            texts: _,
            notes: _,
            projections: _,
            offsets: _,
            contours: _,
            remembered: _,
        } = self;
        walk_own(w, id);
        match plane {
            SketchPlane::World(_) => {}
            SketchPlane::Datum(datum) => walk_input(w, datum),
            SketchPlane::Face { body: on, face } => {
                walk_body(w, on);
                topo(w, face);
            }
        }
        let SketchFrame { anchor, origin, x_guide, y_guide, shift: _, seat: _ } = frame;
        walk_part(w, anchor);
        walk_part(w, origin);
        walk_part(w, x_guide);
        walk_part(w, y_guide);
        if let Some(source) = source {
            walk_input(w, source);
        }
    }

    fn walk_inner(&mut self, w: &mut dyn Walker) {
        let SketchRec {
            id: _,
            name: _,
            plane: _,
            frame: _,
            source: _,
            points,
            entities,
            constraints,
            figures,
            patterns,
            texts,
            notes,
            projections,
            offsets,
            contours,
            remembered: _,
        } = self;
        walk_store(points, w);
        walk_store(entities, w);
        walk_store(constraints, w);
        walk_store(figures, w);
        walk_store(patterns, w);
        walk_store(texts, w);
        walk_store(notes, w);
        walk_store(projections, w);
        walk_store(offsets, w);
        walk_store(contours, w);
    }
}

impl Walk for SketchPointRec {
    fn walk(&mut self, w: &mut dyn Walker) {
        let SketchPointRec { id, at: _, made: _ } = self;
        walk_own(w, id);
    }
}

impl Walk for EntityRec {
    fn walk(&mut self, w: &mut dyn Walker) {
        let EntityRec { id, kind, usage: _ } = self;
        walk_own(w, id);
        match kind {
            EntityKind::Line(points) => line(w, points),
            EntityKind::Arc(points) => arc(w, points),
            EntityKind::Circle { centre, radius: _ } => walk_part(w, centre),
            EntityKind::Ellipse { frame, span, values: _ } => {
                ellipse(w, frame);
                ellipse_span(w, span);
            }
            EntityKind::Spline { nodes, ends: _ } => {
                for node in nodes {
                    let SplineNode { point, arrive: _, leave: _ } = node;
                    walk_part(w, point);
                }
            }
        }
    }
}

impl Walk for ConstraintRec {
    fn walk(&mut self, w: &mut dyn Walker) {
        let ConstraintRec { id, kind, dimension } = self;
        walk_own(w, id);
        // A dimension holds a value, a mode, a label and a formula kept by name: no reference. Destructured so a reference added to it
        // has to be walked here.
        if let Some(held) = dimension {
            let Dimension { value: _, mode: _, label: _, kept: _ } = held;
        }
        constraint_points(w, kind);
    }
}

/// Walks the points and curves a constraint ties: the kinds tying points and circles.
fn constraint_points(w: &mut dyn Walker, kind: &mut ConstraintKind) {
    match kind {
        ConstraintKind::Fixed { point } | ConstraintKind::FixedRadius { centre: point } => walk_part(w, point),
        ConstraintKind::Horizontal { first, second }
        | ConstraintKind::Vertical { first, second }
        | ConstraintKind::Coincident { first, second }
        | ConstraintKind::Distance { first, second, axis: _ }
        | ConstraintKind::CircleTangent { first_centre: first, second_centre: second, touch: _ }
        | ConstraintKind::EqualRadius { first_centre: first, second_centre: second }
        | ConstraintKind::Concentric { first_centre: first, second_centre: second }
        | ConstraintKind::PointOnCircle { point: first, centre: second } => {
            walk_part(w, first);
            walk_part(w, second);
        }
        ConstraintKind::Angle { from, vertex, to } => {
            walk_part(w, from);
            walk_part(w, vertex);
            walk_part(w, to);
        }
        ConstraintKind::Diameter { centre, size: _ } => walk_part(w, centre),
        ConstraintKind::EdgeDistance { first, second } => {
            let EdgeEnd { centre: first_centre, side: _ } = first;
            walk_part(w, first_centre);
            let EdgeEnd { centre: second_centre, side: _ } = second;
            walk_part(w, second_centre);
        }
        ConstraintKind::PointOnEllipse { point, ellipse: frame } => {
            walk_part(w, point);
            ellipse(w, frame);
        }
        ConstraintKind::PointOnCurve { point, curve: on } => {
            walk_part(w, point);
            curve(w, on);
        }
        ConstraintKind::TangentCurves { first, second, near: _, at_end } => {
            curve(w, first);
            curve(w, second);
            if let Some(end) = at_end {
                walk_part(w, end);
            }
        }
        ConstraintKind::CurveDistance { from, to } => {
            curve(w, from);
            curve(w, to);
        }
        ConstraintKind::ArcLength { arc: points } => arc(w, points),
        ConstraintKind::MidpointOnArc { point, of } => {
            walk_part(w, point);
            arc(w, of);
        }
        ConstraintKind::Orientation { side: _, turn: _ }
        | ConstraintKind::Parallel { first: _, second: _ }
        | ConstraintKind::Perpendicular { first: _, second: _ }
        | ConstraintKind::Equal { first: _, second: _ }
        | ConstraintKind::Collinear { first: _, second: _ }
        | ConstraintKind::AngleLines { first: _, second: _ }
        | ConstraintKind::Midpoint { point: _, of: _ }
        | ConstraintKind::PointOnLine { point: _, line: _ }
        | ConstraintKind::DistancePL { point: _, line: _, side: _ }
        | ConstraintKind::Tangent { line: _, centre: _, fallback_radius: _ }
        | ConstraintKind::Symmetric { first: _, second: _, axis: _ } => constraint_lines(w, kind),
    }
}

/// Walks the points a constraint ties: the kinds tying segments.
fn constraint_lines(w: &mut dyn Walker, kind: &mut ConstraintKind) {
    match kind {
        ConstraintKind::Orientation { side, turn: _ } => line(w, side),
        ConstraintKind::Parallel { first, second }
        | ConstraintKind::Perpendicular { first, second }
        | ConstraintKind::Equal { first, second }
        | ConstraintKind::Collinear { first, second }
        | ConstraintKind::AngleLines { first, second } => {
            line(w, first);
            line(w, second);
        }
        ConstraintKind::Midpoint { point, of: segment }
        | ConstraintKind::PointOnLine { point, line: segment }
        | ConstraintKind::DistancePL { point, line: segment, .. } => {
            walk_part(w, point);
            line(w, segment);
        }
        ConstraintKind::Tangent { line: segment, centre, fallback_radius: _ } => {
            line(w, segment);
            walk_part(w, centre);
        }
        ConstraintKind::Symmetric { first, second, axis } => {
            walk_part(w, first);
            walk_part(w, second);
            line(w, axis);
        }
        ConstraintKind::Fixed { point: _ }
        | ConstraintKind::FixedRadius { centre: _ }
        | ConstraintKind::Horizontal { first: _, second: _ }
        | ConstraintKind::Vertical { first: _, second: _ }
        | ConstraintKind::Coincident { first: _, second: _ }
        | ConstraintKind::Distance { first: _, second: _, axis: _ }
        | ConstraintKind::Angle { from: _, vertex: _, to: _ }
        | ConstraintKind::CircleTangent { first_centre: _, second_centre: _, touch: _ }
        | ConstraintKind::EqualRadius { first_centre: _, second_centre: _ }
        | ConstraintKind::PointOnCircle { point: _, centre: _ }
        | ConstraintKind::PointOnEllipse { point: _, ellipse: _ }
        | ConstraintKind::PointOnCurve { point: _, curve: _ }
        | ConstraintKind::TangentCurves { first: _, second: _, near: _, at_end: _ }
        | ConstraintKind::Concentric { first_centre: _, second_centre: _ }
        | ConstraintKind::Diameter { centre: _, size: _ }
        | ConstraintKind::EdgeDistance { first: _, second: _ }
        | ConstraintKind::CurveDistance { from: _, to: _ }
        | ConstraintKind::ArcLength { arc: _ }
        | ConstraintKind::MidpointOnArc { point: _, of: _ } => {}
    }
}

/// Walks the two ends of a segment.
fn line(w: &mut dyn Walker, points: &mut LinePoints) {
    let LinePoints { start, end } = points;
    walk_part(w, start);
    walk_part(w, end);
}

/// Walks the centre and the ends of an arc.
fn arc(w: &mut dyn Walker, points: &mut ArcPoints) {
    let ArcPoints { centre, start, end, turning: _ } = points;
    walk_part(w, centre);
    walk_part(w, start);
    walk_part(w, end);
}

/// Walks the frame points of an ellipse.
fn ellipse(w: &mut dyn Walker, frame: &mut EllipseFrame) {
    let EllipseFrame { centre, major, minor } = frame;
    walk_part(w, centre);
    walk_part(w, major);
    walk_part(w, minor);
}

/// Walks the ends of the span of an arc of an ellipse.
fn ellipse_span(w: &mut dyn Walker, span: &mut Option<EllipseSpan>) {
    if let Some(EllipseSpan { from, to, turning: _ }) = span {
        walk_part(w, from);
        walk_part(w, to);
    }
}

/// Walks a curve as a constraint refers to it.
fn curve(w: &mut dyn Walker, curve: &mut CurveRef) {
    match curve {
        CurveRef::Point { point } | CurveRef::Round { centre: point } => walk_part(w, point),
        CurveRef::Line(points) => line(w, points),
        CurveRef::Arc(points) => arc(w, points),
        CurveRef::Oval { ellipse: frame, span } => {
            ellipse(w, frame);
            ellipse_span(w, span);
        }
        CurveRef::Spline { curve: spline } => walk_part(w, spline),
    }
}

impl Walk for FigureRec {
    fn walk(&mut self, w: &mut dyn Walker) {
        let FigureRec { id, shape, curves, own: held } = self;
        walk_own(w, id);
        match shape {
            FigureShape::Rectangle(frame) => rectangle(w, frame),
            FigureShape::Polygon(PolygonFrame { circle, on_circle: _, sides: _, turn: _ }) => walk_part(w, circle),
            FigureShape::Slot => {}
        }
        for curve in curves {
            walk_part(w, curve);
        }
        for constraint in held {
            walk_part(w, constraint);
        }
    }
}

/// Walks the frame of a rectangle.
fn rectangle(w: &mut dyn Walker, frame: &mut RectFrame) {
    let RectFrame { corners, sides, centre, diagonals, anchor } = frame;
    let RectCorners { first, second, third, fourth } = corners;
    walk_part(w, first);
    walk_part(w, second);
    walk_part(w, third);
    walk_part(w, fourth);
    let RectSides { first, second, third, fourth } = sides;
    walk_part(w, first);
    walk_part(w, second);
    walk_part(w, third);
    walk_part(w, fourth);
    walk_part(w, centre);
    if let Some(RectDiagonals { first_third, second_fourth }) = diagonals {
        walk_part(w, first_third);
        walk_part(w, second_fourth);
    }
    match anchor {
        RectAnchor::Corner(corner) => walk_part(w, corner),
        RectAnchor::Centre => {}
    }
}

/// What the layout of a pattern refers to besides its source and copies: the line or the point of a mirror, the
/// lines its rows are measured from, its path. A pattern along a path is nothing without its path: a curve of it
/// deleted takes the pattern and its copies, as its source does.
fn walk_layout(w: &mut dyn Walker, kind: &mut PatternKind) {
    match kind {
        PatternKind::Mirror(MirrorAbout::Line(line)) => walk_input(w, line),
        PatternKind::Mirror(MirrorAbout::Point(point)) => walk_input(w, point),
        PatternKind::Linear(linear) => walk_row_lines(w, linear),
        PatternKind::Path(path) => {
            for curve in &mut path.path {
                walk_part(w, curve);
            }
        }
        PatternKind::Mirror(MirrorAbout::Axis(_)) | PatternKind::Circular(_) => {}
    }
}

/// The lines the rows of a linear pattern are measured from: a row along a line reads the line, as a mirror reads its
/// line, and a delete of the line lets the row go of it.
fn walk_row_lines(w: &mut dyn Walker, linear: &mut LinearPattern) {
    let rows = std::iter::once(&mut linear.first).chain(linear.second.as_mut());
    for row in rows {
        if let RowFrom::Line(line) = &mut row.direction.from {
            walk_input(w, line);
        }
    }
}

impl Walk for PatternRec {
    fn walk(&mut self, w: &mut dyn Walker) {
        let PatternRec { id, source, kind, copies, points, point_copies, ties, images } = self;
        walk_own(w, id);
        // A MIRROR READS WHAT IT REFLECTS AND WHAT ABOUT, its copies held to them by ties: a curve of it deleted, the
        // source, a copy or the line, leaves the rest standing, as the images stood once the mirror was laid. A pattern
        // is its source and its copies: one of them deleted takes the pattern.
        let walk_held: fn(&mut dyn Walker, &mut crate::Id<EntityRec>) = match kind {
            PatternKind::Mirror(_) => walk_input,
            PatternKind::Linear(_) | PatternKind::Circular(_) | PatternKind::Path(_) => walk_part,
        };
        let walk_point: fn(&mut dyn Walker, &mut crate::Id<SketchPointRec>) = match kind {
            PatternKind::Mirror(_) => walk_input,
            PatternKind::Linear(_) | PatternKind::Circular(_) | PatternKind::Path(_) => walk_part,
        };
        walk_layout(w, kind);
        for curve in source.iter_mut().chain(copies.iter_mut()) {
            walk_held(w, curve);
        }
        for point in points.iter_mut().chain(point_copies.iter_mut()) {
            walk_point(w, point);
        }
        for tie in ties.iter_mut() {
            walk_input(w, tie);
        }
        for PointImage { source, image, instance: _ } in images.iter_mut() {
            walk_input(w, source);
            walk_input(w, image);
        }
    }
}

impl Walk for TextRec {
    fn walk(&mut self, w: &mut dyn Walker) {
        let TextRec { id, at: _, height: _, turn: _, text: _, usage: _, outlines: _, font: _ } = self;
        walk_own(w, id);
    }
}

impl Walk for NoteRec {
    fn walk(&mut self, w: &mut dyn Walker) {
        let NoteRec { id, at: _, text: _ } = self;
        walk_own(w, id);
    }
}

impl Walk for ProjectionRec {
    fn walk(&mut self, w: &mut dyn Walker) {
        let ProjectionRec { id, source, follow: _, points, curves, usage: _ } = self;
        walk_own(w, id);
        match source {
            ProjectionSource::Edge { body: on, edge: geometry }
            | ProjectionSource::Face { body: on, face: geometry } => {
                walk_body(w, on);
                topo(w, geometry);
            }
        }
        for point in points {
            walk_part(w, point);
        }
        for projected in curves {
            let ProjectedCurve { entity, edge } = projected;
            walk_part(w, entity);
            edge_name(w, edge);
        }
    }
}

impl Walk for OffsetRec {
    fn walk(&mut self, w: &mut dyn Walker) {
        let OffsetRec { id, source, dimension, side: _, copies, cuts } = self;
        walk_own(w, id);
        walk_part(w, source);
        if let Some(dimension) = dimension {
            walk_part(w, dimension);
        }
        for copy in copies {
            walk_part(w, copy);
        }
        for cut in cuts {
            let OffsetCut { end: _, line: crossing, point } = cut;
            walk_part(w, crossing);
            walk_part(w, point);
        }
    }
}

impl Walk for ContourRec {
    fn walk(&mut self, w: &mut dyn Walker) {
        let ContourRec { id, boundary, parent, closure: _, glyph, mark: _, place: _ } = self;
        walk_own(w, id);
        for curve in boundary {
            walk_part(w, curve);
        }
        if let Some(parent) = parent {
            walk_part(w, parent);
        }
        if let Some(GlyphOf { text, outline: _ }) = glyph {
            walk_part(w, text);
        }
    }
}
