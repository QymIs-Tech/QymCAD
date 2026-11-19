//! The example plugin `qymcad.box`: one workbench, `boxes`, with one command taking one tool, `box`, which lays a
//! box in the part worked in. Its three fields (width, depth, height) are typed at the geometry; Enter applies the
//! box as one undo step through the document-write grant.
//!
//! It asks for `ui` (it registers a bench, a command and a tool), `doc-read` (it reads which part is worked in) and
//! `doc-ops` (its tool's product changes the document). The package's folder holds the manifest, the words
//! and the help it is shipped with.

use qymcad_plugin_sdk::state::{self, StateMiss};
use qymcad_plugin_sdk::wit::qymcad::plugin::requests::{
    BoxSize, Combine, FeatureCode, FeatureOp, FeatureSpec, NewFeature, NodePlace, OpRequest, PrimitiveShape,
    PrimitiveSpec,
};
use qymcad_plugin_sdk::wit::qymcad::plugin::types::{FeatureField, Placement, Point3, Refusal, ValueInput, Vector3};
use qymcad_plugin_sdk::wit::qymcad::plugin::ui_types::{
    ArticleRef, BenchDecl, CommandPlace, CommandRow, Draft, DraftRefusal, FeatureNumber, FieldAnchor, FieldDefault,
    FieldSpec, FieldValue, IconRef, InputRef, Lit, Naming, Needs, OpKind, Product, ProductKind, Runs, Shelf, Shown,
    ToolHead, ToolRef, ToolRun, ToolSpec, ToolStart, ToolState,
};
use qymcad_plugin_sdk::words::own;
use qymcad_plugin_sdk::{Plugin, Tool, View, Workbench, command_spec};

/// The code of the workbench.
const BENCH: &str = "boxes";

/// The code of the tool and of the command taking it.
const TOOL: &str = "box";

/// The program's icon of a box.
const ICON: &str = "part/box";

/// The help article of the plugin, `help/en/box.md` in its folder.
const ARTICLE: &str = "box";

/// One field of the tool: its code, the box size it gives, its caption's key, and the length it starts with.
struct Side {
    key: &'static str,
    field: FeatureField,
    caption: &'static str,
    start_mm: f64,
}

/// The fields of the tool, in the order they are shown: a 20 x 20 x 20 mm cube until a size is typed.
const SIDES: [Side; 3] = [
    Side { key: "width", field: FeatureField::Width, caption: "field-width", start_mm: 20.0 },
    Side { key: "depth", field: FeatureField::Depth, caption: "field-depth", start_mm: 20.0 },
    Side { key: "height", field: FeatureField::Height, caption: "field-height", start_mm: 20.0 },
];

/// The plugin.
#[derive(Default)]
struct Boxes;

impl Plugin for Boxes {
    fn workbenches(&self) -> Vec<Workbench> {
        let decl = BenchDecl {
            id: BENCH.to_owned(),
            name: own("bench-name"),
            icon: IconRef::Builtin(ICON.to_owned()),
            help: ArticleRef::Own(ARTICLE.to_owned()),
            default: Lit::On,
        };
        let command = CommandRow {
            bench: BENCH.to_owned(),
            id: TOOL.to_owned(),
            name: own("tool-name"),
            hint: own("tool-hint"),
            icon: IconRef::Builtin(ICON.to_owned()),
            help: ArticleRef::Own(ARTICLE.to_owned()),
            hotkey: None,
            group: None,
            shelf: Shelf::Bar,
            places: vec![CommandPlace::Toolbar],
            needs: Needs::InPart,
            runs: Runs::Tool(ToolRun { tool: tool_ref(), preset: None }),
        };
        vec![Workbench { decl, commands: vec![command], tools: vec![Box::new(BoxTool)] }]
    }
}

/// The reference of the tool.
fn tool_ref() -> ToolRef {
    ToolRef { bench: BENCH.to_owned(), tool: TOOL.to_owned() }
}

/// The tool laying a box.
struct BoxTool;

impl Tool for BoxTool {
    fn spec(&self) -> ToolSpec {
        let head = ToolHead {
            name: own("tool-name"),
            icon: IconRef::Builtin(ICON.to_owned()),
            help: ArticleRef::Own(ARTICLE.to_owned()),
        };
        let mut spec = command_spec(tool_ref(), head, ProductKind::Operation(OpKind::Feature(FeatureCode::Primitive)));
        spec.fields = SIDES.iter().map(field_of).collect();
        spec
    }

    fn start(&self, start: ToolStart, _view: &View) -> Result<ToolState, Refusal> {
        state::taken(&start.origin).map_err(|miss| miss.refusal())
    }

    fn request(&self, state: ToolState, view: &View) -> Draft {
        let size = match sizes(&state) {
            Ok(size) => size,
            // A state that does not read is refused as a whole: Enter says why and keeps the tool, writing nothing.
            Err(miss) => return Draft::Refused(DraftRefusal { refusal: miss.refusal(), at: InputRef::Whole }),
        };
        let part = view.path().last().copied().unwrap_or_else(|| view.info().root);
        let spec =
            PrimitiveSpec { shape: PrimitiveShape::Box(size), placement: at_origin(), combine: Combine::NewBody };
        let feature = NewFeature { spec: FeatureSpec::Primitive(spec), part, place: NodePlace::AtBar };
        Draft::Ready(Product::Operation(OpRequest::Feature(FeatureOp::Create(feature))))
    }
}

/// The field of one side: a length of the box node, typed in the box, nameable.
fn field_of(side: &Side) -> FieldSpec {
    FieldSpec {
        key: side.key.to_owned(),
        caption: own(side.caption),
        value: FieldValue::Feature(FeatureNumber { kind: FeatureCode::Primitive, field: side.field }),
        default: FieldDefault::Number(side.start_mm),
        anchor: FieldAnchor::InBox,
        naming: Naming::Nameable,
        shown: Shown::Always,
    }
}

/// The value of one side: the text typed into its field, read by the host as a formula, or the length it starts
/// with while nothing is typed.
fn side_value(state: &ToolState, side: &Side) -> Result<ValueInput, StateMiss> {
    Ok(match state::field_text(state, side.key)? {
        Some(text) => ValueInput::Formula(text),
        None => ValueInput::Literal(side.start_mm),
    })
}

/// The size of the box the fields of `state` give.
fn sizes(state: &ToolState) -> Result<BoxSize, StateMiss> {
    let [width, depth, height] = &SIDES;
    Ok(BoxSize {
        width: side_value(state, width)?,
        depth: side_value(state, depth)?,
        height: side_value(state, height)?,
    })
}

/// The placement of the box: at the origin of its part, along the part's axes.
fn at_origin() -> Placement {
    Placement {
        origin: Point3 { x: 0.0, y: 0.0, z: 0.0 },
        x_axis: Vector3 { x: 1.0, y: 0.0, z: 0.0 },
        z_axis: Vector3 { x: 0.0, y: 0.0, z: 1.0 },
    }
}

qymcad_plugin_sdk::plugin!(Boxes);
