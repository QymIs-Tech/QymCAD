//! The names the Sketch workbench declares: its tools, the twelve constraints the constraint tool lays, the mode group
//! that chooses among them, and the groups of its bar. The one job owned here: every code of the workbench is spelled
//! once, so a command row, the tool it takes and the preset it carries cannot drift apart.

/// A tool of the Sketch workbench, by its code.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum SketchTool {
    /// The arrow: puts every tool down; window and crossing selection, drags of what is selected, worked by the view
    /// with no tool in hand. Its row runs an action of the workbench; no tool is held under this code.
    Select,
    /// A point.
    Point,
    /// A line, laid as a chain.
    Line,
    /// A rectangle.
    Rect,
    /// A circle.
    Circle,
    /// An arc.
    Arc,
    /// A regular polygon.
    Polygon,
    /// A slot.
    Slot,
    /// An ellipse.
    Ellipse,
    /// A spline through its nodes.
    Spline,
    /// A text whose glyph outlines are geometry.
    Text,
    /// Construction geometry: what is selected is switched, or what is drawn next.
    Construction,
    /// Delete what is picked.
    Delete,
    /// Mirror what is picked about an axis.
    Mirror,
    /// A linear pattern of what is picked.
    PatternLinear,
    /// A circular pattern of what is picked.
    PatternCircular,
    /// Copies along a path of curves.
    PatternPath,
    /// Body edges or a face outline projected into the sketch.
    Project,
    /// A corner rounded.
    Corner,
    /// A corner bevelled.
    CornerChamfer,
    /// Curves offset.
    Offset,
    /// What is picked moved from a base point to a target.
    Move,
    /// What is picked copied from a base point to a target.
    Copy,
    /// What is picked turned about a centre.
    Rotate,
    /// What is picked made larger or smaller about a centre.
    Scale,
    /// A piece of a curve trimmed away.
    Trim,
    /// A curve extended to the next curve it meets.
    Extend,
    /// A curve broken in two.
    Break,
    /// A dimension: a length, a distance, between points or from an edge.
    Dim,
    /// An angle dimension.
    DimAngle,
    /// A radius or diameter dimension.
    DimRadius,
    /// A distance measured on the sheet; changes nothing.
    Measure,
    /// A constraint, of the kind its mode says.
    Constrain,
    /// The insert: the sketch geometry the clipboard holds laid where its base point is clicked. Taken from the Edit
    /// menu and by the search, beside the copy and the cut that fill the clipboard.
    Paste,
    /// The copy of what is picked to the clipboard, by a base point clicked: taken from the Edit menu and by the
    /// search; the window's Ctrl+C takes it.
    ClipCopy,
    /// The cut of what is picked to the clipboard, by a base point clicked: the originals go when the insert lands.
    /// Taken from the Edit menu and by the search; the window's Ctrl+X takes it.
    ClipCut,
}

impl SketchTool {
    /// The code of the tool in the workbench, as its [`qymcad_tool::ToolId`] and every stored name spell it.
    #[must_use]
    pub fn code(self) -> &'static str {
        match self {
            SketchTool::Select => "select",
            SketchTool::Point => "point",
            SketchTool::Line => "line",
            SketchTool::Rect => "rect",
            SketchTool::Circle => "circle",
            SketchTool::Arc => "arc",
            SketchTool::Polygon => "polygon",
            SketchTool::Slot => "slot",
            SketchTool::Ellipse => "ellipse",
            SketchTool::Spline => "spline",
            SketchTool::Text => "text",
            SketchTool::Construction => "construction",
            SketchTool::Delete => "delete",
            SketchTool::Mirror => "mirror",
            SketchTool::PatternLinear => "pattern-linear",
            SketchTool::PatternCircular => "pattern-circular",
            SketchTool::PatternPath => "pattern-path",
            SketchTool::Project => "project",
            SketchTool::Corner => "corner",
            SketchTool::CornerChamfer => "corner-chamfer",
            SketchTool::Offset => "offset",
            SketchTool::Move => "move",
            SketchTool::Copy => "copy",
            SketchTool::Rotate => "rotate",
            SketchTool::Scale => "scale",
            SketchTool::Trim => "trim",
            SketchTool::Extend => "extend",
            SketchTool::Break => "break",
            SketchTool::Dim => "dim",
            SketchTool::DimAngle => "dim-angle",
            SketchTool::DimRadius => "dim-radius",
            SketchTool::Measure => "measure",
            SketchTool::Constrain => "constrain",
            SketchTool::Paste => "paste",
            SketchTool::ClipCopy => "clip-copy",
            SketchTool::ClipCut => "clip-cut",
        }
    }
}

/// An action of the workbench: a command that holds no tool.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) enum SketchAction {
    /// The arrow: the tool in hand is put down, and the view selects as with no tool.
    Select,
    /// Construction: the curves selected turned into construction aids or back by the construction tool; with no
    /// curve selected, what is drawn next switched between geometry and construction, as the released button and its
    /// key X did (`construction_toggle`).
    Construction,
}

impl SketchAction {
    /// Every action of the workbench.
    pub(crate) const ALL: [SketchAction; 2] = [SketchAction::Select, SketchAction::Construction];

    /// The code of the action, the same as of its command and of the tool name it stands for.
    pub(crate) fn code(self) -> &'static str {
        match self {
            SketchAction::Select => SketchTool::Select.code(),
            SketchAction::Construction => SketchTool::Construction.code(),
        }
    }
}

/// One of the twelve constraints of the bar: a choice of the mode group [`CONSTRAINT_MODE`] of the constraint tool,
/// so the twelve buttons are one tool taken with twelve presets.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum ConstraintChoice {
    /// Two points meet, or a point lands on a line.
    Coincident,
    /// Level: two points or a line.
    Horizontal,
    /// Upright: two points or a line.
    Vertical,
    /// Two lines parallel.
    Parallel,
    /// Two lines square.
    Perpendicular,
    /// Two lines of one length, or two round curves of one radius.
    Equal,
    /// Two lines on one straight.
    Collinear,
    /// Two round curves about one centre.
    Concentric,
    /// A line and a round curve, or two curves, touching.
    Tangent,
    /// Two points mirrored about an axis line.
    Symmetric,
    /// A point at the middle of a line.
    Midpoint,
    /// Points pinned where they stand.
    Fix,
}

/// The code of the mode group of the constraint tool whose choices are [`ConstraintChoice`].
pub const CONSTRAINT_MODE: &str = "kind";

impl ConstraintChoice {
    /// Every constraint, in the order of the bar.
    pub const ALL: [ConstraintChoice; 12] = [
        ConstraintChoice::Coincident,
        ConstraintChoice::Horizontal,
        ConstraintChoice::Vertical,
        ConstraintChoice::Parallel,
        ConstraintChoice::Perpendicular,
        ConstraintChoice::Equal,
        ConstraintChoice::Collinear,
        ConstraintChoice::Concentric,
        ConstraintChoice::Tangent,
        ConstraintChoice::Symmetric,
        ConstraintChoice::Midpoint,
        ConstraintChoice::Fix,
    ];

    /// The code of the choice in the mode group [`CONSTRAINT_MODE`].
    #[must_use]
    pub fn code(self) -> &'static str {
        match self {
            ConstraintChoice::Coincident => "coincident",
            ConstraintChoice::Horizontal => "horizontal",
            ConstraintChoice::Vertical => "vertical",
            ConstraintChoice::Parallel => "parallel",
            ConstraintChoice::Perpendicular => "perpendicular",
            ConstraintChoice::Equal => "equal",
            ConstraintChoice::Collinear => "collinear",
            ConstraintChoice::Concentric => "concentric",
            ConstraintChoice::Tangent => "tangent",
            ConstraintChoice::Symmetric => "symmetric",
            ConstraintChoice::Midpoint => "midpoint",
            ConstraintChoice::Fix => "fix",
        }
    }
}

/// The code of the mode group of the dimension tool whose choices are [`DimChoice`].
pub(crate) const DIM_MODE: &str = "measures";

/// What the dimension tool measures: a choice of the mode group [`DIM_MODE`], so the rows of the arc length and of the
/// edge distance take the one dimension tool with a preset each.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) enum DimChoice {
    /// A length, a distance or a size, by the picks.
    Distance,
    /// The length of an arc.
    ArcLength,
    /// The gap between the edges of two circles, or from a point to an edge.
    EdgeDistance,
}

impl DimChoice {
    /// The code of the choice in the mode group [`DIM_MODE`].
    pub(crate) fn code(self) -> &'static str {
        match self {
            DimChoice::Distance => "distance",
            DimChoice::ArcLength => "arc-length",
            DimChoice::EdgeDistance => "edge-distance",
        }
    }
}

/// A group of the bar of the workbench, drawn with a caption: the order is the bar's, from drawing to constraining.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) enum Group {
    /// The shapes.
    Create,
    /// The kind of geometry drawn.
    Kind,
    /// The edits of what is drawn.
    Edit,
    /// The dimensions and the measure.
    Dims,
    /// The constraints.
    Constraints,
}

impl Group {
    /// The code of the group.
    pub(crate) fn code(self) -> &'static str {
        match self {
            Group::Create => "create",
            Group::Kind => "kind",
            Group::Edit => "edit",
            Group::Dims => "dims",
            Group::Constraints => "constraints",
        }
    }

    /// The caption of the group on the bar, the released bar's (`tb-group-*`, `tb-type`).
    pub(crate) fn caption(self) -> qymcad_phrase::Key {
        match self {
            Group::Create => qymcad_phrase::key!("tb-group-create"),
            Group::Kind => qymcad_phrase::key!("tb-type"),
            Group::Edit => qymcad_phrase::key!("tb-group-edit"),
            Group::Dims => qymcad_phrase::key!("tb-group-dim"),
            Group::Constraints => qymcad_phrase::key!("tb-group-constraints"),
        }
    }
}
