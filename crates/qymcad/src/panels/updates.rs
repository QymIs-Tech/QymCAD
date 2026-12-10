//! WHETHER A NEWER VERSION EXISTS, as the window asks and says it: the check at start when the settings say it is due,
//! the check by hand from the Help menu, the note on the line of messages, and the window that names this version and
//! the newer one with the way to its release page.
//!
//! Only a release asks: a build with no release tag has nothing to compare against, and inside a Flatpak there is no
//! network ([`qymcad_update::Install`]). Nothing here waits for the network: [`UpdateService`] asks on a thread of its
//! own and is ticked once a frame.

use egui_phosphor::regular as ph;
use qymcad_diag::BuildStamp;
use qymcad_home::UnixSecs;
use qymcad_phrase::{Phrase, Said, Tone, key};
use qymcad_settings::{LastAsked, SettingsStore};
use qymcad_shell::{Dialog, DialogId, DialogOutcome, Modality, PanelView};
use qymcad_ui::glyph_words;
use qymcad_ui::{NoticeSize, say as voice};
use qymcad_update::{
    CheckClock, Due, Fitness, GivenAnswer, HttpFetch, Install, InstallFacts, ReleaseTag, UpdateOutcome, UpdateService,
    due,
};

use super::dialogs::UPDATES;
use crate::ask::{Ask, Opening};
use crate::program::Program;

/// The width of the window of updates, points.
const WINDOW_WIDTH: f32 = 380.0;
/// The most the notes of a release stand before they scroll, points: the released 220, so a release that had a lot
/// to say does not push the window past the screen.
const NOTES_HEIGHT: f32 = 220.0;

/// WHAT THIS COPY OF THE PROGRAM IS, as the check of updates takes it: the release tag it was built with (none for a
/// build of no release) and how it is installed. A window's run reads both off its own process; a check starts the
/// program as the copy it means to look at (a release, a Flatpak), as it starts it on the graphics of a machine.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ThisCopy {
    /// The release tag, when the copy is a release.
    pub release: Option<String>,
    /// How the copy is installed.
    pub install: InstallFacts,
    /// Where the answer of a check comes from.
    pub answers: AnswerFrom,
}

/// WHERE THE ANSWER OF A CHECK OF UPDATES COMES FROM: the site, as every copy handed out asks it, or an answer given -
/// what a check of the window starts the program with to look at each outcome without the network.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum AnswerFrom {
    /// The site ([`HttpFetch`]).
    Site,
    /// The answer given, to every ask.
    Given(GivenAnswer),
}

impl ThisCopy {
    /// The copy this process is.
    #[must_use]
    pub fn of_this_process() -> ThisCopy {
        ThisCopy {
            release: BuildStamp::of_this_build().release,
            install: InstallFacts::of_this_process(),
            answers: AnswerFrom::Site,
        }
    }

    /// A build of no release, installed as this process is: the copy a check starts by default, which never asks the
    /// network.
    #[must_use]
    pub fn unreleased() -> ThisCopy {
        ThisCopy { release: None, install: InstallFacts::of_this_process(), answers: AnswerFrom::Site }
    }
}

/// THE CHECK OF THE RUN: the one service, the release this copy calls itself, how it is installed, whether the start
/// asked yet, whether a person asked by hand, and the outcome as of this frame.
pub(crate) struct Updates {
    service: UpdateService,
    ours: Option<ReleaseTag>,
    install: Install,
    start: AtStart,
    by: AskedBy,
    outcome: UpdateOutcome,
}

/// Whether the start of the run looked whether a check is due.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum AtStart {
    /// Not yet: the first frame looks.
    ToLook,
    /// It looked.
    Looked,
}

/// Who asked last: a failed check the person did not ask for is silent, one they asked for is owed its answer.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum AskedBy {
    /// The start of the run, or nobody.
    Start,
    /// The person, from the Help menu.
    Hand,
}

/// The fetcher of `answers`.
fn fetcher(answers: &AnswerFrom) -> Box<dyn qymcad_update::Fetch> {
    match answers {
        AnswerFrom::Site => Box::new(HttpFetch),
        AnswerFrom::Given(given) => Box::new(given.clone()),
    }
}

impl Updates {
    /// The check of `copy`.
    pub(crate) fn new(copy: &ThisCopy) -> Updates {
        let install = Install::from_facts(&copy.install);
        Updates {
            service: UpdateService::new(fetcher(&copy.answers), install),
            ours: copy.release.as_deref().map(ReleaseTag::new),
            install,
            start: AtStart::ToLook,
            by: AskedBy::Start,
            outcome: UpdateOutcome::Idle,
        }
    }

    /// Whether this copy can ask at all: a release, not inside a Flatpak. The menu item and the row of the settings
    /// stand only then, as released.
    pub(crate) fn offered(&self) -> bool {
        self.ours.is_some() && self.install.may_ask()
    }

    /// ONCE A FRAME: at the first frame of the run the check is asked when the settings say it is due, and the outcome
    /// that arrived is taken. Never waits for the network.
    pub(crate) fn frame(&mut self, store: &mut SettingsStore) {
        if self.start == AtStart::ToLook {
            self.start = AtStart::Looked;
            let last_checked = match store.machine().update_last_asked {
                LastAsked::Never => None,
                LastAsked::At(at) => Some(at),
            };
            let clock = CheckClock { last_checked, now: UnixSecs::now() };
            if due(store.settings().update.every, clock) == Due::Now {
                self.ask(store, AskedBy::Start);
            }
        }
        self.outcome = self.service.tick();
    }

    /// THE CHECK ASKED BY HAND from the Help menu: always, even with the check at start switched off - pressing it is
    /// the asking.
    pub(crate) fn ask_by_hand(&mut self, store: &mut SettingsStore) {
        self.ask(store, AskedBy::Hand);
    }

    /// Asks, and remembers when on this machine once a thread asks.
    fn ask(&mut self, store: &mut SettingsStore, by: AskedBy) {
        let Some(ours) = self.ours.clone() else { return };
        self.by = by;
        if self.service.ask(&ours) == qymcad_update::Asked::Started {
            let _saved = store.remember(|machine| machine.update_last_asked = LastAsked::At(UnixSecs::now()));
        }
    }

    /// The window of the check closed: what a check by hand found is said on the line only while the window is open,
    /// as released.
    pub(crate) fn seen(&mut self) {
        self.by = AskedBy::Start;
    }

    /// The outcome as of this frame.
    pub(crate) fn outcome(&self) -> &UpdateOutcome {
        &self.outcome
    }
}

/// WHAT THE CHECK HAS TO SAY ON THE LINE OF MESSAGES: nothing while nothing was asked or nothing was found; a check
/// that found nothing or could not reach the site only to the person who asked by hand; a newer version as a button
/// that opens the window. Answers what the note asks.
pub(crate) fn note(ui: &mut egui::Ui, program: &Program) -> Option<Ask> {
    let world = &program.world;
    let words = &world.words;
    let updates = &world.updates;
    let by_hand = updates.by == AskedBy::Hand;
    let said = match updates.outcome() {
        UpdateOutcome::Asking => Some(key!("update-asking")),
        UpdateOutcome::UpToDate if by_hand => Some(key!("update-none")),
        UpdateOutcome::Unreachable { .. } if by_hand => Some(key!("update-unreachable")),
        UpdateOutcome::Idle | UpdateOutcome::UpToDate | UpdateOutcome::Unreachable { .. } => None,
        UpdateOutcome::Found(found) => {
            ui.separator();
            let text = format!(
                "{} {} {}",
                ph::ARROW_CIRCLE_UP,
                words.say_key(key!("update-found")),
                found.latest.latest.as_str()
            );
            // the colour of an action a hint offers, as the released badge was drawn
            let tint = qymcad_ui::colour(world.looks.palette.colour(qymcad_scheme::Role::HintAction));
            return ui
                .button(egui::RichText::new(text).color(tint))
                .clicked()
                .then_some(Ask::Open(Opening::UpdatesShown));
        }
    };
    if let Some(said) = said {
        ui.separator();
        ui.label(egui::RichText::new(words.say_key(said)).weak());
    }
    None
}

/// THE WINDOW OF UPDATES: this version, the outcome, the newer version with the way to its page, and the warning when
/// this version is declared unfit.
#[derive(Default)]
pub(crate) struct UpdatesWindow;

impl Dialog<Ask> for UpdatesWindow {
    fn id(&self) -> DialogId {
        DialogId::new(UPDATES)
    }

    fn modality(&self) -> Modality {
        Modality::Modeless
    }

    fn title(&self, view: &dyn PanelView) -> String {
        super::titled(view, ph::ARROW_CLOCKWISE, key!("help-check-updates"))
    }

    fn size(&self) -> egui::Vec2 {
        egui::vec2(WINDOW_WIDTH, 0.0)
    }

    fn crossed(&mut self, _view: &dyn PanelView) -> Vec<Ask> {
        vec![Ask::UpdatesSeen]
    }

    fn show(&mut self, ui: &mut egui::Ui, view: &dyn PanelView) -> DialogOutcome<Ask> {
        let Some(program) = Program::of(view) else { return DialogOutcome::Closed(Vec::new()) };
        let world = &program.world;
        let words = &world.words;
        let ours = world
            .updates
            .ours
            .as_ref()
            .map_or_else(|| BuildStamp::of_this_build().head().to_owned(), |tag| tag.as_str().to_owned());
        let _yours = ui.horizontal(|ui| {
            ui.label(words.say_key(key!("update-yours")));
            ui.monospace(ours);
        });
        let mut asks = Vec::new();
        match world.updates.outcome() {
            UpdateOutcome::Found(found) => {
                let _newest = ui.horizontal(|ui| {
                    ui.label(words.say_key(key!("update-newest")));
                    ui.monospace(found.latest.latest.as_str());
                    if let Some(published) = &found.latest.published {
                        ui.weak(published.as_str());
                    }
                });
                if found.ours == Fitness::Unfit {
                    let unfit =
                        qymcad_notice::Notice { tone: Tone::Warning, phrase: Phrase::new(key!("update-unfit")) };
                    let _unfit = voice(ui, &unfit, NoticeSize::Line, &world.looks.palette, words);
                }
                // the free line of the release, in the colour of what a hint offers, then the notes, as released
                if let Some(notice) = &found.latest.notice {
                    let tint = qymcad_ui::colour(world.looks.palette.colour(qymcad_scheme::Role::HintAction));
                    ui.label(egui::RichText::new(notice).color(tint));
                }
                if let Some(notes) = &found.latest.notes {
                    ui.separator();
                    let _notes = egui::ScrollArea::vertical()
                        .max_height(NOTES_HEIGHT)
                        .show(ui, |ui| ui.label(egui::RichText::new(notes).small()));
                    ui.separator();
                }
                if ui.button(glyph_words(ph::ARROW_SQUARE_OUT, &words.say_key(key!("update-open-page")))).clicked() {
                    asks.push(Ask::Open(Opening::Page(found.latest.url.clone())));
                }
            }
            // a site not reached is a warning, not good news: a person on an old version must not read it as "none
            // newer" (released); why it was not reached is said under it
            UpdateOutcome::Unreachable { why } => {
                let unreached =
                    qymcad_notice::Notice { tone: Tone::Warning, phrase: Phrase::new(key!("update-unreachable")) };
                let _unreached = voice(ui, &unreached, NoticeSize::Line, &world.looks.palette, words);
                ui.label(egui::RichText::new(words.say(&why.phrase())).weak());
            }
            outcome @ (UpdateOutcome::Idle | UpdateOutcome::Asking | UpdateOutcome::UpToDate) => {
                if let Some(said) = outcome.key() {
                    ui.label(words.say_key(said));
                }
            }
        }
        DialogOutcome::Open(asks)
    }
}
