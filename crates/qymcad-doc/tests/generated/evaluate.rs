//! Generated tables of parameters, written in any row order, chains, circles, names nobody holds and numbers past the
//! spec among them: every parameter gets the number the test's own reading of the formulas gives, a parameter on a
//! circle is a circle of names that starts and ends with its own, the field's check agrees with the evaluation, and
//! an evaluation made twice is the one made once.

use proptest::prelude::*;
use qymcad_doc::{
    Id, ParamRec, Refusal, RefusalCode, RefusalPlace, Value, ValueFault, ValueInput, ValueKey, check_value, evaluate,
};
use std::collections::BTreeSet;

use crate::strategies::{Draft, Param, Reading, Wide, change, config, draft, empty_history, param_name, read_params};

/// The most parameters of a table.
const MOST: usize = 12;

/// A table: a formula per parameter of the pool, the row order it is written in.
#[derive(Clone, Debug)]
struct TableCase {
    drafts: Vec<Draft>,
    order: Vec<usize>,
}

fn table() -> impl Strategy<Value = TableCase> {
    (1..=MOST)
        .prop_flat_map(|count| {
            let drafts = proptest::collection::vec(draft(count + 1), count);
            let order = Just((0..count).collect::<Vec<usize>>()).prop_shuffle();
            (drafts, order)
        })
        .prop_map(|parts| TableCase { drafts: parts.0, order: parts.1 })
}

proptest! {
    #![proptest_config(config(256))]

    #[test]
    fn every_parameter_of_a_table_in_any_order_gets_the_number_its_formulas_give(case in table()) {
        let params: Vec<Param> = case
            .drafts
            .iter()
            .enumerate()
            .map(|(k, draft)| Param { name: param_name(k), formula: draft.formula() })
            .collect();
        let mut history = empty_history();
        let ids: Vec<Id<ParamRec>> = change(&mut history, |edit| {
            let mut ids = vec![None; params.len()];
            for row in &case.order {
                let id = edit.new_id::<ParamRec>();
                let param = &params[*row];
                let rec = ParamRec {
                    id,
                    name: param.name.clone(),
                    value: Value::formula(param.formula.clone()),
                    comment: String::new(),
                };
                ids[*row] = Some(edit.params().insert(rec)?);
            }
            Ok(ids.into_iter().map(Option::unwrap).collect())
        })
        .unwrap()
        .applied;
        let head = history.head();
        prop_assert!(head.doc.audit().is_empty(), "{:?}", head.doc.audit());
        let evaluation = evaluate(&head.doc, &Wide);
        prop_assert_eq!(&evaluation, &*head.evaluation, "the evaluation made twice is the one made once");
        let wanted = read_params(&params);
        let view = head.view();
        for (k, (want, id)) in wanted.iter().zip(&ids).enumerate() {
            let key = ValueKey::Param(*id);
            let got = evaluation.number(&key);
            match want {
                Reading::Number(number) => {
                    let text = params[k].formula.text();
                    prop_assert_eq!(got.clone().map(f64::to_bits), Ok(number.to_bits()), "p{} = {}", k, text);
                }
                Reading::Circle => match &got {
                    Err(ValueFault::Circle { chain }) => {
                        prop_assert_eq!(chain.first(), Some(&params[k].name));
                        prop_assert_eq!(chain.last(), Some(&params[k].name));
                        let circle: BTreeSet<_> = wanted
                            .iter()
                            .enumerate()
                            .filter(|(_, reading)| **reading == Reading::Circle)
                            .map(|(at, _)| param_name(at))
                            .collect();
                        prop_assert!(chain.iter().all(|name| circle.contains(name)), "{:?}", chain);
                    }
                    other => prop_assert!(false, "p{} on a circle came to {:?}", k, other),
                },
                Reading::Fault => {
                    prop_assert!(
                        matches!(&got, Err(fault) if !matches!(fault, ValueFault::Circle { .. })),
                        "p{} = {} came to {:?}", k, params[k].formula.text(), got
                    );
                }
            }
            prop_assert_eq!(evaluation.number_of_name(&params[k].name), got.clone());
            let typed = ValueInput::Formula(params[k].formula.clone());
            let checked = check_value(&view, &key, &typed, &Wide);
            let agreed = got.map_err(|fault| Refusal {
                cause: RefusalCode::Value(fault.refusal()),
                at: RefusalPlace::Value(key.clone()),
            });
            prop_assert_eq!(checked, agreed, "the field's check of p{}", k);
        }
    }
}
