//! The buttons and the menus of the rows of the lists of the panels, pressed as a person presses them: found by the
//! words the row shows and the glyph of the button on its line, or the words of the entry; the tick before a row.

use egui::{Pos2, Rect};
use qymcad::harness::SeenNode;

use crate::driver::Driver;
use crate::error::DriverError;

/// The role the accessibility tree gives a tick.
pub const CHECK_BOX: &str = "CheckBox";

/// A button of a row of a list: the words the row shows and the glyph of the button.
#[derive(Clone, Copy, Debug)]
pub struct RowButton<'a> {
    /// The words of the row.
    pub words: &'a str,
    /// The glyph of its button.
    pub glyph: &'a str,
}

/// An entry of the menu of a row of a list: the words the row shows and the key of the words of the entry.
#[derive(Clone, Copy, Debug)]
pub struct RowEntry<'a> {
    /// The words of the row.
    pub words: &'a str,
    /// The words of the entry.
    pub entry: qymcad_phrase::Key,
}

impl Driver {
    /// THE TICK OF A ROW: of the tick boxes on the line of `line` and left of it, the nearest.
    #[must_use]
    pub fn tick_left_of(&self, line: Rect) -> Option<SeenNode> {
        let on_line =
            |rect: Rect| rect.right() <= line.left() && (rect.center().y - line.center().y).abs() < line.height() / 2.0;
        let gap = |node: &SeenNode| node.bounds.map_or(f32::MAX, |rect| line.left() - rect.right());
        self.harness()
            .seen()
            .nodes
            .iter()
            .filter(|node| node.role == CHECK_BOX && node.bounds.is_some_and(on_line))
            .min_by(|a, b| gap(a).total_cmp(&gap(b)))
            .cloned()
    }

    /// The lowest of the widgets showing `words`: the row of a list, where a title or a card above may show them too.
    #[must_use]
    pub fn lowest_widget(&self, words: &str) -> Option<Rect> {
        let shown = self.widgets(words).into_iter().filter_map(|node| node.bounds);
        shown.max_by(|a, b| a.top().total_cmp(&b.top()))
    }

    /// THE TICK OF THE ROW ON THE LINE OF `line` PRESSED ([`Driver::tick_left_of`]), the click waiting for rest.
    ///
    /// # Errors
    /// [`DriverError::NoTick`] when the line has no tick.
    pub fn press_tick_on(&mut self, line: Rect) -> Result<(), DriverError> {
        let tick = self.tick_left_of(line).and_then(|node| node.bounds).ok_or(DriverError::NoTick { line })?;
        self.click(tick.center())
    }

    /// THE TICK BEFORE THE WORDS OF A ROW PRESSED: on the line of the lowest widget showing `words`
    /// ([`Driver::lowest_widget`]).
    ///
    /// # Errors
    /// [`DriverError::NoSuchWords`] when no widget shows the words; [`DriverError::NoTick`] when its line has no tick.
    pub fn press_row_tick(&mut self, words: &str) -> Result<(), DriverError> {
        let line = self.lowest_widget(words).ok_or_else(|| DriverError::NoSuchWords { words: words.to_owned() })?;
        self.press_tick_on(line)
    }

    /// THE BUTTON SHOWING `glyph` ON THE LINE OF A ROW whose words stand at `row`, right of them: the cross, the swap
    /// of a row of a list of a panel, the one standing on that row's line and not on a neighbour's.
    #[must_use]
    pub fn button_on_row(&self, row: Pos2, glyph: &str) -> Option<Pos2> {
        self.harness()
            .seen()
            .nodes
            .iter()
            .filter(|node| node.label.as_deref() == Some(glyph))
            .filter_map(|node| node.bounds)
            .find(|rect| rect.center().x > row.x && (rect.center().y - row.y).abs() < rect.height())
            .map(|rect| rect.center())
    }

    /// THE ENTRY OF THE MENU OF A ROW PRESSED: the menu opened by the right button on the row - of the widgets showing
    /// its words (the path bar, a card may show them too), the one whose menu has the entry - the program let come to
    /// rest after.
    ///
    /// # Errors
    /// [`DriverError::NoSuchWords`] when no row shows the words, or its menu holds no such entry.
    pub fn row_menu(&mut self, row: RowEntry<'_>) -> Result<(), DriverError> {
        let entry = self.say(row.entry);
        let rows: Vec<_> = self.widgets(row.words).into_iter().filter_map(|node| node.bounds).collect();
        let mut missed = DriverError::NoSuchWords { words: row.words.to_owned() };
        for at in rows {
            match self.menu_item_over(at.center(), &entry) {
                Ok(()) => return self.settle(),
                Err(error) => missed = error,
            }
        }
        Err(missed)
    }

    /// THE BUTTON OF THE ROW SHOWING ITS WORDS PRESSED, the program let come to rest: of the widgets showing them (a
    /// title, the path bar, a card may show them too), the one with that button on its line.
    ///
    /// # Errors
    /// [`DriverError::NoSuchWords`] when no row of those words has the button.
    pub fn press_row_button(&mut self, button: RowButton<'_>) -> Result<(), DriverError> {
        let rows = self.widgets(button.words).into_iter().filter_map(|node| node.bounds);
        let at = rows.map(|row| row.center()).find_map(|row| self.button_on_row(row, button.glyph));
        let at = at.ok_or_else(|| DriverError::NoSuchWords { words: button.words.to_owned() })?;
        self.click(at)?;
        self.settle()
    }
}
