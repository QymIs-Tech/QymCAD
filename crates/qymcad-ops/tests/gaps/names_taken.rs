//! A request that takes a name away is checked whole: the name taken first, then the request with its own check, as
//! any request runs - the taking does not let through what the request alone would be refused.

use qymcad_doc::{
    AnyId, ConstraintKind, DimLabel, DimMode, DistanceAxis, Id, InputSlot, LabelAlong, LabelStand, RefusalPlace,
    SketchItem, SketchItemValue, SketchPointRec, ValueInput, ValueKey,
};
use qymcad_math::Point2;
use qymcad_ops::{
    AddConstraint, AddDimension, GiveName, HeldSize, HeldTie, LineBy, NameTaken, NamedRequest, NewParam, OpRequest,
    PolygonBy, PolygonFit, Shape, SketchOp, Spot, ValueOp,
};
use qymcad_phrase::{Arg, Notice, Phrase, key};
use qymcad_value::{Code, Ident};

use crate::bench::{Bench, points};

/// A point pinned, and a polygon whose count of sides is named "n"; then the point pinned again, the request taking
/// "n" away beside it. The pin again is refused alone (the point holds it already), and so is it with the name taken
/// away: the request is refused and "n" stays. Red before: the scratch check skipped the request's own check and the
/// second pin was written.
#[test]
fn a_request_taking_a_name_away_is_refused_as_the_request_alone_is() {
    let mut bench = Bench::new("names-taken");
    let sketch = bench.sketch();
    let p = |x, y| Point2 { x, y };
    let point: Id<SketchPointRec> = points(&bench.draw(sketch, Shape::Point(Spot::At(p(-20.0, 0.0)))))[0];
    let pin = OpRequest::Sketch(SketchOp::Constrain(AddConstraint {
        sketch,
        kind: ConstraintKind::Fixed { point },
        if_held: HeldTie::Refused,
    }));
    let _pinned = bench.run(&pin);
    let polygon = Shape::Polygon(PolygonBy {
        first: Spot::At(p(20.0, 0.0)),
        second: p(30.0, 0.0),
        sides: ValueInput::Literal(6.0),
        fit: PolygonFit::Inscribed,
    });
    let made = bench.draw(sketch, polygon);
    let figure = made.iter().find_map(|id| if let AnyId::Figure(f) = id { Some(*f) } else { None }).expect("a figure");
    let name = Ident::new("n").expect("a name");
    let key = ValueKey::SketchItem(SketchItemValue { sketch, item: SketchItem::PolygonSides(figure) });
    let _named = bench.run(&OpRequest::Value(ValueOp::NameValue(GiveName { key, name: name.clone() })));
    let alone = bench.refused(&pin);
    let at = InputSlot { code: Code::new("sides").expect("a code") };
    let taking = OpRequest::Named(NamedRequest {
        request: Box::new(pin),
        names: Vec::new(),
        taken: vec![NameTaken { at, name }],
    });
    let refused = bench.refused(&taking);
    let stays = bench.doc(|doc| doc.names().all().any(|named| named.name.as_str() == "n"));
    assert_eq!(refused.cause, alone.cause, "the request taking a name away is refused as the request alone");
    assert!(stays, "the name was taken away by a refused request");
}

/// A NEW DIMENSION ASKED WITH A NAME A PARAMETER HOLDS IS REFUSED AT ITS NAME NAMING THE HOLDER: a line, the parameter
/// "w", and a dimension of the line asked with the name "w" - refused at the input of its name in the words "The name
/// "w" is already taken by: a project parameter", nothing laid. Red
/// before: the words said only that the name was given to another value.
#[test]
fn a_new_dimension_asked_with_a_taken_name_is_refused_naming_the_holder() {
    let mut bench = Bench::new("dimension-name-taken");
    let sketch = bench.sketch();
    let made = bench.draw(
        sketch,
        Shape::Line(LineBy { from: Spot::At(Point2 { x: 0.0, y: 0.0 }), to: Spot::At(Point2 { x: 20.0, y: 0.0 }) }),
    );
    let ends = points(&made);
    let name = Ident::new("w").expect("a name");
    let _param = bench
        .run(&OpRequest::Value(ValueOp::AddParam(NewParam { name: name.clone(), value: ValueInput::Literal(30.0) })));
    let dimension = AddDimension {
        sketch,
        kind: ConstraintKind::Distance { first: ends[0], second: ends[1], axis: DistanceAxis::Aligned },
        value: ValueInput::Literal(25.0),
        mode: DimMode::Driving,
        label: DimLabel { stand: LabelStand::Default, along: LabelAlong::Default },
        name: Some(name),
        if_held: HeldSize::Reference,
    };
    let refused = bench.refused(&OpRequest::Sketch(SketchOp::Dimension(dimension)));
    let taken = Phrase::new(key!("par-name-taken"))
        .with("name", Arg::Text("w".to_owned()))
        .with("where", Arg::Phrase(Box::new(Phrase::new(key!("par-owner-project")))));
    let at = InputSlot { code: Code::new("name").expect("a code") };
    assert_eq!(Notice::of(&refused).phrase, taken, "the words of the refusal");
    assert_eq!(refused.at, RefusalPlace::Input(at), "the place of the refusal");
}
