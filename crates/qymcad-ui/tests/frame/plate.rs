//! The plate of the tool's words in the frame of the checks, and the box that keeps off it: beside it while the tool is
//! in hand and once it grows, over where it stood when the tool is a view left on.
//!
//! A module of `tests/frame.rs`: it drives the window of that target ([`Bench`]) and reads what it painted.

use super::*;

/// Whether a frame of the checks lays the plate of the tool in hand.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum PlateLaid {
    /// No: the box and the bar alone.
    Not,
    /// After the box, as the window lays it.
    AfterTheBox,
}

/// The id of the plate of the checks.
const PLATE: &str = "the plate of the checks";

/// What the plate of the checks is laid with: the view under the bar of the window, no hint.
pub(super) fn plate_look<'a>(words: &'a Words, palette: &'a Palette) -> PlateLook<'a> {
    let canvas = Rect::from_min_size(Pos2::new(0.0, 40.0), SCREEN - vec2(0.0, 40.0));
    PlateLook { canvas, id: Id::new(PLATE), words, palette, hint: None }
}

/// The sentence the plate of the checks says first, and one more of its sentences.
const FIRST: &str = "A name a formula reads the value by";
const SECOND: &str = "A reference only shows the value";

/// A window with the box of the tool by its arrow and the plate saying [`FIRST`].
fn by_its_arrow() -> Bench {
    let mut bench = Bench::new();
    bench.held.derived.says = vec![Notice { tone: Tone::Info, phrase: Phrase::new(key!("sk-driver-name-hint")) }];
    bench.held.spec.box_place = BoxPlace::ByHandle(arrow());
    bench.plate = PlateLaid::AfterTheBox;
    bench
}

/// The arrow of the tool laid down to `tip`, 40 points long, and the frames drawn until the window asks for no more,
/// ten at most.
fn arrow_to(bench: &mut Bench, tip: Pos2) {
    let spot = |at: Pos2| ScreenPoint { x: f64::from(at.x), y: f64::from(at.y) };
    let from = spot(tip - vec2(0.0, 40.0));
    let segment = ScreenSegment { from, to: spot(tip) };
    bench.handles = vec![HandleOnScreen { handle: arrow(), shape: HitShape::Segment(segment), foot: Some(from) }];
    drawn_to_rest(bench);
}

/// Frames drawn until the window asks for no more, ten at most.
fn drawn_to_rest(bench: &mut Bench) {
    for _frame in 0..10 {
        let _drawn = bench.frame(Vec::new());
        if !bench.ctx.has_requested_repaint() {
            return;
        }
    }
}

/// The words of the box lying over `sentence` of the plate, those of its buttons included, where each stands.
fn over_the_plate(bench: &Bench, sentence: &str) -> Vec<String> {
    let said = text_rect(bench, sentence);
    let _box_is_drawn = text_rect(bench, &bench.words.say_key(key!("f-length-x")));
    let others = bench.texts.iter().filter(|painted| !painted.text.contains(sentence));
    let over = others.filter(|painted| painted.rect.intersects(said));
    over.map(|painted| format!("`{}` at {:?} lies over the plate at {said:?}", painted.text, painted.rect)).collect()
}

/// A BOX KEEPS OFF THE WORDS OF THE PLATE: the arrow its box stands by points at the plate, at each of its ends and in
/// its middle, from 20 to 90 points over it, and no word of the box lies over the sentence of the plate; nor once the
/// plate says one sentence more and stands higher, whole in the window, as soon as the window asks for no more frames.
#[test]
fn a_box_by_an_arrow_at_the_plate_keeps_off_its_words() {
    let mut failures = Vec::new();
    for (along, over) in [0.0_f32, 0.5, 1.0].into_iter().flat_map(|along| (2_u8..10).map(move |over| (along, over))) {
        let mut bench = by_its_arrow();
        drawn_to_rest(&mut bench);
        let said = text_rect(&bench, FIRST);
        let tip = Pos2::new(said.left() + said.width() * along, said.top() - 10.0 * f32::from(over));
        arrow_to(&mut bench, tip);
        failures.extend(over_the_plate(&bench, FIRST).into_iter().map(|words| format!("{tip:?}: {words}")));
        let more = Notice { tone: Tone::Info, phrase: Phrase::new(key!("sk-driven-hint")) };
        bench.held.derived.says.push(more);
        drawn_to_rest(&mut bench);
        let last = text_rect(&bench, SECOND);
        if last.bottom() > SCREEN.y {
            failures.push(format!("{tip:?}, grown: the plate came to rest with {last:?} past the foot of the window"));
        }
        for sentence in [FIRST, SECOND] {
            failures
                .extend(over_the_plate(&bench, sentence).into_iter().map(|words| format!("{tip:?}, grown: {words}")));
        }
    }
    assert!(failures.is_empty(), "{failures:#?}");
}

/// A VIEW LEFT ON LAYS NO PLATE AND ITS BOX KEEPS OFF NONE: the box of a tool whose plate stood while it was in hand,
/// left on and its arrow moved to where the plate was, stands where the box of one never in hand stands.
#[test]
fn the_box_of_a_view_left_on_does_not_keep_off_the_plate_of_the_tool_it_was() {
    let mut bench = by_its_arrow();
    arrow_to(&mut bench, Pos2::new(300.0, 200.0));
    let tip = text_rect(&bench, FIRST).left_top() - vec2(0.0, 20.0);
    let mut fresh = by_its_arrow();
    for one in [&mut bench, &mut fresh] {
        one.held.in_hand = qymcad_tool::HeldAs::LeftOn;
        arrow_to(one, tip);
    }
    let caption = bench.words.say_key(key!("f-length-x"));
    let stands = text_rect(&bench, &caption);
    let alone = text_rect(&fresh, &caption);
    assert!((stands.min - alone.min).length() < 1.0, "the box stands at {stands:?}, alone at {alone:?}");
}
