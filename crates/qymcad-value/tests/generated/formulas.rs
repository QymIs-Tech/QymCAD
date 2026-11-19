//! Generated formula trees over every operator, function and constant: the text printed in any layout parses, reads
//! back as the formula it was parsed from, reads the names the tree reads, and evaluates to the tree's own value.

use proptest::prelude::*;
use qymcad_value::{ExprError, Formula};

use crate::strategies::{Layout, Scene, Style, Tree, config, scene, style};

/// The value a formula must evaluate to: the tree's own, or the refusal of a result that is not finite.
fn wanted(scene: &Scene) -> Result<u64, ExprError> {
    let value = scene.tree.value(&scene.values);
    if value.is_finite() { Ok(value.to_bits()) } else { Err(ExprError::NotANumber) }
}

proptest! {
    #![proptest_config(config(512))]

    #[test]
    fn every_printed_formula_parses_back_to_the_formula_of_its_own_text(scene in scene(), style in style()) {
        let text = scene.tree.print(&scene.names, style);
        let formula = Formula::parse(&text);
        prop_assert!(formula.is_ok(), "{text:?} is refused: {formula:?}");
        let formula = formula.unwrap();
        prop_assert_eq!(formula.text(), text.as_str());
        prop_assert_eq!(Formula::parse(formula.text()).unwrap(), formula.clone());
        let plain = match &scene.tree {
            Tree::Number(_) => true,
            Tree::Negate(inner) => matches!(**inner, Tree::Number(_)),
            Tree::Name(_) | Tree::Constant(_) | Tree::Binary(_) | Tree::Power(_) | Tree::One(_) | Tree::Two(_) => false,
        };
        prop_assert_eq!(formula.as_literal().is_some(), plain);
    }

    #[test]
    fn every_printed_formula_evaluates_to_the_value_of_its_tree(scene in scene(), style in style()) {
        let text = scene.tree.print(&scene.names, style);
        let formula = Formula::parse(&text).unwrap();
        let got = formula.eval(&scene.scope()).map(f64::to_bits);
        prop_assert_eq!(got, wanted(&scene), "{}", text);
    }

    #[test]
    fn the_least_and_the_fullest_parentheses_give_one_value_and_one_list_of_names(scene in scene(), style in style()) {
        let least = Formula::parse(&scene.tree.print(&scene.names, Style { layout: Layout::Least, ..style })).unwrap();
        let full = Formula::parse(&scene.tree.print(&scene.names, Style { layout: Layout::Full, ..style })).unwrap();
        let scope = scene.scope();
        prop_assert_eq!(least.eval(&scope).map(f64::to_bits), full.eval(&scope).map(f64::to_bits));
        let mut at = Vec::new();
        scene.tree.names(&mut at);
        let wanted: Vec<&str> = at.iter().map(|place| scene.names[*place].as_str()).collect();
        let read: Vec<&str> = least.names().map(qymcad_value::Ident::as_str).collect();
        prop_assert_eq!(&read, &wanted);
        let read: Vec<&str> = full.names().map(qymcad_value::Ident::as_str).collect();
        prop_assert_eq!(&read, &wanted);
    }

    #[test]
    fn a_name_missing_from_the_scope_is_refused_by_its_name(scene in scene(), style in style()) {
        let mut at = Vec::new();
        scene.tree.names(&mut at);
        let formula = Formula::parse(&scene.tree.print(&scene.names, style)).unwrap();
        let mut scope = scene.scope();
        // A name spelled as a constant in another case (`E`, `Pi`) falls back to the constant when no value holds it.
        let constants = ["pi", "tau", "e"];
        let unread = at.iter().find(|place| {
            let lower = scene.names[**place].as_str().to_lowercase();
            !constants.contains(&lower.as_str())
        });
        if let Some(first) = unread {
            let missing = scene.names[*first].clone();
            scope.remove(&missing);
            let got = formula.eval(&scope);
            prop_assert_eq!(got, Err(ExprError::UnknownName { name: missing }));
        }
    }
}
