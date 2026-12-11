//! The layout model as a contract: where a registered place stands, how the person moves, stacks, resizes, hides and
//! puts back a panel, what is saved and how a saved layout comes back - every change through the one request door,
//! every refusal typed - and the shell's own source naming no workbench.

use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

use qymcad_phrase::{MessageKey, Said};
use qymcad_settings::PanelKey;
use qymcad_shell::{
    CardSpec, Content, Contribution, ContributionId, Dialog, DialogId, Edge, LayoutMode, LayoutNews, Opacity, Over,
    Panel, PanelPlace, PanelSpec, PanelView, Place, Resize, Route, SavedLayout, Seen, Shell, ShellAsk, ShellChange,
    ShellRefusal, ShellRequest, Slot, Target,
};

/// The request type of the checks: only the shell's own.
#[derive(Debug, PartialEq)]
enum Ask {
    Shell(ShellRequest),
}

impl From<ShellRequest> for Ask {
    fn from(request: ShellRequest) -> Ask {
        Ask::Shell(request)
    }
}

impl ShellAsk for Ask {
    fn route(self) -> Route<Ask> {
        match self {
            Ask::Shell(request) => Route::Shell(request),
        }
    }
}

/// A panel that draws nothing: the layout does not look inside.
struct Blank;

impl Panel<Ask> for Blank {
    fn fill(&mut self, _ui: &mut egui::Ui, _view: &dyn PanelView) -> Vec<Ask> {
        Vec::new()
    }
}

/// One place of a contribution.
struct Row {
    key: &'static str,
    place: Place,
}

/// A contribution of places only.
struct Places {
    id: &'static str,
    rows: Vec<Row>,
}

impl Contribution<Ask> for Places {
    fn id(&self) -> ContributionId {
        ContributionId::new(self.id)
    }

    fn panels(&self) -> Vec<PanelSpec<Ask>> {
        self.rows
            .iter()
            .map(|row| PanelSpec { key: key(row.key), place: row.place, content: Content::Panel(Box::new(Blank)) })
            .collect()
    }

    fn cards(&self) -> Vec<CardSpec<Ask>> {
        Vec::new()
    }

    fn dialogs(&self) -> Vec<Box<dyn Dialog<Ask>>> {
        Vec::new()
    }
}

fn key(text: &str) -> PanelKey {
    PanelKey(text.to_owned())
}

/// Two places at the left and one at the right, as a contribution would register them, plus the menu and the middle.
fn four() -> Shell<Ask> {
    let mut shell = Shell::new();
    let rows = vec![
        Row { key: "menu", place: Place::new(Slot::Menu) },
        Row { key: "alpha", place: Place::new(Slot::Left).resizable(200.0) },
        Row { key: "gamma", place: Place::new(Slot::Left) },
        Row { key: "beta", place: Place::new(Slot::Right) },
        Row { key: "middle", place: Place::new(Slot::Centre) },
    ];
    shell.register(&Places { id: "bench", rows }).expect("the places register");
    shell
}

fn change(shell: &mut Shell<Ask>, change: ShellChange) -> Result<LayoutNews, ShellRefusal> {
    shell.request(ShellRequest::Layout(change))
}

fn move_to(shell: &mut Shell<Ask>, panel: &str, to: Target) -> Result<LayoutNews, ShellRefusal> {
    change(shell, ShellChange::Move { key: key(panel), to })
}

fn seen(shell: &mut Shell<Ask>, panel: &str, seen: Seen) -> Result<LayoutNews, ShellRefusal> {
    change(shell, ShellChange::Seen { key: key(panel), seen })
}

/// The strips of an edge as the names of their panels.
fn strips(shell: &Shell<Ask>, edge: Edge) -> Vec<Vec<String>> {
    shell.layout().strips(edge).into_iter().map(|strip| strip.keys().map(|key| key.0.clone()).collect()).collect()
}

fn names(keys: &[&PanelKey]) -> Vec<String> {
    keys.iter().map(|key| key.0.clone()).collect()
}

/// A saved layout of one place.
fn one(panel: &str, place: PanelPlace) -> SavedLayout {
    let mut places = BTreeMap::new();
    places.insert(key(panel), place);
    SavedLayout::from_places(places)
}

/// THE SHELL DOES NOT KNOW A SINGLE PANEL OR WORKBENCH BY NAME: the keys travel through it as opaque values. Every file
/// of its source, in every folder, is read - not a hand-made list that a new module escapes - and only the code, not
/// the prose, which names a tree or a bar on purpose as examples of what might stand in a place.
#[test]
fn the_shell_names_no_workbench_and_no_panel_in_its_code() {
    let mut folders = vec![Path::new(env!("CARGO_MANIFEST_DIR")).join("src")];
    let mut files = Vec::new();
    // the folders of child modules too: a module split into a folder is no way out of the check
    while let Some(folder) = folders.pop() {
        for entry in fs::read_dir(&folder).expect("a source folder reads") {
            let path = entry.expect("an entry reads").path();
            if path.is_dir() { folders.push(path) } else { files.push(path) }
        }
    }
    let mut read = 0;
    for path in files {
        let text = fs::read_to_string(&path).expect("a source file reads");
        read += 1;
        let code: Vec<&str> =
            text.lines().map(str::trim_start).filter(|line| !line.starts_with("//")).collect::<Vec<_>>();
        // WHOLE WORDS: a plain `contains("part")` finds it inside "apart"
        let words: Vec<String> =
            code.join("\n").split(|c: char| !c.is_alphanumeric() && c != '_').map(str::to_lowercase).collect();
        for name in [
            "sketch",
            "part",
            "assembly",
            "cam",
            "joint",
            "tree",
            "toolbar",
            "properties",
            "sketcher",
            "status",
            "props",
            "wbtools",
            "menubar",
        ] {
            assert!(!words.iter().any(|word| word == name), "{} names `{name}`", path.display());
        }
    }
    assert!(read > 10, "the whole source was read, {read} files");
}

/// A place stands where it was registered until somebody moves it: a strip of its own, after the ones registered at
/// its edge before it.
#[test]
fn a_place_stands_where_it_was_registered() {
    let shell = four();
    assert_eq!(shell.layout().slot_of(&key("alpha")), Some(Slot::Left));
    assert_eq!(shell.layout().slot_of(&key("beta")), Some(Slot::Right));
    assert_eq!(
        strips(&shell, Edge::Left),
        vec![vec!["alpha"], vec!["gamma"]],
        "the first registered is nearer the edge"
    );
    assert_eq!(shell.layout().slot_of(&key("nobody")), None, "an unregistered key has no place");
}

/// THE MENU AND THE MIDDLE ARE NOT IN THE LAYOUT: no place for them, no moving or hiding (refused in words), nothing
/// kept for them, and no record of a file moves them.
#[test]
fn the_menu_and_the_middle_are_not_in_the_layout() {
    let mut shell = four();
    assert_eq!(names(&shell.layout().movable()), vec!["alpha", "gamma", "beta"]);
    assert_eq!(shell.layout().place_of(&key("menu")), None);
    assert_eq!(shell.layout().slot_of(&key("menu")), Some(Slot::Menu));
    let moved = move_to(&mut shell, "menu", Target::NewStrip { edge: Edge::Bottom, before: 0 });
    assert_eq!(moved, Err(ShellRefusal::NotInLayout { key: key("menu") }));
    assert_eq!(seen(&mut shell, "middle", Seen::Hidden), Err(ShellRefusal::NotInLayout { key: key("middle") }));
    assert!(shell.layout().saved().places().is_empty(), "a refused move or hide saves nothing");
    let restored = change(
        &mut shell,
        ShellChange::Restore(one("menu", PanelPlace { edge: Edge::Bottom, ..PanelPlace::default() })),
    );
    assert_eq!(restored, Ok(LayoutNews::Unchanged));
    assert_eq!(shell.layout().slot_of(&key("menu")), Some(Slot::Menu), "a record of a file cannot move the menu");
}

/// A STACK: a place taken into the strip of another stands after it along the edge, in one strip.
#[test]
fn a_place_is_taken_under_another() {
    let mut shell = four();
    move_to(&mut shell, "beta", Target::Into { edge: Edge::Left, strip: 0, before: 1 }).expect("beta moves");
    assert_eq!(strips(&shell, Edge::Left), vec![vec!["alpha", "beta"], vec!["gamma"]]);
    assert!(strips(&shell, Edge::Right).is_empty(), "nothing is left at the right");
    move_to(&mut shell, "gamma", Target::Into { edge: Edge::Left, strip: 0, before: 0 }).expect("gamma moves");
    assert_eq!(
        strips(&shell, Edge::Left),
        vec![vec!["gamma", "alpha", "beta"]],
        "it goes before the one it is dropped before"
    );
}

/// A STRIP OF ITS OWN, before the strip named or innermost.
#[test]
fn a_place_gets_a_strip_of_its_own() {
    let mut shell = four();
    move_to(&mut shell, "beta", Target::NewStrip { edge: Edge::Left, before: 0 }).expect("beta moves");
    assert_eq!(strips(&shell, Edge::Left), vec![vec!["beta"], vec!["alpha"], vec!["gamma"]]);
    move_to(&mut shell, "alpha", Target::NewStrip { edge: Edge::Left, before: 9 }).expect("alpha moves");
    assert_eq!(
        strips(&shell, Edge::Left),
        vec![vec!["beta"], vec!["gamma"], vec!["alpha"]],
        "past the count: innermost"
    );
}

/// A place taken to another edge forgets its sizes: they were the sizes of where it stood.
#[test]
fn a_moved_place_forgets_its_sizes() {
    let mut shell = four();
    change(&mut shell, ShellChange::Resize { key: key("alpha"), size: Resize::Across(333.0) }).expect("it resizes");
    assert_eq!(shell.layout().place_of(&key("alpha")).and_then(|place| place.across), Some(333.0));
    move_to(&mut shell, "alpha", Target::NewStrip { edge: Edge::Bottom, before: 0 }).expect("alpha moves");
    let place = shell.layout().place_of(&key("alpha")).expect("alpha has a place");
    assert_eq!(place.edge, Edge::Bottom);
    assert_eq!(place.across, None);
}

/// THE THICKNESS OF A STRIP is every panel's of it; the length along is the panel's own.
#[test]
fn a_strip_is_resized_whole() {
    let mut shell = four();
    move_to(&mut shell, "gamma", Target::Into { edge: Edge::Left, strip: 0, before: 1 }).expect("gamma moves");
    change(&mut shell, ShellChange::Resize { key: key("gamma"), size: Resize::Across(250.0) }).expect("it resizes");
    assert_eq!(shell.layout().place_of(&key("alpha")).and_then(|place| place.across), Some(250.0));
    assert_eq!(shell.layout().place_of(&key("gamma")).and_then(|place| place.across), Some(250.0));
    change(&mut shell, ShellChange::Resize { key: key("alpha"), size: Resize::Along(120.0) }).expect("it resizes");
    assert_eq!(shell.layout().place_of(&key("alpha")).and_then(|place| place.along), Some(120.0));
    assert_eq!(shell.layout().place_of(&key("gamma")).and_then(|place| place.along), None);
}

/// Hiding keeps the place: shown again, it comes back where it stood.
#[test]
fn a_hidden_place_comes_back_where_it_stood() {
    let mut shell = four();
    move_to(&mut shell, "beta", Target::Into { edge: Edge::Left, strip: 1, before: 0 }).expect("beta moves");
    seen(&mut shell, "beta", Seen::Hidden).expect("beta hides");
    assert_eq!(shell.layout().place_of(&key("beta")).map(|place| place.seen), Some(Seen::Hidden));
    seen(&mut shell, "beta", Seen::Shown).expect("beta shows");
    assert_eq!(strips(&shell, Edge::Left), vec![vec!["alpha"], vec!["beta", "gamma"]]);
}

/// Putting back returns exactly the registration and leaves nothing to keep.
#[test]
fn putting_back_returns_the_registration() {
    let mut shell = four();
    move_to(&mut shell, "alpha", Target::NewStrip { edge: Edge::Bottom, before: 0 }).expect("alpha moves");
    seen(&mut shell, "beta", Seen::Hidden).expect("beta hides");
    assert_eq!(change(&mut shell, ShellChange::Restore(SavedLayout::default())), Ok(LayoutNews::Changed));
    assert_eq!(shell.layout().slot_of(&key("alpha")), Some(Slot::Left));
    assert_eq!(shell.layout().place_of(&key("beta")).map(|place| place.seen), Some(Seen::Shown));
    assert!(shell.layout().saved().places().is_empty(), "a reset leaves no saved place");
}

/// ONLY THE CHANGES ARE SAVED, and they survive a restart through the settings record. Saving the defaults too would
/// freeze them: a place added later would never reach anybody who had moved one panel once.
#[test]
fn only_the_changes_are_saved_and_survive_the_settings_record() {
    let mut shell = four();
    move_to(&mut shell, "beta", Target::NewStrip { edge: Edge::Top, before: 0 }).expect("beta moves");
    change(&mut shell, ShellChange::Over { key: key("beta"), over: Over::Over }).expect("beta stands over");
    // a thickness is kept by a panel resized by hand: the one registered resizable
    change(&mut shell, ShellChange::Resize { key: key("alpha"), size: Resize::Across(248.4) }).expect("it resizes");
    let saved = shell.layout().saved();
    assert_eq!(saved.places().keys().map(|key| key.0.clone()).collect::<Vec<_>>(), vec!["alpha", "beta"]);

    let record = SavedLayout::from_settings(&saved.to_settings());
    let mut fresh = four();
    change(&mut fresh, ShellChange::Restore(record)).expect("the layout restores");
    let place = fresh.layout().place_of(&key("beta")).expect("beta has a place");
    assert_eq!(place, shell.layout().place_of(&key("beta")).expect("a place"));
    let resized = fresh.layout().place_of(&key("alpha")).expect("alpha has a place");
    assert_eq!(resized, PanelPlace { across: Some(248.0), ..shell.layout().place_of(&key("alpha")).expect("a place") });
    assert_eq!(fresh.layout().slot_of(&key("alpha")), Some(Slot::Left));
}

/// A record of the settings that does not read is dropped, and the panel stands where it was registered.
#[test]
fn a_record_that_does_not_read_is_dropped() {
    let mut records = BTreeMap::new();
    records.insert(key("alpha"), ron::Value::String("left".to_owned()));
    records.insert(key("beta"), ron::Value::Unit);
    assert!(SavedLayout::from_settings(&records).places().is_empty(), "no record reads, so no place is kept");
}

/// A place put back by hand where it was registered leaves no record either.
#[test]
fn a_place_put_back_by_hand_leaves_no_record() {
    let mut shell = four();
    move_to(&mut shell, "beta", Target::NewStrip { edge: Edge::Top, before: 0 }).expect("beta moves");
    move_to(&mut shell, "beta", Target::NewStrip { edge: Edge::Right, before: 0 }).expect("beta moves back");
    assert!(shell.layout().saved().places().is_empty(), "{:?}", shell.layout().saved());
}

/// A saved place that nobody registers any more is dropped rather than kept as a ghost.
#[test]
fn a_saved_place_of_a_panel_that_is_gone_is_dropped() {
    let mut shell = four();
    let mut places = BTreeMap::new();
    places.insert(key("alpha"), PanelPlace { edge: Edge::Top, ..PanelPlace::default() });
    places.insert(key("gone"), PanelPlace::default());
    change(&mut shell, ShellChange::Restore(SavedLayout::from_places(places))).expect("the layout restores");
    assert_eq!(shell.layout().slot_of(&key("alpha")), Some(Slot::Top));
    assert_eq!(shell.layout().slot_of(&key("gone")), None);
    assert_eq!(shell.layout().saved().places().len(), 1, "and it is not written out again");
}

/// A key nobody registered cannot be placed: the refusal names it and nothing enters the layout.
#[test]
fn an_unknown_key_cannot_be_placed() {
    let mut shell = four();
    let moved = move_to(&mut shell, "nobody", Target::NewStrip { edge: Edge::Top, before: 0 });
    assert_eq!(moved, Err(ShellRefusal::UnknownPanel { key: key("nobody") }));
    assert_eq!(seen(&mut shell, "nobody", Seen::Hidden), Err(ShellRefusal::UnknownPanel { key: key("nobody") }));
    assert!(shell.layout().saved().places().is_empty(), "an unknown panel saves nothing");
}

/// THE MIDDLE IS LAST: the toolkit requires its central panel after every side one.
#[test]
fn the_middle_comes_last() {
    assert_eq!(Slot::ORDER.last(), Some(&Slot::Centre));
    assert_eq!(Slot::ORDER.first(), Some(&Slot::Menu));
}

/// A PLACE THAT MAY NOT BE HIDDEN stays shown: asked by the person (refused in words) and asked by a record of a file.
#[test]
fn a_place_never_hidden_stays_shown() {
    let mut shell = four();
    let rows = vec![Row { key: "delta", place: Place::new(Slot::Top).never_hidden() }];
    shell.register(&Places { id: "more", rows }).expect("delta registers");
    assert_eq!(seen(&mut shell, "delta", Seen::Hidden), Err(ShellRefusal::NeverHidden { key: key("delta") }));
    assert_eq!(shell.layout().place_of(&key("delta")).map(|place| place.seen), Some(Seen::Shown));
    let kept = one("delta", PanelPlace { edge: Edge::Bottom, seen: Seen::Hidden, ..PanelPlace::default() });
    change(&mut shell, ShellChange::Restore(kept)).expect("the layout restores");
    let place = shell.layout().place_of(&key("delta")).expect("delta has a place");
    assert_eq!(place.edge, Edge::Bottom, "the file moves it");
    assert_eq!(place.seen, Seen::Shown, "and cannot hide it");
}

/// A PINNED PLACE keeps its edge against the person and against a file, and may still be hidden.
#[test]
fn a_pinned_place_keeps_its_edge() {
    let mut shell = four();
    let rows = vec![Row { key: "line", place: Place::new(Slot::Bottom).pinned() }];
    shell.register(&Places { id: "more", rows }).expect("line registers");
    let moved = move_to(&mut shell, "line", Target::NewStrip { edge: Edge::Top, before: 0 });
    assert_eq!(moved, Err(ShellRefusal::Pinned { key: key("line") }));
    let kept = one("line", PanelPlace { edge: Edge::Top, seen: Seen::Hidden, ..PanelPlace::default() });
    change(&mut shell, ShellChange::Restore(kept)).expect("the layout restores");
    let place = shell.layout().place_of(&key("line")).expect("line has a place");
    assert_eq!(place.edge, Edge::Bottom);
    assert_eq!(place.seen, Seen::Hidden);
    assert!(!names(&shell.layout().movable()).contains(&"line".to_owned()));
    assert!(names(&shell.layout().at_edges()).contains(&"line".to_owned()), "it stands among the places at the edges");
}

/// A PANEL AT A SIDE NEVER STANDS OVER THE VIEW: the person is refused, a file is put right, and a panel taken from
/// the top to a side stands beside the view there.
#[test]
fn a_panel_at_a_side_never_stands_over_the_view() {
    let mut shell = four();
    let over = change(&mut shell, ShellChange::Over { key: key("alpha"), over: Over::Over });
    assert_eq!(over, Err(ShellRefusal::OverAtSide { key: key("alpha") }));
    let kept = one("beta", PanelPlace { edge: Edge::Left, over: Over::Over, ..PanelPlace::default() });
    change(&mut shell, ShellChange::Restore(kept)).expect("the layout restores");
    assert_eq!(shell.layout().place_of(&key("beta")).map(|place| place.over), Some(Over::Beside));
    move_to(&mut shell, "gamma", Target::NewStrip { edge: Edge::Top, before: 0 }).expect("gamma moves");
    change(&mut shell, ShellChange::Over { key: key("gamma"), over: Over::Over }).expect("gamma stands over");
    move_to(&mut shell, "gamma", Target::NewStrip { edge: Edge::Right, before: 0 }).expect("gamma moves");
    assert_eq!(shell.layout().place_of(&key("gamma")).map(|place| place.over), Some(Over::Beside));
}

/// The opacity of a place is not a saved change: the settings say it again at every start.
#[test]
fn the_opacity_is_not_a_saved_change() {
    let mut shell = four();
    let opacity = Opacity::from_percent(60).expect("an opacity");
    let changed = change(&mut shell, ShellChange::Opacity { key: key("beta"), opacity });
    assert_eq!(changed, Ok(LayoutNews::Unchanged));
    assert_eq!(shell.layout().registered(&key("beta")).map(Place::ground), Some(opacity));
    assert_eq!(Opacity::from_percent(101), None);
}

/// EVERY REFUSAL OF THE SHELL HAS ITS OWN WORDS: one key per variant, from the built-in catalogue.
#[test]
fn every_shell_refusal_has_its_own_words() {
    let refusals = [
        ShellRefusal::UnknownPanel { key: key("a") },
        ShellRefusal::NotInLayout { key: key("a") },
        ShellRefusal::Pinned { key: key("a") },
        ShellRefusal::NeverHidden { key: key("a") },
        ShellRefusal::OverAtSide { key: key("a") },
        ShellRefusal::UnknownDialog { id: DialogId::new("a") },
    ];
    let keys: Vec<String> = refusals
        .iter()
        .map(|refusal| match refusal.phrase().key {
            MessageKey::Builtin(key) => key.as_str().to_owned(),
            MessageKey::Plugin(_) => panic!("{refusal:?} speaks with a plugin's words"),
        })
        .collect();
    let mut distinct = keys.clone();
    distinct.sort();
    distinct.dedup();
    assert_eq!(distinct.len(), keys.len(), "two refusals share words: {keys:?}");
}

/// The containers of the strips of an edge, each as the names of its panels: the panel first, its tabs after it.
fn containers(shell: &Shell<Ask>, edge: Edge) -> Vec<Vec<Vec<String>>> {
    shell
        .layout()
        .strips(edge)
        .into_iter()
        .map(|strip| strip.panels.into_iter().map(|tabs| tabs.keys.into_iter().map(|key| key.0).collect()).collect())
        .collect()
}

/// A place kept for a panel, by its name.
struct Kept {
    name: &'static str,
    place: PanelPlace,
}

/// A saved layout of these places.
fn layout_of(places: &[Kept]) -> ShellChange {
    let places = places.iter().map(|kept| (key(kept.name), kept.place.clone())).collect();
    ShellChange::Restore(SavedLayout::from_places(places))
}

/// A PANEL STANDING AS A TAB WITH ANOTHER is in that one's container wherever it stands, and goes with it when it
/// moves; taken anywhere by itself, it stands alone again. Red before: a place had no tab of another panel.
#[test]
fn a_panel_standing_as_a_tab_goes_with_its_panel_and_leaves_it_when_moved() {
    let mut shell = four();
    let tab = PanelPlace { edge: Edge::Left, tab: Some(key("beta")), ..PanelPlace::default() };
    change(&mut shell, layout_of(&[Kept { name: "gamma", place: tab }])).expect("the layout restores");
    assert_eq!(containers(&shell, Edge::Left), vec![vec![vec!["alpha".to_owned()]]]);
    assert_eq!(containers(&shell, Edge::Right), vec![vec![vec!["beta".to_owned(), "gamma".to_owned()]]]);
    move_to(&mut shell, "beta", Target::NewStrip { edge: Edge::Bottom, before: 0 }).expect("beta moves");
    assert_eq!(containers(&shell, Edge::Bottom), vec![vec![vec!["beta".to_owned(), "gamma".to_owned()]]]);
    move_to(&mut shell, "gamma", Target::NewStrip { edge: Edge::Left, before: 1 }).expect("gamma moves alone");
    assert_eq!(strips(&shell, Edge::Left), vec![vec!["alpha"], vec!["gamma"]]);
    assert_eq!(shell.layout().place_of(&key("gamma")).and_then(|place| place.tab), None);
}

/// A tab of a panel nobody registers, of the middle, or of a panel that is itself a tab stands alone at its own edge:
/// a hand-edited record never hides a panel inside nothing.
#[test]
fn a_tab_of_what_cannot_hold_it_stands_alone() {
    let mut shell = four();
    let of = |host: &str| PanelPlace { edge: Edge::Left, strip: 1, tab: Some(key(host)), ..PanelPlace::default() };
    change(
        &mut shell,
        layout_of(&[Kept { name: "gamma", place: of("gone") }, Kept { name: "beta", place: of("middle") }]),
    )
    .expect("the layout restores");
    assert_eq!(strips(&shell, Edge::Left), vec![vec!["alpha"], vec!["gamma", "beta"]]);
    change(
        &mut shell,
        layout_of(&[Kept { name: "gamma", place: of("beta") }, Kept { name: "beta", place: of("gamma") }]),
    )
    .expect("the layout restores");
    assert_eq!(strips(&shell, Edge::Left), vec![vec!["alpha"], vec!["gamma", "beta"]], "two tabs of each other");
}

/// A FLOATING PANEL is in no strip, it is listed with its tabs among the floating ones, and a move takes it back to an
/// edge. Red before: a place had no window.
#[test]
fn a_floating_panel_is_in_no_strip_and_a_move_docks_it() {
    let mut shell = four();
    let window = egui::Rect::from_min_size(egui::pos2(300.0, 200.0), egui::vec2(260.0, 180.0));
    let floating = PanelPlace { edge: Edge::Right, float: Some(window), ..PanelPlace::default() };
    let tab = PanelPlace { edge: Edge::Left, tab: Some(key("beta")), ..PanelPlace::default() };
    change(&mut shell, layout_of(&[Kept { name: "beta", place: floating }, Kept { name: "gamma", place: tab }]))
        .expect("the layout restores");
    assert!(shell.layout().strips(Edge::Right).is_empty(), "beta floats");
    let floats: Vec<Vec<String>> =
        shell.layout().floating().into_iter().map(|tabs| tabs.keys.into_iter().map(|key| key.0).collect()).collect();
    assert_eq!(floats, vec![vec!["beta".to_owned(), "gamma".to_owned()]]);
    move_to(&mut shell, "beta", Target::NewStrip { edge: Edge::Right, before: 0 }).expect("beta docks");
    assert_eq!(shell.layout().floating(), Vec::new());
    assert_eq!(containers(&shell, Edge::Right), vec![vec![vec!["beta".to_owned(), "gamma".to_owned()]]]);
}

/// THE TAB AND THE WINDOW SURVIVE THE SETTINGS RECORD in whole points, and a record written before they existed - no
/// `tab`, no `float` - reads as a panel standing alone at its edge.
#[test]
fn a_tab_and_a_window_survive_the_record_and_an_older_record_reads() {
    let window = egui::Rect::from_min_size(egui::pos2(300.4, 200.0), egui::vec2(260.0, 180.6));
    let mut places = BTreeMap::new();
    places.insert(key("beta"), PanelPlace { edge: Edge::Right, float: Some(window), ..PanelPlace::default() });
    places.insert(key("gamma"), PanelPlace { edge: Edge::Left, tab: Some(key("beta")), ..PanelPlace::default() });
    let back = SavedLayout::from_settings(&SavedLayout::from_places(places).to_settings());
    let beta = back.places().get(&key("beta")).and_then(|place| place.float);
    assert_eq!(beta, Some(egui::Rect::from_min_size(egui::pos2(300.0, 200.0), egui::vec2(260.0, 181.0))));
    assert_eq!(back.places().get(&key("gamma")).and_then(|place| place.tab.clone()), Some(key("beta")));
    let mut older = ron::Map::new();
    for (field, value) in [("edge", "top"), ("seen", "shown"), ("over", "over")] {
        older.insert(ron::Value::String(field.to_owned()), ron::Value::String(value.to_owned()));
    }
    for field in ["strip", "order"] {
        older.insert(ron::Value::String(field.to_owned()), ron::Value::Number(ron::value::Number::U32(0)));
    }
    for field in ["across", "along"] {
        older.insert(ron::Value::String(field.to_owned()), ron::Value::Option(None));
    }
    let mut records = BTreeMap::new();
    records.insert(key("alpha"), ron::Value::Map(older));
    let read = SavedLayout::from_settings(&records);
    let alpha = read.places().get(&key("alpha")).cloned().expect("the older record reads");
    assert_eq!((alpha.edge, alpha.tab, alpha.float), (Edge::Top, None, None));
}

/// HOW THE LAYOUT IS DRAWN changes through the request door and is no change of the saved layout: every start draws it
/// fixed.
#[test]
fn the_layout_is_opened_to_be_edited_and_fixed_again_without_a_saved_change() {
    let mut shell = four();
    assert_eq!(shell.layout().mode(), LayoutMode::Fixed);
    assert_eq!(shell.request(ShellRequest::LayoutMode(LayoutMode::Editing)), Ok(LayoutNews::Unchanged));
    assert_eq!(shell.layout().mode(), LayoutMode::Editing);
    assert!(shell.layout().saved().places().is_empty());
    assert_eq!(shell.request(ShellRequest::LayoutMode(LayoutMode::Fixed)), Ok(LayoutNews::Unchanged));
    assert_eq!(shell.layout().mode(), LayoutMode::Fixed);
}

/// A STRIP NESTED BY HAND DEEPER STANDS INSIDE THE SIDE THAT TAKES THE CORNERS: a layout restored with the panel at
/// the left at depth 0 and a panel moved to the top at depth 1 lays the left first - it takes the whole height - and
/// the top after it, between the sides; with no depth kept the top is laid first, as the program lays it. Reported
/// behaviour: the panels could not be laid with the sides at the whole height and the bars between them.
#[test]
fn a_strip_nested_deeper_by_hand_stands_inside_the_side_that_takes_the_corners() {
    let mut shell = four();
    let top = PanelPlace { edge: Edge::Top, ..PanelPlace::default() };
    let left = PanelPlace { edge: Edge::Left, ..PanelPlace::default() };
    let laid = |shell: &Shell<Ask>| -> Vec<Edge> {
        shell.layout().strips_from_outside().into_iter().map(|strip| strip.edge).collect()
    };
    let mut places = BTreeMap::new();
    places.insert(key("gamma"), PanelPlace { depth: None, ..top.clone() });
    change(&mut shell, ShellChange::Restore(SavedLayout::from_places(places))).expect("restored");
    let by_edge = laid(&shell);
    let mut places = BTreeMap::new();
    places.insert(key("gamma"), PanelPlace { depth: Some(1), ..top });
    places.insert(key("alpha"), PanelPlace { depth: Some(0), ..left });
    change(&mut shell, ShellChange::Restore(SavedLayout::from_places(places))).expect("restored");
    let by_hand = laid(&shell);
    assert_eq!(by_edge.first(), Some(&Edge::Top), "laid by the edge: {by_edge:?}");
    assert_eq!(by_hand.iter().take(2).copied().collect::<Vec<_>>(), [Edge::Left, Edge::Top], "nested: {by_hand:?}");
}

/// A BAR KEEPS NO THICKNESS DRAGGED: a layout restored with a thickness of 300 points on a panel of its natural size
/// moved to the top, and 260 on one registered resizable - the bar comes back with none, the resizable panel with 260.
/// Reported behaviour: after the layout was edited by hand the bars stood hundreds of points thick.
#[test]
fn a_bar_keeps_no_thickness_dragged() {
    let mut shell = four();
    let mut places = BTreeMap::new();
    places.insert(key("gamma"), PanelPlace { edge: Edge::Top, across: Some(300.0), ..PanelPlace::default() });
    places.insert(key("alpha"), PanelPlace { edge: Edge::Left, across: Some(260.0), ..PanelPlace::default() });
    change(&mut shell, ShellChange::Restore(SavedLayout::from_places(places))).expect("restored");
    let across = |panel: &str| shell.layout().place_of(&key(panel)).and_then(|place| place.across);
    assert_eq!((across("gamma"), across("alpha")), (None, Some(260.0)), "the thickness kept by the bar and the panel");
}
