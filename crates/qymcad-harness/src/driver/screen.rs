//! THE SCREEN AS THE ACCESSIBILITY TREE READS IT: every widget of the last frame with its role, words and place. A
//! button is found by its words, a field by the caption beside it, never by the toolkit's memory of where it drew
//! them; a command runs from its button on screen, from the menu of the bar's "more" button, or from the search of
//! the commands; a tool is taken by the command that takes it.

use egui::Pos2;
use qymcad::harness::SeenNode;
use qymcad_phrase::{Key, MessageKey, Phrase, key};
use qymcad_tool::{CommandId, Runs, ToolId};

use super::Driver;
use crate::error::DriverError;
use crate::machine::SCREEN;

/// The role the accessibility tree gives a field of text.
pub const TEXT_INPUT: &str = "TextInput";

/// The role the accessibility tree gives a label. The toolkit writes the words of a label into its value and leaves
/// its label empty (egui 0.35, `Response::fill_accesskit_node_from_widget_info`); every other widget carries its words
/// in its label.
pub(crate) const LABEL: &str = "Label";
/// The role a drop-down list is named by in the accessibility tree.
const COMBO_BOX: &str = "ComboBox";

/// The role the accessibility tree gives a button, a selectable label among them (an item of a list).
pub(crate) const BUTTON: &str = "Button";

/// The role the accessibility tree gives a window of the shell.
pub(crate) const WINDOW: &str = "Window";

/// How far apart two widgets of one line of a bar stand at most, up and down, points.
const SAME_LINE: f32 = 4.0;

/// How far right of a readout the cross of its slot stands at most, points: the spacing of an item of a bar.
const RIGHT_AFTER: f32 = 24.0;

/// THE WORDS A WIDGET SHOWS: the value of a label (a link, a label too, has them as its label), the label of every other
/// widget.
#[must_use]
pub fn words_of(node: &SeenNode) -> Option<&str> {
    if node.role == LABEL { node.value.as_deref().or(node.label.as_deref()) } else { node.label.as_deref() }
}

/// The first and the last character of the font of icons (the Private Use Area the icons of the program are drawn
/// from): a label that starts with an icon is read by the words after it.
const ICONS: std::ops::RangeInclusive<char> = '\u{E000}'..='\u{F8FF}';

/// Whether a character is drawn from the font of icons.
pub(crate) fn is_icon(c: char) -> bool {
    ICONS.contains(&c)
}

/// The arrow the toolkit sets after the words of an item that opens a submenu, which it reads out with them.
const SUBMENU: char = '\u{23F5}';

/// WORDS LOOKED FOR ON SCREEN, in the language of the program.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Wanted<'a> {
    /// The words.
    pub words: &'a str,
}

impl Wanted<'_> {
    /// WHETHER A LABEL SHOWS THE WORDS: the label is the words, or an icon and the words, as a button of the menu and
    /// a row of the tree are written, the arrow of a submenu after them aside.
    #[must_use]
    pub fn on(&self, label: &str) -> bool {
        let bare = label
            .trim_start_matches(|c: char| ICONS.contains(&c) || c.is_whitespace())
            .trim_end_matches(|c: char| c == SUBMENU || c.is_whitespace());
        !self.words.is_empty() && (label == self.words || bare == self.words)
    }
}

impl Driver {
    /// The words of a key of the catalogue, in the language of the program.
    #[must_use]
    pub fn say(&self, key: Key) -> String {
        self.harness.say(&Phrase::new(key))
    }

    /// The words of a message key with no arguments.
    #[must_use]
    pub fn say_message(&self, key: &MessageKey) -> String {
        self.harness.say(&Phrase::of_key(key.clone()))
    }

    /// Every widget of the last frame showing `words`, in the order of the tree (a popup's after the window's): the
    /// buttons, rows and fields by their labels, the captions by their values.
    #[must_use]
    pub fn widgets(&self, words: &str) -> Vec<SeenNode> {
        let wanted = Wanted { words };
        self.harness
            .seen()
            .nodes
            .iter()
            .filter(|node| words_of(node).is_some_and(|said| wanted.on(said)))
            .cloned()
            .collect()
    }

    /// The widget showing `words` that a press reaches, standing on top: the last of the tree (where a popup or a menu
    /// opened over the window stands) that is not a bare label; a label only when nothing else shows the words.
    #[must_use]
    pub fn widget(&self, words: &str) -> Option<SeenNode> {
        let shown: Vec<SeenNode> = self.widgets(words).into_iter().filter(|node| node.bounds.is_some()).collect();
        let pressable = shown.iter().rev().find(|node| node.role != LABEL).cloned();
        pressable.or_else(|| shown.last().cloned())
    }

    /// EVERY CAPTION SHOWING `words` among what `takes` lets through, in the order of the tree: the labels; where none
    /// writes them, the drop-down lists showing them (the sign "R" / "\u{d8}" that leads a round size); else the last
    /// widget of the words.
    fn captions(&self, words: &str, takes: impl Fn(egui::Rect) -> bool) -> Vec<SeenNode> {
        let inside = |node: &SeenNode| node.bounds.is_some_and(&takes);
        let shown: Vec<SeenNode> = self.widgets(words).into_iter().filter(inside).collect();
        let labels: Vec<SeenNode> = shown.iter().filter(|node| node.role == LABEL).cloned().collect();
        if !labels.is_empty() {
            return labels;
        }
        let lists: Vec<SeenNode> = self.list_nodes(words).filter(|node| inside(node)).cloned().collect();
        if lists.is_empty() { shown.last().cloned().into_iter().collect() } else { lists }
    }

    /// The caption showing `words`: the last of them ([`Driver::captions`]).
    pub(crate) fn caption(&self, words: &str) -> Option<SeenNode> {
        self.captions(words, |_| true).pop()
    }

    /// The middle of the widget showing `words`.
    ///
    /// # Errors
    /// [`DriverError::NoSuchWords`] when none shows them.
    pub fn place_of(&self, words: &str) -> Result<Pos2, DriverError> {
        self.widget(words)
            .and_then(|node| node.bounds)
            .map(|rect| rect.center())
            .ok_or_else(|| DriverError::NoSuchWords { words: words.to_owned() })
    }

    /// PRESS THE WIDGET showing `words`.
    ///
    /// # Errors
    /// [`DriverError::NoSuchWords`] when none shows them.
    pub fn press_words(&mut self, words: &str) -> Result<(), DriverError> {
        let at = self.place_of(words)?;
        self.click(at)
    }

    /// PRESS THE WIDGET showing the words of `key`.
    ///
    /// # Errors
    /// [`DriverError::NoSuchWords`] when none shows them.
    pub fn press(&mut self, key: Key) -> Result<(), DriverError> {
        let words = self.say(key);
        self.press_words(&words)
    }

    /// PRESS THE BUTTON OF THE BAR OF THE COMMAND IN HAND showing the words of `key`: the box at the geometry shows
    /// buttons of the same words (its Cancel steps back where the bar's puts the tool down), and which of the two a
    /// frame lists last follows the order of the layers, so the bar's is taken by where it stands.
    ///
    /// # Errors
    /// [`DriverError::NoSuchWords`] when the bar of the command shows no such button.
    pub fn press_on_command_bar(&mut self, key: Key) -> Result<(), DriverError> {
        let words = self.say(key);
        let at = self.command_bar_place(&words).ok_or(DriverError::NoSuchWords { words })?;
        self.click(at)
    }

    /// Where the bar of the command shows a button of `words`, if it does: the one door that tells a button of the bar
    /// from a button elsewhere with the same words (the Cancel of the bar and the Cancel of a box).
    pub(crate) fn command_bar_place(&self, words: &str) -> Option<Pos2> {
        self.on_command_bar(words)
            .into_iter()
            .filter(|node| node.role != LABEL)
            .find_map(|node| node.bounds)
            .map(|rect| rect.center())
    }

    /// WHETHER THE BAR OF THE COMMAND SHOWS `words`, read by where they stand: the bar lays its ends first and its
    /// words after them.
    #[must_use]
    pub fn command_bar_shows(&self, words: &str) -> bool {
        !self.on_command_bar(words).is_empty()
    }

    /// WHERE THE BAR OF THE COMMAND SHOWS `words` FIRST: the leftmost widget of those words standing on it, a label
    /// too, as the name of the tool at its head stands before a choice of the same words in a list; `None` when the
    /// bar shows no such words.
    pub(crate) fn command_bar_rect(&self, words: &str) -> Option<egui::Rect> {
        self.on_command_bar(words).into_iter().filter_map(|node| node.bounds).min_by(|a, b| a.min.x.total_cmp(&b.min.x))
    }

    /// The widgets showing `words` ([`Driver::widgets`]) that stand on the bar of the command.
    fn on_command_bar(&self, words: &str) -> Vec<SeenNode> {
        let Some(bar) = self.harness.panel_laid(COMMAND_BAR) else { return Vec::new() };
        self.widgets(words)
            .into_iter()
            .filter(|node| node.bounds.is_some_and(|rect| bar.contains(rect.center())))
            .collect()
    }

    /// WHERE THE DROP-DOWN LIST SHOWING `current` STANDS: a list of a mode group shows the choice in force as its
    /// value; the one on the command bar first, else one at the geometry or in the box. A caption or a command of the
    /// same words is no list.
    #[must_use]
    pub fn list_showing(&self, current: &str) -> Option<egui::Rect> {
        let lists = self.lists_showing(current);
        let bar = self.harness.panel_laid(COMMAND_BAR);
        let on_bar = lists.iter().find(|rect| bar.is_some_and(|bar| bar.contains(rect.center())));
        on_bar.or_else(|| lists.first()).copied()
    }

    /// Where every drop-down list showing `current` stands, in the order drawn.
    pub(crate) fn lists_showing(&self, current: &str) -> Vec<egui::Rect> {
        self.list_nodes(current).filter_map(|node| node.bounds).collect()
    }

    /// Every drop-down list showing `current`, in the order drawn: the toolkit writes the choice shown into the value
    /// of a list and leaves its label empty.
    fn list_nodes(&self, current: &str) -> impl Iterator<Item = &SeenNode> {
        let nodes = self.harness.seen().nodes.iter();
        nodes.filter(move |node| node.role == COMBO_BOX && node.value.as_deref() == Some(current))
    }

    /// THE WORDS OF EVERY CHOICE THE DROP-DOWN LISTS ON SCREEN OFFER: each list opened, the words of its popup read,
    /// and the list closed again by a second click, as a person looks at what a list holds.
    ///
    /// # Errors
    /// [`DriverError::StillBusy`] when the program does not come to rest after a click.
    pub fn listed_choices(&mut self) -> Result<Vec<String>, DriverError> {
        let lists: Vec<Pos2> = self
            .harness
            .seen()
            .nodes
            .iter()
            .filter(|node| node.role == COMBO_BOX)
            .filter_map(|node| node.bounds)
            .map(|rect| rect.center())
            .collect();
        let mut words = Vec::new();
        for at in lists {
            let popup = self.popup_opened(at)?;
            words.extend(popup.into_iter().filter(|node| node.role != LABEL).filter_map(|node| node.label));
            self.click(at)?;
        }
        Ok(words)
    }

    /// THE WIDGETS A CLICK AT `at` OPENS: the list (or the menu) at `at` pressed, and what the frame after it holds
    /// that the frame before did not - the widgets of its popup, a widget of the ribbon of the same words aside.
    ///
    /// # Errors
    /// [`DriverError::StillBusy`] when the program does not come to rest after the click.
    pub fn popup_opened(&mut self, at: Pos2) -> Result<Vec<SeenNode>, DriverError> {
        let before = self.harness.seen().nodes.clone();
        self.click(at)?;
        Ok(self
            .harness
            .seen()
            .nodes
            .iter()
            .filter(|node| node.bounds.is_some() && !before.contains(node))
            .cloned()
            .collect())
    }

    /// DOUBLE-CLICK THE WIDGET showing `words`: a row of the tree steps into its part, opens its sketch, reopens its
    /// node.
    ///
    /// # Errors
    /// [`DriverError::NoSuchWords`] when none shows them.
    pub fn double_click_words(&mut self, words: &str) -> Result<(), DriverError> {
        let at = self.place_of(words)?;
        self.double_click(at)
    }

    /// PRESS A WAY THROUGH THE MENUS: each key's words pressed in turn (the menu, then its item). An item is pressed
    /// among the widgets the press before it brought up, so a button of the bar with the same words (the assembly's
    /// "New part" beside the File menu's) is never taken for it.
    ///
    /// # Errors
    /// [`DriverError::NoSuchWords`] for the first item not on screen.
    pub fn menu(&mut self, way: &[Key]) -> Result<(), DriverError> {
        let words: Vec<String> = way.iter().map(|key| self.say(*key)).collect();
        self.menu_words(&words)
    }

    /// WALK DOWN THE MENUS BY THEIR WORDS as shown: the title of the bar, then each item under it, as [`Driver::menu`]
    /// does by keys.
    ///
    /// # Errors
    /// [`DriverError::NoSuchWords`] when a title or an item is not on screen.
    pub fn menu_words(&mut self, way: &[String]) -> Result<(), DriverError> {
        let mut before: Vec<SeenNode> = Vec::new();
        for (place, words) in way.iter().enumerate() {
            let words = words.clone();
            let at = if place == 0 {
                self.place_of(&words)?
            } else {
                self.widgets(&words)
                    .into_iter()
                    .rev()
                    .filter(|node| !before.contains(node))
                    .find_map(|node| node.bounds)
                    .map(|rect| rect.center())
                    .ok_or_else(|| DriverError::NoSuchWords { words: words.clone() })?
            };
            before.clone_from(&self.harness.seen().nodes);
            self.click(at)?;
        }
        Ok(())
    }

    /// THE CROSS THAT LETS GO OF WHAT A SLOT HOLDS, on the bar right after the slot's readout `readout` (the readout's
    /// words end with it, after the glyph of the slot): two slots may read alike (the sketch and the axis of a
    /// revolution, "selected: 1"), and only the one that offers a reset has a cross there. The cross of a value laid on
    /// a row of its own ("Point 1" of a fillet) stands right after the row's words the same way.
    #[must_use]
    pub fn slot_reset(&self, readout: &str) -> Option<egui::Rect> {
        let nodes = &self.harness.seen().nodes;
        let crosses: Vec<egui::Rect> = nodes
            .iter()
            // the cross alone, or the cross before the words the tool gives the reset ("X/Y" of a revolution)
            .filter(|node| node.label.as_deref().is_some_and(|label| label.starts_with(egui_phosphor::regular::X)))
            .filter_map(|node| node.bounds)
            .collect();
        nodes
            .iter()
            .filter(|node| words_of(node).is_some_and(|said| said.ends_with(readout)))
            .filter_map(|node| node.bounds)
            .find_map(|words| {
                let after = crosses.iter().copied().filter(|cross| {
                    (cross.center().y - words.center().y).abs() < SAME_LINE
                        && cross.left() >= words.right()
                        && cross.left() - words.right() < RIGHT_AFTER
                });
                // the nearest one: "Cancel" of the ends of the bar starts with a cross too
                after.min_by(|one, other| one.left().total_cmp(&other.left()))
            })
    }

    /// THE FIELD OF TEXT standing after the caption `caption`: the nearest field on the caption's line to its right, or
    /// right under it.
    #[must_use]
    pub fn field_after(&self, caption: &str) -> Option<SeenNode> {
        let label = self.caption(caption)?.bounds?;
        self.field_beside(label, |_| true)
    }

    /// THE FIELD OF THE TOOL IN HAND after the caption `caption`, read in the view only: every field of a tool stands
    /// at the geometry, and a panel beside the view may show the same caption (the value of a dimension listed in the
    /// panel of the sketch) - typing there changed another record. Measured on the fixtures: the height of the
    /// rectangle went into the width listed in the panel, and every block came out 30 x 30 instead of 40 x 30.
    pub fn field_at_geometry(&mut self, caption: &str) -> Option<SeenNode> {
        self.field_where(caption, Where::View)
    }

    /// THE NUMBER THE FIELD `field` OF THE TOOL IN HAND SHOWS, read off the window at the geometry by its caption as
    /// the person reads it: its unit left off, a decimal comma read as a point. `None` with nothing in hand, the field
    /// not shown, or no number in it.
    pub fn field_number(&mut self, field: &qymcad_tool::FieldKey) -> Option<f64> {
        let caption = self
            .harness()
            .held(|tool| {
                tool.shown_fields().iter().find(|spec| spec.key == *field).map(|spec| tool.derived.field_words(spec))
            })
            .flatten()?;
        let words = self.harness().say(&caption);
        let text = self.field_at_geometry(&words).and_then(|node| node.value)?;
        let number: String = text.chars().take_while(|c| c.is_ascii_digit() || matches!(c, '.' | '-' | ',')).collect();
        number.replace(',', ".").parse().ok()
    }

    /// EVERY FIELD AT THE GEOMETRY after a caption `caption`: a box that writes the caption twice (the X of an origin
    /// and the X of a direction) holds a field after each.
    pub fn fields_at_geometry(&mut self, caption: &str) -> Vec<SeenNode> {
        self.fields_where(caption, Where::View)
    }

    /// THE FIELD OF A PANEL after the caption `caption`, read outside the view only: a card's field whose caption the
    /// view also writes (the X, Y and Z of a datum point beside the axes of the view).
    pub fn field_in_panels(&mut self, caption: &str) -> Option<SeenNode> {
        self.field_where(caption, Where::Panels)
    }

    /// The field after the last caption `caption` shown where `place` says, among the fields shown there.
    fn field_where(&mut self, caption: &str, place: Where) -> Option<SeenNode> {
        self.fields_where(caption, place).pop()
    }

    /// THE FIELDS AFTER EVERY CAPTION `caption` shown where `place` says, in the order of the captions
    /// ([`Driver::captions`]).
    fn fields_where(&mut self, caption: &str, place: Where) -> Vec<SeenNode> {
        // the panels stand over the view: a field is of the view where no panel covers it
        let Ok(view) = self.view().map(|view| view.clear) else { return Vec::new() };
        let inside = |rect: egui::Rect| view.contains(qymcad_ui::screen_of(rect.center())) == (place == Where::View);
        let captions = self.captions(caption, inside);
        captions.iter().filter_map(|node| node.bounds).filter_map(|label| self.field_beside(label, inside)).collect()
    }

    /// The nearest field standing after `label`, on its line to its right or right under it, among those `takes`.
    pub(crate) fn field_beside(&self, label: egui::Rect, takes: impl Fn(egui::Rect) -> bool) -> Option<SeenNode> {
        let from = label.right_center();
        // A field stands after its caption on the caption's line to its right, or right under it.
        let beside = |field: egui::Rect| {
            let on_line = field.center().y >= label.top() && field.center().y <= label.bottom();
            let under = field.top() >= label.top() && field.left() <= label.right();
            (on_line && field.left() >= label.left()) || under
        };
        let on_line = |node: &SeenNode| {
            node.bounds.is_some_and(|field| field.center().y >= label.top() && field.center().y <= label.bottom())
        };
        // a field on the caption's line before one under it, the nearest of them to the caption
        let nearest = |nodes: Vec<&SeenNode>| {
            nodes.into_iter().min_by(|a, b| distance(a, from).total_cmp(&distance(b, from))).cloned()
        };
        let fields: Vec<&SeenNode> =
            self.text_fields().filter(|node| node.bounds.is_some_and(|rect| takes(rect) && beside(rect))).collect();
        nearest(fields.iter().copied().filter(|node| on_line(node)).collect())
            .or_else(|| nearest(fields.iter().copied().filter(|node| !on_line(node)).collect()))
    }

    /// TYPE TEXT INTO THE FIELD after a caption: the field clicked, its text replaced.
    ///
    /// # Errors
    /// [`DriverError::NoSuchWords`] when no field stands after the caption.
    pub fn fill_field(&mut self, entry: &Entry<'_>) -> Result<(), DriverError> {
        let field = self
            .field_after(entry.caption)
            .and_then(|node| node.bounds)
            .ok_or_else(|| DriverError::NoSuchWords { words: entry.caption.to_owned() })?;
        self.type_over(field, entry.text)
    }

    /// Every field of text on screen.
    pub fn text_fields(&self) -> impl Iterator<Item = &SeenNode> + '_ {
        self.harness.seen().nodes.iter().filter(|node| node.role == TEXT_INPUT)
    }

    /// The fields of text whose middle stands inside `window`.
    pub fn text_fields_in(&self, window: egui::Rect) -> impl Iterator<Item = &SeenNode> + '_ {
        self.text_fields().filter(move |node| node.bounds.is_some_and(|rect| window.contains(rect.center())))
    }

    /// THE FIELD OF TEXT AT `field` CLICKED AND `text` TYPED OVER WHAT IT SHOWS, the keyboard left in it.
    ///
    /// # Errors
    /// The refusal of the click or of the keys.
    pub fn type_over(&mut self, field: egui::Rect, text: &str) -> Result<(), DriverError> {
        self.click(field.center())?;
        self.replace_text(text)
    }

    /// RUN A COMMAND of the registry as a person does: its button when one stands on screen, else through the search
    /// of the commands (its name typed, its row pressed).
    ///
    /// # Errors
    /// [`DriverError::NoSuchCommand`] when the registry holds no such command or neither door shows it.
    pub fn run_command(&mut self, command: &CommandId) -> Result<(), DriverError> {
        let missing = || DriverError::NoSuchCommand { command: command.clone() };
        let name = self.harness.commands().into_iter().find(|row| row.command == *command).map(|row| row.name);
        let name = name.ok_or_else(missing)?;
        let missed = |error| if matches!(error, DriverError::NoSuchWords { .. }) { missing() } else { error };
        // a command of the workbench worked in named alike stands under the same words ("Circular pattern" of a sketch
        // and of a part): the search lists both, those of the workbench worked in first
        let worked_in = self.harness.bench();
        let mut here: Vec<_> = self.harness.commands().into_iter().filter(|row| row.name == name).collect();
        here.sort_by_key(|row| Some(&row.bench) != worked_in.as_ref());
        let under_another = worked_in.as_ref() != Some(&command.bench)
            && here.first().is_some_and(|row| Some(&row.bench) == worked_in.as_ref());
        if let (true, Some(place)) = (under_another, here.iter().position(|row| row.command == *command)) {
            return self.search_for_row(&name, place).map_err(missed);
        }
        // A button laid past the edge of the window is no door a person can press: the search is.
        // Its button on the bar of the tools first, a square of an icon: the words of a row elsewhere (a constraint
        // listed in the properties) may be the same as the name of a command.
        if let Some(rect) = self.bar_button(&name).and_then(|node| node.bounds) {
            return self.click(rect.center());
        }
        // A command the bar has no room for stands in the menu of its "more" button, as the person finds it there.
        if let MoreList::Lists(row) = self.more_lists(&name)? {
            return self.click(row.at);
        }
        if let Some(at) = self.pressable(&name) {
            return self.click(at);
        }
        // A search that lists no row is no door of this command; every other fault of the gestures is its own.
        self.search_for(&name).map_err(missed)
    }

    /// WHETHER THE "MORE" LIST OF THE BAR LISTS `name`: the list opened by its button, as a person looks there for a
    /// command the bar has no room for. A row of the name the list shows is left open for its click; a list without it
    /// is closed by its button again, as a person who did not find the command there closes it: Esc with nothing in
    /// hand would also let the selection go.
    ///
    /// # Errors
    /// What a click of the button of the list meets.
    pub fn more_lists(&mut self, name: &str) -> Result<MoreList, DriverError> {
        let Some(more) = self.pressable(&self.say(key!("bar-more-hint"))) else { return Ok(MoreList::NoList) };
        let before = self.widgets(name);
        self.click(more)?;
        let listed = self.widgets(name).into_iter().find(|node| !before.contains(node) && on_window(node));
        if let Some(at) = listed.and_then(|node| node.bounds).map(|rect| rect.center()) {
            return Ok(MoreList::Lists(MoreRow { at, button: more }));
        }
        self.click(more)?;
        Ok(MoreList::Lacks)
    }

    /// THE BUTTON OF THE BAR OF THE TOOLS showing `words`: a square of an icon inside the window - a chip of a tool's
    /// bar, a row of the properties or of a menu may say the same words and is no such button. `None` when no button
    /// of a bar shows them: one the bar had no room for stands in its "More" list.
    #[must_use]
    pub fn bar_button(&self, words: &str) -> Option<SeenNode> {
        self.widgets(words)
            .into_iter()
            .filter(|node| node.role == BUTTON && on_window(node))
            .find(|node| node.bounds.is_some_and(|rect| (rect.width() - rect.height()).abs() < SQUARE_SLACK))
    }

    /// Where the button or the menu item named `name` stands in the window; `None` when none stands there.
    fn pressable(&self, name: &str) -> Option<Pos2> {
        self.widgets(name)
            .into_iter()
            .find(|node| node.role == BUTTON && on_window(node))
            .and_then(|node| node.bounds)
            .map(|rect| rect.center())
    }

    /// TAKE A TOOL by the command that takes it (the one with no preset first), and check it is in hand.
    ///
    /// # Errors
    /// [`DriverError::NoCommandFor`] when no command takes it; [`DriverError::NotTaken`] when it is not in hand after.
    pub fn take(&mut self, tool: &ToolId) -> Result<(), DriverError> {
        let command = self.command_taking(tool)?.command;
        if self.tool_in_hand().as_ref() == Some(tool) {
            return Ok(());
        }
        self.take_with(tool, &command)
    }

    /// `command` run and `tool` in hand after it.
    fn take_with(&mut self, tool: &ToolId, command: &CommandId) -> Result<(), DriverError> {
        // no button of the window is reached with the button of a drag held: the drag is given up first
        if self.dragging() {
            self.escape()?;
        }
        self.run_command(command)?;
        if self.tool_in_hand().as_ref() == Some(tool) {
            Ok(())
        } else {
            Err(DriverError::NotTaken { tool: tool.clone() })
        }
    }

    /// TAKE `tool` BY ITS COMMAND THAT PRESETS `mode`: the circular pattern of components, whose kind no list offers.
    ///
    /// # Errors
    /// [`DriverError::NoCommandFor`] when no command of the tool presets the mode; [`DriverError::NotTaken`] when the
    /// tool is not in hand after it.
    pub fn take_named(&mut self, tool: &ToolId, mode: &qymcad_tool::ModeIs) -> Result<(), DriverError> {
        let presets = |row: &qymcad::harness::CommandSeen| match &row.runs {
            Runs::Tool(run) => {
                run.tool == *tool && run.preset.as_ref().is_some_and(|preset| preset.modes.contains(mode))
            }
            Runs::Action(_) | Runs::Press(_) => false,
        };
        let row = self.harness.commands().into_iter().find(presets);
        let command = row.ok_or_else(|| DriverError::NoCommandFor { tool: tool.clone() })?.command;
        self.take_with(tool, &command)
    }

    /// THE COMMAND THAT TAKES `tool` as a person finds the tool: the one that takes it bare, else one of its presets.
    ///
    /// # Errors
    /// [`DriverError::NoCommandFor`] when no command takes it.
    pub(crate) fn command_taking(&self, tool: &ToolId) -> Result<qymcad::harness::CommandSeen, DriverError> {
        let commands = self.harness.commands();
        let takes = |preset: Preset| {
            commands.iter().find(|row| match &row.runs {
                Runs::Tool(run) => run.tool == *tool && (preset == Preset::Any || run.preset.is_none()),
                Runs::Action(_) | Runs::Press(_) => false,
            })
        };
        takes(Preset::None)
            .or_else(|| takes(Preset::Any))
            .cloned()
            .ok_or_else(|| DriverError::NoCommandFor { tool: tool.clone() })
    }

    /// Whether a command row of the registry takes `tool`.
    #[must_use]
    pub fn commands_take(&self, tool: &ToolId) -> bool {
        self.harness.commands().iter().any(|row| match &row.runs {
            Runs::Tool(run) => run.tool == *tool,
            Runs::Action(_) | Runs::Press(_) => false,
        })
    }

    /// Whether the command that takes the tool stands and may run now.
    #[must_use]
    pub fn may_take(&self, tool: &ToolId) -> bool {
        self.command_taking(tool).is_ok_and(|row| self.harness.lacks(&row.command).is_none())
    }

    /// The tool in hand.
    #[must_use]
    pub fn tool_in_hand(&self) -> Option<ToolId> {
        self.harness.held(|tool| tool.spec.id.clone())
    }

    /// HOW MANY VALUES THE TOOL IN HAND HOLDS in all its slots together; `None` with no tool in hand, so a count of
    /// none is never read off a tool that fell out of the hand. One slot is counted by [`Driver::held_count`].
    #[must_use]
    pub fn values_held(&self) -> Option<usize> {
        self.harness.held(|tool| tool.state.slots.values().map(|fill| fill.values().len()).sum())
    }

    /// HOW MANY EDGES THE TOOL IN HAND LIGHTS as the ones it will take beyond its clicks, before Enter
    /// (`Derived::taken`); none with no tool in hand.
    #[must_use]
    pub fn edges_lit(&self) -> usize {
        self.harness.held(|tool| tool.derived.taken.len()).unwrap_or(0)
    }

    /// Whether the tool in hand holds a step it made until Enter, taken back when it is put down (a joint made at its
    /// second click).
    #[must_use]
    pub fn holds_made_step(&self) -> bool {
        self.harness.held(|tool| tool.derived.takes_back == qymcad_tool::TakesBack::MadeStep) == Some(true)
    }

    /// WHETHER ESC NOW TAKES BACK THE SKETCH OPEN: nothing in hand, nothing selected, and the sketch open is new with
    /// nothing drawn in it - left by Esc it is taken back with the step that made it, opened by mistake. A sketch made
    /// earlier and reopened empty is not taken back; a take-back that leaves the document as it was is read as such.
    #[must_use]
    pub fn esc_takes_back_sketch(&self) -> bool {
        self.tool_in_hand().is_none()
            && self
                .harness
                .read(|read| {
                    read.selection().is_empty() && read.sketch_scope().is_some_and(|sketch| read.sketch_as_made(sketch))
                })
                .unwrap_or(false)
    }

    /// A DRAG STILL HELD GIVEN UP by Esc: whatever the tool did with it, the button comes up; nothing without a drag.
    ///
    /// # Errors
    /// [`DriverError::StillBusy`] when the program does not come to rest after the key.
    pub fn give_up_drag(&mut self) -> Result<(), DriverError> {
        if self.dragging() {
            self.escape()?;
        }
        Ok(())
    }

    /// PUT THE TOOL IN HAND DOWN: Esc until nothing is in hand, at most as many times as a tool has steps back - one
    /// out of a field, one for each value its slots hold, and the tool put down.
    ///
    /// # Errors
    /// [`DriverError::StillBusy`] when the program does not come to rest after a key; [`DriverError::StillInHand`] when
    /// the tool is still in hand after every Esc it was given.
    pub fn put_down(&mut self) -> Result<(), DriverError> {
        self.give_up_drag()?;
        let held = u32::try_from(self.values_held().unwrap_or(0)).unwrap_or(u32::MAX);
        let tries = PUT_DOWN_TRIES.saturating_add(held);
        for _ in 0..tries {
            if self.tool_in_hand().is_none() {
                return Ok(());
            }
            self.escape()?;
        }
        match self.tool_in_hand() {
            None => Ok(()),
            Some(tool) => Err(DriverError::StillInHand { tool, escapes: tries }),
        }
    }
}

/// The key of the panel of the bar of the command in hand, as the program lays it.
const COMMAND_BAR: &str = "command_bar";

/// Whether a widget stands inside the window, where a person can press it.
pub(crate) fn on_window(node: &SeenNode) -> bool {
    let window = egui::Rect::from_min_size(Pos2::ZERO, egui::vec2(SCREEN.width, SCREEN.height));
    node.bounds.is_some_and(|rect| window.contains(rect.center()))
}

/// HOW FAR A WIDGET STANDS FROM A POINT, to its nearest edge; a widget with no place stands nowhere near. Measured to
/// the centre, the name field of a card (8 px after its caption, 232 px wide) stood farther than the field of X under
/// it (97 px to its edge, 60 px wide), and the name was typed into X.
fn distance(node: &SeenNode, from: Pos2) -> f32 {
    node.bounds.map_or(f32::INFINITY, |rect| rect.distance_to_pos(from))
}

/// What the "More" list of the bar of tools holds of a name ([`Driver::more_lists`]).
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum MoreList {
    /// The bar shows no "More" button: every command it holds stands on it.
    NoList,
    /// The list, left open, lists the name.
    Lists(MoreRow),
    /// The list does not list the name; it is closed again.
    Lacks,
}

/// The row of a name the open "More" list shows, and the button that opened the list, which closes it again.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MoreRow {
    /// Where the row stands.
    pub at: Pos2,
    /// Where the "More" button stands.
    pub button: Pos2,
}

/// Text for the field after a caption.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Entry<'a> {
    /// The caption's words.
    pub caption: &'a str,
    /// The text typed.
    pub text: &'a str,
}

/// How far the width and the height of a button of the bar of the tools may differ, points: its frame is a square of
/// the side the settings give; a row of a list or a menu is many times wider than high.
const SQUARE_SLACK: f32 = 2.0;

/// The most Esc a tool is put down with: a step back out of a field, out of the last pick of each of a few slots, and
/// the tool put down.
const PUT_DOWN_TRIES: u32 = 6;

/// Which commands of a tool a take looks among.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Preset {
    /// Only the command that takes the tool as it is.
    None,
    /// Any command that takes the tool.
    Any,
}

/// Where a field is looked for: in the view, or in the panels beside it.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Where {
    View,
    Panels,
}
