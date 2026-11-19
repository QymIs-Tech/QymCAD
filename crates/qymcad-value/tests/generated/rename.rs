//! Generated renames over formulas reading names in several scripts: a rename writes the text a printing with the new
//! name writes, finds exactly the places the name is read at, evaluates as before with the value under the new name,
//! and a rename back gives the formula it started from.

use proptest::prelude::*;
use qymcad_value::{Formula, Ident, Rename};

use crate::strategies::{Scene, Style, config, name, scene, style};

/// A formula, the place of the name renamed, the new name (read by no other place) and the style of the text.
#[derive(Clone, Debug)]
struct Case {
    scene: Scene,
    from: usize,
    to: Ident,
    style: Style,
}

fn case() -> impl Strategy<Value = Case> {
    (scene(), any::<prop::sample::Index>(), name(), style()).prop_filter_map("a new name read nowhere", |parts| {
        let from = parts.1.index(parts.0.names.len());
        (!parts.0.names.contains(&parts.2)).then_some(Case { scene: parts.0, from, to: parts.2, style: parts.3 })
    })
}

proptest! {
    #![proptest_config(config(512))]

    #[test]
    fn a_rename_writes_the_text_printed_with_the_new_name_and_reads_back_from_it(case in case()) {
        let formula = Formula::parse(&case.scene.tree.print(&case.scene.names, case.style)).unwrap();
        let rename = Rename { from: case.scene.names[case.from].clone(), to: case.to.clone() };
        let renamed = formula.renamed(&rename);
        let mut names = case.scene.names.clone();
        names[case.from] = case.to.clone();
        prop_assert_eq!(renamed.text(), case.scene.tree.print(&names, case.style));
        prop_assert_eq!(Formula::parse(renamed.text()).unwrap(), renamed.clone());
        let back = renamed.renamed(&Rename { from: case.to.clone(), to: rename.from.clone() });
        prop_assert_eq!(back, formula);
    }

    #[test]
    fn a_renamed_formula_mentions_exactly_the_renamed_names_and_evaluates_as_before(case in case()) {
        let formula = Formula::parse(&case.scene.tree.print(&case.scene.names, case.style)).unwrap();
        let from = case.scene.names[case.from].clone();
        let renamed = formula.renamed(&Rename { from: from.clone(), to: case.to.clone() });
        let mut at = Vec::new();
        case.scene.tree.names(&mut at);
        let reads_from = at.contains(&case.from);
        for (place, name) in case.scene.names.iter().enumerate() {
            prop_assert_eq!(formula.mentions(name), at.contains(&place), "{:?}", name);
            let still = place != case.from && at.contains(&place);
            prop_assert_eq!(renamed.mentions(name), still, "{:?} after the rename", name);
        }
        prop_assert_eq!(renamed.mentions(&case.to), reads_from);
        let mut scope = case.scene.scope();
        let before = formula.eval(&scope).map(f64::to_bits);
        let value = scope.remove(&from).unwrap();
        scope.insert(case.to.clone(), value);
        prop_assert_eq!(renamed.eval(&scope).map(f64::to_bits), before);
    }
}
