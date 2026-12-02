//! A piece made a part through the window: the field of its name starts on the name the catalogue offers (the part the
//! piece came from with "piece" after it, `piece-part-name-offered`), and Enter makes the part under that name; the
//! name typed over the offer is the name the part takes. The command is found by the search with a face selected and
//! no body, and the tool takes the piece clicked after it, as the released program waited for that click.

use qymcad_harness::{Driver, Entry, Fixture, MoreList, Snapshot, StepKind, check_all};
use qymcad_math::Point3;
use qymcad_phrase::{Arg, Phrase, key};
use qymcad_tool::{Aim, code};

use crate::start;

/// How the field of the name is ended.
#[derive(Clone, Copy, Debug)]
enum Naming {
    /// Left on the name offered.
    Offered,
    /// A name typed over the offer.
    Typed,
}

/// A point of the top face of the upper piece the fixture splits off the block.
const UPPER: Point3 = Point3 { x: 20.0, y: 15.0, z: 10.0 };

/// The name typed over the offer.
const TYPED: &str = "Lid";

/// The text of the field of the name of the part, when the box shows it.
fn name_field(driver: &Driver) -> Option<String> {
    let caption = driver.say(key!("piece-part-name"));
    driver.field_after(&caption).and_then(|node| node.value)
}

#[test]
fn a_piece_made_a_part_offers_its_part_with_piece_after_it_and_takes_the_name_the_field_ends_on() {
    let mut failures: Vec<String> = Vec::new();
    for naming in [Naming::Offered, Naming::Typed] {
        let mut driver = start(&format!("piece-name-{naming:?}"));
        Fixture::OverlappingPiecesUpperPicked.build(&mut driver).expect("the block is split");
        let part = driver.last_component().expect("the part of the block");
        let from = driver.row_words(part).expect("the part has a row");
        let offered = driver.harness().say(&Phrase::new(key!("piece-part-name-offered")).with("name", Arg::Text(from)));
        let before = Snapshot::of(&driver).expect("the program runs");
        let tool = driver.tool("part", code!("piece-to-part")).expect("the piece tool");
        driver.take(&tool).expect("the tool is taken by the search");
        if name_field(&driver).is_none_or(|text| text.is_empty()) {
            driver.click_aim(&Aim::Face(UPPER)).expect("the upper piece is clicked");
        }
        let shown = name_field(&driver);
        if shown.as_deref() != Some(offered.as_str()) {
            failures.push(format!("{naming:?}: the field of the name reads {shown:?}, the offer is {offered:?}"));
        }
        let wanted = match naming {
            Naming::Offered => offered.clone(),
            Naming::Typed => {
                let caption = driver.say(key!("piece-part-name"));
                driver.fill_field(&Entry { caption: &caption, text: TYPED }).expect("the name typed");
                TYPED.to_owned()
            }
        };
        driver.enter().expect("Enter makes the part");
        driver.settle().expect("the program settles");
        let made = driver.last_component().expect("a part is made");
        let named = driver.row_words(made).expect("the new part has a row");
        if made == part || named != wanted {
            failures.push(format!("{naming:?}: the part made reads {named:?}, {wanted:?} was asked"));
        }
        let checked = check_all(&mut driver, &before, StepKind::Edit);
        if !checked.violations.is_empty() {
            failures.push(format!("{naming:?}: {:?}", checked.violations));
        }
        driver.quit();
    }
    assert!(failures.is_empty(), "the name of a piece made a part: {failures:#?}");
}

/// A half of the last node: its slot and the height of its top.
#[derive(Clone, Copy, Debug)]
struct Half {
    slot: u32,
    top: f64,
}

/// THE HALVES OF A SPLIT TAKE THEIR PLACES BACK TO FRONT ALONG THE NORMAL: the released split laid its pieces into the
/// node's bodies in that order (`split_body`), a file names a half by its place, and a material feature after the split
/// joined the first (`active_body`). The block 40 x 30 x 10 split 5 below its top: the lower half takes the first slot.
/// The halves took their slots by size, and of two halves of 6000 mm^3 the upper one stood first.
#[test]
fn the_halves_of_a_split_stand_back_to_front_along_the_normal() {
    use qymcad_harness::{ToolUse, Typed};
    let mut driver = start("split-halves-in-order");
    Fixture::Block.build(&mut driver).expect("the block");
    let split = driver.tool("part", code!("split-body")).expect("the split");
    // the top clicked once is the plane and, by its face, the body: a second click on it lets the plane go, as the
    // released split let go a plane clicked again (`take_plane`)
    let picks = vec![Aim::Face(UPPER)];
    driver.use_tool(&ToolUse::of(split, picks, vec![Typed::number(code!("offset"), -5.0)])).expect("split 5 below");
    let halves: Vec<Half> = driver
        .harness()
        .read(|read| {
            let last = read.doc().timeline().in_order().last().map(|node| node.id);
            read.derived()
                .bodies()
                .iter()
                .filter(|(key, _)| Some(key.node) == last)
                .filter_map(|(key, body)| match body.built.mesh().bounds() {
                    qymcad_math::Box3::Spanned(span) => Some(Half { slot: key.slot.index, top: span.max.z }),
                    qymcad_math::Box3::Empty => None,
                })
                .collect()
        })
        .unwrap_or_default();
    driver.quit();
    let first_low = halves.iter().find(|half| half.slot == 0).is_some_and(|half| (half.top - 5.0).abs() < 1e-6);
    assert!(first_low, "the halves of the split: {halves:?}; the lower half stands first");
}

/// "MAKE PART" STANDS ONLY IN THE SEARCH OF THE COMMANDS, as the released command (`Shelf::SearchOnly`): no button of
/// the bar of tools names it, and its name typed in the search takes it in hand.
#[test]
fn make_part_has_no_button_on_the_bar_and_the_search_takes_it() {
    let mut driver = start("piece-search-only");
    Fixture::OverlappingPiecesUpperPicked.build(&mut driver).expect("the block is split");
    let name = driver.say(key!("act-piece-to-part"));
    let on_bar: Vec<String> = driver.command_buttons().into_iter().map(|button| button.words).collect();
    // the buttons the bar has no room for stand in its "More" list, opened by its own button at the end of the bar
    let in_more = driver.more_lists(&name).expect("the More list looked into");
    let tool = driver.tool("part", code!("piece-to-part")).expect("the piece tool");
    let searched = driver.search_for(&name);
    let held = driver.tool_in_hand();
    driver.quit();
    assert!(!on_bar.is_empty() && !on_bar.contains(&name), "the bar of tools shows {name:?}: {on_bar:?}");
    assert!(!matches!(in_more, MoreList::Lists(_)), "the More list of the bar shows {name:?}");
    assert!(searched.is_ok() && held == Some(tool), "the search of {name:?}: {searched:?}, in hand {held:?}");
}

/// A PIECE MADE A PART LEAVES THE PART IT CAME FROM: the block split in two, "Make part" taken by the search, the upper
/// piece clicked and Enter - the new part stands with one body, the piece, made by a node that reads it from the
/// part it came from; that part keeps the lower piece alone. Reported behaviour: the piece stood in both parts.
#[test]
fn a_piece_made_a_part_leaves_the_part_it_came_from() {
    let mut driver = start("piece-leaves-its-part");
    Fixture::OverlappingPiecesUpperPicked.build(&mut driver).expect("the block is split");
    let Ok(qymcad_doc::AnyId::Component(old)) = driver.last_component() else { panic!("the part of the block") };
    let tool = driver.tool("part", code!("piece-to-part")).expect("the piece tool");
    driver.take(&tool).expect("the tool is taken by the search");
    if name_field(&driver).is_none_or(|text| text.is_empty()) {
        driver.click_aim(&Aim::Face(UPPER)).expect("the upper piece is clicked");
    }
    driver.enter().expect("Enter makes the part");
    driver.settle().expect("the program settles");
    let Ok(qymcad_doc::AnyId::Component(new)) = driver.last_component() else { panic!("the part made") };
    let standing = |part| {
        driver
            .harness()
            .read(|read| {
                read.derived().bodies().values().filter(|body| body.owner == part && body.consumed_by.is_none()).count()
            })
            .unwrap_or(0)
    };
    let in_old = standing(old);
    let in_new = standing(new);
    let linked = driver
        .harness()
        .read(|read| {
            read.doc().timeline().in_order().any(|node| {
                node.part == new
                    && matches!(&node.kind, qymcad_doc::FeatureKind::Piece(piece)
                        if read.doc().node(piece.source.node).is_some_and(|maker| maker.part == old))
            })
        })
        .unwrap_or(false);
    driver.quit();
    assert!(
        new != old && in_old == 1 && in_new == 1 && linked,
        "the old part stands with {in_old} bodies, the new with {in_new}, the piece read from the old part {linked}"
    );
}
