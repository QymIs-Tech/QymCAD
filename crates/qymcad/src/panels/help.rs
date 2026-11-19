//! THE HELP WINDOW: the contents on the left with the search over them, the article on the right with the way back,
//! its title and the way to the same article on the site. The help is not one page, and without a list that stays
//! there is no knowing what is in it; what people remember of an article is a word of it, so the search looks inside
//! the articles too, and a match in a title stands first.

use egui_phosphor::regular as ph;
use qymcad_help::{ArticleEntry, ArticleId, HelpLanguage, ImagePath, Link, SearchForms};
use qymcad_phrase::{Arg, Phrase, key};
use qymcad_shell::{Dialog, DialogId, DialogOutcome, Modality, PanelView};
use qymcad_ui::glyph_words;
use qymcad_ui::{MarkdownView, NoticeSize, Pictures, markdown};
use qymcad_words::{Forms, Query};

use super::dialogs::{HELP, help_language};
use crate::ask::{Ask, Opening};
use crate::program::Program;

/// The article the help opens at when nothing else is asked: the first page of the help.
pub(crate) const FRONT: &str = "index";
/// The width of the contents, points.
const CONTENTS_WIDTH: f32 = 240.0;
/// The margin of an article's text on both sides, points: text nailed to the edge of the panel is harder to read, the
/// eye has nothing to catch on when the line comes back, and the right edge ran into the scroll bar.
const ARTICLE_MARGIN: i8 = 8;

/// THE HELP: the article shown, where the person came from, what the search holds.
pub(crate) struct Help {
    /// The article shown; none for the first page.
    article: Option<ArticleId>,
    /// The articles left by following a link or the contents, the last left last. Going back takes the last and adds
    /// nothing, or there would be no way out.
    back: Vec<ArticleId>,
    /// The search over the contents.
    query: String,
    /// The number of the last asking of an article from outside the help that was taken.
    taken: Option<u64>,
}

impl Help {
    /// The help on its first page.
    pub(crate) fn new() -> Help {
        Help { article: None, back: Vec::new(), query: String::new(), taken: None }
    }

    /// The article shown: the one gone to, else the first page.
    fn shown(&self) -> Option<ArticleId> {
        self.article.clone().or_else(|| ArticleId::new(FRONT))
    }

    /// Go to `next`, remembering where the person came from.
    fn go(&mut self, next: ArticleId) {
        let here = self.shown();
        if here.as_ref() != Some(&next) {
            self.back.extend(here);
            self.article = Some(next);
        }
    }
}

impl Dialog<Ask> for Help {
    fn id(&self) -> DialogId {
        DialogId::new(HELP)
    }

    fn modality(&self) -> Modality {
        Modality::Modeless
    }

    fn title(&self, view: &dyn PanelView) -> String {
        super::titled(view, ph::BOOK_OPEN, key!("help-title"))
    }

    fn size(&self) -> egui::Vec2 {
        egui::vec2(860.0, 600.0)
    }

    fn show(&mut self, ui: &mut egui::Ui, view: &dyn PanelView) -> DialogOutcome<Ask> {
        let Some(program) = Program::of(view) else { return DialogOutcome::Closed(Vec::new()) };
        let world = &program.world;
        let language = help_language(program);
        let sections = crate::help_tables::help_sections(world);
        if let Some(asked) = &program.hand.article
            && self.taken != Some(asked.number)
        {
            self.taken = Some(asked.number);
            self.go(asked.article.clone());
        }
        let mut asks = Vec::new();
        let mut next = None;
        let _columns = ui.horizontal_top(|ui| {
            let _contents = ui.vertical(|ui| {
                ui.set_width(CONTENTS_WIDTH);
                next = self.contents(ui, program, &language, &sections);
            });
            ui.separator();
            let _article = ui.vertical(|ui| {
                let words = &world.words;
                let mut back = false;
                let mut site = false;
                let here = self.shown();
                let article = here.as_ref().and_then(|id| world.help.article(&language, id, &sections));
                let named = here.as_ref().map_or(FRONT, ArticleId::as_str).to_owned();
                let title = article.as_ref().map_or_else(|| named.clone(), |shown| shown.entry.title.clone());
                let _head = ui.horizontal(|ui| {
                    let button = egui::Button::new(glyph_words(ph::ARROW_LINE_UP, &words.say_key(key!("help-back"))));
                    back = ui.add_enabled(!self.back.is_empty(), button).clicked();
                    ui.label(egui::RichText::new(&title).weak().small());
                    if let Some(id) = &here {
                        let _right = ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            let url = world.help.site_url(&language, id).as_str().to_owned();
                            let open = glyph_words(ph::ARROW_SQUARE_OUT, &words.say_key(key!("help-open-on-site")));
                            site = ui.button(open).on_hover_text(url).clicked();
                        });
                    }
                });
                ui.separator();
                let followed = egui::ScrollArea::vertical()
                    .id_salt("help-article")
                    .show(ui, |ui| {
                        let margin = egui::Margin { left: ARTICLE_MARGIN, right: ARTICLE_MARGIN, top: 0, bottom: 0 };
                        egui::Frame::NONE
                            .inner_margin(margin)
                            .show(ui, |ui| {
                                if let Some(article) = &article {
                                    let ctx = ui.ctx().clone();
                                    let shown = MarkdownView {
                                        id: egui::Id::new("help-article"),
                                        palette: &world.looks.palette,
                                        words,
                                        pictures: &HelpPictures { ctx: &ctx, help: &world.help },
                                    };
                                    let blocks = crate::help_tables::article_blocks(world, article, &language);
                                    markdown(ui, &blocks, &shown)
                                } else {
                                    // A missing article is said in words: an empty window reads as a broken program.
                                    let missing =
                                        Phrase::new(key!("help-missing")).with("what", Arg::Text(named.clone()));
                                    let notice =
                                        qymcad_notice::Notice { tone: qymcad_phrase::Tone::Refusal, phrase: missing };
                                    let _said =
                                        qymcad_ui::say(ui, &notice, NoticeSize::Line, &world.looks.palette, words);
                                    None
                                }
                            })
                            .inner
                    })
                    .inner;
                match followed {
                    Some(Link::Article(to)) => next = Some(to),
                    Some(Link::Web(url)) => asks.push(Ask::Open(Opening::Page(url))),
                    Some(Link::Unknown(_)) | None => {}
                }
                if site && let Some(id) = &here {
                    let url = world.help.site_url(&language, id).as_str().to_owned();
                    asks.push(Ask::Open(Opening::Page(url)));
                }
                if back && let Some(previous) = self.back.pop() {
                    self.article = Some(previous);
                }
            });
        });
        if let Some(to) = next {
            self.go(to);
        }
        DialogOutcome::Open(asks)
    }
}

impl Help {
    /// The contents, or what the search found in their place (two lists at once are read as one and clicked in the
    /// wrong place); the article clicked.
    fn contents(
        &mut self,
        ui: &mut egui::Ui,
        program: &Program,
        language: &HelpLanguage,
        sections: &[qymcad_help::WorkbenchHelp],
    ) -> Option<ArticleId> {
        let world = &program.world;
        let words = &world.words;
        let _search = ui.horizontal(|ui| {
            ui.label(ph::MAGNIFYING_GLASS);
            let field = egui::TextEdit::singleline(&mut self.query)
                .id(egui::Id::new("help-search"))
                .hint_text(words.say_key(key!("help-search")))
                .desired_width(f32::INFINITY);
            ui.add(field);
        });
        ui.separator();
        let mut clicked = None;
        let current = self.shown();
        let mut row = |ui: &mut egui::Ui, entry: &ArticleEntry| {
            if ui.selectable_label(Some(&entry.id) == current.as_ref(), &entry.title).clicked() {
                clicked = Some(entry.id.clone());
            }
        };
        let _list =
            egui::ScrollArea::vertical().id_salt("help-contents").show(ui, |ui| match Query::new(&self.query) {
                None => {
                    let contents = world.help.contents(language, sections);
                    for entry in &contents.root {
                        row(ui, entry);
                    }
                    for section in &contents.sections {
                        ui.add_space(4.0);
                        ui.strong(words.say(&Phrase::of_key(section.title.clone())));
                        for entry in &section.articles {
                            row(ui, entry);
                        }
                    }
                }
                Some(query) => {
                    let hit = |forms: &SearchForms<'_>| {
                        words.matches_text(&query, &Forms { shown: forms.shown, english: forms.english }).is_some()
                    };
                    let found = world.help.search(language, sections, &hit);
                    if found.is_empty() {
                        let none =
                            Phrase::new(key!("help-nothing-found")).with("q", Arg::Text(self.query.trim().to_owned()));
                        ui.label(egui::RichText::new(words.say(&none)).weak().small());
                    }
                    for entry in &found {
                        row(ui, entry);
                    }
                }
            });
        clicked
    }
}

/// How long a frame of an animation of the help stands, seconds. Half a second: faster and it flickers, leaving no time
/// to read what changed; slower and the program looks as though it were thinking.
const FRAME_SECONDS: f64 = 0.5;

/// THE PICTURES OF AN ARTICLE, from the pictures of the help: a still as it is, an animation (a folder of frames,
/// since the toolkit decodes no animated format) by the frame the clock stands at, the next frame asked for when it
/// is due, or the picture would freeze on its first frame.
struct HelpPictures<'a> {
    ctx: &'a egui::Context,
    help: &'a qymcad_help::HelpIndex,
}

impl Pictures for HelpPictures<'_> {
    fn picture(&self, path: &ImagePath) -> Option<egui::load::SizedTexture> {
        let shown = match self.help.image(path)? {
            qymcad_help::Image::Still { bytes } => Frame { name: path.as_str().to_owned(), bytes },
            qymcad_help::Image::Frames { frames } => {
                let count = qymcad_value::real(frames.len());
                let phase = (self.ctx.input(|input| input.time) / FRAME_SECONDS) % count;
                let frame = usize::try_from(qymcad_value::grid_cell(phase, qymcad_value::CellSide::UNIT)?).ok()?;
                self.ctx.request_repaint_after(std::time::Duration::from_secs_f64(FRAME_SECONDS));
                Frame { name: format!("{}/{frame}", path.as_str()), bytes: frames.get(frame)? }
            }
        };
        let name = format!("help:{}", shown.name);
        let texture = super::picture::png_texture(self.ctx, &name, shown.bytes, egui::TextureOptions::LINEAR)?;
        Some(egui::load::SizedTexture::from_handle(&texture))
    }
}

/// The picture standing now: a still, or the frame of an animation the clock stands at, by the name it is kept under.
struct Frame<'a> {
    name: String,
    bytes: &'a [u8],
}
