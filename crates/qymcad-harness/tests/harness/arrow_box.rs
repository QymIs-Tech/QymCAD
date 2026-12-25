//! How the box of the tool in hand stands to an arrow of it: by the tip and clear of the arrow, over it, or away.

use qymcad_harness::Driver;

use crate::{arrow_on_screen, laid_handles};

/// An arrow of the tool in hand and the caption of the field its box leads with.
pub(crate) struct ArrowBox<'a> {
    /// The handle of the arrow.
    pub(crate) handle: &'a str,
    /// The caption of the field.
    pub(crate) caption: &'a str,
}

/// How the box of the tool in hand stands to one of its arrows.
pub(crate) struct BoxStand {
    /// The place of the box.
    pub(crate) place: BoxPlace,
    /// Where both stand, in words.
    pub(crate) words: String,
}

/// Where a box stands to an arrow.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum BoxPlace {
    /// Over the arrow, somewhere from its foot to its tip.
    Over,
    /// Clear of the arrow and within [`BY_TIP`] of its tip.
    ByTip,
    /// Clear of the arrow and farther from its tip.
    Away,
}

/// THE BOX OF THE TOOL IN HAND STANDS BY THE TIP OF ITS ARROW, clear of the arrow ([`box_stand`]). A fault in words
/// otherwise.
pub(crate) fn box_by_arrow(driver: &mut Driver, at: &ArrowBox<'_>) -> Result<(), String> {
    let stand = box_stand(driver, at)?;
    if stand.place == BoxPlace::ByTip { Ok(()) } else { Err(stand.words) }
}

/// How the box of the field after the caption, its buttons with it, stands to the arrow; what is not on screen, in
/// words.
pub(crate) fn box_stand(driver: &mut Driver, at: &ArrowBox<'_>) -> Result<BoxStand, String> {
    let ArrowBox { handle, caption } = *at;
    let handles = laid_handles(driver).ok_or("no tool in hand")?;
    let arrow = arrow_on_screen(&handles, handle).ok_or_else(|| format!("no arrow {handle} on screen"))?;
    let foot = qymcad_ui::pos_of(arrow.from);
    let tip = qymcad_ui::pos_of(arrow.to);
    // the field of this caption nearest the tip: a box writing the caption twice (an origin and a direction) holds the
    // one by the arrow and another a few rows down
    let field = driver
        .fields_at_geometry(caption)
        .into_iter()
        .filter_map(|node| node.bounds)
        .min_by(|a, b| a.distance_to_pos(tip).total_cmp(&b.distance_to_pos(tip)));
    let field = field.ok_or_else(|| format!("no field after {caption:?} at the geometry"))?;
    // the box runs from its first field down to its buttons, which stand under the fields at the geometry: a box left of
    // the tip is nearest it by the one on the right
    let under = |words: qymcad_phrase::Key| {
        let of_field = |rect: &egui::Rect| rect.distance_to_pos(field.center());
        let buttons = driver.widgets(&driver.say(words)).into_iter().filter_map(|node| node.bounds);
        let under = buttons.filter(|rect| rect.top() > field.bottom());
        under.min_by(|a, b| of_field(a).total_cmp(&of_field(b)))
    };
    let buttons = [under(qymcad_phrase::key!("cmd-apply-enter")), under(qymcad_phrase::key!("cmd-cancel-esc"))];
    let whole = buttons.into_iter().flatten().fold(field, egui::Rect::union);
    let from_tip = whole.distance_to_pos(tip);
    let over = (0_u8..=10).any(|step| whole.contains(foot.lerp(tip, f32::from(step) / 10.0)));
    Ok(BoxStand {
        place: match over {
            true => BoxPlace::Over,
            false if from_tip <= BY_TIP => BoxPlace::ByTip,
            false => BoxPlace::Away,
        },
        words: format!("the box {whole:?} stands {from_tip} points from the tip {tip:?} of the arrow from {foot:?}"),
    })
}

/// The farthest a box by an arrow stands from the arrow's tip, points: the rings and the arrow it stands clear of reach
/// some 60 about it.
const BY_TIP: f32 = 80.0;
