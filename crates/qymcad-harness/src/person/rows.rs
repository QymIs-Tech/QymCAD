//! The buttons and the menus of the rows of the lists of the panels, pressed as a person presses them: found by the
//! words the row shows and the glyph of the button on its line, or the words of the entry.

use egui::Pos2;

use crate::driver::Driver;
use crate::error::DriverError;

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
