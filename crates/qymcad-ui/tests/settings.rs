//! The settings window driven through real frames of the toolkit: the pages of the list in their order, and the reset
//! under the rows of a page answers the reset of the page shown, once.

#[path = "common/words.rs"]
mod english;

use english::english_words;

use std::path::Path;

use egui::epaint::Shape;
use egui::{Context, Event, Id, Modifiers, PointerButton, Pos2, RawInput, Rect, Ui, vec2};
use qymcad_home::Home;
use qymcad_phrase::{Phrase, key};
use qymcad_scheme::{Palette, dark};
use qymcad_settings::{
    FieldId, PageId, Samples, SettingRow, SettingValue, SettingsChange, SettingsStore, WorkbenchCode,
};
use qymcad_ui::{CardSamples, SettingsAsk, SettingsHost, SettingsView, SettingsWindowState, settings_window};
use qymcad_words::Words;

/// The words the checks read on screen.
const ENGLISH: &str = "language-name = English
settings-reset-section = Reset this section
settings-search = Search the settings
settings-sec-general = General
settings-sec-appearance = Appearance
settings-sec-view = View
settings-sec-mouse = Mouse and selection
settings-sec-panels = Panels
settings-sec-files = Files and work
settings-sec-system = System
settings-msaa = Antialiasing (GPU)
settings-msaa-off = Off
settings-msaa-two = 2x
settings-msaa-four = 4x
settings-msaa-eight = 8x
settings-msaa-draws-with = Drawn with { $drawn } now: this card does not take { $asked }.
";

/// A page of the list by its words.
struct OwnPage {
    name: &'static str,
    page: PageId,
}

/// The program's own pages in the order of the list.
const OWN_PAGES: [OwnPage; 7] = [
    OwnPage { name: "General", page: PageId::General },
    OwnPage { name: "Appearance", page: PageId::Appearance },
    OwnPage { name: "View", page: PageId::View },
    OwnPage { name: "Mouse and selection", page: PageId::MouseAndPick },
    OwnPage { name: "Panels", page: PageId::Panels },
    OwnPage { name: "Files and work", page: PageId::FilesAndWork },
    OwnPage { name: "System", page: PageId::System },
];

/// The size of the window of the checks, in points.
const SCREEN: egui::Vec2 = vec2(1000.0, 800.0);

fn words() -> Words {
    english_words(ENGLISH)
}

/// A store of factory settings in a folder of its own.
fn store(name: &str) -> SettingsStore {
    let root = Path::new(env!("CARGO_TARGET_TMPDIR")).join("qymcad-ui-settings").join(name);
    let _gone = std::fs::remove_dir_all(&root);
    SettingsStore::open(Home::under(root)).store
}

/// The program's side of the window in the checks: no workbench section, no row of a panel of its own.
struct Host;

impl SettingsHost for Host {
    fn section_name(&self, _bench: &WorkbenchCode) -> Phrase {
        Phrase::new(key!("language-name"))
    }

    fn caution(&self, _bench: &WorkbenchCode) -> Option<Phrase> {
        None
    }

    fn fill(&mut self, _ui: &mut Ui, _row: &SettingRow, _value: &SettingValue) -> Option<SettingValue> {
        None
    }

    fn show_folder(&mut self) {}
}

/// A text painted, and where.
struct Painted {
    text: String,
    rect: Rect,
}

struct Bench {
    ctx: Context,
    store: SettingsStore,
    state: SettingsWindowState,
    words: Words,
    palette: Palette,
    texts: Vec<Painted>,
    samples: Option<CardSamples>,
}

impl Bench {
    fn new(name: &str) -> Bench {
        Bench {
            ctx: Context::default(),
            store: store(name),
            state: SettingsWindowState::new(Id::new("the settings of the checks")),
            words: words(),
            palette: dark(),
            texts: Vec::new(),
            samples: None,
        }
    }

    fn frame(&mut self, events: Vec<Event>) -> Vec<SettingsAsk> {
        let input =
            RawInput { events, screen_rect: Some(Rect::from_min_size(Pos2::ZERO, SCREEN)), ..RawInput::default() };
        let mut asked = Vec::new();
        let output = self.ctx.run_ui(input, |ui| {
            let view = SettingsView {
                rows: self.store.rows(),
                store: &self.store,
                words: &self.words,
                palette: &self.palette,
                help_languages: &[],
                card: qymcad_ui::Card::Offered,
                samples: self.samples.clone(),
            };
            asked.extend(settings_window(ui, &view, &mut self.state, &mut Host));
        });
        self.texts = Vec::new();
        for clipped in &output.shapes {
            collect(&clipped.shape, &mut self.texts);
        }
        asked
    }

    /// A click on the text painted that holds `words`: the pointer comes, the button goes down, the button comes up.
    fn click_on(&mut self, words: &str) -> Vec<SettingsAsk> {
        let _settle = self.frame(Vec::new());
        let at = self
            .texts
            .iter()
            .find(|painted| painted.text.contains(words))
            .map_or_else(|| panic!("`{words}` is not on the screen"), |painted| painted.rect.center());
        let button = |pressed| Event::PointerButton {
            pos: at,
            button: PointerButton::Primary,
            pressed,
            modifiers: Modifiers::NONE,
        };
        let mut asked = self.frame(vec![Event::PointerMoved(at)]);
        asked.extend(self.frame(vec![button(true)]));
        asked.extend(self.frame(vec![button(false)]));
        asked
    }
}

fn collect(shape: &Shape, texts: &mut Vec<Painted>) {
    if let Shape::Text(text) = shape {
        texts.push(Painted {
            text: text.galley.text().to_owned(),
            rect: text.galley.rect.translate(text.pos.to_vec2()),
        });
    }
    if let Shape::Vec(inner) = shape {
        for shape in inner {
            collect(shape, texts);
        }
    }
}

/// THE LIST ON THE LEFT HOLDS THE PROGRAM'S PAGES IN THE ORDER OF THE MAP, and the reset under a page answers the
/// reset of that page, once: each page clicked in the list, then its reset.
#[test]
fn every_own_page_is_listed_in_order_and_its_reset_answers_that_page() {
    let mut bench = Bench::new("reset");
    let _settle = bench.frame(Vec::new());
    let names: Vec<&str> = OWN_PAGES.iter().map(|own| own.name).collect();
    // a row of the list is the mark of its page, a space and its name
    let page_of = |painted: &Painted| names.iter().copied().find(|name| painted.text.ends_with(&format!(" {name}")));
    let mut listed: Vec<&Painted> = bench.texts.iter().filter(|painted| page_of(painted).is_some()).collect();
    listed.sort_by(|a, b| a.rect.top().total_cmp(&b.rect.top()));
    let mut order: Vec<&str> = listed.iter().filter_map(|painted| page_of(painted)).collect();
    order.dedup();
    assert_eq!(order, names, "the pages of the list, top to bottom");
    for own in OWN_PAGES {
        let _shown = bench.click_on(own.name);
        let asked = bench.click_on("Reset this section");
        assert_eq!(asked, vec![SettingsAsk::Reset(own.page.clone())], "the reset under {}", own.name);
    }
}

/// A card planned for the run: the counts it takes and the count it draws with, and what the row must show.
struct CardCase {
    takes: &'static [Samples],
    draws: Samples,
    asked: &'static str,
    shown: &'static [&'static str],
    hidden: &'static [&'static str],
    says: Option<&'static str>,
}

/// THE ANTIALIASING OFFERS ONLY THE COUNTS THE CARD PLANNED TAKES, AND SAYS WHEN IT DRAWS WITH ANOTHER: a table over
/// cards - one that takes off and four drawing with four while the setting asks eight, one that takes every count
/// drawing with eight as asked, one that takes off and two. Reported behaviour: the row offered eight samples on a card
/// that takes four, and nothing said the picture was drawn with four.
#[test]
fn the_antialiasing_offers_only_the_counts_the_card_planned_takes_and_says_when_it_draws_with_another() {
    let cases = [
        CardCase {
            takes: &[Samples::Off, Samples::Four],
            draws: Samples::Four,
            asked: "eight",
            shown: &["Off", "4x"],
            hidden: &["2x", "8x"],
            says: Some("Drawn with 4x now: this card does not take 8x."),
        },
        CardCase {
            takes: &[Samples::Off, Samples::Two, Samples::Four, Samples::Eight],
            draws: Samples::Eight,
            asked: "eight",
            shown: &["Off", "2x", "4x", "8x"],
            hidden: &[],
            says: None,
        },
        CardCase {
            takes: &[Samples::Off, Samples::Two],
            draws: Samples::Two,
            asked: "two",
            shown: &["Off", "2x"],
            hidden: &["4x", "8x"],
            says: None,
        },
    ];
    let mut faults = Vec::new();
    for (at, case) in cases.iter().enumerate() {
        let mut bench = Bench::new(&format!("antialiasing-{at}"));
        let change = SettingsChange { field: FieldId::Antialiasing, value: SettingValue::Choice(case.asked.into()) };
        bench.store.apply(change).expect("the setting taken");
        bench.samples = Some(CardSamples { takes: case.takes.iter().copied().collect(), draws: case.draws });
        let _page = bench.click_on("System");
        let _settle = bench.frame(Vec::new());
        let on = |words: &str| bench.texts.iter().any(|painted| painted.text == words);
        for shown in case.shown.iter().filter(|words| !on(words)) {
            faults.push(format!("case {at}: {shown} is not offered"));
        }
        for hidden in case.hidden.iter().filter(|words| on(words)) {
            faults.push(format!("case {at}: {hidden} is offered, the card does not take it"));
        }
        let said = bench.texts.iter().any(|painted| painted.text.starts_with("Drawn with"));
        match case.says {
            Some(words) if !on(words) => faults.push(format!("case {at}: `{words}` is not said")),
            None if said => faults.push(format!("case {at}: a difference is said where there is none")),
            Some(_) | None => {}
        }
    }
    assert!(faults.is_empty(), "{faults:#?}");
}

/// A page the window stood on and the page it settles on.
struct Settles {
    page: PageId,
    want: PageId,
}

/// THE PAGE OF THE WINDOW SETTLES where its rows are: a page the list holds stays, an add-on's page whose rows left gives
/// way to the page of the add-ons, any other page whose rows left to the general page.
#[test]
fn a_page_whose_rows_left_gives_way_to_the_page_it_hung_under() {
    let on = WorkbenchCode::new("machining").expect("a code");
    let gone = WorkbenchCode::new("nesting").expect("a code");
    let mut rows = qymcad_settings::own_rows();
    rows.push(qymcad_settings::add_on_places_row(on.clone()));
    let cases = [
        Settles { page: PageId::General, want: PageId::General },
        Settles { page: PageId::Panels, want: PageId::Panels },
        Settles { page: PageId::AddOns, want: PageId::AddOns },
        Settles { page: PageId::AddOn(on.clone()), want: PageId::AddOn(on) },
        Settles { page: PageId::AddOn(gone.clone()), want: PageId::AddOns },
        Settles { page: PageId::Plugin(gone.clone()), want: PageId::General },
        Settles { page: PageId::Workbench(gone), want: PageId::General },
    ];
    for case in cases {
        assert_eq!(qymcad_ui::settled_page(&case.page, &rows), case.want, "{:?}", case.page);
    }
}
