//! The icons the program draws, named by what they stand for.
//!
//! The list is written here once, each id with the path of its file inside a theme (`icons/sketch/line.svg`). Themes,
//! the cascade, the gallery and the checks walk [`IconId::ALL`]; nothing scans source text to learn the list.

use qymcad_phrase::{Key, key};

/// The folder of a theme the icon files live in.
pub const ICONS_FOLDER: &str = "icons";

macro_rules! icons {
    ($( $(#[doc = $doc:literal])+ $id:ident = $path:literal; )+) => {
        /// An icon of the program.
        #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
        pub enum IconId {
            $( $(#[doc = $doc])+ $id, )+
        }

        impl IconId {
            /// Every icon, in the order of the gallery.
            pub const ALL: &'static [IconId] = &[ $( IconId::$id, )+ ];

            /// The path of the icon inside `icons/`, without `.svg` (`sketch/line`).
            #[must_use]
            pub const fn path(self) -> &'static str {
                match self {
                    $( IconId::$id => $path, )+
                }
            }
        }
    };
}

icons! {
    // --- Sketch creation ---
    /// Sketch: select.
    SketchSelect = "sketch/select";
    /// Sketch: point.
    SketchPoint = "sketch/point";
    /// Sketch: line.
    SketchLine = "sketch/line";
    /// Sketch: rect.
    SketchRect = "sketch/rect";
    /// Sketch: circle.
    SketchCircle = "sketch/circle";
    /// Sketch: arc.
    SketchArc = "sketch/arc";
    /// Sketch: polygon.
    SketchPolygon = "sketch/polygon";
    /// Sketch: slot.
    SketchSlot = "sketch/slot";
    /// Sketch: ellipse.
    SketchEllipse = "sketch/ellipse";
    /// Sketch: spline.
    SketchSpline = "sketch/spline";
    /// Sketch: text.
    SketchText = "sketch/text";
    /// Sketch: construction.
    SketchConstruction = "sketch/construction";
    /// Sketch: the curves clicked one by one turned into construction.
    SketchConstructionPick = "sketch/construction_pick";

    // --- Sketch modification ---
    /// Sketch: fillet.
    SketchFillet = "sketch/fillet";
    /// Sketch: chamfer.
    SketchChamfer = "sketch/chamfer";
    /// Sketch: trim.
    SketchTrim = "sketch/trim";
    /// Sketch: cut to the clipboard.
    SketchClipCut = "sketch/clip_cut";
    /// Sketch: extend.
    SketchExtend = "sketch/extend";
    /// Sketch: break.
    SketchBreak = "sketch/break";
    /// Sketch: offset.
    SketchOffset = "sketch/offset";
    /// Sketch: mirror.
    SketchMirror = "sketch/mirror";
    /// Sketch: copy.
    SketchCopy = "sketch/copy";
    /// Sketch: paste the copied curves.
    SketchPaste = "sketch/paste";
    /// Sketch: copy to the clipboard.
    SketchClipCopy = "sketch/clip_copy";
    /// Sketch: array linear.
    SketchArrayLinear = "sketch/array_linear";
    /// Sketch: array circular.
    SketchArrayCircular = "sketch/array_circular";
    /// Sketch: a pattern along a path.
    SketchArrayPath = "sketch/array_path";
    /// Sketch: delete.
    SketchDelete = "sketch/delete";
    /// Sketch: move.
    SketchMove = "sketch/move";
    /// Sketch: rotate.
    SketchRotate = "sketch/rotate";
    /// Sketch: scale.
    SketchScale = "sketch/scale";
    /// Sketch: measure.
    SketchMeasure = "sketch/measure";
    /// Sketch: project.
    SketchProject = "sketch/project";
    /// Sketch: dim linear.
    SketchDimLinear = "sketch/dim_linear";
    /// Sketch: dim angle.
    SketchDimAngle = "sketch/dim_angle";
    /// Sketch: dim radius.
    SketchDimRadius = "sketch/dim_radius";
    /// Sketch: arc length dimension.
    SketchDimArcLength = "sketch/dim_arc_length";
    /// Sketch: tangent dimension between two edges.
    SketchDimEdgeDistance = "sketch/dim_edge_distance";

    // --- Sketch constraints ---
    /// Constraint: coincident.
    ConstraintCoincident = "constraint/coincident";
    /// Constraint: horizontal.
    ConstraintHorizontal = "constraint/horizontal";
    /// Constraint: vertical.
    ConstraintVertical = "constraint/vertical";
    /// Constraint: parallel.
    ConstraintParallel = "constraint/parallel";
    /// Constraint: perpendicular.
    ConstraintPerpendicular = "constraint/perpendicular";
    /// Constraint: equal.
    ConstraintEqual = "constraint/equal";
    /// Constraint: collinear.
    ConstraintCollinear = "constraint/collinear";
    /// Constraint: concentric.
    ConstraintConcentric = "constraint/concentric";
    /// Constraint: tangent.
    ConstraintTangent = "constraint/tangent";
    /// Constraint: symmetric.
    ConstraintSymmetric = "constraint/symmetric";
    /// Constraint: midpoint.
    ConstraintMidpoint = "constraint/midpoint";
    /// Constraint: lock.
    ConstraintLock = "constraint/lock";

    // --- Datums & Planes ---
    /// Datum: plane.
    DatumPlane = "datum/plane";
    /// Datum: point.
    DatumPoint = "datum/point";
    /// Datum: axis.
    DatumAxis = "datum/axis";
    /// Datum: sketch pick plane.
    SketchPickPlane = "datum/sketch_pick_plane";

    // --- 3D Solids ---
    /// Part: extrude.
    PartExtrude = "part/extrude";
    /// Part: cut by an extrusion.
    PartCut = "part/cut";
    /// Part: back to picking contours for the active command.
    PartContourReselect = "part/contour_reselect";
    /// Part: revolve.
    PartRevolve = "part/revolve";
    /// Part: sweep.
    PartSweep = "part/sweep";
    /// Part: loft.
    PartLoft = "part/loft";
    /// Part: fillet.
    PartFillet = "part/fillet";
    /// Part: chamfer.
    PartChamfer = "part/chamfer";
    /// Part: shell.
    PartShell = "part/shell";
    /// Part: hole.
    PartHole = "part/hole";
    /// Part: draft.
    PartDraft = "part/draft";
    /// Part: section.
    PartSection = "part/section";
    /// Part: thread.
    PartThread = "part/thread";
    /// Part: push face.
    PartPushFace = "part/push_face";
    /// Part: remove face.
    PartRemoveFace = "part/remove_face";
    /// Part: split body.
    PartSplitBody = "part/split_body";
    /// Part: move a body (its gizmo).
    PartMoveBody = "part/move_body";
    /// Part: make a piece of a body a part of its own.
    PartPieceToPart = "part/piece_to_part";
    /// Part: split face.
    PartSplitFace = "part/split_face";
    /// Part: thicken.
    PartThicken = "part/thicken";
    /// Part: face copy.
    PartFaceCopy = "part/face_copy";
    /// Part: measure.
    PartMeasure = "part/measure";

    // --- 3D Primitives ---
    /// Part: box.
    PartBox = "part/box";
    /// Part: cylinder.
    PartCylinder = "part/cylinder";
    /// Part: sphere.
    PartSphere = "part/sphere";
    /// Part: cone.
    PartCone = "part/cone";
    /// Part: torus.
    PartTorus = "part/torus";
    /// Part: prism.
    PartPrism = "part/prism";

    // --- Booleans ---
    /// Part: boolean bodies.
    PartBooleanBodies = "part/boolean_bodies";

    // --- Surfaces ---
    /// Part: offset surface.
    PartOffsetSurface = "part/offset_surface";
    /// Part: surface replace.
    PartSurfaceReplace = "part/surface_replace";
    /// Part: patch.
    PartPatch = "part/patch";
    /// Part: stitch.
    PartStitch = "part/stitch";
    /// Part: trim surface.
    PartTrimSurface = "part/trim_surface";
    /// Part: recognise.
    PartRecognise = "part/recognise";

    // --- 3D Patterns ---
    /// Part: array linear.
    PartArrayLinear = "part/array_linear";
    /// Part: array circular.
    PartArrayCircular = "part/array_circular";
    /// Part: mirror.
    PartMirror = "part/mirror";

    // --- Assembly ---
    /// Assembly: new part.
    AssemblyNewPart = "assembly/new_part";
    /// Assembly: new subassembly.
    AssemblyNewSubassembly = "assembly/new_subassembly";
    /// Assembly: insert component.
    AssemblyInsertComponent = "assembly/insert_component";
    /// Assembly: joint.
    AssemblyJoint = "assembly/joint";
    /// Assembly: rigid joint.
    AssemblyRigidJoint = "assembly/rigid_joint";
    /// Assembly: ground.
    AssemblyGround = "assembly/ground";
    /// Assembly: group.
    AssemblyGroup = "assembly/group";
    /// Assembly: width.
    AssemblyWidth = "assembly/width";
    /// Assembly: tangent.
    AssemblyTangent = "assembly/tangent";
    /// Assembly: relation.
    AssemblyRelation = "assembly/relation";
    /// Assembly: array linear.
    AssemblyArrayLinear = "assembly/array_linear";
    /// Assembly: array circular.
    AssemblyArrayCircular = "assembly/array_circular";
    /// Assembly: mirror.
    AssemblyMirror = "assembly/mirror";
    /// Assembly: section.
    AssemblySection = "assembly/section";

    // --- Machining ---
    /// Machining: the workbench, an end mill over a stock with a pocket.
    MachiningBench = "machining/machining";
    /// Machining: bring a part in, a part lowered onto the table of the machine.
    MachiningBringIn = "machining/bring_in";
    /// Machining: a setup, a part in a see-through stock on the table, the zero at a corner of its top.
    MachiningSetup = "machining/setup";
    /// Machining: a 2D contour, a path running round the top of a part on the table, the cutter on it.
    MachiningContour = "machining/contour";
    /// Machining: a 2D pocket, a part with a recess in its top, rings of a path inside it, the cutter on them.
    MachiningPocket = "machining/pocket";
    /// Machining: facing, the top of a stock taken down in rows side by side, the cutter on the last of them.
    MachiningFace = "machining/face";
    /// Machining: clear flat areas.
    MachiningFlats = "machining/flats";
    /// Machining: a slot, a groove of round ends cut along a line in the top of a part, the cutter at its end.
    MachiningSlot = "machining/slot";
    /// Machining: drilling, a part with holes in its top, a drill over one of them on its way down.
    MachiningDrill = "machining/drill";
    /// Machining: engraving, a line of a sketch cut into the top of a part, the cutter on it.
    MachiningEngrave = "machining/engrave";
    /// Machining: V-carving, a groove of a V in section cut by a cone, deeper where it is wider.
    MachiningVCarve = "machining/v_carve";
    /// Machining: roughing by layers, a stock standing in steps over the part inside it, an end mill on a step.
    MachiningRough3d = "machining/rough_3d";
    /// Machining: the waterline, a steep wall ringed by levels, a ball end mill at its side.
    MachiningWaterline = "machining/waterline";
    /// Machining: parallel rows, a wavy surface with a row along it, a ball end mill on the row.
    MachiningParallel = "machining/parallel";
    /// Machining: a drawing projected, a line over a dome and the same line cut into it.
    MachiningProject = "machining/project";
    /// Machining: the pencil, a line along the joint of two walls and a floor, a small ball end mill on it.
    MachiningPencil = "machining/pencil";
    /// Machining: chamfer, the top edge of a block bevelled by a cone.
    MachiningChamfer = "machining/chamfer";
    /// Machining: boring, a wide hole cut open, an end mill in it over the helix it went down.
    MachiningBore = "machining/bore";
    /// Machining: thread milling, a hole cut open with a thread in its walls, the tooth of a thread mill in one groove.
    MachiningThread = "machining/thread_mill";
    /// Machining: a step done by hand between the operations, a hand over the table of the machine.
    MachiningManual = "machining/manual_step";
    /// Machining: a clamp, a strap over the edge of a stock on the table with its bolt standing out of it.
    MachiningFixture = "machining/fixture";
    /// Machining: a setup played without a machine, a part half cut under the cutter, a triangle of playing beside it.
    MachiningSimulate = "machining/simulate";
    /// Machining: the machine the project is written for, a spindle in its gantry over a table.
    MachiningMachine = "machining/machine";
    /// Machining: the files of the machines and the controllers, a page of words beside a control panel.
    MachiningKits = "machining/kits";
    /// Machining: the holes of a part found, a magnifying glass over a plate with holes.
    MachiningFindHoles = "machining/find_holes";
    /// Machining: the programs written, a page of a program with an arrow down out of it.
    MachiningProgram = "machining/program";
    /// Machining: a template of operations, a stack of pages of steps drawn dashed, a mark of laying beside them.
    MachiningTemplate = "machining/template";
    /// Machining: copies of an operation, a part outlined on a sheet and the same outline dashed in a grid beside it.
    MachiningPattern = "machining/pattern";
    /// Machining: a copy against its body in the CAD, a solid box beside the same box dashed with a corner changed.
    MachiningCompare = "machining/compare";
}

impl IconId {
    /// The icon of a path inside `icons/`, with or without `.svg`, or none for a file no icon of the program has.
    #[must_use]
    pub fn from_path(path: &str) -> Option<IconId> {
        let bare = path.trim().trim_start_matches('/').trim_end_matches(".svg");
        IconId::ALL.iter().copied().find(|id| id.path() == bare)
    }

    /// The file name of the icon inside a theme (`icons/sketch/line.svg`).
    #[must_use]
    pub fn file(self) -> String {
        format!("{ICONS_FOLDER}/{}.svg", self.path())
    }

    /// The gallery category of the icon.
    #[must_use]
    pub fn category(self) -> IconCategory {
        let folder = self.path().split('/').next().unwrap_or_default();
        IconCategory::ALL.iter().copied().find(|category| category.folder() == folder).unwrap_or(IconCategory::Part)
    }
}

/// A category of the icon gallery: the first folder of an icon's path.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum IconCategory {
    /// Sketch tools.
    Sketch,
    /// Sketch constraints.
    Constraint,
    /// Datums and view.
    Datum,
    /// Part tools.
    Part,
    /// Assembly tools.
    Assembly,
    /// Machining tools.
    Machining,
}

impl IconCategory {
    /// Every category, in gallery order.
    pub const ALL: &'static [IconCategory] = &[
        IconCategory::Sketch,
        IconCategory::Constraint,
        IconCategory::Part,
        IconCategory::Assembly,
        IconCategory::Machining,
        IconCategory::Datum,
    ];

    /// The folder of the category inside `icons/`.
    #[must_use]
    pub const fn folder(self) -> &'static str {
        match self {
            IconCategory::Sketch => "sketch",
            IconCategory::Constraint => "constraint",
            IconCategory::Datum => "datum",
            IconCategory::Part => "part",
            IconCategory::Assembly => "assembly",
            IconCategory::Machining => "machining",
        }
    }

    /// The catalogue key of the gallery filter of the category.
    #[must_use]
    pub const fn key(self) -> Key {
        match self {
            IconCategory::Sketch => key!("icontheme-mgr-filter-sketch"),
            IconCategory::Constraint => key!("icontheme-mgr-filter-constraint"),
            IconCategory::Datum => key!("icontheme-mgr-filter-datum"),
            IconCategory::Part => key!("icontheme-mgr-filter-part"),
            IconCategory::Assembly => key!("icontheme-mgr-filter-assembly"),
            IconCategory::Machining => key!("icontheme-mgr-filter-machining"),
        }
    }
}
