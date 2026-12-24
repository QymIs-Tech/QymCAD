//! The rows of a menu. The one job owned here: [`menu_rows`], each row on one line however narrow the menu shown before
//! it was.

/// THE ROWS OF A MENU STAND ON ONE LINE EACH: called first in the filling of every menu and every submenu, a submenu
/// being an area of its own that takes no style from the menu it opens from. The toolkit keeps the size of a menu by
/// its id and lays the next opening in it, so rows that wrap stay as narrow as the narrowest menu shown there. Reported
/// behaviour: after a menu of one short item the next one stood 70 points wide, its words broken in the middle.
pub fn menu_rows(ui: &mut egui::Ui) {
    ui.style_mut().wrap_mode = Some(egui::TextWrapMode::Extend);
}
