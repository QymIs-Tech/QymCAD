//! The one catalogue of commands ([`qymcad_tool::Commands`]) as the bars and the keys read it: a command is one row,
//! a row registered twice is kept once in the place it came first; the bar of a workbench is the catalogue's order
//! with no set kept, the person's order first with a set - a row never placed standing after the row the catalogue
//! puts before it, the rows put into "More" off the bar in the same order, a code removed since the set was kept passed
//! over - and a caption stands before each group of buttons; a key runs the very row its button runs.

use qymcad_help::ArticleId;
use qymcad_home::Platform;
use qymcad_phrase::{MessageKey, key};
use qymcad_settings::BarSet;
use qymcad_settings::HotkeySettings;
use qymcad_settings::hotkeys::{AreaId, Chord, KeyPress, PlatformKeys};
use qymcad_tool::{
    ArticleRef, BarGroup, BarItem, Binding, Code, CommandId, CommandPlace, CommandRow, Commands, IconId, IconRef,
    Needs, Runs, Shelf, ToolId, ToolRun, WorkbenchId, kit,
};

/// One row of the catalogue of the checks.
#[derive(Clone, Copy)]
struct RowOf {
    bench: &'static str,
    code: &'static str,
    group: &'static str,
    shelf: Shelf,
    key: &'static str,
}

/// A workbench's area and the row its key runs there.
struct RunsIn {
    area: &'static str,
    of: RowOf,
}

/// The catalogue of the checks: four buttons of a part in two groups, a row found by search only, a button of the
/// sketch.
const ROWS: [RowOf; 6] = [
    RowOf { bench: "part", code: "a", group: "first", shelf: Shelf::Bar, key: "E" },
    RowOf { bench: "part", code: "b", group: "first", shelf: Shelf::Bar, key: "" },
    RowOf { bench: "part", code: "c", group: "second", shelf: Shelf::Bar, key: "" },
    RowOf { bench: "part", code: "d", group: "second", shelf: Shelf::Bar, key: "" },
    RowOf { bench: "part", code: "hidden", group: "second", shelf: Shelf::SearchOnly, key: "" },
    RowOf { bench: "sketch", code: "e", group: "first", shelf: Shelf::Bar, key: "E" },
];

fn bench(code: &str) -> WorkbenchId {
    WorkbenchId::new(code).expect("a bench")
}

fn group(code: &str) -> BarGroup {
    BarGroup::of(code, key!("cmd-box")).expect("a group")
}

fn id(row: RowOf) -> CommandId {
    CommandId { bench: bench(row.bench), command: Code::new(row.code).expect("a code") }
}

fn row(of: RowOf) -> CommandRow {
    let bench = bench(of.bench);
    CommandRow {
        id: id(of),
        name: MessageKey::Builtin(key!("cmd-box")),
        hint: MessageKey::Builtin(key!("cmd-box")),
        icon: IconRef::Builtin(IconId::PartBox),
        help: ArticleRef::Builtin(ArticleId::new("part/box").expect("an article")),
        action: kit::action(&bench, of.code).expect("an action"),
        key: kit::binding(of.key).expect("a binding"),
        group: Some(group(of.group)),
        shelf: of.shelf,
        places: vec![CommandPlace::Toolbar],
        needs: Needs::Anything,
        runs: Runs::Tool(ToolRun {
            tool: ToolId { bench: bench.clone(), tool: Code::new(of.code).expect("a code") },
            preset: None,
        }),
        lit_by: qymcad_tool::LitBy::Tool,
    }
}

fn commands() -> Commands {
    Commands::of(ROWS.into_iter().map(row).collect())
}

/// The codes of the buttons of a bar, its captions as `[group]`.
fn shown(items: &[BarItem]) -> Vec<String> {
    items
        .iter()
        .map(|item| match item {
            BarItem::Caption(group) => format!("[{}]", group.key.as_str()),
            BarItem::Command(id) => id.command.as_str().to_owned(),
        })
        .collect()
}

/// The codes of a bar in their order and those moved into its "more".
struct Codes {
    order: &'static [&'static str],
    in_more: &'static [&'static str],
}

fn set(codes: &Codes) -> BarSet {
    BarSet {
        order: codes.order.iter().map(|code| (*code).to_owned()).collect(),
        in_more: codes.in_more.iter().map(|code| (*code).to_owned()).collect(),
    }
}

/// One bar asked of the catalogue: the set the person kept and the bar and "More" it gives.
struct BarCase {
    what: &'static str,
    set: BarSet,
    bar: &'static [&'static str],
    more: &'static [&'static str],
}

#[test]
fn the_bar_is_the_catalogue_or_the_persons_order_with_more_and_captions_before_their_groups() {
    let commands = commands();
    let cases = [
        BarCase {
            what: "without a set the bar is the catalogue",
            set: BarSet::default(),
            bar: &["[first]", "a", "b", "[second]", "c", "d"],
            more: &[],
        },
        BarCase {
            what: "d follows c, its neighbour in the catalogue; b follows a and goes into More",
            set: set(&Codes { order: &["c", "a"], in_more: &["b"] }),
            bar: &["[second]", "c", "d", "[first]", "a"],
            more: &["b"],
        },
        BarCase {
            what: "a code that is gone is passed over; b once; a has nothing before it and stands first",
            set: set(&Codes { order: &["gone", "b", "b"], in_more: &["gone"] }),
            bar: &["[first]", "a", "b", "[second]", "c", "d"],
            more: &[],
        },
        BarCase {
            what: "the rows put into More keep their order there",
            set: set(&Codes { order: &[], in_more: &["d", "a"] }),
            bar: &["[first]", "b", "[second]", "c"],
            more: &["a", "d"],
        },
    ];
    let mut faults = Vec::new();
    for case in cases {
        let arranged = commands.bar(&bench("part"), &case.set);
        let bar = shown(&arranged.bar);
        let more: Vec<&str> = arranged.more.iter().map(|id| id.command.as_str()).collect();
        if bar != case.bar || more != case.more {
            faults.push(format!("{}: bar {bar:?}, More {more:?}; wanted {:?}, {:?}", case.what, case.bar, case.more));
        }
    }
    assert!(faults.is_empty(), "{}", faults.join("\n"));
}

#[test]
fn a_command_is_one_row_and_its_key_runs_the_row_its_button_runs() {
    let twice = Commands::of(vec![row(ROWS[0]), row(ROWS[1]), row(RowOf { group: "second", ..ROWS[0] })]);
    let codes: Vec<&str> = twice.rows().map(|row| row.id.command.as_str()).collect();
    assert_eq!(codes, ["a", "b"], "a row registered twice is kept once, where it came first");
    assert_eq!(
        twice.row(&id(ROWS[0])).and_then(|row| row.group.clone()),
        Some(group("first")),
        "the row kept is the first one registered"
    );
    let commands = commands();
    let ids: Vec<&CommandId> = commands.rows().map(|row| &row.id).collect();
    let once = ids.iter().enumerate().all(|(at, id)| !ids[..at].contains(id));
    assert!(once && ids.len() == ROWS.len(), "every row of the catalogue stands once: {ids:?}");
    let keys = HotkeySettings::default();
    let chord = Chord::parse("E").expect("a chord");
    for RunsIn { area, of } in [RunsIn { area: "part", of: ROWS[0] }, RunsIn { area: "sketch", of: ROWS[5] }] {
        let area = AreaId::new(area).expect("an area");
        let press = KeyPress { area: &area, chord: &chord, keys: PlatformKeys::of(Platform::Linux) };
        assert_eq!(
            commands.for_chord(&keys, press),
            Some(&id(of)),
            "the key of the button does not run its row in the area of its workbench"
        );
    }
    let a = row(ROWS[0]);
    assert_eq!(commands.by_action(&a.action), Some(&a.id), "the action of a row runs that row");
    let own = ToolId { bench: bench("part"), tool: Code::new("a").expect("a code") };
    assert_eq!(
        commands.rows().find(|r| r.id == a.id).map(|r| r.runs.clone()),
        Some(Runs::Tool(ToolRun { tool: own, preset: None })),
        "a row found launches the tool of its own button"
    );
    assert_eq!(a.key, Binding::parse("E").expect("a binding"), "the factory key of the row");
}
