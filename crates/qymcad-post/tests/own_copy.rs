//! A file of a controller or of a machine written again as the person's own copy, and what the reader says of a text
//! that does not read.

use qymcad_home::{BuiltIn, ResourceBytes, ResourceId};
use qymcad_phrase::DisplayName;
use qymcad_post::{Controller, ControllerProblem, CopyAs, Machine, RonWrong, built_in_controllers, built_in_machines};

/// The text of a built-in file.
fn text_of(built_in: &BuiltIn) -> String {
    match &built_in.bytes {
        ResourceBytes::File(bytes) => String::from_utf8(bytes.clone()).expect("a built-in file is text"),
        ResourceBytes::Folder(_) => panic!("{} is a folder", built_in.name.as_str()),
    }
}

/// The comments of `text`, line by line.
fn comments(text: &str) -> Vec<String> {
    text.lines().filter_map(|line| line.find("//").map(|at| line.split_at(at).1.to_owned())).collect()
}

/// The lines that differ between two texts of as many lines.
fn changed(texts: [&str; 2]) -> usize {
    let [before, after] = texts;
    assert_eq!(before.lines().count(), after.lines().count(), "the copy has another count of lines");
    before.lines().zip(after.lines()).filter(|pair| pair.0 != pair.1).count()
}

/// Names a copy is given, each hard on a RON string in its own way.
const NAMES: [&str; 4] = ["Мой станок (копия)", "a \"quoted\" \\ name", "id: \"x\", // no comment", "(),:"];

#[test]
fn a_copy_of_every_built_in_controller_keeps_its_comments_and_changes_its_id_and_name_alone() {
    let id = ResourceId::new("my-own").expect("an id");
    for built_in in built_in_controllers() {
        let text = text_of(&built_in);
        for name in NAMES {
            let copy = Controller::copied(&text, CopyAs { id: &id, name }).expect("the copy reads");
            let read = Controller::parse(copy.as_bytes()).expect("the copy reads");
            assert_eq!(read.id(), &id, "{}", built_in.name.as_str());
            assert_eq!(read.name(), name, "{}", built_in.name.as_str());
            assert_eq!(comments(&copy).len(), comments(&text).len() + usize::from(name.contains("//")));
            assert_eq!(changed([&text, &copy]), 2, "{}: more than the id and the name changed", built_in.name.as_str());
        }
    }
}

#[test]
fn a_copy_of_every_built_in_machine_is_named_as_typed_and_keeps_its_controller() {
    let id = ResourceId::new("my-own").expect("an id");
    for built_in in built_in_machines() {
        let text = text_of(&built_in);
        let before = Machine::parse(text.as_bytes()).expect("a built-in machine reads");
        for name in NAMES {
            let copy = Machine::copied(&text, CopyAs { id: &id, name }).expect("the copy reads");
            let read = Machine::parse(copy.as_bytes()).expect("the copy reads");
            assert_eq!(read.id(), &id);
            assert_eq!(read.shown(), DisplayName::Given(name.to_owned()));
            assert_eq!(read.controller(), before.controller());
            assert_eq!(changed([&text, &copy]), 2, "more than the id and the name changed");
        }
    }
}

/// A machine whose own `id` and `name` hide among comments, strings and records that spell the same words.
#[test]
fn the_id_and_the_name_are_found_past_comments_strings_and_records_that_spell_them() {
    let text = concat!(
        "/* id: \"no\", /* nested, name: */ */\n",
        "Machine( // id: \"no\"\n",
        "  controller: r#\"a \"name: b\" id: c\"#, format: 1,\n",
        "  name /* the name */ : /* here */ Typed(\"id: \\\"no\\\", name: (\") /* after */ ,\n",
        "  travels: Known(x_mm: 1.0, y_mm: 2.0, z_mm: 3.0), table: AroundParts, spindle: Unknown,\n",
        "  rapid: Unknown, feed_most: Unknown, tool_change: ByHand, id: \"last\"//end\n",
        ")",
    );
    let id = ResourceId::new("my-own").expect("an id");
    let copy = Machine::copied(text, CopyAs { id: &id, name: "Mine" }).expect("the copy reads");
    let wanted = text
        .replace("Typed(\"id: \\\"no\\\", name: (\")", "Typed(\"Mine\")")
        .replace("id: \"last\"//end", "id: \"my-own\"//end");
    assert_eq!(copy, wanted);
}

/// A controller whose comments write a letter that is itself a bracket or a quote, standing before the id.
#[test]
fn the_id_is_found_past_a_letter_that_is_a_bracket_or_a_quote() {
    let text = include_str!("../controllers/grbl.ron");
    let id = ResourceId::new("my-own").expect("an id");
    let last = |text: &str| {
        let mut lines: Vec<&str> = text.lines().collect();
        let at = lines.iter().position(|line| line.trim_start().starts_with("id:")).expect("the id");
        let own = lines.remove(at);
        let end = lines.iter().rposition(|line| line.trim() == ")").expect("the end of the record");
        lines.insert(end, own);
        lines.join("\n")
    };
    let at = text.find("replacement:").expect("the letter a comment is written with");
    let begins = at + text.get(at..).and_then(|rest| rest.find('\'')).expect("a letter");
    let ends = begins + 1 + text.get(begins + 1..).and_then(|rest| rest.find('\'')).expect("its end") + 1;
    for letter in ["'('", "')'", "'\"'", "'\\''", "'\\\\'", "','"] {
        let mut changed = text.to_owned();
        changed.replace_range(begins..ends, letter);
        let moved = last(&changed);
        let copy = match Controller::copied(&moved, CopyAs { id: &id, name: "Mine" }) {
            Ok(copy) => copy,
            Err(problem) => panic!("{letter}: {problem:?}"),
        };
        assert_eq!(Controller::parse(copy.as_bytes()).expect("the copy reads").id(), &id, "{letter}");
    }
}

#[test]
fn a_text_that_does_not_read_says_what_is_wrong_in_it() {
    struct Row {
        from: &'static str,
        to: &'static str,
        wrong: fn(&RonWrong) -> bool,
    }
    let rows = [
        Row {
            from: "extension:",
            to: "extention:",
            wrong: |wrong| matches!(wrong, RonWrong::Unknown { word, known } if word == "extention" && known.contains(&"extension")),
        },
        Row {
            from: "distance: Absolute",
            to: "distance: Absolut",
            wrong: |wrong| matches!(wrong, RonWrong::Unknown { word, known } if word == "Absolut" && known.contains(&"Absolute")),
        },
        Row { from: "distance: Absolute,", to: "", wrong: |wrong| *wrong == RonWrong::Missing { field: "distance" } },
        Row {
            from: "distance: Absolute,",
            to: "distance: Absolute, distance: Absolute,",
            wrong: |wrong| *wrong == RonWrong::Twice { field: "distance" },
        },
        Row { from: "distance: Absolute,", to: "distance: Absolute", wrong: |wrong| *wrong == RonWrong::Spelling },
    ];
    let text = include_str!("../controllers/grbl.ron");
    for row in rows {
        let spoilt = text.replacen(row.from, row.to, 1);
        assert_ne!(spoilt, text, "{} is not in the file", row.from);
        match Controller::parse(spoilt.as_bytes()) {
            Err(ControllerProblem::NotRon { wrong, .. }) => assert!((row.wrong)(&wrong), "{}: {wrong:?}", row.to),
            other => panic!("{}: {other:?}", row.to),
        }
    }
}
