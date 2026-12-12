//! What a controller cannot be told is refused, whole, with the refusal that names it: no file is written in part,
//! and every refusal says itself in words of the catalogue.

#[expect(dead_code, reason = "each probe of the post takes what it needs of the shared reference part")]
mod common;

use common::{CatalogueNames, Operation, Swap, controller, swapped};
use qymcad_phrase::{Said, Tone};
use qymcad_post::{
    ArcPlane, BlockName, Controller, CoolantName, CycleName, Job, NumberRole, PostRefusal, ProgramInfo, emit,
};
use qymcad_toolpath::WorkOffset;

/// One refusal: a controller (switched or as built in), a program, and the refusal it must meet.
struct Row {
    /// What is refused.
    what: &'static str,
    /// The built-in controller.
    controller: &'static str,
    /// The switch of its file; none for the file as built in.
    swap: Option<Swap>,
    /// The program.
    operation: Operation,
    /// The program number; none for the reference one.
    number: Option<u32>,
    /// The work offset; none for `G54`.
    offset: Option<u16>,
    /// The refusal.
    refusal: PostRefusal,
}

const ROWS: &[Row] = &[
    Row {
        what: "an arc in a plane the controller does not turn arcs in",
        controller: "grbl",
        swap: Some(Swap { from: "planes: [Xy, Xz, Yz]", to: "planes: [Xz, Yz]" }),
        operation: Operation::Contour,
        number: None,
        offset: None,
        refusal: PostRefusal::ArcNotWritable { plane: ArcPlane::Xy },
    },
    Row {
        what: "an arc on a controller that writes none",
        controller: "linuxcnc",
        swap: Some(Swap { from: "centre: Incremental", to: "centre: NotWritten" }),
        operation: Operation::Contour,
        number: None,
        offset: None,
        refusal: PostRefusal::ArcNotWritable { plane: ArcPlane::Xy },
    },
    Row {
        what: "an arc cut into more pieces than one arc takes",
        controller: "grbl",
        swap: Some(Swap {
            from: "planes: [Xy, Xz, Yz], max_sweep_deg: 360.0, fallback: Refuse",
            to: "planes: [Xy, Xz, Yz], max_sweep_deg: 0.01, fallback: Refuse",
        }),
        operation: Operation::Contour,
        number: None,
        offset: None,
        refusal: PostRefusal::ArcTooManyPieces { most: 10_000 },
    },
    Row {
        what: "a cycle the controller does not run, with no spelling out",
        controller: "grbl",
        swap: Some(Swap { from: "otherwise: Expand", to: "otherwise: Refuse" }),
        operation: Operation::Drill,
        number: None,
        offset: None,
        refusal: PostRefusal::CycleNotWritable { cycle: CycleName::Peck },
    },
    Row {
        what: "a coolant the controller has no word for",
        controller: "grbl",
        swap: Some(Swap { from: "flood: Some(\"M8\")", to: "flood: None" }),
        operation: Operation::Contour,
        number: None,
        offset: None,
        refusal: PostRefusal::CoolantNotWritable { coolant: CoolantName::Flood },
    },
    Row {
        what: "a line longer than the controller reads",
        controller: "grbl",
        swap: Some(Swap { from: "max_line: Some(79)", to: "max_line: Some(10)" }),
        operation: Operation::Contour,
        number: None,
        offset: None,
        refusal: PostRefusal::LineTooLong { line: 1, length: 15, max: 10 },
    },
    Row {
        what: "more blocks than the line numbers count",
        controller: "fanuc-0i",
        swap: Some(Swap { from: "max: 99999, width: 0, past_max: Wrap", to: "max: 50, width: 0, past_max: Refuse" }),
        operation: Operation::Contour,
        number: None,
        offset: None,
        refusal: PostRefusal::LineNumbersExhausted { max: 50 },
    },
    Row {
        what: "a program number past the O-word",
        controller: "fanuc-0i",
        swap: None,
        operation: Operation::Contour,
        number: Some(10_000),
        offset: None,
        refusal: PostRefusal::ProgramNumberOutOfFormat { number: 10_000, max: 9999 },
    },
    Row {
        what: "a coordinate with more digits than the controller reads",
        controller: "grbl",
        swap: Some(Swap {
            from: "axis: (decimals: 3, zeros: Keep, point: WhenFraction, leading: Keep, sign: MinusOnly)",
            to: "axis: (decimals: 3, zeros: Keep, point: WhenFraction, leading: Keep, sign: MinusOnly, integer_digits: Some(1))",
        }),
        operation: Operation::Contour,
        number: None,
        offset: None,
        refusal: PostRefusal::NumberOutOfFormat { role: NumberRole::Axis, value: 22.0 },
    },
    Row {
        what: "a work offset past the controller's",
        controller: "grbl",
        swap: None,
        operation: Operation::Contour,
        number: None,
        offset: Some(7),
        refusal: PostRefusal::OffsetNotWritable { index: 7 },
    },
    Row {
        what: "a numbered work offset past the controller's count",
        controller: "fanuc-0i",
        swap: None,
        operation: Operation::Contour,
        number: None,
        offset: Some(55),
        refusal: PostRefusal::OffsetNotWritable { index: 55 },
    },
    Row {
        what: "a header naming the tool of a program with none",
        controller: "grbl",
        swap: Some(Swap { from: "start: [Comment(\"{program.name}\")]", to: "start: [Comment(\"T{tool.number}\")]" }),
        operation: Operation::NoteOnly,
        number: None,
        offset: None,
        refusal: PostRefusal::NoTool { block: BlockName::Start },
    },
    Row {
        what: "a header naming the spindle speed of a program that turns none",
        controller: "grbl",
        swap: Some(Swap { from: "start: [Comment(\"{program.name}\")]", to: "start: [Comment(\"S{spindle.rpm}\")]" }),
        operation: Operation::ToolOnly,
        number: None,
        offset: None,
        refusal: PostRefusal::NoSpindleSpeed { block: BlockName::Start },
    },
];

#[test]
fn what_the_controller_cannot_be_told_is_refused_whole_with_its_reason() {
    let names = CatalogueNames::english();
    for row in ROWS {
        let controller = match row.swap {
            Some(swap) => Controller::parse(swapped(row.controller, swap).as_bytes()).expect("the switched file reads"),
            None => controller(row.controller),
        };
        let program = row.operation.program();
        let reference = row.operation.info();
        let info = ProgramInfo {
            number: row.number.unwrap_or(reference.number),
            offset: row.offset.and_then(WorkOffset::new).unwrap_or(reference.offset),
            ..reference
        };
        let refused = emit(Job { program: &program, info: &info, names: &names }, &controller);
        assert_eq!(refused, Err(row.refusal.clone()), "{}", row.what);
        assert_eq!(row.refusal.tone(), Tone::Refusal, "{}", row.what);
        let said = names.say(&row.refusal.phrase());
        assert!(!said.is_empty() && !said.contains("post-refused-"), "{} says itself in words: `{said}`", row.what);
    }
}
