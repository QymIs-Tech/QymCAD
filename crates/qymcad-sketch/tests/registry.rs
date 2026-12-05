//! The Sketch registered alone, against the help on disk: every command takes a registered tool or runs an action of
//! the workbench and opens an article that exists, every tool carries a contract without a gap against its spec, every
//! tool is taken by a row or by a press of the view (the drags), and a tool taken by a row with no preset shows that row's name, icon and article.
//! The words are not checked here: the catalogue stage adds the keys this crate introduces.

use std::path::PathBuf;
use std::sync::Arc;

use qymcad_phrase::MessageKey;
use qymcad_pick::WantKind;
use qymcad_sketch::{SketchBench, SketchTool};
use qymcad_tool::{
    AddOnSwitches, ArticleRef, ArticleShelf, Registry, Runs, Shelves, ToolId, ToolRun, WordShelf, Workbench,
};

/// The program's help in English, as the files of the tree hold it.
struct HelpOnDisk {
    root: PathBuf,
}

impl ArticleShelf for HelpOnDisk {
    fn has(&self, article: &ArticleRef) -> bool {
        match article {
            ArticleRef::Builtin(id) => self.root.join(format!("{}.md", id.as_str())).is_file(),
            ArticleRef::Plugin(_) => false,
        }
    }
}

/// A catalogue that holds every key.
struct EveryWord;

impl WordShelf for EveryWord {
    fn has(&self, _key: &MessageKey) -> bool {
        true
    }
}

fn registry() -> Registry {
    let bench: Arc<dyn Workbench> = Arc::new(SketchBench::new().expect("the Sketch's own data is sound"));
    let help = HelpOnDisk { root: PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../docs/help/en") };
    let shelves = Shelves { articles: &help, words: &EveryWord };
    match Registry::build(&[bench], &AddOnSwitches::default(), &shelves) {
        Ok(registry) => registry,
        Err(errors) => panic!("the Sketch does not register: {errors:#?}"),
    }
}

#[test]
fn the_sketch_registers_every_command_and_every_tool_under_contract() {
    let registry = registry();
    assert!(registry.tools_without_contract().is_empty(), "tools without a contract");
}

/// The rows that take a tool, with the preset they take it with.
fn rows_taking<'r>(registry: &'r Registry, tool: &ToolId) -> Vec<&'r ToolRun> {
    registry
        .commands()
        .rows()
        .filter_map(|row| match &row.runs {
            Runs::Tool(run) if run.tool == *tool => Some(run),
            Runs::Tool(_) | Runs::Action(_) | Runs::Press(_) => None,
        })
        .collect()
}

#[test]
fn every_tool_of_the_sketch_is_taken_by_a_command_row() {
    let registry = registry();
    let untaken: Vec<ToolId> = registry
        .tools()
        .iter()
        .map(|tool| tool.spec().id.clone())
        .filter(|id| rows_taking(&registry, id).is_empty())
        .filter(|id| !registry.grabs().any(|grab| grab.item.tool.tool == *id))
        .collect();
    assert!(untaken.is_empty(), "tools no button, menu item, search row or press of the view takes: {untaken:?}");
}

#[test]
fn every_tool_taken_by_a_plain_row_shows_the_head_of_that_row() {
    let registry = registry();
    let mut drifted = Vec::new();
    for tool in registry.tools().iter() {
        let head = &tool.spec().head;
        let plain = registry
            .commands()
            .rows()
            .find(|row| matches!(&row.runs, Runs::Tool(run) if run.tool == tool.spec().id && run.preset.is_none()));
        if let Some(row) = plain
            && (row.name != head.name || row.icon != head.icon || row.help != head.help)
        {
            drifted.push(tool.spec().id.clone());
        }
    }
    assert!(drifted.is_empty(), "tools whose bar shows another name, icon or article than their row: {drifted:?}");
}

/// THE DRAG OF THE VIEW OPENS THE ARTICLE OF THE ARROW it is worked with: the tool a press of the view takes to move
/// geometry (`drag`) shows the article of the arrow's row. Red before: it showed the constraints article, the head of
/// a tool no tool row takes having fallen back to the constraint tool's without a word.
#[test]
fn the_drag_of_the_view_opens_the_article_of_the_arrow() {
    let registry = registry();
    let arrow = registry
        .commands()
        .rows()
        .find(|row| matches!(&row.runs, Runs::Action(_)))
        .map(|row| row.help.clone())
        .expect("the arrow's row");
    let drag = registry
        .tools()
        .iter()
        .find(|tool| tool.spec().id.tool.as_str() == "drag")
        .map(|tool| tool.spec().head.help.clone())
        .expect("the drag of the view");
    assert_eq!(drag, arrow, "the drag opens another article than the arrow's");
}

/// The kinds of the view that are things of a body: a face, an edge, a vertex, a whole body, a sheet on a face, an
/// axis (a straight edge or the axis of a round face is one).
const OF_A_BODY: [WantKind; 8] = [
    WantKind::Face,
    WantKind::Edge,
    WantKind::SharpEdge,
    WantKind::Corner,
    WantKind::AnyVertex,
    WantKind::Body,
    WantKind::SheetFirst,
    WantKind::Axis,
];

/// ONLY THE PROJECTION OF THE SKETCH WANTS A THING OF A BODY: no slot of any other tool of the Sketch wants a face, an
/// edge, a vertex, a body or an axis of a body, so no other tool lights one under the pointer or takes one - an edge
/// comes into a sketch by the projection alone. Reported behaviour: the dimension tool lit the edges of the model in a
/// sketch, took one and laid its projection as construction by itself.
#[test]
fn only_the_projection_of_the_sketch_wants_a_thing_of_a_body() {
    let registry = registry();
    let mut wanting = Vec::new();
    for tool in registry.tools().iter() {
        let spec = tool.spec();
        if spec.id.tool.as_str() == SketchTool::Project.code() {
            continue;
        }
        for slot in &spec.slots {
            for kind in OF_A_BODY.iter().filter(|kind| slot.wants.takes(**kind)) {
                wanting.push(format!("{}/{}: {kind:?}", spec.id.tool.as_str(), slot.key.as_str()));
            }
        }
    }
    assert!(wanting.is_empty(), "slots of the Sketch that want a thing of a body:\n{}", wanting.join("\n"));
}
