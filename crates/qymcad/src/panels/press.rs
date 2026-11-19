//! WHAT A BARE PRESS OF THE VIEW TAKES TO DRAG with nothing in hand: the workbench worked in answers for each thing
//! hit ([`qymcad_tool::Workbench::press_takes`]), and a press on a thing it does not take moves the view
//! ([`qymcad_viewport::Grips`]), as the released sketch panned on a left drag that took nothing. The one job owned
//! here: that answer as the view reads it.

use qymcad_pick::Hit;

/// What a bare press takes to drag: what the workbench worked in drags; `None` with a tool `held` in hand or no
/// workbench worked in, every thing the click takes being the tool's.
pub(crate) fn press_test<'w, T>(
    world: &'w crate::program::World,
    held: Option<&T>,
) -> Option<impl Fn(&Hit) -> bool + 'w> {
    let bench = held.is_none().then(|| world.active_bench()).flatten()?;
    // nothing is in hand here, so no record is held
    Some(move |hit: &Hit| {
        world
            .with_bench(&crate::program::tool::Holding::default(), |view| world.registry.press_takes(&bench, hit, view))
    })
}
