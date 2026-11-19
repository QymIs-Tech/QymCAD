//! Contributions and the places they fill: a contribution in whole or not at all, the cards wanted, a long message cut
//! short beside its badge, and a list taking the height of its container.

use super::*;

/// A CONTRIBUTION COMES IN WHOLE OR NOT AT ALL, AND LEAVES WHOLE: a taken key of any kind refuses all of it; a
/// withdrawn one takes its panels, dialogs and modal away and leaves the person's layout of its panels for its return.
#[test]
fn a_contribution_comes_in_whole_or_not_at_all_and_leaves_whole() {
    let mut bench = Bench::new(Setup {
        panels: vec![
            panel("a1", Place::new(Slot::Left), Draws::Button),
            panel("cards", Place::new(Slot::Right), Draws::Cards),
        ],
        cards: vec![CardRow { key: "c1", wanted: Live::Wanted }],
        dialogs: vec![DialogRow { id: "d1", modality: Modality::Modal }],
    });
    let none = || Setup { panels: Vec::new(), cards: Vec::new(), dialogs: Vec::new() };
    let clashing = bench.kit(
        "other",
        Setup {
            panels: vec![
                panel("b1", Place::new(Slot::Left), Draws::Button),
                panel("a1", Place::new(Slot::Top), Draws::Button),
            ],
            ..none()
        },
    );
    assert_eq!(bench.shell.register(&clashing), Err(RegisterRefusal::PanelTaken { key: key("a1") }));
    assert!(bench.shell.layout().registered(&key("b1")).is_none(), "nothing of a refused contribution stays");
    let twice = bench.kit(
        "twice",
        Setup {
            panels: vec![
                panel("b1", Place::new(Slot::Left), Draws::Button),
                panel("b1", Place::new(Slot::Right), Draws::Button),
            ],
            ..none()
        },
    );
    assert_eq!(bench.shell.register(&twice), Err(RegisterRefusal::PanelTaken { key: key("b1") }));
    let again = bench.kit("program", none());
    assert_eq!(
        bench.shell.register(&again),
        Err(RegisterRefusal::ContributionTaken { id: ContributionId::new("program") })
    );
    let card = bench.kit("cards", Setup { cards: vec![CardRow { key: "c1", wanted: Live::Wanted }], ..none() });
    assert_eq!(bench.shell.register(&card), Err(RegisterRefusal::CardTaken { key: CardKey::new("c1") }));
    let dialog =
        bench.kit("dialogs", Setup { dialogs: vec![DialogRow { id: "d1", modality: Modality::Modal }], ..none() });
    assert_eq!(bench.shell.register(&dialog), Err(RegisterRefusal::DialogTaken { id: DialogId::new("d1") }));
    assert_eq!(bench.shell.contributions(), [ContributionId::new("program")]);

    let addon = || Setup {
        panels: vec![panel("x1", Place::new(Slot::Left), Draws::Button)],
        cards: Vec::new(),
        dialogs: vec![DialogRow { id: "x2", modality: Modality::Modal }],
    };
    let kit = bench.kit("addon", addon());
    bench.shell.register(&kit).expect("the add-on registers");
    let moved = ShellChange::Move { key: key("x1"), to: Target::NewStrip { edge: Edge::Top, before: 0 } };
    bench.shell.request(ShellRequest::Layout(moved)).expect("x1 moves");
    bench.open("x2");
    assert_eq!(bench.shell.modals().top(), Some(&ModalReason::Dialog(DialogId::new("x2"))));
    bench.shell.withdraw(&ContributionId::new("addon"));
    assert!(bench.shell.layout().registered(&key("x1")).is_none());
    assert_eq!(bench.shell.shown(&DialogId::new("x2")), None);
    assert!(bench.shell.modals().is_empty(), "its open modal dialog left the stack");
    bench.frame(Vec::new());
    assert!(!bench.drew("x1"), "a withdrawn panel is not drawn");
    let kit = bench.kit("addon", addon());
    bench.shell.register(&kit).expect("the add-on registers again");
    assert_eq!(bench.shell.layout().slot_of(&key("x1")), Some(Slot::Top), "it comes back where the person put it");
}

/// ONLY THE CARDS WANTED ARE DRAWN in the place of the cards.
#[test]
fn only_the_cards_wanted_are_drawn_in_their_place() {
    let mut bench = Bench::new(Setup {
        panels: vec![panel("cards", Place::new(Slot::Right).resizable(290.0), Draws::Cards)],
        cards: vec![CardRow { key: "wanted", wanted: Live::Wanted }, CardRow { key: "absent", wanted: Live::Absent }],
        dialogs: Vec::new(),
    });
    bench.frame(Vec::new());
    assert!(bench.drew("wanted"));
    assert!(!bench.drew("absent"));
}

/// THE LINE OF MESSAGES KEEPS ITS BADGE: the badge takes its room first at the right end of the line, the message
/// lies left of it - cut short when it is long - and the badge still answers a click. Reported behaviour: a long
/// message pushed the fault badges off the end of the line.
#[test]
fn a_long_message_is_cut_short_and_the_badge_stays_on_the_line() {
    for message in ["Saved".to_owned(), "a long message that says a great deal ".repeat(60)] {
        let mut bench = Bench::new(Setup {
            panels: vec![
                panel("line", Place::new(Slot::Bottom), Draws::Line { message: message.clone() }),
                panel("middle", Place::new(Slot::Centre), Draws::Button),
            ],
            cards: Vec::new(),
            dialogs: Vec::new(),
        });
        bench.frame(Vec::new());
        bench.frame(Vec::new());
        let line = bench.shell.laid_out(&key("line")).expect("the line is laid out");
        let badge = bench.rect("badge");
        let said = bench.rect("message");
        assert!(badge.min.x >= line.min.x && badge.max.x <= line.max.x + 0.5, "the badge {badge:?} is off {line:?}");
        assert!(badge.max.x <= SCREEN.x + 0.5, "the badge {badge:?} is off the window");
        assert!(said.max.x <= badge.min.x + 0.5, "the message {said:?} runs under the badge {badge:?}");
        assert!(said.width() > 0.0, "the message is shown");
        bench.click_on("badge");
        assert!(bench.pressed("faults"), "the badge answers a click with a message of {} letters", message.len());
    }
}

/// How a list stands in its strip.
#[derive(Clone, Copy, Debug)]
enum Stacking {
    /// A strip of its own.
    Alone,
    /// One strip with another panel under it.
    UnderAnother,
}

/// A LIST TAKES THE HEIGHT OF ITS CONTAINER, alone in a strip and stacked with another: no pixel height of its own
/// stops it short. Reported behaviour: the list of constraints and the faults window stopped at a fixed 360 points
/// in a tall window.
#[test]
fn a_list_takes_the_height_of_its_container_alone_and_in_a_stack() {
    /// What a frame of the toolkit leaves round a list in its container: the panel's margins and half a border.
    const ROUND: f32 = 24.0;
    for stacking in [Stacking::Alone, Stacking::UnderAnother] {
        let mut bench = Bench::new(Setup {
            panels: vec![
                panel("list", Place::new(Slot::Left).resizable(260.0), Draws::List),
                panel("other", Place::new(Slot::Left).resizable(260.0), Draws::Button),
                panel("middle", Place::new(Slot::Centre), Draws::Button),
            ],
            cards: Vec::new(),
            dialogs: Vec::new(),
        });
        let least = match stacking {
            Stacking::Alone => SCREEN.y - ROUND,
            Stacking::UnderAnother => {
                let into = Target::Into { edge: Edge::Left, strip: 0, before: 1 };
                let moved = ShellChange::Move { key: key("other"), to: into };
                bench.shell.request(ShellRequest::Layout(moved)).expect("other moves under the list");
                SCREEN.y / 2.0 - ROUND
            }
        };
        bench.frame(Vec::new());
        bench.frame(Vec::new());
        let container = bench.shell.laid_out(&key("list")).expect("the list is laid out");
        let list = bench.rect("list");
        assert!(
            list.height() >= container.height() - ROUND,
            "{stacking:?}: the list {list:?} stops short of {container:?}"
        );
        assert!(list.height() >= least, "{stacking:?}: the list is {} high", list.height());
        assert!(list.height() > 360.0, "{stacking:?}: no fixed height of 360 points");
    }
}
