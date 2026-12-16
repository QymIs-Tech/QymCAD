//! The words of an operation the program named: what it does with its main numbers, as the revision's evaluation
//! worked them out.

use qymcad_curve2::thread::{CustomProfile, Pitch, ThreadSide, ThreadSpec, ThreadStandard};
use qymcad_doc::{
    AnyId, BodyOp, ByStandard, ChamferSize, Combine, Extent, FeatureField, FeatureKind, FeaturePlane, FeatureValue,
    HolePlace, Id, Lean, LoftResult, Node, PrimitiveShape, ThreadPitch, TopoQuery, TopoRef, Value, ValueKey,
    body_part_name,
};
use qymcad_math::{Length, tol};
use qymcad_phrase::{Arg, DisplayName, Measure, Phrase, Precision, key};
use qymcad_value::{Quantity, plain_digits};

use crate::TreeInput;
use crate::look::{Glyph, Tail, combine_glyph};

/// The numbers of a node, as the revision's evaluation worked them out.
pub(crate) struct Numbers<'d> {
    pub(crate) input: &'d TreeInput<'d>,
    pub(crate) node: Id<Node>,
}

impl Numbers<'_> {
    /// The number of `field`, its value as typed when the evaluation has none.
    fn of(&self, field: FeatureField, value: &Value) -> f64 {
        let key = ValueKey::Feature(FeatureValue { node: self.node, field });
        self.input.numbers.number(&key).unwrap_or_else(|_| value.input().plain_number().unwrap_or(0.0))
    }

    /// The number of `field` as the tree writes it: digits alone, in millimetres and the person's decimals for a length
    /// and an angle (the words crate writes them), a count whole.
    fn text(&self, field: FeatureField, value: &Value) -> Arg {
        number(qymcad_ops::field_spec(field).quantity, self.of(field, value))
    }

    /// The size of `field` whatever its sign: the side of an extrusion is the sign of its length, and the row writes
    /// the height alone ("Extrude h=8" against the normal too), as the released tree wrote a height kept positive
    /// beside its direction.
    fn size(&self, field: FeatureField, value: &Value) -> Arg {
        number(qymcad_ops::field_spec(field).quantity, self.of(field, value).abs())
    }
}

/// A number of `quantity` as an argument of a phrase: a length as digits alone in millimetres, an angle in
/// degrees with the person's decimals, a count whole, a share in per cent to a tenth, any other number with three
/// digits at most. The one door of digits is the words crate's: the tree only says which quantity a number is.
fn number(quantity: Quantity, value: f64) -> Arg {
    match quantity {
        Quantity::Length => Arg::length_digits(value),
        Quantity::Angle => Arg::Angle(value),
        Quantity::Count => Arg::Count(whole(value)),
        // a share said in per cent by the digits its field shows (qymcad_value::format_value), not multiplied here
        Quantity::Share => Arg::Number(Measure {
            value: qymcad_value::format_value(&qymcad_value::NumberStyle::default(), quantity, value)
                .and_then(|shown| shown.digits.parse::<f64>().ok())
                .unwrap_or(value),
            precision: Precision::Tenths,
        }),
        Quantity::Feed | Quantity::Turns | Quantity::Time => {
            Arg::Number(Measure { value, precision: Precision::Tenths })
        }
        Quantity::Ratio | Quantity::Scale | Quantity::Plain => {
            Arg::Number(Measure { value, precision: Precision::Thousandths })
        }
    }
}

/// A count from its number, rounded to the nearest whole; zero for a number past what a count holds.
fn whole(value: f64) -> i64 {
    qymcad_value::count_of(value.max(0.0), qymcad_value::CountRange { min: 0, max: u32::MAX }).map_or(0, i64::from)
}

/// A length with a direction: "+5" along, "-5" against, "0" on the spot.
fn signed(value: f64) -> Arg {
    let digits = Arg::length_digits(value);
    if value > 0.0 { Arg::Phrase(Box::new(Phrase::new(key!("number-plus")).with("n", digits))) } else { digits }
}

/// What a set of edges or faces is defined by, in words: how many were picked, or the description itself.
fn which(reference: &TopoRef) -> Phrase {
    match &reference.query {
        TopoQuery::Pick(_) => Phrase::new(key!("count-edges")).with("n", Arg::Text(String::from("1"))),
        TopoQuery::Picks(list) if list.is_empty() => Phrase::new(key!("all-of-them")),
        TopoQuery::Picks(list) => Phrase::new(key!("count-edges")).with("n", Arg::Text(list.len().to_string())),
        TopoQuery::Adjacent { faces } if **faces == TopoQuery::Whole => Phrase::new(key!("expand-every-edge")),
        TopoQuery::Adjacent { .. } => Phrase::new(key!("expand-face-edges")),
        TopoQuery::Whole => Phrase::new(key!("expand-every-face")),
        TopoQuery::Leaning { lean: Lean::Convex, .. } => Phrase::new(key!("expand-convex-edges")),
        TopoQuery::Leaning { lean: Lean::Concave, .. } => Phrase::new(key!("expand-concave-edges")),
        TopoQuery::Between { .. } => Phrase::new(key!("expand-between-done")),
        TopoQuery::TangentChain { .. } => Phrase::new(key!("expand-tangent-chain")),
        TopoQuery::Oriented { .. } => Phrase::new(key!("expand-parallel")),
        TopoQuery::Extreme { .. } => Phrase::new(key!("expand-topmost")),
        TopoQuery::Largest => Phrase::new(key!("expand-largest")),
        TopoQuery::OfNode { .. } => Phrase::new(key!("expand-feature-faces")),
        TopoQuery::FromSource { .. } | TopoQuery::Union { .. } | TopoQuery::Minus { .. } | TopoQuery::Filter { .. } => {
            Phrase::new(key!("expand-described-short"))
        }
    }
}

/// How many elements a reference picked by hand; none for a description.
fn picks(reference: &TopoRef) -> Arg {
    let count = if let TopoQuery::Picks(list) = &reference.query {
        list.len()
    } else {
        usize::from(matches!(reference.query, TopoQuery::Pick(_)))
    };
    Arg::Text(count.to_string())
}

/// The glyph, the words and what follows them of an operation the program named.
pub(crate) fn operation_words(input: &TreeInput<'_>, n: &Numbers<'_>, kind: &FeatureKind) -> Option<Worded> {
    let doc = input.doc;
    let phrase = |k| Phrase::new(k);
    Some(match kind {
        FeatureKind::Prism(prism) => prism_words(n, prism),
        FeatureKind::Revolve(revolve) => {
            let words = phrase(key!("feat-revolve")).with("angle", n.text(FeatureField::Angle, &revolve.turn.angle));
            Worded::of(Glyph::Cube, words, None)
        }
        FeatureKind::Sweep(_) => Worded::of(Glyph::Cube, phrase(key!("feat-sweep")), None),
        FeatureKind::Loft(loft) => {
            let tail = match loft.result {
                LoftResult::Surface => Some(phrase(key!("feat-suffix-surface"))),
                LoftResult::Solid(Combine::NewBody) => None,
                LoftResult::Solid(Combine::Cut(_)) => Some(phrase(key!("feat-suffix-cut"))),
                LoftResult::Solid(Combine::Add(_)) => Some(phrase(key!("feat-suffix-union"))),
                LoftResult::Solid(Combine::Intersect(_)) => Some(phrase(key!("feat-suffix-intersect"))),
            };
            let words = phrase(key!("feat-loft"))
                .with("n", Arg::Text((loft.sections.len() + loft.face_sections.len()).to_string()));
            Worded::of(Glyph::Stack, words, tail.map(Tail::Words))
        }
        FeatureKind::Primitive(primitive) => primitive_words(n, &primitive.shape),
        FeatureKind::Fillet(fillet) => {
            let words = phrase(key!("feat-fillet"))
                .with("r", n.text(FeatureField::Radius, &fillet.radius))
                .with("which", Arg::Phrase(Box::new(which(&fillet.edges))));
            Worded::of(Glyph::Circle, words, None)
        }
        FeatureKind::Chamfer(chamfer) => chamfer_words(n, chamfer),
        FeatureKind::Shell(shell) => {
            let words = phrase(key!("feat-shell"))
                .with("t", n.text(FeatureField::Thickness, &shell.thickness))
                .with("n", picks(&shell.open));
            Worded::of(Glyph::Shell, words, None)
        }
        FeatureKind::Draft(draft) => {
            let words = phrase(key!("feat-draft"))
                .with("angle", n.text(FeatureField::Angle, &draft.angle))
                .with("n", picks(&draft.faces));
            Worded::of(Glyph::Draft, words, None)
        }
        FeatureKind::Hole(hole) => {
            let d = n.text(FeatureField::Diameter, &hole.diameter);
            let h = n.text(FeatureField::HoleDepth, &hole.depth);
            let words = match &hole.place {
                HolePlace::SketchPoints { sketch, .. } => {
                    let count = doc.sketch(*sketch).map_or(0, |record| record.lone_points().count());
                    phrase(key!("feat-holes")).with("n", Arg::Text(count.to_string())).with("d", d).with("h", h)
                }
                HolePlace::Face { .. } => phrase(key!("feat-hole")).with("d", d).with("h", h),
            };
            Worded::of(Glyph::Circle, words, None)
        }
        FeatureKind::Thread(thread) => thread_words(n, thread),
        FeatureKind::Auger(auger) => {
            let words = phrase(key!("feat-auger"))
                .with("d", n.text(FeatureField::OuterDiameter, &auger.size.outer_diameter))
                .with("pitch", n.text(FeatureField::Pitch, &auger.size.pitch))
                .with("len", n.text(FeatureField::Length, &auger.run.length));
            Worded::of(Glyph::Spiral, words, None)
        }
        FeatureKind::Sketch(_)
        | FeatureKind::Plane(_)
        | FeatureKind::Point(_)
        | FeatureKind::Axis(_)
        | FeatureKind::PushFace(_)
        | FeatureKind::RemoveFace(_)
        | FeatureKind::Thicken(_)
        | FeatureKind::FaceCopy(_)
        | FeatureKind::OffsetSurface(_)
        | FeatureKind::SurfaceReplace(_)
        | FeatureKind::Patch(_)
        | FeatureKind::Stitch(_)
        | FeatureKind::Trim(_)
        | FeatureKind::SplitFace(_)
        | FeatureKind::SplitBody(_)
        | FeatureKind::Mirror(_)
        | FeatureKind::LinearArray(_)
        | FeatureKind::CircularArray(_)
        | FeatureKind::BodyBoolean(_)
        | FeatureKind::Move(_)
        | FeatureKind::Piece(_)
        | FeatureKind::MirrorPart(_)
        | FeatureKind::Instance(_)
        | FeatureKind::CompPattern(_)
        | FeatureKind::Import(_)
        | FeatureKind::MeshPiece(_)
        | FeatureKind::MeshSolid(_)
        | FeatureKind::MeshRecognised(_) => return surface_words(input, n, kind),
    })
}

/// The glyph, the words and what follows them of an operation the program named.
pub(crate) struct Worded {
    pub(crate) glyph: Glyph,
    pub(crate) words: Phrase,
    pub(crate) tail: Option<Tail>,
}

impl Worded {
    fn of(glyph: Glyph, words: Phrase, tail: Option<Tail>) -> Worded {
        Worded { glyph, words, tail }
    }
}

/// The words of an extrusion: "Extrude h=8" for a body of its own, "Boss h=20", "Cut h=16" or "Intersect h=20" with
/// the body of its part.
fn prism_words(n: &Numbers<'_>, prism: &qymcad_doc::PrismFeature) -> Worded {
    let height = match &prism.extent {
        Extent::Length { value }
        | Extent::Symmetric { value }
        | Extent::TwoSides { first: value, .. }
        | Extent::AlongFace { depth: value, .. } => n.size(FeatureField::Distance, value),
        Extent::ThroughAll { .. } | Extent::ThroughAllBothSides | Extent::ToFace { .. } | Extent::ToPlane { .. } => {
            Arg::Text(String::from("..."))
        }
    };
    let words = match prism.combine {
        Combine::NewBody => Phrase::new(key!("feat-extrude")).with("h", height),
        Combine::Add(_) => combined(key!("bool-boss"), height),
        Combine::Cut(_) => combined(key!("bool-cut"), height),
        Combine::Intersect(_) => combined(key!("bool-intersect-short"), height),
    };
    Worded::of(combine_glyph(prism.combine), words, None)
}

/// The words of a chamfer: its size (one distance, two, or a distance and an angle) and its edges.
fn chamfer_words(n: &Numbers<'_>, chamfer: &qymcad_doc::ChamferFeature) -> Worded {
    let size = match &chamfer.size {
        ChamferSize::Symmetric { distance } => n.text(FeatureField::ChamferDistance, distance),
        ChamferSize::TwoDistances { first, second } => Arg::Phrase(Box::new(
            Phrase::new(key!("feat-size-two"))
                .with("a", n.text(FeatureField::ChamferDistance, first))
                .with("b", Arg::length_digits(n.of(FeatureField::ChamferSecond, second))),
        )),
        ChamferSize::DistanceAngle { distance, angle } => Arg::Phrase(Box::new(
            Phrase::new(key!("feat-chamfer-dist-angle"))
                .with("d", n.text(FeatureField::ChamferDistance, distance))
                .with("angle", Arg::Angle(n.of(FeatureField::ChamferSecond, angle))),
        )),
    };
    let words = Phrase::new(key!("feat-chamfer"))
        .with("size", size)
        .with("which", Arg::Phrase(Box::new(which(&chamfer.edges))));
    Worded::of(Glyph::Triangle, words, None)
}

/// "Boss h=20": the words of a boolean with the height of its extrusion.
fn combined(op: qymcad_phrase::Key, height: Arg) -> Phrase {
    Phrase::new(key!("feat-combine")).with("op", Arg::Phrase(Box::new(Phrase::new(op)))).with("h", height)
}

/// The words of a primitive.
fn primitive_words(n: &Numbers<'_>, shape: &PrimitiveShape) -> Worded {
    let twice = |field, value| Arg::length_digits(2.0 * n.of(field, value));
    match shape {
        PrimitiveShape::Box { width, depth, height } => {
            let words = Phrase::new(key!("feat-box"))
                .with("x", n.text(FeatureField::Width, width))
                .with("y", n.text(FeatureField::Depth, depth))
                .with("z", n.text(FeatureField::Height, height));
            Worded::of(Glyph::Cube, words, None)
        }
        PrimitiveShape::Cylinder { radius, height } => {
            let words = Phrase::new(key!("feat-cylinder"))
                .with("d", twice(FeatureField::Radius, radius))
                .with("h", n.text(FeatureField::Height, height));
            Worded::of(Glyph::Cylinder, words, None)
        }
        PrimitiveShape::Sphere { radius } => Worded::of(
            Glyph::Circle,
            Phrase::new(key!("feat-sphere")).with("d", twice(FeatureField::Radius, radius)),
            None,
        ),
        PrimitiveShape::Cone { radius, top_radius, height } => {
            let words = Phrase::new(key!("feat-cone"))
                .with("d1", twice(FeatureField::Radius, radius))
                .with("d2", twice(FeatureField::SecondRadius, top_radius))
                .with("h", n.text(FeatureField::Height, height));
            Worded::of(Glyph::Cube, words, None)
        }
        PrimitiveShape::Torus { radius, tube_radius } => {
            let words = Phrase::new(key!("feat-torus"))
                .with("r", n.text(FeatureField::Radius, radius))
                .with("r2", n.text(FeatureField::SecondRadius, tube_radius));
            Worded::of(Glyph::Circle, words, None)
        }
        PrimitiveShape::Prism { radius, sides, height } => {
            let words = Phrase::new(key!("feat-prism"))
                .with("n", n.text(FeatureField::Sides, sides))
                .with("d", twice(FeatureField::Radius, radius))
                .with("h", n.text(FeatureField::Height, height));
            Worded::of(Glyph::Hexagon, words, None)
        }
    }
}

/// The words of a thread: its designation (M, Tr, Rd, or a diameter), its side and its length, and the starts when
/// there are several.
fn thread_words(n: &Numbers<'_>, thread: &qymcad_doc::ThreadFeature) -> Worded {
    let size = &thread.size;
    let length = |field, value: &Value| Length::mm(n.of(field, value));
    let given = |standard: &ByStandard, field| match standard {
        ByStandard::Standard => None,
        ByStandard::Given(value) => Some(length(field, value)),
    };
    let starts = n.of(FeatureField::Starts, &size.starts);
    let spec = ThreadSpec {
        standard: size.standard,
        nominal: length(FeatureField::Nominal, &size.nominal),
        pitch: match &size.pitch {
            ThreadPitch::Standard => Pitch::Standard,
            ThreadPitch::Given(value) => Pitch::Given(length(FeatureField::Pitch, value)),
        },
        starts: count_of(starts),
        hand: size.hand,
        side: size.side,
        fit: length(FeatureField::Fit, &size.fit),
        crest_radius: given(&size.crest_radius, FeatureField::CrestRadius),
        root_radius: given(&size.root_radius, FeatureField::RootRadius),
        custom: CustomProfile {
            depth: given(&size.depth, FeatureField::ThreadDepth),
            angle: qymcad_math::Angle::degrees(n.of(FeatureField::ProfileAngle, &size.profile_angle)),
        },
    };
    let geometry = spec.geometry();
    // The designation of a thread is its name in millimetres in every unit ("M10x1.5"), the digits of a plain number.
    let mm = |length: Length| plain_digits(length.mm, Precision::Thousandths);
    let (major, pitch) = (mm(geometry.major), mm(geometry.pitch));
    let name = match spec.standard {
        ThreadStandard::MetricIso => format!("M{major}\u{d7}{pitch}"),
        ThreadStandard::TrapezoidalTr => format!("Tr{major}\u{d7}{pitch}"),
        ThreadStandard::RoundRd => format!("Rd{major}\u{d7}{pitch}"),
        ThreadStandard::Acme | ThreadStandard::Buttress | ThreadStandard::Custom => {
            format!("\u{d8}{major}\u{d7}{pitch}")
        }
    };
    let flank = match spec.side {
        ThreadSide::Internal => key!("thread-internal"),
        ThreadSide::External => key!("thread-external"),
    };
    let words = Phrase::new(key!("feat-thread"))
        .with("name", Arg::Text(name))
        .with("side", Arg::Phrase(Box::new(Phrase::new(flank))))
        .with("len", n.text(FeatureField::Length, &thread.run.length));
    let tail = (spec.starts > 1)
        .then(|| Tail::Words(Phrase::new(key!("count-starts")).with("n", Arg::Text(spec.starts.to_string()))));
    Worded::of(Glyph::Spiral, words, tail)
}

/// A whole count from its number: a number past the counts a thread takes is the least count, one.
fn count_of(number: f64) -> u32 {
    qymcad_value::count_of(number, qymcad_value::CountRange { min: 1, max: u32::MAX }).unwrap_or(1)
}

/// The words of the operations on faces, surfaces, copies and imports.
fn surface_words(input: &TreeInput<'_>, n: &Numbers<'_>, kind: &FeatureKind) -> Option<Worded> {
    let phrase = |k| Phrase::new(k);
    let offset_tail = |value: f64| (value.abs() >= tol::VALUE).then(|| Tail::Signed(signed(value)));
    Some(match kind {
        FeatureKind::PushFace(push) => {
            let d = signed(n.of(FeatureField::Distance, &push.distance));
            Worded::of(Glyph::PushFace, phrase(key!("feat-push-face")).with("d", d), None)
        }
        FeatureKind::Trim(_) => Worded::of(Glyph::Scissors, phrase(key!("feat-trim")), None),
        FeatureKind::Stitch(stitch) => {
            let words = phrase(key!("feat-stitch")).with("n", Arg::Text(stitch.sheets.len().to_string()));
            Worded::of(Glyph::Stitch, words, None)
        }
        FeatureKind::MeshSolid(_) => {
            let open = input.facts.open.contains(&n.node);
            Worded::of(
                Glyph::Cube,
                phrase(if open { key!("feat-mesh-solid-open") } else { key!("feat-mesh-solid") }),
                None,
            )
        }
        FeatureKind::MeshRecognised(_) => {
            let open = input.facts.open.contains(&n.node);
            let word = if open { key!("feat-mesh-recognised-open") } else { key!("feat-mesh-recognised") };
            Worded::of(Glyph::Cube, phrase(word), None)
        }
        FeatureKind::Patch(patch) => {
            Worded::of(Glyph::Patch, phrase(key!("feat-patch")).with("n", picks(&patch.edges)), None)
        }
        FeatureKind::SurfaceReplace(replace) => {
            Worded::of(Glyph::Replace, phrase(key!("feat-surface-replace")).with("n", picks(&replace.faces)), None)
        }
        FeatureKind::FaceCopy(copy) => {
            Worded::of(Glyph::FaceCopy, phrase(key!("feat-face-copy")).with("n", picks(&copy.faces)), None)
        }
        FeatureKind::OffsetSurface(offset) => {
            let d = n.text(FeatureField::OffsetDistance, &offset.offset);
            Worded::of(Glyph::Offset, phrase(key!("feat-offset-surface")).with("d", d), None)
        }
        FeatureKind::RemoveFace(remove) => {
            Worded::of(Glyph::Erase, phrase(key!("feat-remove-face")).with("n", picks(&remove.faces)), None)
        }
        FeatureKind::SplitFace(split) => Worded::of(
            Glyph::SplitFace,
            phrase(key!("feat-split-face")),
            offset_tail(n.of(FeatureField::SplitOffset, &split.offset)),
        ),
        FeatureKind::Thicken(thicken) => {
            let d = signed(n.of(FeatureField::Thickness, &thicken.thickness));
            Worded::of(Glyph::Thicken, phrase(key!("feat-thicken")).with("d", d), None)
        }
        FeatureKind::SplitBody(split) => {
            let words = phrase(key!("feat-split-body")).with("n", Arg::Text(split.pieces.pieces.to_string()));
            Worded::of(Glyph::SplitBody, words, offset_tail(n.of(FeatureField::SplitOffset, &split.offset)))
        }
        FeatureKind::Mirror(_)
        | FeatureKind::LinearArray(_)
        | FeatureKind::CircularArray(_)
        | FeatureKind::BodyBoolean(_)
        | FeatureKind::Move(_)
        | FeatureKind::Piece(_)
        | FeatureKind::MirrorPart(_)
        | FeatureKind::Instance(_)
        | FeatureKind::Import(_)
        | FeatureKind::MeshPiece(_) => return copy_words(input, n, kind),
        FeatureKind::Sketch(_)
        | FeatureKind::Plane(_)
        | FeatureKind::Point(_)
        | FeatureKind::Axis(_)
        | FeatureKind::Prism(_)
        | FeatureKind::Revolve(_)
        | FeatureKind::Sweep(_)
        | FeatureKind::Loft(_)
        | FeatureKind::Primitive(_)
        | FeatureKind::Fillet(_)
        | FeatureKind::Chamfer(_)
        | FeatureKind::Shell(_)
        | FeatureKind::Draft(_)
        | FeatureKind::Hole(_)
        | FeatureKind::Thread(_)
        | FeatureKind::Auger(_)
        | FeatureKind::CompPattern(_) => return None,
    })
}

/// The words of the copies, the booleans of bodies, the moves and the imports.
fn copy_words(input: &TreeInput<'_>, n: &Numbers<'_>, kind: &FeatureKind) -> Option<Worded> {
    let doc = input.doc;
    let phrase = |k| Phrase::new(k);
    Some(match kind {
        FeatureKind::Mirror(mirror) => {
            let across = match &mirror.plane {
                FeaturePlane::Face(_) => Arg::Phrase(Box::new(phrase(key!("ref-face")))),
                FeaturePlane::Datum(_) => Arg::Phrase(Box::new(phrase(key!("ref-datum")))),
                FeaturePlane::World(base) => Arg::from(DisplayName::Made(Phrase::new(base.word()))),
            };
            Worded::of(Glyph::Mirror, phrase(key!("feat-mirror")).with("plane", across), None)
        }
        FeatureKind::LinearArray(array) => {
            let first = whole(n.of(FeatureField::Count(qymcad_doc::ArrayDirection::First), &array.first.count));
            let second = whole(n.of(FeatureField::Count(qymcad_doc::ArrayDirection::Second), &array.second.count));
            let times = if second > 1 { format!("\u{d7}{first}\u{d7}{second}") } else { format!("\u{d7}{first}") };
            Worded::of(Glyph::LinearPattern, phrase(key!("feat-linear-array")).with("n", Arg::Text(times)), None)
        }
        FeatureKind::CircularArray(array) => {
            let words = phrase(key!("feat-circular-array"))
                .with("n", n.text(FeatureField::Count(qymcad_doc::ArrayDirection::First), &array.count))
                .with("angle", n.text(FeatureField::Angle, &array.angle));
            Worded::of(Glyph::CircularPattern, words, None)
        }
        FeatureKind::BodyBoolean(boolean) => {
            let word = match boolean.op {
                BodyOp::Cut => key!("feat-body-cut"),
                BodyOp::Union => key!("feat-body-union"),
                BodyOp::Intersect => key!("feat-body-intersect"),
            };
            Worded::of(Glyph::Intersect, phrase(word), None)
        }
        FeatureKind::Move(_) => Worded::of(Glyph::Move, phrase(key!("feat-move")), None),
        FeatureKind::Piece(piece) => Worded::of(
            Glyph::Cube,
            phrase(key!("feat-piece")).with(
                "part",
                Arg::from(body_part_name(&doc, piece.source).unwrap_or_else(|| DisplayName::Given(String::new()))),
            ),
            None,
        ),
        FeatureKind::MirrorPart(_) => Worded::of(Glyph::Mirror, phrase(key!("feat-mirror-part")), None),
        FeatureKind::Instance(instance) => {
            let name = qymcad_doc::display_name_arg(&doc, AnyId::Component(instance.source));
            Worded::of(Glyph::CubeTransparent, phrase(key!("feat-part-instance")).with("name", name), None)
        }
        FeatureKind::Import(import) => Worded::of(
            Glyph::Import,
            phrase(key!("feat-import")).with("file", qymcad_doc::display_name_arg(&doc, AnyId::Source(import.source))),
            None,
        ),
        FeatureKind::MeshPiece(piece) => Worded::of(
            Glyph::Import,
            phrase(key!("feat-mesh-piece"))
                .with("file", qymcad_doc::display_name_arg(&doc, AnyId::Source(piece.source))),
            None,
        ),
        FeatureKind::Sketch(_)
        | FeatureKind::Plane(_)
        | FeatureKind::Point(_)
        | FeatureKind::Axis(_)
        | FeatureKind::Prism(_)
        | FeatureKind::Revolve(_)
        | FeatureKind::Sweep(_)
        | FeatureKind::Loft(_)
        | FeatureKind::Primitive(_)
        | FeatureKind::Fillet(_)
        | FeatureKind::Chamfer(_)
        | FeatureKind::Shell(_)
        | FeatureKind::Draft(_)
        | FeatureKind::Hole(_)
        | FeatureKind::Thread(_)
        | FeatureKind::Auger(_)
        | FeatureKind::CompPattern(_)
        | FeatureKind::PushFace(_)
        | FeatureKind::RemoveFace(_)
        | FeatureKind::Thicken(_)
        | FeatureKind::FaceCopy(_)
        | FeatureKind::OffsetSurface(_)
        | FeatureKind::SurfaceReplace(_)
        | FeatureKind::Patch(_)
        | FeatureKind::Stitch(_)
        | FeatureKind::Trim(_)
        | FeatureKind::SplitFace(_)
        | FeatureKind::SplitBody(_)
        | FeatureKind::MeshSolid(_)
        | FeatureKind::MeshRecognised(_) => return None,
    })
}
