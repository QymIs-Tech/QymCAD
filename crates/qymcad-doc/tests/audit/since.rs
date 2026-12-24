//! THE CHECK BY WHAT A STEP WROTE ANSWERS THE WHOLE CHECK: chains of steps on the two sketches of the sound document,
//! breaking ones among them, each draft checked both ways before the history judges it.

use std::sync::Arc;

use super::fixture::{Calm, SketchIds, sound, step_name};
use super::*;
use proptest::prelude::*;

/// A step on the items of a sketch; the places are taken round what the sketch holds.
#[derive(Clone, Copy, Debug)]
enum Act {
    /// A point moved.
    Move(usize),
    /// A curve taken out, whoever names it left naming it.
    DropCurve(usize),
    /// A point taken out alike.
    DropPoint(usize),
    /// A contour laid inside another, itself among them.
    Nest(usize),
    /// A contour naming a curve of the other sketch.
    Foreign(usize),
    /// An offset driven by a constraint that measures no curve distance.
    Offset(usize),
    /// A contour added.
    Contour,
    /// A point moved past every number.
    NotFinite(usize),
    /// The points written so many times over that their log does not reach back.
    Rewritten(usize),
}

fn act() -> impl Strategy<Value = Act> {
    let place = || 0..8_usize;
    prop_oneof![
        4 => place().prop_map(Act::Move),
        2 => Just(Act::Contour),
        2 => place().prop_map(Act::Nest),
        1 => place().prop_map(Act::DropCurve),
        1 => place().prop_map(Act::DropPoint),
        1 => place().prop_map(Act::Foreign),
        1 => place().prop_map(Act::Offset),
        1 => place().prop_map(Act::NotFinite),
        1 => place().prop_map(Act::Rewritten),
    ]
}

/// The id at `place` of `store`, taken round.
fn nth<T>(store: &Store<T>, place: usize) -> Option<Id<T>> {
    store.ids().nth(place.checked_rem(store.len())?)
}

fn move_point(sketch: &mut SketchRec, place: usize, by: f64) {
    if let Some(id) = nth(&sketch.points, place)
        && let Some(point) = StoreEdit::over(&mut sketch.points).get_mut(id)
    {
        point.at.x += by;
    }
}

/// The two sketches of the sound document.
#[derive(Clone, Copy)]
struct Pair<'a> {
    own: &'a SketchIds,
    other: &'a SketchIds,
}

fn applied(edit: &mut Edit<'_>, act: Act, ids: Pair<'_>) {
    let fresh = edit.new_id();
    let offset = edit.new_id();
    let mut sketches = edit.sketches();
    let sketch = sketches.get_mut(ids.own.sketch).expect("GUARD: the sketch");
    match act {
        Act::Move(place) => move_point(sketch, place, 1.0),
        Act::NotFinite(place) => move_point(sketch, place, f64::INFINITY),
        Act::Rewritten(place) => {
            for _ in 0..9 {
                let held = sketch.points.clone();
                move_point(sketch, place, 1.0);
                drop(held);
            }
        }
        Act::DropCurve(place) => {
            if let Some(id) = nth(&sketch.entities, place) {
                drop(StoreEdit::over(&mut sketch.entities).remove(id));
            }
        }
        Act::DropPoint(place) => {
            if let Some(id) = nth(&sketch.points, place) {
                let _taken = StoreEdit::over(&mut sketch.points).remove(id);
            }
        }
        Act::Contour => {
            let like = sketch.contours.iter().next().cloned();
            if let Some(like) = like {
                let made = ContourRec { id: fresh, parent: Some(like.id), ..like };
                StoreEdit::over(&mut sketch.contours).insert(made).expect("a fresh id");
            }
        }
        Act::Nest(place) => {
            let parent = nth(&sketch.contours, place);
            if let Some(id) = nth(&sketch.contours, place / 2)
                && let Some(contour) = StoreEdit::over(&mut sketch.contours).get_mut(id)
            {
                contour.parent = parent;
            }
        }
        Act::Foreign(place) => {
            if let Some(id) = nth(&sketch.contours, place)
                && let Some(contour) = StoreEdit::over(&mut sketch.contours).get_mut(id)
            {
                contour.boundary.push(ids.other.lines[0]);
            }
        }
        Act::Offset(place) => {
            let made = OffsetRec {
                id: offset,
                source: ids.own.lines[0],
                dimension: nth(&sketch.constraints, place),
                side: CurveSide::Left,
                copies: Vec::new(),
                cuts: Vec::new(),
            };
            StoreEdit::over(&mut sketch.offsets).insert(made).expect("a fresh id");
        }
    }
}

proptest! {
    #![proptest_config(ProptestConfig { cases: 256, ..ProptestConfig::default() })]

    #[test]
    fn the_check_by_what_a_step_wrote_answers_the_whole_check(acts in proptest::collection::vec(act(), 1..16)) {
        let mut sound = sound();
        // one memory over the whole chain: steps refused leave it ahead of the head, steps undone too
        let kept = KeptReferrers::default();
        // the steps of its own making the document stand before the chain and are never undone
        let made = sound.history.names().undo.len();
        for (at, act) in acts.iter().enumerate() {
            let ids = Pair { own: &sound.ids.sketch, other: &sound.ids.second };
            let mut wrong = None;
            let _landed = sound.history.run(step_name(), &Calm, &mut |edit| {
                applied(edit, *act, ids);
                let was = Arc::clone(&edit.base().doc);
                let now = edit.view().as_view().doc();
                if !was.audit().is_empty() {
                    return Ok(());
                }
                let whole = now.audit();
                let since = now.audit_since(&was, &kept);
                if since != whole {
                    wrong = Some(format!("after {act:?}: {since:?} by what it wrote, {whole:?} whole"));
                }
                Ok(())
            });
            prop_assert!(wrong.is_none(), "{:?}", wrong);
            if at % 5 == 4 && sound.history.names().undo.len() > made {
                let _back = sound.history.undo();
            }
        }
    }
}
