//! THE DOORS A TOOL IS TAKEN BY, AND THE LANGUAGE CHANGED BETWEEN TWO GESTURES: a tool taken by the button of its
//! command on the bar of its workbench, by the key of its command, or by its name typed in the search of the commands;
//! the language of the interface changed in the settings window (the File menu, Settings, the row of the language,
//! another language of its list) and the window closed by the cross of its title, as a person does it with a tool in
//! hand.

use egui::{Pos2, Rect};
use qymcad::harness::SeenNode;
use qymcad_phrase::{Key, key};
use qymcad_tool::{CommandId, EntryDoor, ToolId};

use super::Driver;
use super::keys::KeyGiven;
use super::screen::{BUTTON, LABEL, WINDOW, on_window, words_of};
use crate::error::DriverError;

/// The height of the title line of a window of the shell, points: where its cross stands.
const TITLE_HEIGHT: f32 = 30.0;

/// What a door of a tool came to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DoorTaken {
    /// The tool is in hand.
    Taken,
    /// The door does not stand for this tool: its command has no button on screen, no key bound, or the door is no
    /// door of a command.
    NoDoor,
    /// The button of its command is laid past the edge of the window, where no person can press it.
    OffWindow,
}

/// The language the settings window was switched to, and where the choice before stands in its list - following the
/// system, or a language - so it is chosen back by its place whatever language the words are said in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LanguageSwitch {
    /// The place of the choice before in the list of the row: "Same as the system" or a language.
    pub before: usize,
    /// The place of the language chosen.
    pub chosen: usize,
}

impl Driver {
    /// TAKE A TOOL BY ONE DOOR: the button of its command, its key, its name typed in the search of the commands, or
    /// its command chosen from the menu of its workbench. A double click on a row is no door of a command: it answers
    /// [`DoorTaken::NoDoor`] here.
    ///
    /// # Errors
    /// [`DriverError::NoCommandFor`] when no command takes the tool; [`DriverError::NotTaken`] when the door was used
    /// and the tool is not in hand after it; what a gesture answers.
    pub fn take_by(&mut self, tool: &ToolId, door: EntryDoor) -> Result<DoorTaken, DriverError> {
        let row = self.command_taking(tool)?;
        let name = row.name.clone();
        let binding = row.key.clone();
        let menu = row.places.iter().find_map(|place| {
            let qymcad_tool::CommandPlace::Menu(path) = place else { return None };
            path.path.first().cloned()
        });
        let rows = row.places.iter().find_map(|place| {
            let qymcad_tool::CommandPlace::TreeMenu(kinds) = place else { return None };
            Some(kinds.clone())
        });
        let given = match door {
            EntryDoor::Button => match self.widgets(&name).into_iter().find(|node| node.role == BUTTON) {
                Some(button) if on_window(&button) => {
                    let at = button.bounds.map(|rect| rect.center()).ok_or(DriverError::NoSuchWords { words: name })?;
                    self.click(at)?;
                    DoorTaken::Taken
                }
                Some(_) => DoorTaken::OffWindow,
                None => DoorTaken::NoDoor,
            },
            EntryDoor::Key => match self.binding(&binding)? {
                KeyGiven::Pressed => DoorTaken::Taken,
                KeyGiven::Unbound => DoorTaken::NoDoor,
            },
            EntryDoor::Search => {
                self.search_for(&name)?;
                DoorTaken::Taken
            }
            // the view's menu is opened over a pick of the contract: [`Driver::take_from_view_menu`]
            EntryDoor::Reopen | EntryDoor::CanvasMenu => DoorTaken::NoDoor,
            EntryDoor::RowMenu => match rows.and_then(|kinds| self.row_of_kind(&kinds)) {
                Some(item) => {
                    let at = self.tree_row_of(item)?.center();
                    self.menu_item_over(at, &name)?;
                    DoorTaken::Taken
                }
                None => DoorTaken::NoDoor,
            },
            EntryDoor::Menu => match menu {
                Some(title) => {
                    let title = self.say_message(&title);
                    self.menu_words(&[title, name])?;
                    DoorTaken::Taken
                }
                None => DoorTaken::NoDoor,
            },
        };
        if given == DoorTaken::Taken && self.tool_in_hand().as_ref() != Some(tool) {
            return Err(DriverError::NotTaken { tool: tool.clone() });
        }
        Ok(given)
    }

    /// TAKE A TOOL FROM THE MENU OF THE VIEW: a right click at `over`, the first of the ordinary picks of its contract,
    /// and its command chosen from the menu that opens - a command placed over that kind of pick, or over a piece.
    /// [`DoorTaken::NoDoor`] for a command placed in no menu of the view.
    ///
    /// # Errors
    /// [`DriverError::NoCommandFor`] when no command takes the tool; [`DriverError::NoSuchWords`] when the menu that
    /// opens does not list it; [`DriverError::NotTaken`] when it is chosen and the tool is not in hand after it.
    pub fn take_from_view_menu(&mut self, tool: &ToolId, over: &qymcad_tool::Aim) -> Result<DoorTaken, DriverError> {
        let row = self.command_taking(tool)?;
        // placed in a menu of the view at all; whether over the kind of `over` is the program's to say by the menu it
        // opens there
        let in_view = row.places.iter().any(|place| {
            matches!(place, qymcad_tool::CommandPlace::CanvasMenu(_) | qymcad_tool::CommandPlace::PieceMenu)
        });
        if !in_view {
            return Ok(DoorTaken::NoDoor);
        }
        let name = row.name.clone();
        let at = self.aim(over)?;
        self.menu_item_over(at, &name)?;
        if self.tool_in_hand().as_ref() != Some(tool) {
            return Err(DriverError::NotTaken { tool: tool.clone() });
        }
        Ok(DoorTaken::Taken)
    }

    /// THE MENU OPENED BY A RIGHT CLICK AT `at`, and its item showing `words` pressed: one the window did not show
    /// before the click, so a button of the same words elsewhere is never pressed in its place.
    ///
    /// # Errors
    /// [`DriverError::NoSuchWords`] when the menu holds no such item.
    pub fn menu_item_over(&mut self, at: Pos2, words: &str) -> Result<(), DriverError> {
        let before: Vec<_> = self.widgets(words).into_iter().map(|node| node.bounds).collect();
        self.click_with(at, crate::Button::Secondary)?;
        self.settle()?;
        let shown = self.widgets(words).into_iter().map(|node| node.bounds);
        let item = shown.filter(|bounds| !before.contains(bounds)).flatten().last();
        let item = item.ok_or_else(|| DriverError::NoSuchWords { words: words.to_owned() })?;
        self.click(item.center())
    }

    /// The first record of the document whose row in the tree is of one of `kinds` - the row a person right-clicks
    /// for the menu of rows of that kind - among every record ([`qymcad_doc::each_record`]).
    fn row_of_kind(&self, kinds: &[qymcad_tool::RowKind]) -> Option<qymcad_doc::AnyId> {
        self.harness()
            .read(|read| {
                let mut found = None;
                qymcad_doc::each_record(read.doc(), &mut |entry| {
                    if found.is_none() && kinds.contains(&qymcad_tool::RowKind::of(entry.id())) {
                        found = Some(entry.id());
                    }
                });
                found
            })
            .flatten()
    }

    /// RUN A COMMAND BY ITS NAME typed in the search of the commands: the search opened by its key, the name typed, the
    /// row it lists pressed.
    ///
    /// # Errors
    /// [`DriverError::NoSuchWords`] when the search lists no row of the name.
    pub fn search_for(&mut self, name: &str) -> Result<(), DriverError> {
        self.search_for_row(name, 0)
    }

    /// The row at `place` among the rows the search of the commands lists under `name`, pressed: two workbenches may
    /// name a command alike.
    ///
    /// # Errors
    /// [`DriverError::NoSuchWords`] when the search lists no such row.
    pub(crate) fn search_for_row(&mut self, name: &str, place: usize) -> Result<(), DriverError> {
        // the search of the commands is opened by its key, Ctrl+K, as the released program opened it, the keyboard in
        // its field
        self.key_with(egui::Key::K, egui::Modifiers::COMMAND)?;
        let before = self.widgets(name);
        self.type_text(name)?;
        // The rows the search lists are the widgets of the words that were not there before and stand in the window.
        let listed = self.widgets(name).into_iter().filter(|node| !before.contains(node) && on_window(node)).nth(place);
        let Some(at) = listed.and_then(|node| node.bounds).map(|rect| rect.center()) else {
            self.escape()?;
            return Err(DriverError::NoSuchWords { words: name.to_owned() });
        };
        self.click(at)
    }

    /// The command of the registry a search reaches by its words.
    #[must_use]
    pub fn command_named(&self, name: &str) -> Option<CommandId> {
        self.harness().commands().into_iter().find(|row| row.name == name).map(|row| row.command)
    }

    /// THE BUTTONS OF THE COMMANDS of the registry on the bar of tools, each with its words and where it stands. A
    /// tool in hand may show a button of its own bar with a command's name (the mode "Thread" of the thread, the mode
    /// "Dimension" of the dimension): a bar is told to stand still by its buttons at rest standing where they stood,
    /// never by the box of every button so named. Only the bar of tools is read: the list of constraints of the right
    /// panel names its rows as the constraint commands ("Vertical"), and a row of it moving down as the mirror added
    /// rows was counted as a button of the bar moved.
    ///
    /// The buttons come in the order a person reads the bar: the bar lays its buttons row by row, both lanes of a row
    /// at one height (two lanes of square buttons down the left of the window, x 3 and 40 at 1280 x 800), so row by
    /// row from the top, left to right within a row.
    #[must_use]
    pub fn command_buttons(&self) -> Vec<CommandButton> {
        let names: Vec<String> = self.harness().commands().into_iter().map(|row| row.name).collect();
        let Some(bar) = self.harness().tools_bar_laid() else { return Vec::new() };
        let mut buttons: Vec<CommandButton> = self
            .harness()
            .seen()
            .nodes
            .iter()
            .filter(|node| node.role == BUTTON)
            .filter(|node| node.bounds.is_some_and(|at| bar.contains(at.center())))
            .filter_map(|node| {
                let words = words_of(node).filter(|words| names.iter().any(|name| name == words))?;
                Some(CommandButton { words: words.to_owned(), at: node.bounds? })
            })
            .collect();
        buttons.sort_by(|a, b| a.at.top().total_cmp(&b.at.top()).then(a.at.left().total_cmp(&b.at.left())));
        buttons
    }

    /// THE BAR OF THE TOOLS of the workbench worked in, as it stands on screen: the box holding every button of a
    /// command of the registry shown; `None` when no such button is on screen.
    #[must_use]
    pub fn tools_bar(&self) -> Option<Rect> {
        self.command_buttons().into_iter().map(|button| button.at).reduce(Rect::union)
    }

    /// SWITCH THE LANGUAGE OF THE INTERFACE to another of its row in the settings window, the window closed after.
    ///
    /// # Errors
    /// [`DriverError::NoSuchWords`] when the window, its row or a second language is not on screen.
    pub fn switch_language(&mut self) -> Result<LanguageSwitch, DriverError> {
        let list = self.language_list()?;
        let shown = list.shown.clone();
        let follow = self.say(key!("settings-language-follow"));
        // Chosen back: following the system when the settings follow it, else the language spoken; choosing the
        // spoken language by its name while following would leave that language chosen.
        let following = self
            .harness()
            .settings()
            .is_some_and(|settings| settings.general.language == qymcad_phrase::LanguageChoice::FollowSystem);
        let standing = if following { follow.clone() } else { shown.clone() };
        let before = list.items.iter().position(|item| words_of(item) == Some(standing.as_str()));
        let before = before.ok_or_else(|| DriverError::NoSuchWords { words: standing.clone() })?;
        // The last language of the row other than the one spoken, never the way back to following the system.
        let chosen = list
            .items
            .iter()
            .rposition(|item| words_of(item).is_some_and(|words| words != shown && words != follow))
            .ok_or_else(|| DriverError::NoSuchWords { words: shown.clone() })?;
        self.pick_item(&list.items, chosen)?;
        let title = self.say(key!("menu-settings"));
        self.close_window(&title)?;
        Ok(LanguageSwitch { before, chosen })
    }

    /// CHOOSE BACK the language a switch left.
    ///
    /// # Errors
    /// [`DriverError::NoSuchWords`] when the window, its row or the language is not on screen.
    pub fn switch_back(&mut self, switch: LanguageSwitch) -> Result<(), DriverError> {
        let list = self.language_list()?;
        self.pick_item(&list.items, switch.before)?;
        let title = self.say(key!("menu-settings"));
        self.close_window(&title)
    }

    /// The settings window opened on its page General, and the row of the language in it: the language spoken, by its
    /// own name, and the buttons of the languages in their order. The row lays its languages side by side under its
    /// caption, each by its own name, wrapped to the width of the window; the row ends where the next caption stands.
    fn language_list(&mut self) -> Result<LanguageList, DriverError> {
        // the settings open on the page they were closed on: the language stands on the page General
        self.settings_page(key!("settings-sec-general"))?;
        // Read inside the settings window only: a panel of the workbench behind it stands on the same lines.
        let window = self.settings_window()?;
        let inside = |rect: Rect| window.contains(rect.center());
        let caption = self.say(key!("settings-language"));
        let label = self
            .widgets(&caption)
            .into_iter()
            .filter(|node| node.role == LABEL)
            .filter_map(|node| node.bounds)
            .find(|rect| inside(*rect))
            .ok_or_else(|| DriverError::NoSuchWords { words: caption.clone() })?;
        let nodes = self.harness().seen().nodes.clone();
        let next_caption = nodes
            .iter()
            .filter(|node| node.role == LABEL)
            .filter_map(|node| node.bounds)
            // a caption of this column: a label of a box under the window stands inside its rectangle too
            .filter(|rect| inside(*rect) && rect.top() > label.bottom())
            .filter(|rect| (rect.left() - label.left()).abs() <= 1.0)
            .map(|rect| rect.top())
            .fold(window.bottom(), f32::min);
        // Only the buttons of the languages: a button of another layer that stands inside the window's rectangle (the
        // Apply of a tool's box under it) is no item of the row, and a click on its place lands in the window.
        let follow = self.say(key!("settings-language-follow"));
        let names = self.harness().language_names();
        let mut items: Vec<SeenNode> = nodes
            .into_iter()
            .filter(|node| node.role == BUTTON)
            .filter(|node| {
                words_of(node).is_some_and(|words| words == follow || names.iter().any(|name| name == words))
            })
            .filter(|node| {
                node.bounds.is_some_and(|rect| {
                    inside(rect)
                        && rect.left() >= label.left() - 1.0
                        && (on_line_after(Beside { rect, label })
                            || (rect.top() >= label.bottom() - 1.0 && rect.bottom() <= next_caption + 1.0))
                })
            })
            .collect();
        items.sort_by(|a, b| {
            let a = a.bounds.unwrap_or(Rect::NOTHING);
            let b = b.bounds.unwrap_or(Rect::NOTHING);
            a.top().total_cmp(&b.top()).then(a.left().total_cmp(&b.left()))
        });
        if items.is_empty() {
            return Err(DriverError::NoSuchWords { words: caption });
        }
        let shown = self.say(key!("language-name"));
        Ok(LanguageList { shown, items })
    }

    /// The item at `place` of a list opened pressed.
    fn pick_item(&mut self, items: &[SeenNode], place: usize) -> Result<(), DriverError> {
        let at: Option<Pos2> = items.get(place).and_then(|item| item.bounds).map(|rect| rect.center());
        self.click(at.ok_or(DriverError::NoSuchWords { words: format!("item {place}") })?)
    }

    /// The rectangle of the settings window standing open: what tells a row of the settings from a chip or a toggle of
    /// the window behind it that says the same words.
    ///
    /// # Errors
    /// [`DriverError::NoSuchWords`] when the settings window is not open.
    pub fn settings_window(&self) -> Result<Rect, DriverError> {
        let title = self.say(key!("menu-settings"));
        self.window(&title).ok_or(DriverError::NoSuchWords { words: title })
    }

    /// The search field of the settings window standing open: the topmost field of text inside it, over its pages.
    ///
    /// # Errors
    /// [`DriverError::NoSuchWords`] when the settings window is not open or shows no field.
    pub fn settings_search(&self) -> Result<Rect, DriverError> {
        let window = self.settings_window()?;
        self.top_field_in(window).ok_or_else(|| DriverError::NoSuchWords { words: self.say(key!("menu-settings")) })
    }

    /// The topmost field of text standing inside `window`: its search, or the first field of a form.
    pub(crate) fn top_field_in(&self, window: Rect) -> Option<Rect> {
        self.text_fields_in(window).filter_map(|node| node.bounds).min_by(|a, b| a.top().total_cmp(&b.top()))
    }

    /// THE WIDGET SHOWING `words` INSIDE `window` PRESSED, a bare label passed by: the same words may stand on a menu
    /// or a bar outside it.
    pub(crate) fn press_inside(&mut self, window: Rect, words: &str) -> Result<(), DriverError> {
        let inside = self
            .widgets(words)
            .into_iter()
            .filter(|node| node.role != LABEL)
            .filter_map(|node| node.bounds)
            .find(|rect| window.contains(rect.center()))
            .ok_or_else(|| DriverError::NoSuchWords { words: words.to_owned() })?;
        self.click(inside.center())
    }

    /// Where the window titled with the words `title` stands on screen; `None` when it is not open.
    #[must_use]
    pub fn window(&self, title: &str) -> Option<Rect> {
        self.widgets(title).into_iter().filter(|node| node.role == WINDOW).find_map(|node| node.bounds)
    }

    /// THE PAGE `page` OF THE SETTINGS SHOWN: the window opened from the Windows menu when it is not open, and the row
    /// of the page pressed in its tree. Pressed inside the window only: the page "View" and the main menu "View" say
    /// the same word, and a press by the words alone opened the main menu.
    ///
    /// # Errors
    /// [`DriverError::NoSuchWords`] when the window or the row of the page is not on screen.
    pub fn settings_page(&mut self, page: Key) -> Result<(), DriverError> {
        if self.settings_window().is_err() {
            self.menu(&[key!("menu-windows"), key!("win-settings")])?;
            self.settle()?;
        }
        let window = self.settings_window()?;
        let words = self.say(page);
        self.press_inside(window, &words)?;
        self.settle()
    }

    /// THE SETTINGS WINDOW CLOSED when it stands open, as a check left it by a gesture that failed.
    ///
    /// # Errors
    /// What the click on its cross answers.
    pub fn close_settings_if_open(&mut self) -> Result<(), DriverError> {
        let title = self.say(key!("menu-settings"));
        self.close_window_if_open(&title)
    }

    /// THE WINDOWS A CHECK LEFT OPEN CLOSED: the settings and the help. Neither closes by Esc, as in the released
    /// program, so a point that opened one (F1 with a tool in hand) leaves it standing over the bar of the tools, and
    /// the next fixture pressed the help's page instead of the button of a tool.
    ///
    /// # Errors
    /// What the click on a cross answers.
    pub fn close_windows_left_open(&mut self) -> Result<(), DriverError> {
        self.close_settings_if_open()?;
        let help = self.say(key!("help-title"));
        self.close_window_if_open(&help)
    }

    /// The window titled `title` closed when it stands open.
    fn close_window_if_open(&mut self, title: &str) -> Result<(), DriverError> {
        if self.widgets(title).iter().any(|node| node.role == WINDOW) { self.close_window(title) } else { Ok(()) }
    }

    /// THE WINDOW TITLED `title` CLOSED by the cross of its title: the button standing rightmost on the window's top
    /// line, wholly inside the window.
    ///
    /// # Errors
    /// [`DriverError::NoSuchWords`] when the window or its cross is not on screen; what the click answers.
    pub fn close_window(&mut self, title: &str) -> Result<(), DriverError> {
        let window = self.window(title).ok_or_else(|| DriverError::NoSuchWords { words: title.to_owned() })?;
        let top = Rect::from_min_max(window.min, egui::pos2(window.max.x, window.min.y + TITLE_HEIGHT));
        let cross = self
            .harness()
            .seen()
            .nodes
            .iter()
            .filter(|node| node.role == BUTTON)
            .filter_map(|node| node.bounds)
            // whole inside the window: a button of a panel behind it whose middle falls on its top line ("Create a
            // joint" of the panel of joints, sticking out 46 points right of the window) is no cross of it
            .filter(|rect| top.contains(rect.center()) && window.contains_rect(*rect))
            .max_by(|a, b| a.right().total_cmp(&b.right()))
            .ok_or_else(|| DriverError::NoSuchWords { words: title.to_owned() })?;
        self.click(cross.center())
    }
}

/// The row of the language: the words it shows and the items of its list opened.
struct LanguageList {
    shown: String,
    items: Vec<SeenNode>,
}

/// A widget and the label it may stand beside.
#[derive(Clone, Copy)]
pub(crate) struct Beside {
    pub(crate) rect: Rect,
    pub(crate) label: Rect,
}

/// Whether the widget stands on the line of the label, right of it.
pub(crate) fn on_line_after(beside: Beside) -> bool {
    let Beside { rect, label } = beside;
    let middle = rect.center().y;
    middle >= label.top() && middle <= label.bottom() && rect.left() >= label.right()
}

/// A button of a command on screen.
#[derive(Clone, Debug, PartialEq)]
pub struct CommandButton {
    /// Its words: the name of the command.
    pub words: String,
    /// Where it stands, points.
    pub at: Rect,
}
