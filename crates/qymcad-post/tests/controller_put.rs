//! A FIELD OF THE FILE OF A CONTROLLER WRITTEN AGAIN AS A CARD PUTS IT: over every built-in controller and every field
//! a card changes, the text written reads, shows the value put and every other field as it stood, and keeps every
//! comment; a value the controller refuses writes nothing.

#[expect(dead_code, reason = "each probe of the post takes what it needs of the shared reference part")]
mod common;

use common::{comments, text_of};
use qymcad_post::{
    ArcCentre, CommentStyle, Controller, ControllerPut, ControllerShown, DecimalPoint, FirstMove, LineEnd,
    LinesNumbered, Spacing, built_in_controllers,
};

/// A field put and what the card shows after it.
struct Asked {
    put: ControllerPut,
    shows: fn(&mut ControllerShown),
}

/// `put` asked, the card showing after it what it showed before with the change `shows`.
fn ask(put: ControllerPut, shows: fn(&mut ControllerShown)) -> Asked {
    Asked { put, shows }
}

/// Every field a card puts, every choice of each among them.
fn asked() -> Vec<Asked> {
    vec![
        ask(ControllerPut::Name("Mine \"at work\"".to_owned()), |is| "Mine \"at work\"".clone_into(&mut is.name)),
        ask(ControllerPut::Extension("cnc".to_owned()), |is| "cnc".clone_into(&mut is.extension)),
        ask(ControllerPut::LineEnd(LineEnd::Lf), |is| is.line_end = LineEnd::Lf),
        ask(ControllerPut::LineEnd(LineEnd::CrLf), |is| is.line_end = LineEnd::CrLf),
        ask(ControllerPut::Unnumbered, |is| is.lines = LinesNumbered::Off),
        ask(ControllerPut::Numbered, |is| is.lines = LinesNumbered::On { first: 10, step: 10 }),
        ask(ControllerPut::MaxLine(None), |is| is.max_line = None),
        ask(ControllerPut::MaxLine(Some(80)), |is| is.max_line = Some(80)),
        ask(ControllerPut::Spacing(Spacing::Spaced), |is| is.spacing = Spacing::Spaced),
        ask(ControllerPut::Spacing(Spacing::Packed), |is| is.spacing = Spacing::Packed),
        ask(ControllerPut::Decimals(0), |is| is.decimals = 0),
        ask(ControllerPut::Decimals(4), |is| is.decimals = 4),
        ask(ControllerPut::Point(DecimalPoint::Always), |is| is.point = DecimalPoint::Always),
        ask(ControllerPut::Point(DecimalPoint::WhenFraction), |is| is.point = DecimalPoint::WhenFraction),
        ask(ControllerPut::FeedDecimals(2), |is| is.feed_decimals = 2),
        ask(ControllerPut::Centre(ArcCentre::Incremental), |is| is.centre = ArcCentre::Incremental),
        ask(ControllerPut::Centre(ArcCentre::Absolute), |is| is.centre = ArcCentre::Absolute),
        ask(ControllerPut::Centre(ArcCentre::Radius), |is| is.centre = ArcCentre::Radius),
        ask(ControllerPut::Centre(ArcCentre::NotWritten), |is| is.centre = ArcCentre::NotWritten),
        ask(ControllerPut::FirstMove(FirstMove::AsWritten), |is| is.first_move = FirstMove::AsWritten),
        ask(ControllerPut::FirstMove(FirstMove::XyThenZ), |is| is.first_move = FirstMove::XyThenZ),
        ask(ControllerPut::FirstMove(FirstMove::ZThenXy), |is| is.first_move = FirstMove::ZThenXy),
        ask(ControllerPut::Flood(Some("M108".to_owned())), |is| is.flood = Some("M108".to_owned())),
        ask(ControllerPut::Flood(None), |is| is.flood = None),
        ask(ControllerPut::Mist(Some("M107".to_owned())), |is| is.mist = Some("M107".to_owned())),
        ask(ControllerPut::Mist(None), |is| is.mist = None),
        ask(ControllerPut::Comments(CommentStyle::Parens), |is| is.comments = CommentStyle::Parens),
        ask(ControllerPut::Comments(CommentStyle::Semicolon), |is| is.comments = CommentStyle::Semicolon),
        ask(ControllerPut::Comments(CommentStyle::Omitted), |is| is.comments = CommentStyle::Omitted),
    ]
}

/// What a card shows of the text `text`.
fn shown(text: &str) -> ControllerShown {
    ControllerShown::of(&Controller::parse(text.as_bytes()).expect("the text reads"))
}

#[test]
fn every_field_put_on_every_built_in_controller_shows_alone_and_keeps_the_comments() {
    let mut failures = Vec::new();
    for built_in in built_in_controllers() {
        let id = built_in.name.as_str();
        let text = text_of(&built_in);
        for Asked { put, shows } in asked() {
            let written = match Controller::rewritten(&text, &put) {
                Ok(written) => written,
                Err(problem) => {
                    failures.push(format!("{id}: {put:?} refused: {problem:?}"));
                    continue;
                }
            };
            let mut expected = shown(&text);
            shows(&mut expected);
            if shown(&written) != expected {
                failures.push(format!("{id}: {put:?} shows {:?}", shown(&written)));
            }
            if comments(&written) != comments(&text) {
                failures.push(format!("{id}: {put:?} lost a comment"));
            }
        }
    }
    assert!(failures.is_empty(), "{failures:#?}");
}

#[test]
fn the_first_number_and_the_step_are_put_where_the_blocks_are_numbered() {
    for built_in in built_in_controllers() {
        let numbered = Controller::rewritten(&text_of(&built_in), &ControllerPut::Numbered).expect("numbered");
        let first = Controller::rewritten(&numbered, &ControllerPut::FirstNumber(5)).expect("the first number");
        let both = Controller::rewritten(&first, &ControllerPut::NumberStep(5)).expect("the step");
        assert_eq!(shown(&both).lines, LinesNumbered::On { first: 5, step: 5 }, "{}", built_in.name.as_str());
        let bare = Controller::rewritten(&both, &ControllerPut::Unnumbered).expect("numbered no more");
        assert!(
            Controller::rewritten(&bare, &ControllerPut::NumberStep(5)).is_err(),
            "a step of no numbers is written"
        );
    }
}

#[test]
fn a_value_the_controller_refuses_writes_nothing() {
    let text = built_in_controllers().first().map(text_of).expect("a built-in controller");
    let numbered = Controller::rewritten(&text, &ControllerPut::Numbered).expect("numbered");
    let refused = [
        ControllerPut::Extension("n.c".to_owned()),
        ControllerPut::Extension(String::new()),
        ControllerPut::Decimals(7),
        ControllerPut::FeedDecimals(200),
        ControllerPut::NumberStep(0),
        ControllerPut::FirstNumber(100_000),
    ];
    for put in refused {
        assert!(Controller::rewritten(&numbered, &put).is_err(), "{put:?} is written");
    }
}
