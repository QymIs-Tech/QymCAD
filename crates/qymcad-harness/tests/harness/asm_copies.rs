//! The copies of a part an assembly makes - a linear and a circular pattern of components, a mirrored part - drawn and
//! picked where they stand: the view's picture changes at the place of each copy, and a click there takes the copy.

use qymcad_doc::{AnyId, FeatureKind};
use qymcad_harness::{Driver, DriverError, Fixture, ToolUse, Typed};
use qymcad_math::Point3;
use qymcad_raster::{PixelAt, Rgba8};
use qymcad_tool::{Aim, ModeIs, code};

use crate::start;

mod axis;
mod rows;
mod subassemblies;

/// The middle of the top of the block of the fixture (40 x 30 x 10 from the origin).
const TOP: Point3 = Point3 { x: 20.0, y: 15.0, z: 10.0 };

/// One way an assembly copies the block, and the middles of the tops of the copies it makes.
struct Copying {
    name: &'static str,
    using: fn(&mut Driver) -> Result<(), DriverError>,
    tops: Vec<Point3>,
}

/// The colour of the picture where `at` stands, `None` off the picture.
fn colour_at(driver: &mut Driver, look: &crate::Look, at: Point3) -> Option<Rgba8> {
    let screen = look.camera.project(at).screen;
    if screen.x < 0.0 || screen.y < 0.0 {
        return None;
    }
    let (column, row) = (crate::whole(screen.x), crate::whole(screen.y));
    driver.picture(look.size).ok()?.at(PixelAt { column, row })
}

/// The pattern of components on the block, linear as its tool opens: three 45 mm apart.
pub(crate) fn linear(driver: &Driver) -> ToolUse {
    let tool = driver.tool("assembly", code!("comp-pattern")).expect("the pattern of components");
    let values = vec![Typed::number(code!("count"), 3.0), Typed::number(code!("pitch"), 45.0)];
    ToolUse::of(tool, vec![Aim::Face(TOP)], values)
}

/// THE PATTERN OF COMPONENTS USED AS A PERSON USES IT: the command `code` pressed (the linear or the circular pattern),
/// the bar set to `modes`, `picks` clicked, `values` typed and Enter.
fn pattern_by(driver: &mut Driver, code: &'static str, use_of: &PatternUse<'_>) -> Result<(), DriverError> {
    let command = crate::command_coded(driver, &crate::Named { bench: "assembly", code });
    driver.run_command(&command)?;
    driver.settle()?;
    for mode in use_of.modes {
        driver.set_mode(mode)?;
    }
    for pick in use_of.picks {
        driver.click_aim(pick)?;
        driver.settle()?;
    }
    for typed in use_of.values {
        driver.type_field(&typed.field, &typed.text)?;
    }
    driver.enter()?;
    driver.settle()
}

/// What a pattern of components is used with: the modes set, the clicks, the values typed.
struct PatternUse<'a> {
    modes: &'a [ModeIs],
    picks: &'a [Aim],
    values: &'a [Typed],
}

/// The circular pattern of components used with `use_of`, by its own command.
fn circular_with(driver: &mut Driver, use_of: &PatternUse<'_>) -> Result<(), DriverError> {
    pattern_by(driver, "pattern-circular", use_of)
}

/// The circular pattern of components on the block: four about Z.
fn circular(driver: &mut Driver) -> Result<(), DriverError> {
    let values = [Typed::number(code!("round-count"), 4.0), Typed::number(code!("angle"), 360.0)];
    circular_with(driver, &PatternUse { modes: &[], picks: &[Aim::Face(TOP)], values: &values })
}

fn mirrored(driver: &Driver) -> ToolUse {
    let tool = driver.tool("assembly", code!("mirror-part")).expect("the mirror of a part");
    ToolUse::of(tool, vec![Aim::Face(TOP), Aim::Face(Point3 { x: 20.0, y: 0.0, z: 5.0 })], Vec::new())
}

/// What a click at `at` selects, as the selection reads it.
fn taken_at(driver: &mut Driver, at: Point3) -> String {
    driver.click_aim(&Aim::Face(at)).expect("a click");
    driver.settle().expect("settled");
    let taken = driver
        .harness()
        .read(|read| read.selection().items().iter().map(|picked| format!("{:?}", picked.item)).collect::<Vec<_>>())
        .unwrap_or_default()
        .join(",");
    driver.put_down().expect("put down");
    driver.escape().expect("Esc");
    driver.settle().expect("settled");
    taken
}

/// THE COPIES OF A PART ARE DRAWN AND PICKED WHERE THEY STAND: a linear pattern of three 45 mm apart along X, a
/// circular one of four about Z and a mirror of the block in its front face; the picture of the view changes at the
/// middle of the top of each copy (it was empty there before), and a click there selects something other than the
/// original and other than the other copies. Reported behaviour: the copies of a pattern of components were drawn on
/// top of the original, while the pointer over the empty place of a copy lit that copy.
#[test]
fn the_copies_of_a_part_are_drawn_and_picked_where_they_stand() {
    let rows = [
        Copying {
            name: "linear",
            using: |driver| {
                let using = linear(driver);
                driver.use_tool(&using)
            },
            tops: vec![Point3 { x: 65.0, ..TOP }, Point3 { x: 110.0, ..TOP }],
        },
        Copying {
            name: "circular",
            using: circular,
            tops: vec![
                Point3 { x: -15.0, y: 20.0, z: 10.0 },
                Point3 { x: -20.0, y: -15.0, z: 10.0 },
                Point3 { x: 15.0, y: -20.0, z: 10.0 },
            ],
        },
        Copying {
            name: "mirror",
            using: |driver| {
                let using = mirrored(driver);
                driver.use_tool(&using)
            },
            tops: vec![Point3 { x: 20.0, y: -15.0, z: 10.0 }],
        },
    ];
    let mut faults = Vec::new();
    for row in rows {
        let mut driver = start(&format!("asm-copies-{}", row.name));
        Fixture::BlockInAssembly.build(&mut driver).expect("the block");
        let origin = driver.on_screen(Point3::ORIGIN).expect("the origin on screen");
        driver.wheel(origin, -3.0).expect("zoomed out");
        let look = crate::look(&mut driver);
        let before: Vec<Option<Rgba8>> = row.tops.iter().map(|top| colour_at(&mut driver, &look, *top)).collect();
        if let Err(error) = (row.using)(&mut driver) {
            faults.push(format!("{}: {error}", row.name));
            driver.quit();
            continue;
        }
        driver.put_down().expect("put down");
        driver.settle().expect("settled");
        let after: Vec<Option<Rgba8>> = row.tops.iter().map(|top| colour_at(&mut driver, &look, *top)).collect();
        for ((top, was), now) in row.tops.iter().zip(&before).zip(&after) {
            if was.is_none() || was == now {
                faults.push(format!(
                    "{}: the copy at {top:?} is not drawn there: {was:?} before, {now:?} after",
                    row.name
                ));
            }
        }
        let original = taken_at(&mut driver, TOP);
        let mut seen = vec![original.clone()];
        for top in &row.tops {
            let taken = taken_at(&mut driver, *top);
            if taken.is_empty() || seen.contains(&taken) {
                faults.push(format!("{}: the click at {top:?} took {taken:?}, already taken {seen:?}", row.name));
            }
            seen.push(taken);
        }
        driver.quit();
    }
    assert!(faults.is_empty(), "{faults:#?}");
}

/// THE BAR OF A PATTERN OF COMPONENTS NAMES ITS SOURCE, as the released bar said "Source: name" (`cmd-source`): the
/// pattern taken and the block clicked - the bar says the source by the name of the block's part, and no longer counts
/// it. Red before: the bar said "selected: 1".
#[test]
fn the_bar_of_a_pattern_of_components_names_its_source() {
    let mut driver = start("comp-pattern-source-named");
    Fixture::BlockInAssembly.build(&mut driver).expect("the block");
    let tool = driver.tool("assembly", code!("comp-pattern")).expect("the pattern of components");
    driver.take(&tool).expect("taken");
    driver.click_aim(&Aim::Face(TOP)).expect("the block");
    driver.settle().expect("settled");
    let drawn = crate::sketch::words_drawn(&driver);
    let head = driver.say(qymcad_phrase::key!("cmd-source"));
    let head = head.split('{').next().unwrap_or_default().trim_end().to_owned();
    let name = driver.harness().read(|read| {
        let doc = read.doc();
        let part = doc.components().store().iter().find(|component| component.parent.is_some()).map(|c| c.id)?;
        Some(qymcad_doc::display_name(&doc, AnyId::Component(part)))
    });
    let block = match name.flatten().expect("the block's part") {
        qymcad_phrase::DisplayName::Given(text) => text,
        qymcad_phrase::DisplayName::Made(phrase) => driver.harness().say(&phrase),
    };
    driver.quit();
    let named = drawn.iter().any(|words| words.contains(&head) && words.contains(&block));
    assert!(named, "the bar with the block taken: {drawn:?}");
}

/// The words the gate of the tool in hand waits with, when it waits.
fn waits_with(driver: &Driver) -> Option<String> {
    let phrase = driver
        .harness()
        .held(|held| match held.gate() {
            qymcad_tool::Gate::Waiting(notice) => Some(notice.phrase),
            qymcad_tool::Gate::Open
            | qymcad_tool::Gate::Checking
            | qymcad_tool::Gate::Refused(_)
            | qymcad_tool::Gate::Applying => None,
        })
        .flatten()?;
    Some(driver.harness().say(&phrase))
}

/// THE MIRROR OF A PART NAMES THE PART IT COPIES, as the released bar did (`bars.rs`, `PlaneTool::MirrorPart`): the
/// block picked and the mirror taken - the bar and the gate both ask for the plane "the copy of" the block "appears
/// mirrored in" (`mp-pick`, with the name of the part as its row reads); the front of the block clicked - the bar says
/// the plane is taken for it (`mp-plane-taken-of`), not the plate, and the gate is open. Red before: the bar and the
/// gate asked "click the mirror plane" with no name, and the plane taken was said on the plate.
#[test]
fn the_mirror_of_a_part_names_the_part_it_copies() {
    let mut driver = start("asm-mirror-named");
    Fixture::BlockInAssemblyPicked.build(&mut driver).expect("the block picked");
    let part = driver
        .harness()
        .read(|read| read.doc().components().store().iter().find(|c| c.parent.is_some()).map(|c| c.id))
        .flatten()
        .expect("the block's part");
    let name = qymcad_phrase::Arg::Text(driver.row_words(AnyId::Component(part)).expect("its row"));
    let say = |driver: &Driver, key| driver.harness().say(&qymcad_phrase::Phrase::new(key).with("name", name.clone()));
    let ask = say(&driver, qymcad_phrase::key!("mp-pick"));
    let taken = say(&driver, qymcad_phrase::key!("mp-plane-taken-of"));
    let mirror = driver.tool("assembly", code!("mirror-part")).expect("the mirror of a part");
    driver.take(&mirror).expect("the mirror taken with the block picked");
    driver.settle().expect("settled");
    let mut faults = Vec::new();
    let drawn = |driver: &Driver, words: &str| crate::sketch::words_drawn(driver).iter().any(|w| w.contains(words));
    if !drawn(&driver, &ask) || waits_with(&driver).as_deref() != Some(ask.as_str()) {
        faults.push(format!("the part taken: {ask:?} on the bar and the gate: gate {:?}", waits_with(&driver)));
    }
    driver.click_aim(&Aim::Face(Point3 { x: 20.0, y: 0.0, z: 5.0 })).expect("the front of the block: the plane");
    driver.settle().expect("settled");
    let plate: Vec<String> = driver
        .harness()
        .held(|held| held.derived.says.iter().map(|said| driver.harness().say(&said.phrase)).collect())
        .unwrap_or_default();
    let open = driver.harness().held(|held| matches!(held.gate(), qymcad_tool::Gate::Open)) == Some(true);
    if !drawn(&driver, &taken) || plate.contains(&taken) || !open {
        faults.push(format!("the plane taken: {taken:?} on the bar, not the plate {plate:?}, gate open {open}"));
    }
    driver.quit();
    assert!(faults.is_empty(), "{faults:#?}");
}

/// A field of a pattern of components typed as a formula, and the layout it stands in.
struct PatternTyped {
    /// The command of the layout.
    command: &'static str,
    /// The fields typed, each a formula.
    typed: Vec<Typed>,
}

/// THE NUMBERS OF A PATTERN OF COMPONENTS TYPED AS FORMULAS COME BACK TYPED WHEN IT IS REOPENED, as the released double
/// click on a pattern of components gave back its count, its step or angle, with the formulas of its fields as typed:
/// the block patterned linearly with `1+2` copies at `40+5`, and about a circle with `2*2` copies over `180*2`, each
/// reopened by its row - every field reads its formula on the screen.
#[test]
fn the_numbers_of_a_pattern_of_components_typed_as_formulas_come_back_typed() {
    let typed = |field, text: &str| Typed { field: qymcad_tool::FieldKey::of(field), text: text.to_owned() };
    let cases = [
        PatternTyped {
            command: "pattern-linear",
            typed: vec![typed(code!("count"), "1+2"), typed(code!("pitch"), "40+5")],
        },
        PatternTyped {
            command: "pattern-circular",
            typed: vec![typed(code!("round-count"), "2*2"), typed(code!("angle"), "180*2")],
        },
    ];
    let mut faults = Vec::new();
    for case in cases {
        let mut driver = start(&format!("asm-pattern-formulas-{}", case.command));
        Fixture::BlockInAssembly.build(&mut driver).expect("the block");
        let use_of = PatternUse { modes: &[], picks: &[Aim::Face(TOP)], values: &case.typed };
        pattern_by(&mut driver, case.command, &use_of).expect("the pattern laid");
        driver.put_down().expect("put down");
        driver.settle().expect("settled");
        let Ok(node) = driver.last_node(Some(qymcad_doc::FeatureCode::CompPattern)) else {
            faults.push(format!("{}: no node of the pattern", case.command));
            driver.quit();
            continue;
        };
        driver.open_row(node).expect("the pattern reopened by its row");
        driver.settle().expect("settled");
        driver.calm_frames();
        for one in &case.typed {
            let caption = driver
                .harness()
                .held(|tool| tool.spec.field(&one.field).map(|spec| tool.derived.field_words(spec)))
                .flatten()
                .map(|caption| driver.harness().say(&caption))
                .unwrap_or_default();
            let shown = driver.field_at_geometry(&caption).and_then(|field| field.value);
            if shown.as_deref() != Some(one.text.as_str()) {
                faults.push(format!("{}: {:?} reads {shown:?}, typed {:?}", case.command, one.field, one.text));
            }
        }
        driver.quit();
    }
    assert!(faults.is_empty(), "{faults:#?}");
}

/// THE BOX OF A PATTERN OF COMPONENTS STANDS BY THE PART IT COPIES, A FIELD A ROW ABOUT A CIRCLE, as the released box of
/// a pattern stood at the source and laid a circular pattern by the plain layout, a field on each row
/// (`comp_array_layout`: no sections but the directions of a linear one): the pattern taken on the block, its top
/// clicked - the field of the count stands by the part, over the place clicked; the circular pattern pressed and the
/// top clicked, the field of its count stands on a row of its own above the field of its angle (measured y 121 and 146).
#[test]
fn the_box_of_a_pattern_of_components_stands_by_the_part_it_copies() {
    let mut driver = start("asm-pattern-box");
    Fixture::BlockInAssembly.build(&mut driver).expect("the block");
    let tool = driver.tool("assembly", code!("comp-pattern")).expect("the pattern of components");
    driver.take(&tool).expect("taken");
    let clicked = driver.aim(&Aim::Face(TOP)).expect("the top on screen");
    driver.click_aim(&Aim::Face(TOP)).expect("the top clicked");
    driver.settle().expect("settled");
    let field_of = |driver: &mut Driver, field: &str| {
        let key = qymcad_tool::FieldKey::new(field).expect("a field key");
        let caption = driver
            .harness()
            .held(|tool| tool.spec.field(&key).map(|spec| tool.derived.field_words(spec)))
            .flatten()
            .map(|caption| driver.harness().say(&caption))
            .unwrap_or_default();
        driver.field_at_geometry(&caption).and_then(|node| node.bounds)
    };
    let count = field_of(&mut driver, "count");
    driver.put_down().expect("put down");
    let circular = crate::command_coded(&driver, &crate::CIRCULAR_PATTERN);
    driver.run_command(&circular).expect("the circular pattern pressed");
    driver.settle().expect("settled");
    driver.click_aim(&Aim::Face(TOP)).expect("the top clicked");
    driver.settle().expect("settled");
    let round = field_of(&mut driver, "round-count");
    let angle = field_of(&mut driver, "angle");
    driver.quit();
    // by the part the field stands over the place clicked (measured x 690-764 for the top clicked at x 725); in the
    // corner of the view it stood at x 476-550, 213 aside
    assert!(
        count.is_some_and(|field| (field.center().x - clicked.x).abs() < 100.0),
        "the count stands at {count:?}, the top clicked at {clicked:?}"
    );
    let rows = round.zip(angle).is_some_and(|(r, a)| r.bottom() <= a.top() && (r.left() - a.left()).abs() < 4.0);
    assert!(rows, "the count of the circle at {round:?}, its angle at {angle:?}");
}

/// A PATTERN OF COMPONENTS PAST THE LIMIT IS REFUSED IN WORDS OF THE LIMIT, as the released pattern refused a layout
/// past the most copies it lays (`comp_array_gate`): the block picked, the pattern taken, its second direction on,
/// 101 and 100 typed as the counts and Enter - 10 100 copies refused in the words of the limit of 10 000, the tool kept
/// and no copy made. A count alone stops at 10 000 in its field. The counts of the directions share the caption
/// "Copies", each under the axis of its direction.
#[test]
fn a_pattern_of_components_past_the_limit_is_refused_in_words_of_the_limit() {
    use qymcad_phrase::{Arg, Phrase, Tone};
    let mut driver = start("asm-pattern-past-limit");
    Fixture::BlockInAssemblyPicked.build(&mut driver).expect("the block picked");
    let tool = driver.tool("assembly", code!("comp-pattern")).expect("the pattern of components");
    let components = |driver: &Driver| driver.harness().read(|read| read.doc().components().store().iter().count());
    let before = components(&driver);
    driver.take(&tool).expect("taken with the block picked");
    let second =
        qymcad_tool::SwitchIs { key: qymcad_tool::SwitchKey::new("second").expect("a key"), is: qymcad_tool::Lit::On };
    driver.set_switch(&second).expect("the second direction on");
    let field = |code: &str| qymcad_tool::FieldKey::new(code).expect("a field key");
    driver.type_field(&field("count"), "101").expect("the first count typed");
    driver.type_field(&field("count2"), "100").expect("the second count typed");
    let typed =
        driver.harness().held(|tool| tool.state.entry(&field("count")).map(|entry| entry.text.clone())).flatten();
    driver.enter().expect("Enter");
    driver.settle().expect("settled");
    let limit = qymcad_value::Limits::MAX_PATTERN_INSTANCES;
    let words = driver.harness().say(
        &Phrase::new(qymcad_phrase::key!("comp-pattern-too-many"))
            .with("count", Arg::count(101 * 100))
            .with("limit", Arg::count(limit)),
    );
    let said: Vec<String> =
        driver.harness().told().into_iter().filter(|t| t.tone == Tone::Refusal).map(|t| t.words).collect();
    let kept = driver.tool_in_hand().as_ref() == Some(&tool);
    driver.put_down().expect("put down");
    let after = components(&driver);
    driver.quit();
    assert_eq!(typed.as_deref(), Some("101"), "GUARD: the first count holds what was typed");
    assert!(said.iter().any(|said| said.ends_with(&words)) && kept, "refused {said:?}, {words:?} wanted, kept {kept}");
    assert_eq!(after, before, "no copy made");
}

/// THE AXIS OF A PATTERN OF COMPONENTS IS CAPTIONED ON ITS ROW, as the released box laid "Axis  X Y Z" over the copies:
/// the pattern taken on the first of two blocks - the word "Axis" stands left of the button X, on its line. Red before:
/// the buttons of the axis stood with no caption.
#[test]
fn the_axis_of_a_pattern_of_components_is_captioned_on_its_row() {
    let mut driver = start("comp-pattern-axis-caption");
    Fixture::TwoBlocksInAssembly.build(&mut driver).expect("two blocks");
    driver.clear_selection().expect("nothing selected");
    let tool = driver.tool("assembly", code!("comp-pattern")).expect("the pattern of components");
    driver.take(&tool).expect("taken");
    driver.click_aim(&Aim::Face(crate::assembly::FIRST_TOP)).expect("the first block");
    driver.settle().expect("settled");
    let at = |driver: &Driver, words: &str| driver.widgets(words).iter().filter_map(|node| node.bounds).next_back();
    let caption = at(&driver, &driver.say(qymcad_phrase::key!("box-axis")));
    let x = at(&driver, "X");
    driver.quit();
    let lined = caption
        .zip(x)
        .is_some_and(|(caption, x)| caption.right() <= x.left() && (caption.center().y - x.center().y).abs() < 4.0);
    assert!(lined, "the caption {caption:?} and the button X {x:?} of the axis");
}

/// EVERY NUMBER OF A PATTERN OF COMPONENTS HAS ITS "REF.", as the released box ticked its copies and its pitch: the
/// pattern taken on the first of two blocks - a tick "ref." stands on the line of the copies and on the line of the
/// pitch, right of the field. Red before: the numbers had their drivers and no "ref.".
#[test]
fn every_number_of_a_pattern_of_components_has_its_ref() {
    let mut driver = start("comp-pattern-ref");
    Fixture::TwoBlocksInAssembly.build(&mut driver).expect("two blocks");
    driver.clear_selection().expect("nothing selected");
    let tool = driver.tool("assembly", code!("comp-pattern")).expect("the pattern of components");
    driver.take(&tool).expect("taken");
    driver.click_aim(&Aim::Face(crate::assembly::FIRST_TOP)).expect("the first block");
    driver.settle().expect("settled");
    let refs: Vec<egui::Rect> = driver
        .widgets(&driver.say(qymcad_phrase::key!("sk-ref-short")))
        .iter()
        .filter_map(|node| node.bounds)
        .collect();
    let line_of = |caption: qymcad_phrase::Key| {
        let at = driver.widgets(&driver.say(caption)).iter().find_map(|node| node.bounds);
        at.is_some_and(|at| {
            refs.iter().any(|tick| (tick.center().y - at.center().y).abs() < 4.0 && tick.left() > at.right())
        })
    };
    let copies = line_of(qymcad_phrase::key!("cmd-copies"));
    let pitch = line_of(qymcad_phrase::key!("f-pitch"));
    driver.quit();
    assert!(copies && pitch, "\"ref.\" on the line of the copies {copies}, of the pitch {pitch}");
}

/// THE COPIES OF A PATTERN ARE NAMED AFTER ITS SOURCE AND THE SOURCE STANDS UNDER THE PATTERN: the part of the block
/// renamed "Fender" by F2 on its row, a linear pattern of three laid - the copies read "Fender 2" and "Fender 3", and
/// the tree lays the row of the pattern first, the source under it one level in, then the copies. Reported
/// behaviour: the copies were named "Part 2", "Part 3", and the source stood beside the pattern, not in it.
#[test]
fn the_copies_of_a_pattern_are_named_after_its_source_and_the_source_stands_under_the_pattern() {
    let mut driver = start("asm-pattern-names");
    Fixture::BlockInAssembly.build(&mut driver).expect("the block");
    let _root = driver.finish_open();
    let part = driver
        .harness()
        .read(|read| read.doc().components().children(read.doc().root()).next().map(|part| part.id))
        .flatten()
        .expect("the part of the block");
    driver.click(crate::row_rect(&driver, AnyId::Component(part)).center()).expect("the part's row");
    driver.key(egui::Key::F2).expect("F2");
    driver.replace_text("Fender").expect("the name typed");
    driver.enter().expect("Enter");
    driver.settle().expect("renamed");
    let using = linear(&driver);
    driver.use_tool(&using).expect("the pattern laid");
    driver.settle().expect("settled");
    let made = driver
        .harness()
        .read(|read| {
            let doc = read.doc();
            let pattern = doc.comp_patterns().iter().next()?;
            let node = doc.timeline().in_order().find(|node| node.kind == FeatureKind::CompPattern(pattern.id))?.id;
            let names = pattern
                .copies
                .iter()
                .map(|copy| match doc.component(*copy).map(|record| &record.name) {
                    Some(qymcad_doc::Name::Given(text)) => text.clone(),
                    Some(qymcad_doc::Name::Auto(auto)) => format!("{auto:?}"),
                    None => String::new(),
                })
                .collect::<Vec<String>>();
            Some(Made { node, copies: pattern.copies.clone(), names })
        })
        .flatten()
        .expect("the pattern made");
    let top = |driver: &Driver, id: AnyId| driver.tree_row_of(id).ok().map(|rect| rect.top());
    let left = |driver: &Driver, id: AnyId| driver.tree_row_of(id).ok().map(|rect| rect.left());
    let pattern_at = top(&driver, AnyId::Node(made.node));
    let source_at = top(&driver, AnyId::Component(part));
    let copies_at: Vec<Option<f32>> = made.copies.iter().map(|copy| top(&driver, AnyId::Component(*copy))).collect();
    // the source stands one level in, as deep as the copies
    let source_left = left(&driver, AnyId::Component(part));
    let copy_left = made.copies.first().and_then(|copy| left(&driver, AnyId::Component(*copy)));
    driver.quit();
    let mut faults = Vec::new();
    if made.names != ["Fender 2", "Fender 3"] {
        faults.push(format!("the copies are named {:?}", made.names));
    }
    let ordered = pattern_at.is_some_and(|pattern| source_at.is_some_and(|source| source > pattern))
        && copies_at.iter().all(|copy| copy.is_some_and(|copy| source_at.is_some_and(|source| copy > source)));
    if !ordered {
        faults.push(format!("the rows stand at: pattern {pattern_at:?}, source {source_at:?}, copies {copies_at:?}"));
    }
    if !source_left.is_some_and(|source| copy_left.is_some_and(|copy| (source - copy).abs() < 0.5)) {
        faults.push(format!("the source stands at {source_left:?}, not as deep as the copies at {copy_left:?}"));
    }
    assert!(faults.is_empty(), "{faults:#?}");
}

/// A pattern made: its node, its copies and the names they read.
struct Made {
    node: qymcad_doc::Id<qymcad_doc::Node>,
    copies: Vec<qymcad_doc::Id<qymcad_doc::ComponentRec>>,
    names: Vec<String>,
}

/// THE MIRROR OF A PART HOLDS THE PART AND ITS IMAGE UNDER ITS ROW, as a pattern holds its source and its copies: the
/// block in the assembly mirrored in its front face - the tree lays the row of the mirror first, then the part
/// mirrored and its image one level in, as deep as each other. Reported behaviour: the image stood as a part of its
/// own, nothing in the tree joining it to the part it mirrors.
#[test]
fn the_mirror_of_a_part_holds_the_part_and_its_image_under_its_row() {
    let mut driver = start("asm-mirror-rows");
    Fixture::BlockInAssembly.build(&mut driver).expect("the block");
    let _root = driver.finish_open();
    let source = driver
        .harness()
        .read(|read| read.doc().components().children(read.doc().root()).next().map(|part| part.id))
        .flatten()
        .expect("the part of the block");
    let using = mirrored(&driver);
    driver.use_tool(&using).expect("the part mirrored");
    driver.settle().expect("settled");
    let mirror = driver
        .harness()
        .read(|read| {
            read.doc()
                .timeline()
                .in_order()
                .find(|node| matches!(node.kind, FeatureKind::MirrorPart(_)))
                .map(|node| Mirrored { node: node.id, image: node.part })
        })
        .flatten()
        .expect("the mirror made");
    // a row of the tree: its words may stand elsewhere too (a list of the view), right of the tree
    let in_tree =
        |driver: &Driver, id: AnyId| driver.tree_row_of(id).ok().filter(|rect| rect.left() < crate::TREE_RIGHT);
    let top = |driver: &Driver, id: AnyId| in_tree(driver, id).map(|rect| rect.top());
    let left = |driver: &Driver, id: AnyId| in_tree(driver, id).map(|rect| rect.left());
    let mirror_at = top(&driver, AnyId::Node(mirror.node));
    let mirror_left = left(&driver, AnyId::Node(mirror.node));
    let source_at = top(&driver, AnyId::Component(source));
    let image_at = top(&driver, AnyId::Component(mirror.image));
    let source_left = left(&driver, AnyId::Component(source));
    let image_left = left(&driver, AnyId::Component(mirror.image));
    driver.quit();
    let under = |row: Option<f32>| row.is_some_and(|row| mirror_at.is_some_and(|mirror| row > mirror));
    let level = source_left.is_some_and(|source| image_left.is_some_and(|image| (source - image).abs() < 0.5))
        && source_left.is_some_and(|source| mirror_left.is_some_and(|mirror| source > mirror));
    assert!(
        under(source_at) && under(image_at) && level,
        "the mirror at {mirror_at:?} {mirror_left:?}, the part at {source_at:?} {source_left:?}, \
         its image at {image_at:?} \
         {image_left:?}"
    );
}

/// A mirror made: its node and the part of its image.
struct Mirrored {
    node: qymcad_doc::Id<qymcad_doc::Node>,
    image: qymcad_doc::Id<qymcad_doc::ComponentRec>,
}

/// A mirror asked with its clones on or off, and what its image holds.
struct MirrorMade {
    what: &'static str,
    clones: qymcad_tool::Lit,
    holds: &'static [qymcad_doc::FeatureCode],
}

/// THE MIRROR OF A PART MAKES A PART OF ITS OWN WITH ITS CLONES OFF: the block in the assembly mirrored in its front
/// face, "Create clones" on and off - on, the image holds one node that follows the block; off, the image holds the
/// block's own sketch and extrusion copied and a datum plane and a mirror of its body at their end, its own features
/// to edit. Either way every node of the image builds and a click on the top of the image, across the front face,
/// takes the image, and the image of its own stands where the following one does, its box the same.
#[test]
fn the_mirror_of_a_part_makes_a_part_of_its_own_with_its_clones_off() {
    use qymcad_doc::FeatureCode;
    let rows = [
        MirrorMade { what: "clones on", clones: qymcad_tool::Lit::On, holds: &[FeatureCode::MirrorPart] },
        MirrorMade {
            what: "clones off",
            clones: qymcad_tool::Lit::Off,
            holds: &[FeatureCode::Sketch, FeatureCode::Prism, FeatureCode::Plane, FeatureCode::Mirror],
        },
    ];
    let mut faults = Vec::new();
    let mut reaches = Vec::new();
    for row in rows {
        let mut driver = start(&format!("asm-mirror-{}", row.what.replace(' ', "-")));
        Fixture::BlockInAssembly.build(&mut driver).expect("the block");
        let _root = driver.finish_open();
        let source = driver
            .harness()
            .read(|read| read.doc().components().children(read.doc().root()).next().map(|part| part.id))
            .flatten()
            .expect("the part of the block");
        let clones =
            qymcad_tool::SwitchIs { key: qymcad_tool::SwitchKey::new("clones").expect("a key"), is: row.clones };
        let using = ToolUse { switches: vec![clones], ..mirrored(&driver) };
        driver.use_tool(&using).expect("the part mirrored");
        driver.settle().expect("settled");
        let image = driver
            .harness()
            .read(|read| {
                let doc = read.doc();
                let image = doc.components().children(doc.root()).map(|part| part.id).find(|part| *part != source)?;
                let nodes: Vec<qymcad_doc::Id<qymcad_doc::Node>> =
                    doc.timeline().in_order().filter(|node| node.part == image).map(|node| node.id).collect();
                let codes = nodes.iter().filter_map(|id| doc.node(*id)).map(|node| node.kind.code()).collect();
                let built = nodes.iter().all(|id| {
                    read.derived().node(*id).is_some_and(|node| node.outcome == qymcad_rebuild::NodeOutcome::Built)
                });
                let reach = qymcad_ops::DerivedFacts::part_box(&read.facts(), image);
                Some(Image { part: image, codes, built, reach })
            })
            .flatten();
        let taken = taken_at(&mut driver, Point3 { x: 20.0, y: -15.0, z: 10.0 });
        driver.quit();
        let Some(image) = image else {
            faults.push(format!("{}: no image made", row.what));
            continue;
        };
        let picked = taken == format!("Record(Component({:?}))", image.part);
        reaches.push(image.reach);
        if image.codes != row.holds || !image.built || !picked {
            faults.push(format!(
                "{}: the image holds {:?}, built {}, a click on its top takes {taken:?}",
                row.what, image.codes, image.built
            ));
        }
    }
    // the image of its own stands where the following one does, as large
    if let [Some(qymcad_math::Box3::Spanned(linked)), Some(qymcad_math::Box3::Spanned(own))] = reaches.as_slice()
        && (linked.max - own.max).length() + (linked.min - own.min).length() > 1e-6
    {
        faults.push(format!("the images stand apart: following {linked:?}, of its own {own:?}"));
    }
    if !reaches.iter().all(|reach| matches!(reach, Some(qymcad_math::Box3::Spanned(_)))) {
        faults.push(format!("an image has no box: {reaches:?}"));
    }
    assert!(faults.is_empty(), "{faults:#?}");
}

/// The image of a mirror: its part, the kinds of its nodes in their order, whether all build, and its box.
struct Image {
    part: qymcad_doc::Id<qymcad_doc::ComponentRec>,
    codes: Vec<qymcad_doc::FeatureCode>,
    built: bool,
    reach: Option<qymcad_math::Box3>,
}

/// THE IMAGE OF A MIRROR IS NAMED AFTER ITS PART, as the copies of a pattern are: the part of the block renamed
/// "Fender" by F2 on its row, mirrored in its front face with "Create clones" on and off - the image reads "Fender 2"
/// either way. Reported behaviour: the mirror of "Fender" was named "Part 1".
#[test]
fn the_image_of_a_mirror_is_named_after_its_part() {
    let mut faults = Vec::new();
    for clones in [qymcad_tool::Lit::On, qymcad_tool::Lit::Off] {
        let mut driver = start(&format!("asm-mirror-name-{clones:?}"));
        Fixture::BlockInAssembly.build(&mut driver).expect("the block");
        let _root = driver.finish_open();
        let source = driver
            .harness()
            .read(|read| read.doc().components().children(read.doc().root()).next().map(|part| part.id))
            .flatten()
            .expect("the part of the block");
        driver.click(crate::row_rect(&driver, AnyId::Component(source)).center()).expect("the part's row");
        driver.key(egui::Key::F2).expect("F2");
        driver.replace_text("Fender").expect("the name typed");
        driver.enter().expect("Enter");
        driver.settle().expect("renamed");
        let tick = qymcad_tool::SwitchIs { key: qymcad_tool::SwitchKey::new("clones").expect("a key"), is: clones };
        let using = ToolUse { switches: vec![tick], ..mirrored(&driver) };
        driver.use_tool(&using).expect("the part mirrored");
        driver.settle().expect("settled");
        let name = driver
            .harness()
            .read(|read| {
                let doc = read.doc();
                let image = doc.components().children(doc.root()).find(|part| part.id != source)?;
                Some(format!("{:?}", image.name))
            })
            .flatten();
        driver.quit();
        if name.as_deref() != Some("Given(\"Fender 2\")") {
            faults.push(format!("clones {clones:?}: the image is named {name:?}"));
        }
    }
    assert!(faults.is_empty(), "{faults:#?}");
}
