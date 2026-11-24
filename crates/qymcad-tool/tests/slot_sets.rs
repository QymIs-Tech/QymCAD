//! The sets of the values of a slot ([`qymcad_tool::SlotSets`]) through any run of steps: values picked, "Add a set"
//! pressed, a set chosen, a value taken out and picked again, the values laid again in another order. After every step every value stands in the
//! set it was put into - a model kept beside, each value with the set picked into when it was picked - and a new set
//! opens only past a set that holds a value.

use proptest::prelude::*;
use qymcad_math::Point3;
use qymcad_tool::{SlotSets, SlotValue, SpacePoint};

/// One step a person takes with the sets of a slot.
#[derive(Clone, Debug)]
enum Step {
    /// A value picked: it goes into the set picked into.
    Pick,
    /// "+" pressed.
    NewSet,
    /// The row of the set at this place among the standing pressed.
    Choose(usize),
    /// The value at this place among the values taken out.
    TakeOut(usize),
    /// The values laid again backwards, as a reopen may lay them.
    Reversed,
    /// A value taken out before, at this place among them, picked again: it goes into the set picked into now.
    PickAgain(usize),
}

/// Any step.
fn step() -> impl Strategy<Value = Step> {
    prop_oneof![
        4 => Just(Step::Pick),
        2 => Just(Step::NewSet),
        2 => (0usize..8).prop_map(Step::Choose),
        2 => (0usize..8).prop_map(Step::TakeOut),
        1 => Just(Step::Reversed),
        2 => (0usize..8).prop_map(Step::PickAgain),
    ]
}

/// The `n`-th value picked: a point of space of its own.
fn value(n: u32) -> SlotValue {
    SlotValue::Space(SpacePoint { at: Point3 { x: f64::from(n), y: 0.0, z: 0.0 }, on: None, frame: None })
}

/// A value of the slot and the set the model holds it in.
#[derive(Clone, Copy, Debug)]
struct Modelled {
    value: SlotValue,
    set: u32,
}

proptest! {
    /// EVERY VALUE STANDS IN THE SET IT WAS PUT INTO, THROUGH ANY RUN OF STEPS: the set picked into when it was
    /// picked, whatever was opened, chosen or taken out since and however the values are laid again; "+" opens a new
    /// set past every number ever given only while the set picked into holds a value; a value taken out and picked again
    /// goes into the set picked into then.
    #[test]
    fn every_value_stands_in_the_set_it_was_put_into_through_any_run_of_steps(
        steps in proptest::collection::vec(step(), 0..40)
    ) {
        let mut sets = SlotSets::default();
        let mut model: Vec<Modelled> = Vec::new();
        let mut picked: u32 = 0;
        let mut current: u32 = 0;
        let mut known: u32 = 0;
        let mut taken_out: Vec<SlotValue> = Vec::new();
        for one in steps {
            let values: Vec<SlotValue> = model.iter().map(|m| m.value).collect();
            match one {
                Step::Pick => {
                    model.push(Modelled { value: value(picked), set: current });
                    picked += 1;
                }
                Step::NewSet => {
                    let holds = model.iter().any(|m| m.set == current);
                    sets.open_new(&values);
                    if holds {
                        // past every number ever given, so no number comes back
                        current = known.max(current) + 1;
                        known = current;
                    }
                }
                Step::Choose(place) => {
                    let standing = sets.standing(&values);
                    if let Some(set) = standing.get(place % standing.len()) {
                        sets.choose(&values, *set);
                        current = *set;
                    }
                }
                Step::TakeOut(place) => {
                    if !model.is_empty() {
                        let at = place % model.len();
                        taken_out.push(model.remove(at).value);
                        // the host forgets what left the slot
                        let left: Vec<SlotValue> = model.iter().map(|m| m.value).collect();
                        sets.forget_gone(&left);
                    }
                }
                Step::PickAgain(place) => {
                    if !taken_out.is_empty() {
                        let value = taken_out.remove(place % taken_out.len());
                        model.push(Modelled { value, set: current });
                    }
                }
                Step::Reversed => model.reverse(),
            }
            prop_assert_eq!(sets.current(), current);
            for m in &model {
                prop_assert_eq!(sets.set_of(&m.value), m.set, "the value {:?}", m.value);
            }
        }
    }
}
