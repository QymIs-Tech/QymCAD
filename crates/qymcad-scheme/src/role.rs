//! The one list of colour roles: what a colour of the program MEANS, never what it looks like.
//!
//! Every fact about a role lives in its row here and nowhere else: the name a scheme file writes, the catalogue key
//! of its caption in the scheme editor, the editor group it sits in, and its value in the dark scheme. The editor
//! groups, the catalogue keys and the icon tokens are derived from this list, so a role cannot be added to one of
//! them and forgotten in another.
//!
//! The code asks for a meaning (`Role::SketchLine`), the scheme answers with a colour. One colour shared by two roles
//! is no reason to merge the roles: `SketchAxisIdle` and `PanelBorder` are both grey in the dark scheme and part ways
//! in others. The other way round, literals that had drifted for one role (`255,200,90`, `250,200,90`, `255,200,80`,
//! `240,200,90` for one amber) are brought under one row.
//!
//! The machining roles of the add-on that does not exist yet are not here: thirteen roles that nothing drew were
//! listed in every scheme and in the editor, where a person could change a colour and see nothing change.

use qymcad_math::Rgb;
use qymcad_phrase::{Key, key};

/// What a role carries besides its variant.
struct RoleRow {
    /// The name a scheme file writes for it, snake case.
    name: &'static str,
    /// The catalogue key of its caption in the editor.
    key: Key,
    /// The editor group.
    group: RoleGroup,
    /// Its colour in the dark scheme, which is a transcription of the literals the program drew with.
    dark: Rgb,
}

/// One icon token: the CSS variable an icon theme writes (`var(--icon-stroke, #000)`) and the role that answers it.
struct TokenRow {
    role: Role,
    token: &'static str,
}

macro_rules! roles {
    ($(
        $(#[doc = $doc:literal])+
        $role:ident = $name:literal, $key:literal, $group:ident, ($r:literal, $g:literal, $b:literal);
    )+) => {
        /// A colour role of the program. One enum: the editor, the catalogue, the icon tokens and every scheme walk
        /// [`Role::ALL`].
        #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
        pub enum Role {
            $( $(#[doc = $doc])+ $role, )+
        }

        impl Role {
            /// Every role, in editor order: the groups of [`RoleGroup::ALL`] one after another.
            pub const ALL: &'static [Role] = &[ $( Role::$role, )+ ];

            /// The row of the role.
            const fn row(self) -> &'static RoleRow {
                match self {
                    $( Role::$role => const {
                        &RoleRow {
                            name: $name,
                            key: key!($key),
                            group: RoleGroup::$group,
                            dark: Rgb { r: $r, g: $g, b: $b },
                        }
                    }, )+
                }
            }
        }
    };
}

roles! {
    // --- window, panels, text ---
    /// The background of the 3D viewport and of the sketch canvas.
    ViewportBg = "viewport_bg", "scheme-color-viewport-bg", Window, (26, 26, 26);
    /// The background of the bar of the tool in hand.
    ToolbarBg = "toolbar_bg", "scheme-color-toolbar-bg", Window, (34, 40, 46);
    /// The background of a card over the canvas (the value entry of a dimension).
    PanelBg = "panel_bg", "scheme-color-panel-bg", Window, (28, 28, 28);
    /// The border of such a card.
    PanelBorder = "panel_border", "scheme-color-panel-border", Window, (60, 60, 60);
    /// The background of the splash screen at start.
    SplashBg = "splash_bg", "scheme-color-splash-bg", Window, (22, 22, 22);
    /// The background of a component thumbnail in the tree.
    ThumbnailBg = "thumbnail_bg", "scheme-color-thumbnail-bg", Window, (38, 42, 48);
    /// The dimming under a modal window; the place that draws it chooses the alpha.
    Scrim = "scrim", "scheme-color-scrim", Window, (0, 0, 0);
    /// The main text over the canvas.
    TextStrong = "text_strong", "scheme-color-text-strong", Window, (230, 230, 230);
    /// Explanatory text over the canvas.
    TextDim = "text_dim", "scheme-color-text-dim", Window, (170, 170, 170);
    /// Secondary matter: a reference dimension, a hint.
    TextFaint = "text_faint", "scheme-color-text-faint", Window, (135, 135, 135);
    /// The brightest of all: what is under the cursor right now.
    Emphasis = "emphasis", "scheme-color-emphasis", Window, (255, 255, 255);
    /// The mark inside a coloured plate (a constraint glyph).
    GlyphText = "glyph_text", "scheme-color-glyph-text", Window, (255, 255, 255);
    /// The disc behind a glyph. It is the opposite of the glyph, not "the dark one": in a light scheme the glyph turns
    /// dark and a dark disc would swallow it. Reported behaviour: every glyph of the light scheme looked as if under
    /// milk.
    GlyphBacking = "glyph_backing", "scheme-color-glyph-backing", Window, (20, 26, 34);

    // --- grid and axes ---
    /// The major lines of the canvas grid.
    Grid = "grid", "scheme-color-grid", Grid, (70, 74, 80);
    /// The minor grid lines, quieter than the major ones.
    GridMinor = "grid_minor", "scheme-color-grid-minor", Grid, (46, 50, 58);
    /// The X axis of the move gizmo.
    AxisX = "axis_x", "scheme-color-axis-x", Grid, (230, 90, 90);
    /// The Y axis of the move gizmo.
    AxisY = "axis_y", "scheme-color-axis-y", Grid, (90, 200, 110);
    /// The Z axis of the move gizmo.
    AxisZ = "axis_z", "scheme-color-axis-z", Grid, (90, 150, 240);
    /// The X axis of the world grid under the model: muted, it is background.
    GridAxisX = "grid_axis_x", "scheme-color-grid-axis-x", Grid, (205, 85, 85);
    /// The Y axis of the world grid.
    GridAxisY = "grid_axis_y", "scheme-color-grid-axis-y", Grid, (90, 205, 90);
    /// The Z axis of the world grid.
    GridAxisZ = "grid_axis_z", "scheme-color-grid-axis-z", Grid, (95, 135, 235);

    // --- sketch: lines ---
    /// An ordinary sketch line.
    SketchLine = "sketch_line", "scheme-color-sketch-line", SketchLines, (250, 230, 120);
    /// Construction geometry.
    SketchConstruction = "sketch_construction", "scheme-color-sketch-construction", SketchLines, (120, 170, 230);
    /// A live projection of outside geometry into the sketch.
    SketchDriven = "sketch_driven", "scheme-color-sketch-driven", SketchLines, (150, 210, 255);
    /// A live projection made construction geometry, drawn dashed and thin.
    SketchDrivenConstruction = "sketch_driven_construction", "scheme-color-sketch-driven-construction", SketchLines,
        (255, 140, 200);
    /// The edges of the face the sketch lies on.
    SketchFaceEdge = "sketch_face_edge", "scheme-color-sketch-face-edge", SketchLines, (150, 170, 210);
    /// A sketch shown in 3D, on its own, not selected.
    SketchEdge3d = "sketch_edge_3d", "scheme-color-sketch-edge-3d", SketchLines, (150, 180, 235);

    // --- sketch: lines by their state ---
    /// A sketch line free to move: some of its freedom is left.
    SketchLineFree = "sketch_line_free", "scheme-color-sketch-line-free", SketchLineStates, (250, 230, 120);
    /// A sketch line held whole by its constraints.
    SketchLineDefined = "sketch_line_defined", "scheme-color-sketch-line-defined", SketchLineStates, (120, 220, 140);
    /// A sketch line its constraints argue over.
    SketchLineConflict = "sketch_line_conflict", "scheme-color-sketch-line-conflict", SketchLineStates, (230, 120, 120);

    // --- sketch: points by their state, and the point taken by a tool ---
    /// A sketch point on its own.
    SketchPoint = "sketch_point", "scheme-color-sketch-point", SketchPoints, (120, 220, 250);
    /// A sketch point free to move. Its own role, apart from the state colours of the window: a change of it leaves the
    /// captions of the panel and the tone of the messages alone.
    SketchPointFree = "sketch_point_free", "scheme-color-sketch-point-free", SketchPoints, (250, 210, 100);
    /// A sketch point held by its constraints.
    SketchPointDefined = "sketch_point_defined", "scheme-color-sketch-point-defined", SketchPoints, (120, 220, 140);
    /// A sketch point its constraints argue over.
    SketchPointConflict = "sketch_point_conflict", "scheme-color-sketch-point-conflict", SketchPoints, (230, 120, 120);

    // --- sketch: constraints ---
    /// The constraint holds.
    ConstraintOk = "constraint_ok", "scheme-color-constraint-ok", Constraints, (46, 150, 74);
    /// The constraint is selected in the list.
    ConstraintSelected = "constraint_selected", "scheme-color-constraint-selected", Constraints, (220, 140, 40);
    /// The constraint is under the cursor.
    ConstraintHover = "constraint_hover", "scheme-color-constraint-hover", Constraints, (70, 150, 220);
    /// A constraint in conflict with the others.
    ConstraintConflict = "constraint_conflict", "scheme-color-constraint-conflict", Constraints, (235, 95, 85);

    // --- sketch: dimensions ---
    /// A dimension that drives the geometry.
    Dimension = "dimension", "scheme-color-dimension", Dims, (110, 200, 230);
    /// A driven (reference) dimension: it drives nothing, and that must be visible.
    DimensionDriven = "dimension_driven", "scheme-color-dimension-driven", Dims, (135, 135, 135);
    /// The helper leader of a dimension.
    DimHelper = "dim_helper", "scheme-color-dim-helper", Dims, (150, 210, 120);
    /// The ring around the helper, so it reads on a light face.
    DimHelperRing = "dim_helper_ring", "scheme-color-dim-helper-ring", Dims, (40, 70, 30);
    /// A dimension in conflict with the constraints.
    DimensionConflict = "dimension_conflict", "scheme-color-dimension-conflict", Dims, (235, 110, 100);

    // --- sketch: contours ---
    /// A contour on its own.
    ContourIdle = "contour_idle", "scheme-color-contour-idle", Contours, (105, 140, 200);
    /// A contour under the cursor.
    ContourHover = "contour_hover", "scheme-color-contour-hover", Contours, (220, 230, 255);
    /// A contour picked as the profile of an operation.
    ContourProfile = "contour_profile", "scheme-color-contour-profile", Contours, (255, 190, 70);

    // --- sketch: snaps and axes; the colour tells the kind of snap apart ---
    /// The X axis of the sketch canvas.
    SketchAxisX = "sketch_axis_x", "scheme-color-sketch-axis-x", SketchSnap, (180, 80, 80);
    /// The Y axis of the sketch canvas.
    SketchAxisY = "sketch_axis_y", "scheme-color-sketch-axis-y", SketchSnap, (90, 165, 95);
    /// The other guides of the sketch canvas.
    SketchAxisIdle = "sketch_axis_idle", "scheme-color-sketch-axis-idle", SketchSnap, (60, 60, 60);
    /// A vertex, a midpoint, a centre.
    SnapMarker = "snap_marker", "scheme-color-snap-marker", SketchSnap, (255, 220, 90);
    /// An intersection.
    SnapIntersection = "snap_intersection", "scheme-color-snap-intersection", SketchSnap, (120, 230, 250);
    /// A point on an edge.
    SnapEdge = "snap_edge", "scheme-color-snap-edge", SketchSnap, (150, 220, 150);
    /// An axis.
    SnapAxis = "snap_axis", "scheme-color-snap-axis", SketchSnap, (230, 120, 230);
    /// A grid node.
    SnapGrid = "snap_grid", "scheme-color-snap-grid", SketchSnap, (150, 160, 180);

    // --- selection and hover ---
    /// What is selected.
    Selected = "selected", "scheme-color-selected", Select, (255, 170, 60);
    /// Attention is here: under the cursor, a selected datum, the copies in a pattern preview.
    Highlight = "highlight", "scheme-color-highlight", Select, (250, 210, 110);
    /// Taken by the command beyond what is picked: the edges a blend reaches along the tangent chain of a pick.
    Taken = "taken", "scheme-color-taken", Select, (170, 140, 255);
    /// Held in another set than the one picked into now: the edges of the other sets of a blend, muted.
    OtherSet = "other_set", "scheme-color-other-set", Select, (170, 130, 90);
    /// Working right now: a handle being dragged, a joint being turned.
    Active = "active", "scheme-color-active", Select, (250, 200, 90);
    /// A handle of a command that can be dragged.
    Handle = "handle", "scheme-color-handle", Select, (150, 225, 255);
    /// An arrow handle lying on a face.
    HandleFace = "handle_face", "scheme-color-handle-face", Select, (200, 210, 230);
    /// The snap point under the cursor.
    SnapPoint = "snap_point", "scheme-color-snap-point", Select, (80, 220, 120);
    /// The geometry of the clipboard: the curves a copy holds and an insert lays.
    Clip = "clip", "scheme-color-clip", Select, (120, 200, 120);
    /// Text on a bright plate: it stays dark in any scheme.
    PlateText = "plate_text", "scheme-color-plate-text", Select, (20, 22, 26);
    /// The centre of a circular pattern, or the mark of a mirror.
    PatternCenter = "pattern_center", "scheme-color-pattern-center", Select, (255, 140, 60);
    /// A note written on the canvas.
    Annotation = "annotation", "scheme-color-annotation", Select, (190, 205, 230);
    /// The "this is not an error" remark next to a diagnostic.
    Note = "note", "scheme-color-note", Select, (200, 180, 120);
    /// A hint in a panel: what has been selected so far.
    Hint = "hint", "scheme-color-hint", Select, (120, 200, 255);
    /// A hint that asks for something: pick a face, two points are needed.
    HintAction = "hint_action", "scheme-color-hint-action", Select, (230, 170, 90);
    /// The selected node of the tree.
    TreeSelected = "tree_selected", "scheme-color-tree-selected", Select, (120, 200, 255);
    /// A joint connector in the list.
    Connector = "connector", "scheme-color-connector", Select, (230, 120, 240);
    /// The rollback bar of the timeline.
    Rollback = "rollback", "scheme-color-rollback", Select, (220, 135, 45);
    /// A window selection box (left to right: only what is wholly inside).
    SelectWindow = "select_window", "scheme-color-select-window", Select, (110, 180, 255);
    /// A crossing selection box (right to left: everything touched).
    SelectCross = "select_cross", "scheme-color-select-cross", Select, (110, 220, 130);
    /// The rubber line from the last point to the cursor.
    RubberBand = "rubber_band", "scheme-color-rubber-band", Select, (120, 120, 120);

    // --- bodies ---
    /// A body on its best-lit face; deeper faces are proportionally darker.
    BodyFace = "body_face", "scheme-color-body-face", Body, (97, 195, 214);
    /// The same for a ghost: a translucent body outside the context.
    BodyGhost = "body_ghost", "scheme-color-body-ghost", Body, (58, 78, 89);
    /// The same for a body that runs into another.
    BodyClash = "body_clash", "scheme-color-body-clash", Body, (214, 68, 68);
    /// An edge of a body with nothing marked on it.
    EdgeIdle = "edge_idle", "scheme-color-edge-idle", Body, (150, 155, 170);
    /// Where a ghost fades towards: into darkness on a dark canvas, towards the canvas on a light one. The dark value
    /// is the former addend (22, 24, 30) divided by its 0.75 weight.
    GhostTarget = "ghost_target", "scheme-color-ghost-target", Body, (29, 32, 40);
    /// The table of a machine the parts brought into a machining stand on: a steel grey a shade under the idle edges,
    /// so a part on it and its own edges read apart from it.
    MachineTable = "machine_table", "scheme-color-machine-table", Body, (118, 124, 134);
    /// The stock of a setup, drawn see-through over the parts in it: a warm aluminium, apart from the steel of the
    /// table and from the colours of parts.
    MachineStock = "machine_stock", "scheme-color-machine-stock", Body, (196, 178, 140);
    /// The cutter of the simulation of a setup: a bright steel, apart from the stock it cuts and from the table.
    MachineCutter = "machine_cutter", "scheme-color-machine-cutter", Body, (206, 212, 222);
    /// Where the stock of a simulation is cut into a part: a red no material has.
    MachineGouge = "machine_gouge", "scheme-color-machine-gouge", Body, (226, 60, 52);
    /// Where the stock of a simulation compared with its parts stands on them: a clear blue, not enough taken off.
    MachineLeft = "machine_left", "scheme-color-machine-left", Body, (64, 132, 246);
    /// Where it is off them within the tolerance: a green, as it should be.
    MachineWithin = "machine_within", "scheme-color-machine-within", Body, (96, 190, 110);
    /// The edges of a part in the stock of a simulation, seen through it: the light of a blueprint, read over the stock
    /// and over the places cut into the part.
    MachinePart = "machine_part", "scheme-color-machine-part", Body, (150, 220, 255);
    /// A clamp of a setup - a strap, a jaw, a block, a bolt: the blue of a painted fixture, apart from the grey table,
    /// the warm stock and the bright cutter.
    MachineFixture = "machine_fixture", "scheme-color-machine-fixture", Body, (70, 110, 180);
    /// The cuts of a toolpath, along the wall and the floor: a clear blue, the colour pro-CAM draws its cuts in.
    ToolpathCut = "toolpath_cut", "scheme-color-toolpath-cut", Body, (80, 150, 255);
    /// The rapids of a toolpath, through the air: a yellow, drawn dashed.
    ToolpathRapid = "toolpath_rapid", "scheme-color-toolpath-rapid", Body, (240, 210, 70);
    /// The leads into and out of a pass: a green.
    ToolpathLead = "toolpath_lead", "scheme-color-toolpath-lead", Body, (90, 210, 120);
    /// The plunges down into the material: a red.
    ToolpathPlunge = "toolpath_plunge", "scheme-color-toolpath-plunge", Body, (240, 90, 80);
    /// The moves of a toolpath that strike a clamp or rub a part with the holder: a magenta, apart from the red of a
    /// plunge, which reads as one red with an error.
    ToolpathClash = "toolpath_clash", "scheme-color-toolpath-clash", Body, (225, 60, 200);
    /// The paths set aside while another is selected: a grey that reads over the parts and under the path looked at.
    ToolpathAside = "toolpath_aside", "scheme-color-toolpath-aside", Body, (126, 132, 142);

    // --- the roles of faces inside an operation ---
    /// Material will be added.
    Add = "add", "scheme-color-add", Faces, (120, 220, 160);
    /// Material will be taken away.
    Remove = "remove", "scheme-color-remove", Faces, (240, 110, 100);
    /// The face will change (a draft, a cut, an offset).
    Modify = "modify", "scheme-color-modify", Faces, (250, 170, 90);
    /// The face is a reference and does not change (the neutral face of a draft).
    Reference = "reference", "scheme-color-reference", Faces, (90, 160, 250);
    /// An offset into the body.
    OffsetIn = "offset_in", "scheme-color-offset-in", Faces, (240, 140, 120);

    // --- planes and datums ---
    /// A plane that can be picked.
    PlaneFace = "plane_face", "scheme-color-plane-face", Planes, (110, 185, 255);
    /// The fill of such a plane.
    PlaneFill = "plane_fill", "scheme-color-plane-fill", Planes, (90, 170, 255);
    /// A datum plane, not selected.
    PlaneIdle = "plane_idle", "scheme-color-plane-idle", Planes, (110, 130, 110);
    /// The normal of a datum plane.
    PlaneNormal = "plane_normal", "scheme-color-plane-normal", Planes, (90, 130, 230);
    /// A datum point.
    DatumPoint = "datum_point", "scheme-color-datum-point", Planes, (180, 200, 230);
    /// A datum axis.
    DatumAxis = "datum_axis", "scheme-color-datum-axis", Planes, (200, 180, 120);

    // --- tool previews ---
    /// The general preview of the coming result.
    Preview = "preview", "scheme-color-preview", Preview, (120, 200, 255);
    /// The preview of a primitive.
    PreviewPrim = "preview_prim", "scheme-color-preview-prim", Preview, (90, 210, 230);
    /// The preview of a pattern of copies.
    PreviewArray = "preview_array", "scheme-color-preview-array", Preview, (120, 210, 235);
    /// An axis or plane of symmetry: a mirror, a thread, a revolve.
    PreviewAxis = "preview_axis", "scheme-color-preview-axis", Preview, (180, 160, 250);
    /// Helper geometry inside a preview: a datum, a mirror plane, the grid of copies.
    PreviewDatum = "preview_datum", "scheme-color-preview-datum", Preview, (150, 200, 255);
    /// The newest corner of a set: named last, a further pick can still re-aim it.
    PreviewCornerNew = "preview_corner_new", "scheme-color-preview-corner-new", Preview, (240, 200, 90);
    /// A corner already fixed: the next pick cannot move it.
    PreviewCornerFixed = "preview_corner_fixed", "scheme-color-preview-corner-fixed", Preview, (157, 122, 235);
    /// The measuring line, one for the whole program, in 3D and in a sketch.
    Measure = "measure", "scheme-color-measure", Preview, (120, 220, 160);
    /// The cut line of a split preview: a different tool from the measuring line.
    CutLine = "cut_line", "scheme-color-cut-line", Preview, (255, 210, 120);
    /// The caption at a gizmo: the value being dragged.
    GizmoLabel = "gizmo_label", "scheme-color-gizmo-label", Preview, (245, 230, 150);

    // --- assembly ---
    /// A joint on its own.
    JointIdle = "joint_idle", "scheme-color-joint-idle", Assembly, (120, 170, 235);
    /// A joint under the cursor.
    JointHover = "joint_hover", "scheme-color-joint-hover", Assembly, (150, 220, 255);
    /// The first connector picked for a joint.
    JointPickA = "joint_pick_a", "scheme-color-joint-pick-a", Assembly, (110, 230, 130);
    /// The second connector.
    JointPickB = "joint_pick_b", "scheme-color-joint-pick-b", Assembly, (110, 180, 250);
    /// A grounded component.
    Grounded = "grounded", "scheme-color-grounded", Assembly, (150, 210, 140);

    // --- states ---
    /// Success; a sketch fully defined.
    Ok = "ok", "scheme-color-ok", States, (120, 220, 140);
    /// Defined with a caveat (reference dimensions present).
    OkSoft = "ok_soft", "scheme-color-ok-soft", States, (150, 190, 150);
    /// Not defined yet: freedom remains.
    Underdefined = "underdefined", "scheme-color-underdefined", States, (250, 210, 100);
    /// A warning (a redundant constraint).
    Warning = "warning", "scheme-color-warning", States, (210, 160, 40);
    /// An error, a conflict.
    Error = "error", "scheme-color-error", States, (255, 80, 70);
    /// A milder trouble: a bad formula, an over-defining constraint. Red, but not shouting.
    ErrorMild = "error_mild", "scheme-color-error-mild", States, (230, 120, 120);

    // --- the two answers a command expects: their own roles, so a scheme can recolour the Apply button without
    //     recolouring the freedom of a sketch ---
    /// The button that applies a command (Enter). Quieter than `Ok`: a button is a large patch, a mark a thin line.
    Confirm = "confirm", "scheme-color-confirm", Actions, (110, 200, 130);
    /// The button that cancels it (Esc): a way out, not a mistake, so short of the alarm red of `Error`.
    Refuse = "refuse", "scheme-color-refuse", Actions, (215, 125, 120);

    // --- the view cube ---
    /// A face of the view cube at its brightest turn; further faces are proportionally darker.
    ViewcubeFace = "viewcube_face", "scheme-color-viewcube-face", Viewcube, (235, 235, 249);
    /// The edges of the view cube and the background of its home button.
    ViewcubeEdge = "viewcube_edge", "scheme-color-viewcube-edge", Viewcube, (60, 66, 74);

    // --- the interface itself, in effect only for a scheme that paints it. The dark values are the toolkit's own
    //     dark look, so a copy of the dark scheme that turns painting on starts from exactly what was on screen ---
    /// The background of windows and panels.
    UiWindow = "ui_window", "scheme-color-ui-window", Ui, (27, 27, 27);
    /// The background of an input field, the deepest surface.
    UiField = "ui_field", "scheme-color-ui-field", Ui, (10, 10, 10);
    /// The backing of an alternating table row.
    UiStripe = "ui_stripe", "scheme-color-ui-stripe", Ui, (5, 5, 5);
    /// The outlines of windows and widgets.
    UiOutline = "ui_outline", "scheme-color-ui-outline", Ui, (60, 60, 60);
    /// A button at rest.
    UiControl = "ui_control", "scheme-color-ui-control", Ui, (60, 60, 60);
    /// A button under the cursor.
    UiControlHover = "ui_control_hover", "scheme-color-ui-control-hover", Ui, (70, 70, 70);
    /// A button pressed or expanded.
    UiControlActive = "ui_control_active", "scheme-color-ui-control-active", Ui, (55, 55, 55);
    /// What is selected: a list row, a selection inside a field.
    UiAccent = "ui_accent", "scheme-color-ui-accent", Ui, (0, 92, 128);
    /// The main text of the interface.
    UiText = "ui_text", "scheme-color-ui-text", Ui, (180, 180, 180);
    /// Muted text: captions, explanations.
    UiTextDim = "ui_text_dim", "scheme-color-ui-text-dim", Ui, (140, 140, 140);
    /// Text under the cursor and on something pressed.
    UiTextStrong = "ui_text_strong", "scheme-color-ui-text-strong", Ui, (240, 240, 240);
    /// A link.
    UiLink = "ui_link", "scheme-color-ui-link", Ui, (90, 170, 255);

    // --- icon theme tokens ---
    /// The outline and contours of icons.
    IconStroke = "icon_stroke", "scheme-color-icon-stroke", Icons, (0, 0, 0);
    /// The neutral body fill of icons.
    IconNeutral = "icon_neutral", "scheme-color-icon-neutral", Icons, (188, 188, 188);
    /// The universal accent of icons.
    IconAccent = "icon_accent", "scheme-color-icon-accent", Icons, (24, 242, 242);
    /// A translucent dimmed underlay.
    IconDimmed = "icon_dimmed", "scheme-color-icon-dimmed", Icons, (124, 124, 124);
    /// The first accent of sketch icons.
    IconSketchPrimary = "icon_sketch_primary", "scheme-color-icon-sketch-primary", Icons, (24, 242, 242);
    /// The second accent of sketch icons.
    IconSketchSecondary = "icon_sketch_secondary", "scheme-color-icon-sketch-secondary", Icons, (38, 38, 38);
    /// The first accent of constraint icons.
    IconConstraintPrimary = "icon_constraint_primary", "scheme-color-icon-constraint-primary", Icons, (242, 97, 24);
    /// The second accent of constraint icons.
    IconConstraintSecondary = "icon_constraint_secondary", "scheme-color-icon-constraint-secondary", Icons,
        (51, 51, 51);
    /// The first accent of part icons.
    IconPartPrimary = "icon_part_primary", "scheme-color-icon-part-primary", Icons, (24, 242, 242);
    /// The second accent of part icons.
    IconPartSecondary = "icon_part_secondary", "scheme-color-icon-part-secondary", Icons, (242, 170, 24);
    /// The first accent of assembly icons.
    IconAssemblyPrimary = "icon_assembly_primary", "scheme-color-icon-assembly-primary", Icons, (24, 242, 242);
    /// The second accent of assembly icons.
    IconAssemblySecondary = "icon_assembly_secondary", "scheme-color-icon-assembly-secondary", Icons, (242, 170, 24);
    /// The first accent of datum icons.
    IconDatumPrimary = "icon_datum_primary", "scheme-color-icon-datum-primary", Icons, (24, 242, 242);
    /// The second accent of datum icons.
    IconDatumSecondary = "icon_datum_secondary", "scheme-color-icon-datum-secondary", Icons, (242, 170, 24);
}

/// The CSS variables an icon theme may write, each answered by one role.
const TOKENS: &[TokenRow] = &[
    TokenRow { role: Role::IconStroke, token: "icon-stroke" },
    TokenRow { role: Role::IconNeutral, token: "icon-neutral" },
    TokenRow { role: Role::IconAccent, token: "icon-accent" },
    TokenRow { role: Role::IconDimmed, token: "icon-dimmed" },
    TokenRow { role: Role::IconSketchPrimary, token: "icon-sketch-primary" },
    TokenRow { role: Role::IconSketchSecondary, token: "icon-sketch-secondary" },
    TokenRow { role: Role::IconConstraintPrimary, token: "icon-constraint-primary" },
    TokenRow { role: Role::IconConstraintSecondary, token: "icon-constraint-secondary" },
    TokenRow { role: Role::IconPartPrimary, token: "icon-part-primary" },
    TokenRow { role: Role::IconPartSecondary, token: "icon-part-secondary" },
    TokenRow { role: Role::IconAssemblyPrimary, token: "icon-assembly-primary" },
    TokenRow { role: Role::IconAssemblySecondary, token: "icon-assembly-secondary" },
    TokenRow { role: Role::IconDatumPrimary, token: "icon-datum-primary" },
    TokenRow { role: Role::IconDatumSecondary, token: "icon-datum-secondary" },
];

impl Role {
    /// The name a scheme file writes for the role (`sketch_line`).
    #[must_use]
    pub const fn name(self) -> &'static str {
        self.row().name
    }

    /// The role a scheme file names, or none for a name the program does not know.
    #[must_use]
    pub fn from_name(name: &str) -> Option<Role> {
        Role::ALL.iter().copied().find(|role| role.name() == name)
    }

    /// The catalogue key of the role's caption in the scheme editor (`scheme-color-sketch-line`).
    #[must_use]
    pub const fn key(self) -> Key {
        self.row().key
    }

    /// The editor group of the role.
    #[must_use]
    pub const fn group(self) -> RoleGroup {
        self.row().group
    }

    /// The colour of the role in the dark scheme.
    #[must_use]
    pub const fn dark(self) -> Rgb {
        self.row().dark
    }

    /// The icon token the role answers (`icon-stroke`), for the roles of the icon group.
    #[must_use]
    pub fn token(self) -> Option<&'static str> {
        TOKENS.iter().find(|row| row.role == self).map(|row| row.token)
    }

    /// The role that answers an icon token, written with or without the leading `--`.
    #[must_use]
    pub fn from_token(token: &str) -> Option<Role> {
        let bare = token.strip_prefix("--").unwrap_or(token);
        TOKENS.iter().find(|row| row.token == bare).map(|row| row.role)
    }

    /// Every icon token, in the order the icon theme format lists them.
    #[must_use]
    pub fn tokens() -> Vec<&'static str> {
        TOKENS.iter().map(|row| row.token).collect()
    }
}

/// A group of the scheme editor. The groups of the sketch stand under one heading ([`RoleGroup::section`]), so a
/// person setting up the sketch finds its lines, points, constraints, dimensions, contours and snaps in one place. The
/// interface group comes after the canvas groups: it takes effect only when the scheme paints the interface.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum RoleGroup {
    /// Window, panels and text over the canvas.
    Window,
    /// The grid and the axes of the 3D view.
    Grid,
    /// Sketch lines by their kind.
    SketchLines,
    /// Sketch lines by their state.
    SketchLineStates,
    /// Sketch points.
    SketchPoints,
    /// Sketch constraints.
    Constraints,
    /// Dimensions.
    Dims,
    /// Contours.
    Contours,
    /// Snaps and the axes of the sketch.
    SketchSnap,
    /// Selection and hover.
    Select,
    /// Bodies.
    Body,
    /// The roles of faces inside an operation.
    Faces,
    /// Planes and datums.
    Planes,
    /// Tool previews.
    Preview,
    /// Assembly.
    Assembly,
    /// The state colours of the window: captions of the panels, the tone of the messages.
    States,
    /// The two answers of a command.
    Actions,
    /// The view cube.
    Viewcube,
    /// The interface itself.
    Ui,
    /// Icon tokens.
    Icons,
}

/// A heading of the scheme editor that holds several groups.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum RoleSection {
    /// The sketch: its lines, points, constraints, dimensions, contours, snaps and axes.
    Sketch,
}

impl RoleSection {
    /// The catalogue key of the heading.
    #[must_use]
    pub const fn key(self) -> Key {
        match self {
            RoleSection::Sketch => key!("scheme-section-sketch"),
        }
    }
}

impl RoleGroup {
    /// Every group, in editor order.
    pub const ALL: &'static [RoleGroup] = &[
        RoleGroup::Window,
        RoleGroup::Grid,
        RoleGroup::SketchLines,
        RoleGroup::SketchLineStates,
        RoleGroup::SketchPoints,
        RoleGroup::Constraints,
        RoleGroup::Dims,
        RoleGroup::Contours,
        RoleGroup::SketchSnap,
        RoleGroup::Select,
        RoleGroup::Body,
        RoleGroup::Faces,
        RoleGroup::Planes,
        RoleGroup::Preview,
        RoleGroup::Assembly,
        RoleGroup::States,
        RoleGroup::Actions,
        RoleGroup::Viewcube,
        RoleGroup::Ui,
        RoleGroup::Icons,
    ];

    /// The catalogue key of the group's caption (`scheme-group-window`).
    #[must_use]
    pub const fn key(self) -> Key {
        match self {
            RoleGroup::Window => key!("scheme-group-window"),
            RoleGroup::Grid => key!("scheme-group-grid"),
            RoleGroup::SketchLines => key!("scheme-group-sketch-lines"),
            RoleGroup::SketchLineStates => key!("scheme-group-sketch-line-states"),
            RoleGroup::SketchPoints => key!("scheme-group-sketch-points"),
            RoleGroup::Constraints => key!("scheme-group-constraints"),
            RoleGroup::Dims => key!("scheme-group-dims"),
            RoleGroup::Contours => key!("scheme-group-contours"),
            RoleGroup::SketchSnap => key!("scheme-group-sketch-snap"),
            RoleGroup::Select => key!("scheme-group-select"),
            RoleGroup::Body => key!("scheme-group-body"),
            RoleGroup::Faces => key!("scheme-group-faces"),
            RoleGroup::Planes => key!("scheme-group-planes"),
            RoleGroup::Preview => key!("scheme-group-preview"),
            RoleGroup::Assembly => key!("scheme-group-assembly"),
            RoleGroup::States => key!("scheme-group-states"),
            RoleGroup::Actions => key!("scheme-group-actions"),
            RoleGroup::Viewcube => key!("scheme-group-viewcube"),
            RoleGroup::Ui => key!("scheme-group-ui"),
            RoleGroup::Icons => key!("scheme-group-icons"),
        }
    }

    /// The heading the group stands under, when it has one.
    #[must_use]
    pub const fn section(self) -> Option<RoleSection> {
        match self {
            RoleGroup::SketchLines
            | RoleGroup::SketchLineStates
            | RoleGroup::SketchPoints
            | RoleGroup::Constraints
            | RoleGroup::Dims
            | RoleGroup::Contours
            | RoleGroup::SketchSnap => Some(RoleSection::Sketch),
            RoleGroup::Window
            | RoleGroup::Grid
            | RoleGroup::Select
            | RoleGroup::Body
            | RoleGroup::Faces
            | RoleGroup::Planes
            | RoleGroup::Preview
            | RoleGroup::Assembly
            | RoleGroup::States
            | RoleGroup::Actions
            | RoleGroup::Viewcube
            | RoleGroup::Ui
            | RoleGroup::Icons => None,
        }
    }

    /// The roles of the group, in editor order.
    #[must_use]
    pub fn roles(self) -> Vec<Role> {
        Role::ALL.iter().copied().filter(|role| role.group() == self).collect()
    }
}
