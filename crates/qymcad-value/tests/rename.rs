//! Whole-identifier mention search and rename, by one table: a name is found and renamed only where it stands as a
//! whole name, never inside another name, a function name or a number.

use qymcad_value::{Formula, Ident, Rename};

/// A formula, a rename, and the text after it.
struct Row {
    formula: &'static str,
    from: &'static str,
    to: &'static str,
    after: &'static str,
}

const ROWS: &[Row] = &[
    Row { formula: "w*2+5", from: "w", to: "width", after: "width*2+5" },
    Row { formula: "w + wall + w2 + _w + w_", from: "w", to: "x", after: "x + wall + w2 + _w + w_" },
    Row { formula: "a+a+a", from: "a", to: "b", after: "b+b+b" },
    Row { formula: "ab + a + ba + aa", from: "a", to: "c", after: "ab + c + ba + aa" },
    Row { formula: "aa + a", from: "aa", to: "a", after: "a + a" },
    Row { formula: "max(w, w)", from: "w", to: "longer_name", after: "max(longer_name, longer_name)" },
    Row { formula: "max(long, long)", from: "long", to: "l", after: "max(l, l)" },
    Row { formula: "w\u{2212}1", from: "w", to: "h", after: "h\u{2212}1" },
    Row { formula: "\u{2212}w", from: "w", to: "h", after: "\u{2212}h" },
    Row { formula: "ширина*2 + шир", from: "шир", to: "x", after: "ширина*2 + x" },
    Row { formula: "x + шир", from: "x", to: "ширина", after: "ширина + шир" },
    Row { formula: "sin(sin) + sin", from: "sin", to: "s", after: "sin(s) + s" },
    Row { formula: "W + w", from: "w", to: "v", after: "W + v" },
    Row { formula: "E * e", from: "E", to: "k", after: "k * e" },
    Row { formula: "1e3 + e3", from: "e3", to: "k", after: "1e3 + k" },
    Row { formula: "2 * h", from: "w", to: "x", after: "2 * h" },
    Row { formula: "  ( w )^2  ", from: "w", to: "side", after: "  ( side )^2  " },
];

#[test]
fn every_row_of_the_rename_table_renames_whole_names_only() {
    for row in ROWS {
        let formula = Formula::parse(row.formula).unwrap();
        let rename = Rename { from: Ident::new(row.from).unwrap(), to: Ident::new(row.to).unwrap() };
        let renamed = formula.renamed(&rename);
        assert_eq!(renamed.text(), row.after, "{:?}", row.formula);
        // the tree of the renamed formula is the tree of its text, name positions included
        assert_eq!(renamed, Formula::parse(row.after).unwrap(), "{:?}", row.formula);
    }
}

#[test]
fn a_formula_mentions_a_name_exactly_where_rename_finds_it() {
    for row in ROWS {
        let formula = Formula::parse(row.formula).unwrap();
        let from = Ident::new(row.from).unwrap();
        let to = Ident::new(row.to).unwrap();
        let renamed = formula.renamed(&Rename { from: from.clone(), to: to.clone() });
        let changed = renamed.text() != row.formula;
        assert_eq!(formula.mentions(&from), changed, "{:?}", row.formula);
        if changed {
            assert!(renamed.mentions(&to), "{:?}", row.formula);
            let left = formula.names().filter(|name| **name == from).count();
            let now = renamed.names().filter(|name| **name == to).count();
            let had = formula.names().filter(|name| **name == to).count();
            assert_eq!(now, left + had, "{:?}", row.formula);
        }
    }
}

#[test]
fn names_lists_every_name_in_written_order() {
    let formula = Formula::parse("b + max(a, sin(b)) * pi - ширина").unwrap();
    let names: Vec<&str> = formula.names().map(Ident::as_str).collect();
    assert_eq!(names, ["b", "a", "b", "ширина"]);
}
