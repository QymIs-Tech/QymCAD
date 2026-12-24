//! The extrusion: regions of a sketch pushed along the normal of its plane, added to the body, cut out of it or
//! intersected with it, to a length, about the plane, two sides, through everything or up to a face. The Cut command is
//! this tool taken with the combine mode on cut. The one job owned here: the extrusion's spec, its hooks, its reopen
//! and its contract.

use qymcad_curve2::arrange::Pieces;
use qymcad_doc::{
    Combine, ContourRec, Crossing, Extent, FeatureCode, FeatureField, FeatureKind, LaidCurves, LayerWalls,
    PrismFeature, Refusal, Sides, SketchPlane, Value, ValueInput,
};
use qymcad_math::{Point2, Point3, Unit3};
use qymcad_notice::Notice;
use qymcad_phrase::{Phrase, Tone, key};
use qymcad_pick::WantKind;
use qymcad_tool::{
    Aim, Borrows, ChoiceKey, Code, Condition, Derived, Draft, Drives, FieldCase, FieldDefault, FieldInput, FieldKey,
    FieldOrigin, FieldSet, GroupPlace, HandleKey, HandleKind, HandlePlace, HandleSpec, HitAnswer, IconId, IconRef, Lit,
    ModeCase, ModeGroup, ModeIs, ModeKey, ModeOutcome, OpField, OpKind, Pick, ProductKind, RefusalKind, ReopenTarget,
    Reopens, SettingRef, Shown, SlotFill, SlotKey, SwitchIs, SwitchKey, SwitchSpec, TakesBefore, ToolContract,
    ToolHead, ToolRead, ToolSpec, ToolStart, ToolState, Upstream, UpstreamChange, Wanted, WrongAim, usual,
};

use super::frame::{
    BUDGET, Combines, Framed, Hooks, NOWHERE, RECTANGLE, Rise, WIDER, choice, command_spec, field, fixture, mode_is,
    modes, slab,
};
use super::regions::{Asks, Held, Regions};
use super::{EXTRUDE, LENGTH_SETTING};
use crate::common::BLOCK;
use crate::common::{
    PartFault, article, bare, bench, builtin, captioned, element_of, follows_unchanged, plane_of, plane_slot,
    plane_value, put_ref, seen_ref, sketch_on, tool_id,
};
use qymcad_tool::{BoxLayout, BoxOption, BoxPlace, BoxRow, BoxSection, FrameHooks};

/// The keys of the extrusion's spec, the hooks read them back.
#[derive(Clone, Debug)]
pub(super) struct Keys {
    regions: Regions,
    combines: Combines,
    extent: ModeKey,
    length: ChoiceKey,
    symmetric: ChoiceKey,
    two_sides: ChoiceKey,
    through: ChoiceKey,
    through_both: ChoiceKey,
    to_face: ChoiceKey,
    along_face: ChoiceKey,
    walls: ModeKey,
    straight: ChoiceKey,
    normal_to_face: ChoiceKey,
    face: SlotKey,
    flip: SwitchKey,
    last: SwitchKey,
    distance: FieldKey,
    second: FieldKey,
    arrow: HandleKey,
    second_arrow: HandleKey,
}

impl Keys {
    fn new() -> Result<Keys, PartFault> {
        Ok(Keys {
            regions: Regions::new()?,
            combines: Combines::new()?,
            extent: ModeKey::new("extent")?,
            length: ChoiceKey::new("length")?,
            symmetric: ChoiceKey::new("symmetric")?,
            two_sides: ChoiceKey::new("two-sides")?,
            through: ChoiceKey::new("through-all")?,
            through_both: ChoiceKey::new("through-both")?,
            to_face: ChoiceKey::new("to-face")?,
            along_face: ChoiceKey::new("along-face")?,
            walls: ModeKey::new("walls")?,
            straight: ChoiceKey::new("straight")?,
            normal_to_face: ChoiceKey::new("normal-to-face")?,
            face: SlotKey::new("face")?,
            flip: SwitchKey::new("flip")?,
            last: SwitchKey::new("last")?,
            distance: FieldKey::new("length")?,
            second: FieldKey::new("second-side")?,
            arrow: HandleKey::new("length-arrow")?,
            second_arrow: HandleKey::new("second-side-arrow")?,
        })
    }
}

/// The spec: the sketch and its regions (the region picker one press away), the face an extrusion up to a face reaches;
/// how it meets the body and how far it reaches; the length (and the second side's for two sides) at the geometry,
/// its sign its side: along the normal of the sketch plane when positive. The length of a fresh take is the Part's
/// setting of it, signed by the side the operation takes ([`Keys::first_side`]). The flip stands only through
/// everything to one side, the one extent with no number to carry its side.
fn spec(keys: &Keys) -> Result<ToolSpec, PartFault> {
    let head = ToolHead {
        name: builtin(key!("cmd-extrude")),
        icon: IconRef::Builtin(IconId::PartExtrude),
        help: article("part/01-extrude")?,
    };
    let prism = |field| OpField::Feature { kind: FeatureCode::Prism, field };
    // the length stands in every extent, greyed where the extent has none (`Keys::no_length`)
    let mut distance = field(keys.distance.clone(), key!("f-length"), prism(FeatureField::Distance), 0.0);
    distance.default = FieldDefault::Setting(SettingRef { bench: bench()?, name: Code::new(LENGTH_SETTING)? });
    let mut second = field(keys.second.clone(), key!("f-second-side"), prism(FeatureField::SecondDistance), 0.1);
    second.shown = Shown::When(mode_is(&keys.extent, &keys.two_sides));
    let mut slots =
        keys.regions.slots(Asks { sketch: key!("msg-pick-sketch-first"), regions: key!("msg-pick-a-contour") });
    // up to a face of any body of the part, of a sheet, or to a base or datum plane (in the view or by its row); a
    // sheet's face wins a tie with the face of a solid behind it
    let mut face = plane_slot(keys.face.clone(), key!("part-pick-face-up-to"), TakesBefore::Never);
    face.wants.kinds.push(WantKind::SheetFirst);
    // a face of another part seen in context too ([`crate::common::foreign_pick`])
    face.wants.scope = qymcad_pick::PickScope::AnyVisible;
    // several faces of one body up to which each contour goes to the one its run meets (Shift adds a face)
    face.takes = qymcad_tool::Takes::Many { max: None };
    // and the face a layer along a face follows, its depth the length
    face.shown = Shown::When(Condition::Any(vec![
        mode_is(&keys.extent, &keys.to_face),
        mode_is(&keys.extent, &keys.along_face),
    ]));
    slots.push(face);
    Ok(ToolSpec {
        modes: vec![
            keys.combines.modes(),
            ModeGroup {
                place: GroupPlace::Row,
                ..captioned(
                    key!("cmd-extent"),
                    modes(
                        &keys.extent,
                        &keys.length,
                        vec![
                            choice(&keys.length, builtin(key!("cmd-to-length"))),
                            choice(&keys.symmetric, builtin(key!("cmd-symmetric"))),
                            choice(&keys.two_sides, builtin(key!("cmd-two-sides"))),
                            choice(&keys.through, builtin(key!("cmd-through-all"))),
                            choice(&keys.through_both, builtin(key!("cmd-through-both"))),
                            choice(&keys.to_face, builtin(key!("cmd-to-face"))),
                            choice(&keys.along_face, builtin(key!("cmd-along-face"))),
                        ],
                    ),
                )
            },
            // in the box at the figure, by the depth (`layout`)
            ModeGroup {
                shown: Shown::When(mode_is(&keys.extent, &keys.along_face)),
                ..modes(
                    &keys.walls,
                    &keys.straight,
                    vec![
                        choice(&keys.straight, builtin(key!("cmd-walls-straight"))),
                        choice(&keys.normal_to_face, builtin(key!("cmd-walls-normal"))),
                    ],
                )
            },
        ],
        switches: vec![
            SwitchSpec {
                look: qymcad_tool::SwitchLook::Tick,
                key: keys.flip.clone(),
                word: builtin(key!("cmd-flip")),
                default: Lit::Off,
                // the side of a cut through everything, and of an extrusion up to a face or a plane
                shown: Shown::When(Condition::Any(vec![
                    mode_is(&keys.extent, &keys.through),
                    mode_is(&keys.extent, &keys.to_face),
                ])),
                // the released words under the pointer
                hint: Some(builtin(key!("cmd-reverse-hint"))),
            },
            SwitchSpec {
                look: qymcad_tool::SwitchLook::Tick,
                key: keys.last.clone(),
                word: builtin(key!("cmd-up-to-last")),
                default: Lit::Off,
                shown: Shown::When(mode_is(&keys.extent, &keys.to_face)),
                hint: Some(builtin(key!("cmd-up-to-last-hint"))),
            },
        ],
        slots,
        fields: vec![distance, second],
        handles: vec![
            arrow(&keys.arrow, Drives::Field(keys.distance.clone())),
            arrow(&keys.second_arrow, Drives::Field(keys.second.clone())),
        ],
        reopens: vec![Reopens::Node(FeatureCode::Prism)],
        // the box stands at the tip of the arrow of the length, as the released box did; in the corner until it shows
        box_place: BoxPlace::ByHandle(keys.arrow.clone()),
        layout: BoxLayout {
            sections: vec![BoxSection::plain(vec![
                BoxRow::captioned(builtin(key!("cmd-walls"))).option(BoxOption::Mode(keys.walls.clone())),
            ])],
            foot: Vec::new(),
        },
        ..command_spec(tool_id(&bench()?, EXTRUDE)?, head, ProductKind::Operation(OpKind::Feature(FeatureCode::Prism)))
    })
}

/// An arrow of the extrusion driving what `drives` says, free of the snap as the released command's arrows were: the
/// arrow of the length moves its number along the normal, dragged back past the sketch it goes negative; the arrow of
/// the second side moves its number.
fn arrow(key: &HandleKey, drives: Drives) -> HandleSpec {
    HandleSpec::of_command(key, HandleKind::Arrow, drives)
}

impl Keys {
    /// The side a shape goes to by itself: a cut from a sketch on a face of the part goes into the body, against the
    /// face's normal, else it would cut into the empty space outside; everything else goes along the normal. The sign
    /// of a length nobody typed, and the side of a cut through everything while the flip is not set.
    fn first_side(combine: Combine, plane: Option<&SketchPlane>) -> Sides {
        match (combine, plane) {
            (Combine::Cut(_), Some(SketchPlane::Face { .. })) => Sides::AgainstNormal,
            (Combine::NewBody | Combine::Add(_) | Combine::Cut(_) | Combine::Intersect(_), _) => Sides::AlongNormal,
        }
    }

    /// The side the operation chosen takes by itself on the sketch held ([`Keys::first_side`]).
    fn worked_side(&self, state: &ToolState, read: &ToolRead<'_>) -> Sides {
        let combine = self.combines.combine(state.choice(&self.combines.group));
        let plane = self.regions.sketch_of(state).and_then(|s| read.doc.sketch(s)).map(|s| &s.plane);
        Keys::first_side(combine, plane)
    }

    /// Where the flip of a cut through everything stands while the person has not set it (up to a face or a plane an
    /// unset flip runs toward the target, [`Keys::turned_side`]): lit when the side worked out
    /// is against the normal (a cut from a sketch on a face of the part), as the released button showed the side in
    /// force (`command_step`: `smart_flip` every frame while the side is automatic). Lit means against the normal.
    fn worked_flip(&self, state: &ToolState, read: &ToolRead<'_>) -> Lit {
        match self.worked_side(state, read) {
            Sides::AgainstNormal => Lit::On,
            Sides::AlongNormal => Lit::Off,
        }
    }

    /// The side an extrusion up to a face or a plane goes to: the flip as the person turned it; `None` while it is not
    /// turned, toward the target on whichever side it lies.
    fn turned_side(&self, state: &ToolState) -> Option<Sides> {
        state.switches.get(&self.flip).map(|lit| match lit {
            Lit::On => Sides::AgainstNormal,
            Lit::Off => Sides::AlongNormal,
        })
    }

    /// The side a cut through everything goes to: the flip as the person set it, else as worked out.
    fn through_side(&self, state: &ToolState, read: &ToolRead<'_>) -> Sides {
        match state.switches.get(&self.flip).copied().unwrap_or_else(|| self.worked_flip(state, read)) {
            Lit::On => Sides::AgainstNormal,
            Lit::Off => Sides::AlongNormal,
        }
    }

    /// The length nobody typed, dragged or kept from the node reopened, signed by the side the operation takes: a cut
    /// from a face into the body opens at -5 and an addition at 5, and an operation switched turns the sign with it.
    /// About the plane the length has no side and stands positive. A formula is the person's and keeps its sign.
    fn signed_length(&self, state: &ToolState, read: &ToolRead<'_>) -> Vec<FieldSet> {
        let Some(entry) = state.entry(&self.distance) else { return Vec::new() };
        let FieldInput::Parsed(ValueInput::Literal(number)) = entry.input else { return Vec::new() };
        // a layer along a face measures its depth from the face, not from the sketch: no side of the sketch signs it
        if !state.untouched(&self.distance) || state.choice(&self.extent) == Some(&self.along_face) {
            return Vec::new();
        }
        let symmetric = state.choice(&self.extent) == Some(&self.symmetric);
        let signed = match self.worked_side(state, read) {
            Sides::AgainstNormal if !symmetric => -number.abs(),
            Sides::AgainstNormal | Sides::AlongNormal => number.abs(),
        };
        vec![FieldSet { field: self.distance.clone(), input: ValueInput::Literal(signed) }]
    }

    /// The arrows of the length and of the second side, once regions are taken and the view is not borrowed for their
    /// pick, as the released command drew them (`feat_cmd_arrows`): from the middle of the regions taken on the
    /// sketch's plane, the first along the normal at its signed length, the second on the other side from the first;
    /// each laid at the end of its own length, so its tip stands past the face that length makes. Each points the way
    /// its number grows, so a drag of the first back past the sketch makes its length negative. The middle is the
    /// average of the points of the regions' outlines, as the released `feat_cmd_axis` averaged the points of the
    /// contours taken. The host lays only the arrows of the fields shown: the second with two sides, the length while
    /// the extent has one.
    fn arrows(&self, state: &ToolState, read: &ToolRead<'_>) -> Vec<HandlePlace> {
        let contours = self.regions.contours(state);
        let Some(sketch) = self.regions.sketch_of(state) else { return Vec::new() };
        let (Some(plane), Some(record)) = (read.facts.sketch_plane(sketch), read.doc.sketch(sketch)) else {
            return Vec::new();
        };
        let taken: Vec<&ContourRec> = record.contours.iter().filter(|c| contours.contains(&c.id)).collect();
        let outlines = record.contour_outlines(&taken, LaidCurves::Nothing, Pieces::Joined);
        let points: Vec<Point2> =
            outlines.into_iter().flatten().flat_map(|outline| outline.points(qymcad_math::tol::SAG_MAX)).collect();
        if points.is_empty() {
            return Vec::new();
        }
        let count = qymcad_value::real(points.len());
        let sum = points.iter().fold(Point2 { x: 0.0, y: 0.0 }, |sum, p| Point2 { x: sum.x + p.x, y: sum.y + p.y });
        let middle = plane.lift(Point2 { x: sum.x / count, y: sum.y / count });
        let normal = plane.normal();
        // the length nobody typed is drawn at the sign the operation gives it, the same frame it is put in the field
        let signed = self.signed_length(state, read).into_iter().find_map(|set| match set.input {
            ValueInput::Literal(number) => Some(number),
            ValueInput::Formula(_) => None,
        });
        let length = |field: &FieldKey| match signed.filter(|_| *field == self.distance) {
            Some(number) => number,
            None => usual::field_number(state, field, read).unwrap_or(0.0),
        };
        let along = |dir: Unit3, field: &FieldKey| middle + dir.get() * length(field);
        let second: Unit3 = if length(&self.distance) < 0.0 { normal } else { normal.reversed() };
        let first = self.layer_way(state, read, middle).unwrap_or(normal);
        vec![
            HandlePlace {
                item: qymcad_tool::HandleItem::Whole,
                rate: qymcad_tool::HandleRate::AsDragged,
                handle: self.arrow.clone(),
                at: along(first, &self.distance),
                dir: first,
            },
            HandlePlace {
                item: qymcad_tool::HandleItem::Whole,
                rate: qymcad_tool::HandleRate::AsDragged,
                handle: self.second_arrow.clone(),
                at: along(second, &self.second),
                dir: second,
            },
        ]
    }

    /// THE WAY A LAYER ALONG A FACE GROWS as its depth grows, along the normal of the sketch: into the material of the
    /// face for a cut, an intersection or a new body, out of it for an addition. A flat face says the side of its
    /// material by its outward normal; a curved one by the body it bounds, toward its box from the middle of the
    /// profile. `None` for any other extent, or while no face is picked. Reported behaviour: along a face, the arrow
    /// dragged up cut down, and dragged down in an addition grew the layer up.
    fn layer_way(&self, state: &ToolState, read: &ToolRead<'_>, middle: Point3) -> Option<Unit3> {
        if state.choice(&self.extent) != Some(&self.along_face) {
            return None;
        }
        let element = state.values(&self.face).iter().find_map(element_of)?;
        let body = element.body;
        let plane = self.regions.sketch_of(state).and_then(|s| read.facts.sketch_plane(s))?;
        let normal = plane.normal();
        let toward_material = match read.facts.face_place(body, &bare(element.sub.name())) {
            Some(face) => -face.normal.get().dot(normal.get()),
            None => (read.facts.body_facts(body)?.bounds.centre()? - middle).dot(normal.get()),
        };
        let into = if toward_material < 0.0 { normal.reversed() } else { normal };
        let combine = self.combines.combine(state.choice(&self.combines.group));
        Some(if matches!(combine, Combine::Add(_)) { into.reversed() } else { into })
    }

    /// The extent the modes and fields say; `None` for an extrusion up to a face that holds no face yet.
    /// THE FACE AN EXTRUSION REACHES, CLICKED: up to a face or along it, a click on a face goes to the face reached - a
    /// curved face always, as no profile lies on it; a flat one once a profile is held and no face is reached yet -
    /// past the profiles, which would take it first; the face reached clicked again is let go, and another flat face
    /// off the plane of the profile takes its place. `None` for any other click, which the regions place. Reported
    /// behaviour: a sphere clicked to cut up to it was taken as a profile and refused, "the face is not flat"; up to a
    /// face, the face picked could be neither let go nor replaced.
    fn reached_face_hit(
        &self,
        spec: &ToolSpec,
        state: &ToolState,
        pick: &Pick,
        read: &ToolRead<'_>,
    ) -> Option<HitAnswer> {
        let reaching = state.choice(&self.extent).is_some_and(|c| *c == self.to_face || *c == self.along_face);
        if !reaching {
            return None;
        }
        let reached = usual::fill_slot(spec, state, pick, &self.face);
        let (HitAnswer::Fill(put) | HitAnswer::Toggle(put)) = &reached else { return None };
        // a face that is no profile: refused as one by the rule of the profiles
        let as_profile =
            HitAnswer::Fill(qymcad_tool::SlotPut { slot: self.regions.profiles.clone(), value: put.value });
        let curved =
            matches!(crate::common::flat_plane_hit(as_profile, &self.regions.profiles, read), HitAnswer::Refuse(_));
        if let Some(again) = usual::let_go_again(spec, state, pick, &self.face) {
            return Some(again);
        }
        let held = !self.regions.contours(state).is_empty() || !self.regions.faces(state, read).is_empty();
        let waiting = state.values(&self.face).is_empty();
        let elsewhere = !waiting && self.regions.off_profile(state, &put.value, read);
        if !(curved || held && waiting || elsewhere) {
            // a click the profiles take goes to them; with a target held, any other is a target, put in place of
            // those held or added to them
            let profiles_take = matches!(
                usual::fill_slot(spec, state, pick, &self.regions.profiles),
                HitAnswer::Fill(_) | HitAnswer::Toggle(_)
            );
            if waiting || profiles_take {
                return None;
            }
        }
        let answer = crate::common::foreign_refused(&reached, read, crate::common::Foreign::Face).unwrap_or(reached);
        Some(self.added_or_put_instead(state, pick, answer))
    }

    /// A TARGET CLICKED WITH ONE HELD: with Shift a face of the body of those held, up to a face, is added to them, and
    /// anything else is refused in words; a plain click puts the target clicked in their place. Any other answer
    /// stands as it is.
    fn added_or_put_instead(&self, state: &ToolState, pick: &Pick, answer: HitAnswer) -> HitAnswer {
        // a slot of many answers a click by toggling it in: a value held is let go before this, so here it adds
        let (HitAnswer::Fill(put) | HitAnswer::Toggle(put)) = &answer else { return answer };
        let held = state.values(&self.face);
        if put.slot != self.face || held.is_empty() {
            return answer;
        }
        if pick.modifiers.adds() {
            let body_of = |value: &qymcad_tool::SlotValue| element_of(value).map(|element| element.body);
            let one_body = body_of(&put.value).is_some_and(|body| held.iter().all(|h| body_of(h) == Some(body)));
            let up_to_face = state.choice(&self.extent).is_some_and(|c| *c == self.to_face);
            if one_body && up_to_face {
                return answer;
            }
            return HitAnswer::Refuse(crate::common::refused(
                key!("msg-up-to-faces-one-body"),
                qymcad_doc::RefusalPlace::Whole,
            ));
        }
        let mut next = state.clone();
        next.slots.insert(self.face.clone(), SlotFill::of(vec![put.value]));
        HitAnswer::Replace(Box::new(next))
    }

    fn extent_of(&self, state: &ToolState, inputs: usual::Inputs<'_>, read: &ToolRead<'_>) -> Option<Extent> {
        let value = |key: &FieldKey| inputs.value(key).unwrap_or_else(|| Value::literal(0.0));
        Some(match inputs.choice(&self.extent) {
            Some(c) if *c == self.symmetric => Extent::Symmetric { value: value(&self.distance) },
            Some(c) if *c == self.two_sides => {
                Extent::TwoSides { first: value(&self.distance), second: value(&self.second) }
            }
            Some(c) if *c == self.through => Extent::ThroughAll { side: self.through_side(state, read) },
            Some(c) if *c == self.through_both => Extent::ThroughAllBothSides,
            // a face picked is a face of its own body; a base or datum plane is a plane, never a face's plane
            Some(c) if *c == self.to_face => {
                let picked = inputs.items(&self.face);
                if let Some(element) = picked.iter().find_map(element_of) {
                    let crossing = match state.switches.get(&self.last).copied().unwrap_or(Lit::Off) {
                        Lit::On => Crossing::Last,
                        Lit::Off => Crossing::First,
                    };
                    let side = self.turned_side(state);
                    // the faces of the first face's body: each contour ends on the one its run meets
                    let body = element.body;
                    let faces: Vec<qymcad_doc::Picked> = picked
                        .iter()
                        .filter_map(element_of)
                        .filter(|one| one.body == body)
                        .map(|one| crate::common::seen_pick(read, one))
                        .collect();
                    let face = match faces.as_slice() {
                        [_, _, ..] => qymcad_doc::TopoRef::picks(faces),
                        [_] | [] => seen_ref(read, element),
                    };
                    Extent::ToFace { body, face, side, crossing }
                } else {
                    // every face was taken above: what is left is a base or a datum plane
                    Extent::ToPlane { plane: picked.iter().find_map(plane_of)?, side: self.turned_side(state) }
                }
            }
            // a layer follows a face: a base or a datum plane is no face to follow
            Some(c) if *c == self.along_face => {
                let element = inputs.items(&self.face).iter().find_map(element_of)?;
                let walls = match inputs.choice(&self.walls) {
                    Some(c) if *c == self.normal_to_face => LayerWalls::NormalToFace,
                    Some(_) | None => LayerWalls::Straight,
                };
                let face = seen_ref(read, element);
                Extent::AlongFace { body: element.body, face, depth: value(&self.distance), walls }
            }
            Some(_) | None => Extent::Length { value: value(&self.distance) },
        })
    }
}

impl Hooks for Keys {
    /// The flip of a fresh take is the person's to set: until set it stands where the side worked out puts it
    /// ([`Keys::worked_flip`]).
    fn start(&self, spec: &ToolSpec, start: &ToolStart, read: &ToolRead<'_>) -> Result<ToolState, Refusal> {
        let mut state = usual::start_from_selection(spec, start);
        state.switches.remove(&self.flip);
        Ok(self.regions.start(state, read.doc))
    }

    fn hit(&self, spec: &ToolSpec, state: &ToolState, pick: &Pick, read: &ToolRead<'_>) -> HitAnswer {
        self.reached_face_hit(spec, state, pick, read).unwrap_or_else(|| self.regions.hit(spec, state, pick, read))
    }

    fn request(&self, spec: &ToolSpec, state: &ToolState, read: &ToolRead<'_>) -> Draft {
        let inputs = match usual::inputs(spec, state) {
            Ok(inputs) => inputs,
            Err(wanted) => return Draft::Waiting(wanted),
        };
        let Some(extent) = self.extent_of(state, inputs, read) else {
            return Draft::Waiting(Wanted::Slot(self.face.clone()));
        };
        let combine = self.combines.combine(inputs.choice(&self.combines.group));
        let kind = FeatureKind::Prism(PrismFeature {
            faces: self.regions.faces(state, read),
            profiles: self.regions.contours(state),
            extent,
            combine,
        });
        crate::common::node_draft(inputs, read, kind)
    }

    /// The regions, the modes, the signed length and the flip of a cut through everything read back; the face an
    /// extrusion up to a face reaches, as a face of the body of its part (found by the document alone when nothing is
    /// built), so Enter unchanged keeps it.
    fn reopen(&self, spec: &ToolSpec, target: &ReopenTarget, read: &ToolRead<'_>) -> Result<ToolState, Refusal> {
        let mut state = usual::reopen_from_values(spec, target, read)?;
        let ReopenTarget::Node(node) = target else { return Ok(state) };
        let Some(record) = read.doc.node(*node) else { return Ok(state) };
        let FeatureKind::Prism(prism) = &record.kind else { return Ok(state) };
        self.regions.put_back(&mut state, Held { contours: &prism.profiles, faces: &prism.faces }, read.doc);
        state.modes.insert(self.combines.group.clone(), self.combines.choice(prism.combine).clone());
        let extent = match &prism.extent {
            Extent::Length { .. } => &self.length,
            Extent::Symmetric { .. } => &self.symmetric,
            Extent::TwoSides { .. } => &self.two_sides,
            Extent::ThroughAll { .. } => &self.through,
            Extent::ThroughAllBothSides => &self.through_both,
            Extent::ToFace { body, face, side: _, crossing: _ } => {
                state.slots.remove(&self.face);
                put_ref(&mut state, &self.face, *body, face, qymcad_doc::TopoKind::Face);
                &self.to_face
            }
            Extent::AlongFace { body, face, depth: _, walls } => {
                let walls = match walls {
                    LayerWalls::Straight => &self.straight,
                    LayerWalls::NormalToFace => &self.normal_to_face,
                };
                state.modes.insert(self.walls.clone(), walls.clone());
                state.slots.remove(&self.face);
                put_ref(&mut state, &self.face, *body, face, qymcad_doc::TopoKind::Face);
                &self.along_face
            }
            Extent::ToPlane { plane, side: _ } => {
                // a base or a datum plane gives itself back, with no body asked: the part may have none yet
                let values = plane_value(plane, || read.facts.part_body(record.part)).into_iter().collect();
                state.slots.insert(self.face.clone(), SlotFill::of(values));
                &self.to_face
            }
        };
        state.modes.insert(self.extent.clone(), extent.clone());
        // the side the operation takes by itself is left to it, so an operation switched in the reopen goes its own way
        // (released: `flip_auto` stayed on through a reopen and `smart_flip` worked the side out at Apply): a number
        // length on that side stands as one nobody typed and turns its sign with the operation; only a side the person
        // turned stands set. Reported behaviour: a cut on a face reopened, switched to an addition and applied went on
        // into the body, added nothing and was refused.
        let plane = self.regions.sketch_of(&state).and_then(|s| read.doc.sketch(s)).map(|s| &s.plane);
        let worked = Keys::first_side(prism.combine, plane);
        match &prism.extent {
            Extent::Length { value } | Extent::TwoSides { first: value, second: _ } => {
                let along = match value.input() {
                    ValueInput::Literal(number) => Some(*number >= 0.0),
                    ValueInput::Formula(_) => None,
                };
                let on_its_own = along == Some(worked == Sides::AlongNormal);
                if let Some(entry) = state.fields.get_mut(&self.distance).filter(|_| on_its_own) {
                    entry.origin = FieldOrigin::Default;
                }
            }
            Extent::ThroughAll { side } if *side != worked => {
                let against = *side == Sides::AgainstNormal;
                state.switches.insert(self.flip.clone(), if against { Lit::On } else { Lit::Off });
            }
            // up to a face or a plane the flip stands set only where the person turned it; unset, the tool runs toward
            // its target
            Extent::ToFace { side: Some(side), .. } | Extent::ToPlane { side: Some(side), .. } => {
                let against = *side == Sides::AgainstNormal;
                state.switches.insert(self.flip.clone(), if against { Lit::On } else { Lit::Off });
            }
            Extent::ThroughAll { .. }
            | Extent::Symmetric { .. }
            | Extent::AlongFace { .. }
            | Extent::ThroughAllBothSides
            | Extent::ToFace { side: None, .. }
            | Extent::ToPlane { side: None, .. } => {}
        }
        if let Extent::ToFace { crossing: Crossing::Last, .. } = &prism.extent {
            state.switches.insert(self.last.clone(), Lit::On);
        }
        Ok(state)
    }

    /// The sheet of the sketch shown flat while its regions are picked, the arrows of the sizes once it is given back;
    /// through everything, one way or both, dimmed while the extrusion adds: it goes through a body, and an addition
    /// has none to go through. Brought to the sizes by Enter from the picker, the tool says how to set them.
    fn derive(&self, state: &ToolState, read: &ToolRead<'_>) -> Derived {
        let adds = matches!(self.combines.combine(state.choice(&self.combines.group)), Combine::Add(_));
        let unavailable = if adds {
            [&self.through, &self.through_both]
                .into_iter()
                .map(|choice| ModeIs { group: self.extent.clone(), choice: choice.clone() })
                .collect()
        } else {
            Vec::new()
        };
        let borrows = self.regions.borrows(state);
        let handles = if borrows == Borrows::Nothing { self.arrows(state, read) } else { Vec::new() };
        let mut says = if self.regions.stepped(state) {
            vec![Notice { tone: Tone::Info, phrase: Phrase::new(key!("in-drag-or-type")) }]
        } else {
            Vec::new()
        };
        // with two sides the second is a field at the geometry, as the released bar said (`cmd-second-side-note`)
        if state.choice(&self.extent) == Some(&self.two_sides) {
            says.push(Notice { tone: Tone::Info, phrase: Phrase::new(key!("cmd-second-side-note")) });
        }
        // through everything, one way or both, and up to a face use no length: it stands greyed with its number
        let extent = state.choice(&self.extent);
        let no_length = [&self.through, &self.through_both, &self.to_face].into_iter().any(|c| extent == Some(c));
        let inactive = if no_length { vec![self.distance.clone()] } else { Vec::new() };
        Derived {
            borrows,
            unavailable,
            inactive,
            defaults: self.signed_length(state, read),
            switches: vec![SwitchIs { key: self.flip.clone(), is: self.worked_flip(state, read) }],
            handles,
            says,
            ..Derived::default()
        }
    }

    fn frame(&self) -> Option<&dyn FrameHooks> {
        Some(self)
    }
}

impl FrameHooks for Keys {
    /// Enter over the region picker steps to the sizes - unless the extrusion goes up to a face or a plane and holds
    /// it: with nothing left to size, Enter applies (along a face keeps its depth to size). Reported behaviour: up to a
    /// face with several contours, Enter did not apply.
    fn forward(&self, state: &ToolState, _read: &ToolRead<'_>) -> Option<ToolState> {
        let reaching = state.choice(&self.extent).is_some_and(|c| *c == self.to_face);
        if reaching && !state.values(&self.face).is_empty() {
            return None;
        }
        self.regions.forward(state)
    }

    fn missed(&self, state: &ToolState) -> Option<Refusal> {
        self.regions.missed(state)
    }
}

/// The contract: the rectangle of the fixture's sketch (40 x 30 from the origin on XY, the sketch selected) made a
/// body 10 high; a click on nothing refused; a cut or an intersection with no body refused; symmetric about the
/// plane, two sides; up to a face with no face clicked waits for one; at a negative length the body hangs below the
/// plane; the
/// length typed again on the extrusion reopened makes it 20 high, and a sketch laid on it follows that change; the
/// sketch's first dimension set to 50 widens the body.
pub(super) fn contract(keys: &Keys) -> Result<ToolContract, PartFault> {
    let up = |top: f64| slab(RECTANGLE, Rise { bottom: 0.0, top });
    let mode = |group: &ModeKey, choice: &ChoiceKey| ModeIs { group: group.clone(), choice: choice.clone() };
    let reopened = vec![FieldCase { field: keys.distance.clone(), typical: 20.0, outcome: up(20.0) }];
    let mut modes = keys.combines.cases(&up(10.0));
    modes.extend([
        ModeCase {
            mode: mode(&keys.extent, &keys.symmetric),
            outcome: ModeOutcome::Builds(slab(RECTANGLE, Rise { bottom: -5.0, top: 5.0 })),
        },
        ModeCase {
            mode: mode(&keys.extent, &keys.two_sides),
            outcome: ModeOutcome::Builds(slab(RECTANGLE, Rise { bottom: -0.1, top: 10.0 })),
        },
        ModeCase {
            mode: mode(&keys.extent, &keys.to_face),
            outcome: ModeOutcome::Refuses(RefusalKind::Said(builtin(key!("part-pick-face-up-to")))),
        },
        // along a face asks for the face it follows in the slot an extrusion up to a face asks for
        ModeCase {
            mode: mode(&keys.extent, &keys.along_face),
            outcome: ModeOutcome::Refuses(RefusalKind::Said(builtin(key!("part-pick-face-up-to")))),
        },
        // through everything, one way or both, is dimmed while the extrusion adds: a press leaves the length
        ModeCase { mode: mode(&keys.extent, &keys.through), outcome: ModeOutcome::Unavailable },
        ModeCase { mode: mode(&keys.extent, &keys.through_both), outcome: ModeOutcome::Unavailable },
    ]);
    Ok(ToolContract {
        taken: qymcad_tool::TakenBy::Command,
        fixtures: Vec::new(),
        items: Vec::new(),
        sequences: Vec::new(),
        dependency: Some(follows_unchanged(sketch_on(BLOCK.top())?, &reopened, &up(10.0))),
        reopened,
        switches: Vec::new(),
        tool: tool_id(&bench()?, EXTRUDE)?,
        fixture: fixture("rectangle-sketch")?,
        // the sketch selected gives its region at once: a click on the region would let it go
        picks: Vec::new(),
        // a click past the regions of the sketch held is refused as the released click in the view refused it
        wrong: vec![WrongAim {
            aim: Aim::Space(NOWHERE),
            refused: RefusalKind::Said(builtin(key!("msg-miss-contour"))),
        }],
        typical: vec![
            FieldCase { field: keys.distance.clone(), typical: 10.0, outcome: up(10.0) },
            FieldCase {
                field: keys.distance.clone(),
                typical: -10.0,
                outcome: slab(RECTANGLE, Rise { bottom: -10.0, top: 0.0 }),
            },
            FieldCase {
                field: keys.second.clone(),
                typical: 5.0,
                outcome: slab(RECTANGLE, Rise { bottom: -5.0, top: 10.0 }),
            },
        ],
        words: Vec::new(),
        modes,
        result: up(10.0),
        node: Some(FeatureCode::Prism),
        undo: Some(builtin(key!("f-extrusion"))),
        undo_steps: 1,
        kernel_refusal: None,
        upstream: Some(Upstream {
            change: UpstreamChange::SketchDimension { to: 50.0 },
            outcome: slab(WIDER, Rise { bottom: 0.0, top: 10.0 }),
        }),
        contexts: Vec::new(),
        curves: Vec::new(),
        budget: BUDGET,
        skips: Vec::new(),
    })
}

/// The extrusion and its contract.
pub(super) fn made() -> Result<super::Made, PartFault> {
    super::Made::framed(Framed::keyed(Keys::new()?, spec)?, |made| contract(&made.hooks))
}
