//! The shell driven through real frames of the toolkit: pointer events in `RawInput`, the requests the panels and
//! dialogs return read where the program reads them (its `apply`), the rects read from what the frame drew.
//!
//! Contracts: the frame's phases run in their fixed order; with any modal reason open a click reaches nothing but the
//! top modal; a dialog opens another only by a request and closes by its outcome; a contribution registers whole or
//! not at all and withdraws whole; only wanted cards are drawn; the line of messages keeps its badge whatever the
//! message; a list takes the height of its container.

use std::cell::RefCell;
use std::collections::{BTreeMap, VecDeque};
use std::rc::Rc;

use egui::{Context, Event, Modifiers, PointerButton, Pos2, RawInput, Rect, vec2};
use qymcad_settings::PanelKey;
use qymcad_settings::hotkeys::Focus;
use qymcad_shell::{
    Card, CardKey, CardSpec, Content, Contribution, ContributionId, Dialog, DialogId, DialogOutcome, Edge, FrameHost,
    FrameReport, KeysTo, Live, ModalChange, ModalReason, ModalWait, Modality, Panel, PanelSpec, PanelView, Phase,
    Place, RegisterRefusal, Route, Shell, ShellAsk, ShellChange, ShellRefusal, ShellRequest, Shown, Slot, Target,
    status_line,
};

#[path = "frame/contributions.rs"]
mod contributions;

#[path = "frame/widths.rs"]
mod widths;

#[path = "frame/frame_phases.rs"]
mod frame_phases;

#[path = "frame/panel_places.rs"]
mod panel_places;

/// The size of the window in the checks, in points.
const SCREEN: egui::Vec2 = vec2(1280.0, 800.0);

/// The request type of the checks: the shell's, or a press of a named button.
#[derive(Clone, Debug, PartialEq)]
enum Ask {
    Shell(ShellRequest),
    Pressed(String),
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
            Ask::Pressed(_) => Route::Program(self),
        }
    }
}

/// What the frames wrote down for the checks to read.
#[derive(Default)]
struct Notes {
    /// Where each named thing was drawn last.
    rects: BTreeMap<String, Rect>,
    /// Who was called, in order: the phases of the program and the names of what was drawn.
    log: Vec<String>,
    /// Who the keys of each frame belonged to.
    keys: Vec<KeysTo>,
    /// The program's requests, as `apply` received them.
    applied: Vec<Ask>,
    /// What a dialog answers on its next frame, by its id.
    scripts: BTreeMap<String, VecDeque<DialogOutcome<Ask>>>,
    /// The dialogs that read Enter from the frame, in order.
    entered: Vec<String>,
}

type Shared = Rc<RefCell<Notes>>;

/// The program's view in the checks: the shell passes it through untouched.
struct View;

impl PanelView for View {}

/// What a probe panel draws.
#[derive(Clone)]
enum Draws {
    /// A button named as the panel; a click asks `Pressed(name)`.
    Button,
    /// A list of five hundred rows in a scroll area; its viewport is noted under the panel's name.
    List,
    /// The line of messages with one badge, `faults`.
    Line { message: String },
    /// The place of the cards.
    Cards,
}

/// A panel that draws what it is told and notes it.
struct Probe {
    name: &'static str,
    draws: Draws,
    notes: Shared,
}

impl Panel<Ask> for Probe {
    fn fill(&mut self, ui: &mut egui::Ui, _view: &dyn PanelView) -> Vec<Ask> {
        let mut notes = self.notes.borrow_mut();
        notes.log.push(self.name.to_owned());
        match &self.draws {
            Draws::Button => {
                // the middle lies under the panels: its button stands in the part no panel covers, as the cube of a
                // view does
                let response = match qymcad_shell::clear_view_of(ui) {
                    Some(clear) => ui.put(
                        Rect::from_min_size(clear.min + vec2(8.0, 8.0), vec2(80.0, 24.0)),
                        egui::Button::new(self.name),
                    ),
                    None => ui.button(self.name),
                };
                notes.rects.insert(self.name.to_owned(), response.rect);
                if response.clicked() {
                    return vec![Ask::Pressed(self.name.to_owned())];
                }
            }
            Draws::List => {
                let shown = egui::ScrollArea::vertical().id_salt(self.name).show(ui, |ui| {
                    for row in 0..500 {
                        ui.label(format!("row {row}"));
                    }
                });
                notes.rects.insert(self.name.to_owned(), shown.inner_rect);
            }
            Draws::Line { message } => {
                let line = status_line(ui, message.clone().into(), |ui| ui.button("faults"));
                notes.rects.insert("message".to_owned(), line.message.rect);
                notes.rects.insert("badge".to_owned(), line.inner.rect);
                if line.inner.clicked() {
                    return vec![Ask::Pressed("faults".to_owned())];
                }
            }
            Draws::Cards => {}
        }
        Vec::new()
    }
}

/// A card that notes it was drawn.
struct ProbeCard {
    name: &'static str,
    wanted: Live,
    notes: Shared,
}

impl Card<Ask> for ProbeCard {
    fn wanted(&self, _view: &dyn PanelView) -> Live {
        self.wanted
    }

    fn fill(&mut self, _ui: &mut egui::Ui, _view: &dyn PanelView) -> Vec<Ask> {
        self.notes.borrow_mut().log.push(self.name.to_owned());
        Vec::new()
    }
}

/// A dialog with one button named as it, answering what its script says.
struct Scripted {
    id: &'static str,
    modality: Modality,
    notes: Shared,
}

impl Dialog<Ask> for Scripted {
    fn id(&self) -> DialogId {
        DialogId::new(self.id)
    }

    fn modality(&self) -> Modality {
        self.modality
    }

    fn title(&self, _view: &dyn PanelView) -> String {
        self.id.to_owned()
    }

    fn show(&mut self, ui: &mut egui::Ui, _view: &dyn PanelView) -> DialogOutcome<Ask> {
        let response = ui.button(self.id);
        let mut notes = self.notes.borrow_mut();
        // Shown for the first time, the window sizes itself in a pass the toolkit discards, as a window of a size the
        // toolkit does not know yet does.
        if !notes.rects.contains_key(self.id) {
            ui.ctx().request_discard("the window sizes itself");
        }
        notes.log.push(self.id.to_owned());
        if ui.input(|input| input.key_pressed(egui::Key::Enter)) {
            notes.entered.push(self.id.to_owned());
        }
        notes.rects.insert(self.id.to_owned(), response.rect);
        if response.clicked() {
            return DialogOutcome::Open(vec![Ask::Pressed(self.id.to_owned())]);
        }
        notes.scripts.get_mut(self.id).and_then(VecDeque::pop_front).unwrap_or(DialogOutcome::Open(Vec::new()))
    }
}

/// One panel of a kit.
struct PanelRow {
    key: &'static str,
    place: Place,
    draws: Draws,
}

/// One card of a kit.
struct CardRow {
    key: &'static str,
    wanted: Live,
}

/// One dialog of a kit.
struct DialogRow {
    id: &'static str,
    modality: Modality,
}

/// A contribution of probes.
struct Kit {
    id: &'static str,
    panels: Vec<PanelRow>,
    cards: Vec<CardRow>,
    dialogs: Vec<DialogRow>,
    notes: Shared,
}

impl Contribution<Ask> for Kit {
    fn id(&self) -> ContributionId {
        ContributionId::new(self.id)
    }

    fn panels(&self) -> Vec<PanelSpec<Ask>> {
        self.panels
            .iter()
            .map(|row| PanelSpec {
                key: key(row.key),
                place: row.place,
                content: match &row.draws {
                    Draws::Cards => Content::Cards,
                    draws @ (Draws::Button | Draws::List | Draws::Line { .. }) => Content::Panel(Box::new(Probe {
                        name: row.key,
                        draws: draws.clone(),
                        notes: Rc::clone(&self.notes),
                    })),
                },
            })
            .collect()
    }

    fn cards(&self) -> Vec<CardSpec<Ask>> {
        self.cards
            .iter()
            .map(|row| CardSpec {
                key: CardKey::new(row.key),
                card: Box::new(ProbeCard { name: row.key, wanted: row.wanted, notes: Rc::clone(&self.notes) }),
            })
            .collect()
    }

    fn dialogs(&self) -> Vec<Box<dyn Dialog<Ask>>> {
        self.dialogs
            .iter()
            .map(|row| -> Box<dyn Dialog<Ask>> {
                Box::new(Scripted { id: row.id, modality: row.modality, notes: Rc::clone(&self.notes) })
            })
            .collect()
    }
}

/// The program in the checks.
struct Host {
    view: View,
    notes: Shared,
}

impl Host {
    fn log(&self, word: &str) {
        self.notes.borrow_mut().log.push(word.to_owned());
    }
}

impl FrameHost<Ask> for Host {
    fn prologue(&mut self, _ctx: &Context) {
        self.log("prologue");
    }

    fn input(&mut self, _ctx: &Context, keys: &KeysTo) -> Vec<Ask> {
        self.log("input");
        self.notes.borrow_mut().keys.push(keys.clone());
        Vec::new()
    }

    fn view(&self) -> &dyn PanelView {
        &self.view
    }

    fn bar_frame(&self, style: &egui::Style) -> egui::Frame {
        egui::Frame::side_top_panel(style)
    }

    fn panel_title(&self, key: &PanelKey) -> String {
        key.0.clone()
    }

    fn modal_surface(&mut self, ui: &mut egui::Ui, wait: &ModalWait) -> Vec<Ask> {
        let name = wait_name(wait);
        let response = ui.button(name);
        self.notes.borrow_mut().rects.insert(name.to_owned(), response.rect);
        if response.clicked() { vec![Ask::Pressed(name.to_owned())] } else { Vec::new() }
    }

    fn apply(&mut self, asks: Vec<Ask>, _report: &FrameReport) {
        self.log("apply");
        self.notes.borrow_mut().applied.extend(asks);
    }

    fn commit(&mut self, _report: &FrameReport) {
        self.log("commit");
    }
}

fn wait_name(wait: &ModalWait) -> &'static str {
    match wait {
        ModalWait::FileChooser => "file chooser",
        ModalWait::KeyCapture { .. } => "key capture",
        ModalWait::Work => "work",
    }
}

fn key(text: &str) -> PanelKey {
    PanelKey(text.to_owned())
}

/// A window with a shell, the program and the notes.
struct Bench {
    ctx: Context,
    shell: Shell<Ask>,
    host: Host,
    notes: Shared,
    screen: egui::Vec2,
    /// A window of another layer laid over the panels, a button filling it, as a floating window of the program
    /// stands over them; none when `None`.
    over: Option<Rect>,
}

/// What a bench is built with.
struct Setup {
    panels: Vec<PanelRow>,
    cards: Vec<CardRow>,
    dialogs: Vec<DialogRow>,
}

impl Bench {
    fn new(setup: Setup) -> Bench {
        let notes = Shared::default();
        let mut shell = Shell::new();
        let kit = Kit {
            id: "program",
            panels: setup.panels,
            cards: setup.cards,
            dialogs: setup.dialogs,
            notes: Rc::clone(&notes),
        };
        shell.register(&kit).expect("the program's kit registers");
        Bench {
            ctx: Context::default(),
            shell,
            host: Host { view: View, notes: Rc::clone(&notes) },
            notes,
            screen: SCREEN,
            over: None,
        }
    }

    fn kit(&self, id: &'static str, setup: Setup) -> Kit {
        Kit { id, panels: setup.panels, cards: setup.cards, dialogs: setup.dialogs, notes: Rc::clone(&self.notes) }
    }

    fn frame(&mut self, events: Vec<Event>) -> FrameReport {
        let input =
            RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, self.screen)), events, ..RawInput::default() };
        let mut report = FrameReport::default();
        let over = self.over;
        let _output = self.ctx.run_ui(input, |ui| {
            report = self.shell.frame(ui, &mut self.host);
            if let Some(rect) = over {
                egui::Area::new(egui::Id::new("over"))
                    .order(egui::Order::Foreground)
                    .fixed_pos(rect.min)
                    .show(ui.ctx(), |ui| ui.add_sized(rect.size(), egui::Button::new("over")));
            }
        });
        report
    }

    /// A click as a person makes it: the pointer comes, the button goes down, the button comes up - three frames.
    fn click(&mut self, at: Pos2) {
        let button = |pressed| Event::PointerButton {
            pos: at,
            button: PointerButton::Primary,
            pressed,
            modifiers: Modifiers::NONE,
        };
        self.frame(vec![Event::PointerMoved(at)]);
        self.frame(vec![button(true)]);
        self.frame(vec![button(false)]);
    }

    fn click_on(&mut self, name: &str) {
        let at = self.rect(name).center();
        self.click(at);
    }

    fn rect(&self, name: &str) -> Rect {
        self.notes.borrow().rects.get(name).copied().unwrap_or_else(|| panic!("`{name}` was never drawn"))
    }

    fn pressed(&self, name: &str) -> bool {
        self.notes.borrow().applied.contains(&Ask::Pressed(name.to_owned()))
    }

    fn drew(&self, name: &str) -> bool {
        self.notes.borrow().log.iter().any(|word| word == name)
    }

    fn forget(&self) {
        let mut notes = self.notes.borrow_mut();
        notes.log.clear();
        notes.keys.clear();
        notes.applied.clear();
    }

    fn script(&self, dialog: &str, outcome: DialogOutcome<Ask>) {
        self.notes.borrow_mut().scripts.entry(dialog.to_owned()).or_default().push_back(outcome);
    }

    fn open(&mut self, dialog: &str) {
        self.shell.request(ShellRequest::Open(DialogId::new(dialog))).expect("the dialog opens");
    }
}

fn panel(key: &'static str, place: Place, draws: Draws) -> PanelRow {
    PanelRow { key, place, draws }
}

fn ask(request: ShellRequest) -> Ask {
    Ask::from(request)
}

/// THE PHASES RUN IN THEIR ORDER: the program's prologue and keys, the panels at the edges, the dialogs, the middle,
/// the requests applied, the commit - every frame the same.
#[test]
fn a_frame_runs_its_phases_in_the_fixed_order() {
    let mut bench = Bench::new(Setup {
        panels: vec![
            panel("edge", Place::new(Slot::Left), Draws::Button),
            panel("middle", Place::new(Slot::Centre), Draws::Button),
        ],
        cards: Vec::new(),
        dialogs: vec![DialogRow { id: "window", modality: Modality::Modeless }],
    });
    bench.open("window");
    bench.frame(Vec::new());
    for _ in 0..2 {
        bench.forget();
        bench.frame(Vec::new());
        let log = bench.notes.borrow().log.clone();
        // the middle is drawn in the phase of the edges, under the strips drawn over it after it
        assert_eq!(log, ["prologue", "input", "middle", "edge", "window", "apply", "commit"]);
    }
    assert_eq!(Phase::ORDER.first(), Some(&Phase::Prologue));
    assert_eq!(Phase::ORDER.last(), Some(&Phase::Commit));
}

/// A FRAME THE TOOLKIT DRAWS TWICE RUNS THE PROGRAM ONCE: a window shown for the first time sizes itself in a pass
/// the toolkit discards and draws again; the drawing runs in both passes, the prologue, the keys, the apply and the
/// commit once. The window drawn twice shows the second pass happened, so the check is not blind.
#[test]
fn a_frame_the_toolkit_draws_twice_runs_its_prologue_and_commit_once() {
    let mut bench = Bench::new(Setup {
        panels: vec![panel("middle", Place::new(Slot::Centre), Draws::Button)],
        cards: Vec::new(),
        dialogs: vec![DialogRow { id: "window", modality: Modality::Modeless }],
    });
    bench.frame(Vec::new());
    bench.open("window");
    bench.forget();
    bench.frame(Vec::new());
    let log = bench.notes.borrow().log.clone();
    let count = |word: &str| log.iter().filter(|w| *w == word).count();
    assert_eq!(count("window"), 2, "the window sizes itself in a discarded pass first: {log:?}");
    for once in ["prologue", "input", "apply", "commit"] {
        assert_eq!(count(once), 1, "`{once}` runs once in a frame of two passes: {log:?}");
    }
}

/// A CLICK MADE IN A PASS THE TOOLKIT DISCARDS IS APPLIED ONCE: the events of a frame reach its first pass alone, so
/// the request the click made there is carried to the pass that is shown, not dropped with the discarded one.
#[test]
fn a_click_in_a_discarded_pass_is_applied_once() {
    let mut bench = Bench::new(Setup {
        panels: vec![panel("middle", Place::new(Slot::Centre), Draws::Button)],
        cards: Vec::new(),
        dialogs: vec![DialogRow { id: "window", modality: Modality::Modeless }],
    });
    bench.frame(Vec::new());
    let at = bench.rect("middle").center();
    let button =
        |pressed| Event::PointerButton { pos: at, button: PointerButton::Primary, pressed, modifiers: Modifiers::NONE };
    bench.frame(vec![Event::PointerMoved(at)]);
    bench.frame(vec![button(true)]);
    // The window shows for the first time in the frame the button comes up in: that frame is drawn twice.
    bench.open("window");
    bench.forget();
    bench.frame(vec![button(false)]);
    let notes = bench.notes.borrow();
    let windows = notes.log.iter().filter(|word| *word == "window").count();
    assert_eq!(windows, 2, "the frame had a discarded pass: {:?}", notes.log);
    let pressed = notes.applied.iter().filter(|ask| **ask == Ask::Pressed("middle".to_owned())).count();
    assert_eq!(pressed, 1, "the click is applied once: {:?}", notes.applied);
}

/// A row of the modal table: what is opened, the modal that is then on top, and a modal under it, if any.
struct ModalRow {
    why: &'static str,
    open: Vec<ShellRequest>,
    top: &'static str,
    reason: ModalReason,
    under: Option<&'static str>,
}

/// WITH ANY MODAL OPEN, NO CLICK REACHES ANYTHING BUT THE TOP MODAL: not a panel at an edge, not the middle, not a
/// modal lower in the stack; the keys belong to the top modal; and the top modal itself answers. Every reason that
/// holds input is a row; before it opens, the same clicks reach the panels, so the table is not blind.
#[test]
fn with_any_modal_open_a_click_reaches_nothing_but_the_top_modal() {
    let asking = DialogId::new("asking");
    let rows = [
        ModalRow {
            why: "a modal dialog",
            open: vec![ShellRequest::Open(asking.clone())],
            top: "asking",
            reason: ModalReason::Dialog(asking.clone()),
            under: None,
        },
        ModalRow {
            why: "the file chooser",
            open: vec![ShellRequest::Modal(ModalChange::Begin(ModalWait::FileChooser))],
            top: "file chooser",
            reason: ModalReason::Wait(ModalWait::FileChooser),
            under: None,
        },
        ModalRow {
            why: "the capture of a key",
            open: vec![ShellRequest::Modal(ModalChange::Begin(ModalWait::KeyCapture { window: asking.clone() }))],
            top: "key capture",
            reason: ModalReason::Wait(ModalWait::KeyCapture { window: asking.clone() }),
            under: None,
        },
        ModalRow {
            why: "work waited for",
            open: vec![ShellRequest::Modal(ModalChange::Begin(ModalWait::Work))],
            top: "work",
            reason: ModalReason::Wait(ModalWait::Work),
            under: None,
        },
        ModalRow {
            why: "work over a modal dialog",
            open: vec![ShellRequest::Open(asking.clone()), ShellRequest::Modal(ModalChange::Begin(ModalWait::Work))],
            top: "work",
            reason: ModalReason::Wait(ModalWait::Work),
            under: Some("asking"),
        },
    ];
    for row in rows {
        let mut bench = Bench::new(Setup {
            panels: vec![
                panel("pressing", Place::new(Slot::Left).resizable(260.0), Draws::Button),
                panel("middle", Place::new(Slot::Centre), Draws::Button),
            ],
            cards: Vec::new(),
            dialogs: vec![DialogRow { id: "asking", modality: Modality::Modal }],
        });
        bench.frame(Vec::new());
        bench.click_on("pressing");
        bench.click_on("middle");
        assert!(bench.pressed("pressing") && bench.pressed("middle"), "{}: with nothing open the clicks land", row.why);
        assert_eq!(bench.notes.borrow().keys.last(), Some(&KeysTo::Program(Focus::Free)));
        bench.forget();

        for request in row.open {
            bench.shell.request(request).expect("the modal opens");
        }
        bench.frame(Vec::new());
        bench.frame(Vec::new());
        assert_eq!(bench.shell.modals().top(), Some(&row.reason), "{}", row.why);
        assert_eq!(bench.notes.borrow().keys.last(), Some(&KeysTo::TopModal(row.reason.clone())), "{}", row.why);
        bench.click_on("pressing");
        bench.click_on("middle");
        assert!(!bench.pressed("pressing"), "{}: a click reached a panel at the edge", row.why);
        assert!(!bench.pressed("middle"), "{}: a click reached the middle", row.why);
        if let Some(under) = row.under {
            bench.click_on(under);
            assert!(!bench.pressed(under), "{}: a click reached the modal under the top one", row.why);
        }
        bench.click_on(row.top);
        assert!(bench.pressed(row.top), "{}: the top modal does not answer", row.why);
    }
}

/// THE KEYS REACH THE TOP MODAL ALONE: dialogs that read Enter from the frame, one modal over the other, modal or a window
/// beside the work - Enter is seen by the one on top, not by the one under it, which sees it while it stands alone.
#[test]
fn enter_is_read_by_the_top_modal_and_by_nothing_under_it() {
    for under in [Modality::Modal, Modality::Modeless] {
        let mut bench = Bench::new(Setup {
            panels: vec![panel("middle", Place::new(Slot::Centre), Draws::Button)],
            cards: Vec::new(),
            dialogs: vec![
                DialogRow { id: "under", modality: under },
                DialogRow { id: "over", modality: Modality::Modal },
            ],
        });
        bench.open("under");
        bench.frame(Vec::new());
        assert_eq!(read_enter(&mut bench), vec!["under".to_owned()], "{under:?} alone, it reads the key");
        bench.open("over");
        bench.frame(Vec::new());
        assert_eq!(read_enter(&mut bench), vec!["over".to_owned()], "{under:?}: the key is the top modal's alone");
    }
}

/// The dialogs that read an Enter pressed now.
fn read_enter(bench: &mut Bench) -> Vec<String> {
    bench.forget();
    bench.notes.borrow_mut().entered.clear();
    bench.frame(vec![Event::Key {
        key: egui::Key::Enter,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers: Modifiers::NONE,
    }]);
    bench.notes.borrow().entered.clone()
}

/// A KEY WAITED FOR IS READ BY THE WINDOW THAT WAITS ALONE: of two windows open side by side each reads Enter; while
/// one of them waits for a key to bind, the press is its own and not the other's.
#[test]
fn a_key_waited_for_is_read_by_the_window_that_waits_and_by_no_other() {
    let names = ["first", "second"];
    for waits in names {
        let mut bench = Bench::new(Setup {
            panels: vec![panel("middle", Place::new(Slot::Centre), Draws::Button)],
            cards: Vec::new(),
            dialogs: names.map(|id| DialogRow { id, modality: Modality::Modeless }).into(),
        });
        for name in names {
            bench.open(name);
        }
        bench.frame(Vec::new());
        assert_eq!(read_enter(&mut bench), names.map(str::to_owned).to_vec(), "with no wait both read the key");
        let wait = ModalWait::KeyCapture { window: DialogId::new(waits) };
        bench.shell.request(ShellRequest::Modal(ModalChange::Begin(wait.clone()))).expect("the wait begins");
        bench.frame(Vec::new());
        assert_eq!(read_enter(&mut bench), vec![waits.to_owned()], "{waits} waits");
        bench.shell.request(ShellRequest::Modal(ModalChange::End(wait))).expect("the wait ends");
        bench.frame(Vec::new());
        assert_eq!(read_enter(&mut bench), names.map(str::to_owned).to_vec(), "the wait over");
    }
}

/// THE ONE WINDOW HOST: a dialog opens another only by returning a request, and closes by its own outcome; a modal
/// dialog stands on the modal stack while it is open and leaves it when it closes; a request for a dialog nobody
/// registered is refused in the frame's report and changes nothing.
#[test]
fn a_dialog_opens_another_only_by_a_request_and_closes_by_its_outcome() {
    let mut bench = Bench::new(Setup {
        panels: vec![panel("middle", Place::new(Slot::Centre), Draws::Button)],
        cards: Vec::new(),
        dialogs: vec![
            DialogRow { id: "first", modality: Modality::Modeless },
            DialogRow { id: "second", modality: Modality::Modeless },
            DialogRow { id: "asking", modality: Modality::Modal },
        ],
    });
    let [first, second, asking] = ["first", "second", "asking"].map(DialogId::new);
    assert_eq!(bench.shell.shown(&first), Some(Shown::Closed));
    bench.open("first");
    bench.script("first", DialogOutcome::Open(vec![ask(ShellRequest::Open(second.clone()))]));
    let report = bench.frame(Vec::new());
    assert!(report.refusals.is_empty(), "{:?}", report.refusals);
    assert_eq!(bench.shell.shown(&first), Some(Shown::Open));
    assert_eq!(bench.shell.shown(&second), Some(Shown::Open), "opened by the request the first one returned");
    bench.forget();
    bench.frame(Vec::new());
    assert!(bench.drew("second"), "the second dialog is drawn by the host, in its own window");

    bench.script("second", DialogOutcome::Closed(Vec::new()));
    bench.frame(Vec::new());
    assert_eq!(bench.shell.shown(&second), Some(Shown::Closed), "closed by its outcome");
    assert_eq!(bench.shell.shown(&first), Some(Shown::Open));

    bench.script("first", DialogOutcome::Open(vec![ask(ShellRequest::Open(asking.clone()))]));
    bench.frame(Vec::new());
    assert_eq!(bench.shell.modals().top(), Some(&ModalReason::Dialog(asking.clone())));
    bench.frame(Vec::new());
    bench.script("asking", DialogOutcome::Closed(vec![ask(ShellRequest::Close(first.clone()))]));
    bench.frame(Vec::new());
    assert!(bench.shell.modals().is_empty(), "a closed modal dialog leaves the stack");
    assert_eq!(bench.shell.shown(&asking), Some(Shown::Closed));
    assert_eq!(bench.shell.shown(&first), Some(Shown::Closed), "closed by the request the modal one returned");

    bench.open("first");
    let nobody = DialogId::new("nobody");
    bench.script("first", DialogOutcome::Open(vec![ask(ShellRequest::Open(nobody.clone()))]));
    let report = bench.frame(Vec::new());
    assert_eq!(report.refusals, vec![ShellRefusal::UnknownDialog { id: nobody }]);
    assert_eq!(bench.shell.shown(&first), Some(Shown::Open));
}
