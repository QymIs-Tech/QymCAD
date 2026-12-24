//! The widgets of the program, drawn with egui.
//!
//! Every widget is pure: it is drawn from read-only data and a state its caller owns, and it answers what the person
//! did as a typed event. None writes the document, the settings or the toolkit's memory as a store of its own state.
//!
//! - [`expr_field`]: THE value field - a number or a formula, with the completion of value names, Escape that gives
//!   back what the document holds, Enter, Tab and a click elsewhere that commit, and a refusal that keeps the text and
//!   the caret and says why under the field. Its state is a [`FieldState`] the caller keeps; it is told what the
//!   document holds and how a text is judged by a [`FieldContext`].
//! - [`number_field`]: a number with limits and no names to read, through the same field.
//! - [`choice`]: one of named variants; [`icon_button`]: a button with an icon and words on hover.
//! - [`say`], [`tone_mark`]: a notice in words, or its mark alone; [`look_of`]: the only place a tone picks its colour
//!   and icon.
//! - [`visuals_of`]: the toolkit's look made from a colour scheme; [`colour`]: the only conversion of a scheme colour
//!   into a toolkit colour, which the 3D area reads too.
//! - [`markdown`]: the drawing of a help article from its parsed blocks.
//! - [`settings_window`]: the settings window drawn from the rows of the settings, answering [`SettingsAsk`]s.
//! - THE FRAME OF THE TOOL IN HAND, drawn from the host's read side (`qymcad_tool::ToolView`): [`draw_bar`],
//!   [`draw_box`] (laid by [`place_box`], clear of the handles the view laid), [`draw_plate`] and [`tool_keys`];
//!   each answers `qymcad_tool::ToolEvent`s and never changes the host. What the frame keeps between frames is a
//!   [`ToolFrameState`] the caller owns. The handles are the view's own, drawn and hit from the one value its picker
//!   reads; the frame draws none of its own.
//! - [`declared_panel`], [`declared_card`]: a workbench's declared rows drawn, answering [`DeclaredEvent`]s.
//!
//! Every word on screen comes from the catalogue through [`qymcad_words::Words`]; every glyph is a glyph of the
//! toolkit's icon font or a tool icon an icon theme resolved.

mod carry;
mod choice;
mod declared;
mod drawing;
mod edge;
mod field;
mod found;
mod frame;
mod icon;
mod icon_page;
mod icon_tools;
mod list_heads;
mod list_rows;
mod look;
mod markdown;
mod menu_rows;
mod names;
mod number;
mod profile_row;
mod rebuild_sign;
mod rename_row;
mod scheme_page;
mod settings;
mod spinner;
mod start_splash;
mod tab_strip;
mod text_rows;
mod voice;

pub use carry::{Aim, CarryNews, Drops, LaidRow, Landed, LetGo, RowCarry, zone_at};
pub use choice::{ChoiceList, Labelled, Offer, choice, choices_of};
pub use declared::{
    BodyPictures, DeclaredEvent, DeclaredLook, DeclaredState, DeclaredValues, ItemLetGo, ItemRenamed, ItemRenaming,
    ItemSelected, MenuPlace, PictureAsk, PictureSide, StoredField, TypedName, declared_card, declared_panel,
    stored_field, stored_name, stored_number,
};
pub use edge::{
    Pressed, pos_of, press_of, pressed_chord, rect_of, screen_of, screen_rect_of, selection_modifiers, view_seen_at,
};
pub use field::{
    Completion, Drivers, FieldContext, FieldEvent, FieldState, Focus, Judged, LIST_MAX_ROWS, ListRow, ListState,
    Refused, SaidAt, expr_field,
};
pub use found::{FieldWidth, FoundName, FoundRow, Kept, SearchField, kept_rows};
pub use frame::{
    BarLook, BoxLook, BoxPlacing, CLEARANCE, FIELD_WIDTH, FIRST_SIZE, HandleOnScreen, Laid, Laying, NoPressTips,
    NoToolIcons, PlateLook, PressTips, RestChip, Side, SlotSpot, Spot, Tally, ToolFrameState, ToolIcons, draw_bar,
    draw_box, draw_plate, draw_rest_bar, place_box, plate_words, shape_spot, stood_by, tool_keys,
};
pub use icon::{
    ButtonIcon, ButtonState, ButtonTip, CommandTip, IconButton, ThemeIcon, faded, glyph_words, icon_button,
    icon_widget, install_loaders,
};
pub use icon_page::{IconPageAsk, IconPageState, IconPageView, IconTab, icon_page};
pub use icon_tools::{FolderAsk, FolderNote, FolderTool, PackageAsk, PackagerForm};
pub use list_rows::{glyph_of, tick_box};
pub use look::{INTERFACE_ROLES, Look, colour, left_out, look_of, tone_colour_in, visuals_of, work_look};
pub use markdown::{MarkdownView, Pictures, markdown};
pub use menu_rows::menu_rows;
pub use names::{Listed, NamedRow, names_matching, names_under};
pub use number::{NumberEvent, NumberGiven, NumberView, Step, number_field};
pub use rebuild_sign::{
    REBUILD_SIGN, RebuildRunning, RebuildSign, SAVE_WAIT, SIGN_AFTER, SIGN_HOLDS, SignLook, SignMoment, SignTimes,
    rebuild_sign, rebuild_sign_now, rebuild_sign_shown, save_wait_now, sign_since,
};
pub use rename_row::{RenameLook, RenameNews, RowRename};
pub use scheme_page::{Editing, RoleColour, SchemeEdit, SchemePageState, SchemePageView, scheme_page};
pub use settings::{
    Card, CardSamples, SettingsAsk, SettingsHost, SettingsView, SettingsWindowState, Spread, settings_window,
    settled_page,
};
pub use spinner::{CARD_RING, QUIET_RING, Ring, spinner_at};
pub use start_splash::{START_SPLASH, start_splash_passed_over, start_splash_up};
pub use voice::{NoticeSize, notice_job, say, tone_mark};
