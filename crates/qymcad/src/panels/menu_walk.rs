//! THE MENU BAR WALKED BY HOVER: once a menu of the bar is open, the pointer passing over another title of the bar
//! opens that one in its place, on the very frame the pointer arrives, until a click outside or an item chosen closes
//! the menu - as menu bars behave everywhere. The toolkit's menu button toggles its own menu on a click and knows
//! nothing of its neighbours (Reported behaviour: a menu opened by a click, the pointer led to the next title, and
//! nothing opened).
//!
//! The titles of the frame before are kept in the toolkit's memory, so the hand-over is decided before the bar is drawn
//! and the menu handed to is drawn in the same frame.

use egui::{Context, Id, Popup, Rect, Response};

/// Where the titles of the bar stood in the frame before, kept in the toolkit's memory under [`TITLES`].
#[derive(Clone, Debug, Default)]
struct Titles {
    titles: Vec<Title>,
}

/// A title of the bar: where it stands and the menu it opens.
#[derive(Clone, Copy, Debug)]
struct Title {
    rect: Rect,
    popup: Id,
}

/// The key the titles are kept under.
fn titles_key() -> Id {
    Id::new("qymcad-menu-bar-titles")
}

/// HAND THE OPEN MENU OVER to the title under the pointer, before the bar is drawn: with a menu of the bar open, the
/// pointer over another title opens that one instead.
pub(crate) fn hand_over(ctx: &Context) {
    let Titles { titles } = ctx.data(|data| data.get_temp::<Titles>(titles_key())).unwrap_or_default();
    let Some(open) = titles.iter().find(|title| Popup::is_id_open(ctx, title.popup)) else { return };
    let Some(pointer) = ctx.pointer_hover_pos() else { return };
    if let Some(under) = titles.iter().find(|title| title.rect.contains(pointer) && title.popup != open.popup) {
        Popup::open_id(ctx, under.popup);
    }
}

/// KEEP THE TITLES the bar drew this frame, for the hand-over of the next.
pub(crate) fn keep_titles(ctx: &Context, drawn: &[Response]) {
    let titles = drawn
        .iter()
        .map(|response| Title { rect: response.rect, popup: Popup::default_response_id(response) })
        .collect();
    ctx.data_mut(|data| data.insert_temp(titles_key(), Titles { titles }));
}
