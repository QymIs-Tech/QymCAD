//! The profile of a shape made from a sketch: the sketch and the regions of it the shape is made of. The one job owned
//! here: the two slots every such tool asks first, and the rule that ties them - a picked region brings its sketch, a
//! sketch picked with one closed contour brings that contour, and every region held is of the sketch held - and the
//! region picker: the sheet of the sketch shown flat while regions are picked, the view given back for the sizes.
//!
//! Reported behaviour: every contour came in taken, so the first click in the ring round a hole let the rectangle go
//! and the circle alone was extruded (785 mm^3 for a plate of 11215). With two or more closed contours none is taken
//! until the person picks; with one it is taken at once, so Enter alone makes the shape.
//!
//! With something to choose the tool starts where the choice is: a new shape over a sketch of two or more closed
//! contours opens in the region picker, the sheet flat, where a click lands on a region. A single contour opens on the
//! sizes, and so does a shape reopened: it has been told its regions already, and the picker stays one press away.

use qymcad_doc::{
    AnyId, ContourClosure, ContourRec, DocView, FaceRef, Id, ItemRef, Refusal, RefusalPlace, SketchRec, TopoKind,
};
use qymcad_phrase::{Arg, Key, Phrase, key};
use qymcad_pick::WantKind;
use qymcad_select::Picked;
use qymcad_tool::{
    Borrows, Condition, EditingKind, FactKey, Found, HitAnswer, Memo, Pick, Reset, RowKind, Shown, SlotFill, SlotKey,
    SlotPut, SlotSpec, SlotValue, Takes, ToolRead, ToolSpec, ToolState, ViewRequest, usual,
};

use super::frame::{SlotWords, slot};
use crate::common::{PartFault, bare, element_of, face_ref, flat_plane_hit, is_face, put_ref, refused};
use qymcad_math::{Frame3, tol};

/// The two slots of a profile: the sketch, then its regions.
#[derive(Clone, Debug)]
pub(super) struct Regions {
    /// The sketch the regions are of.
    pub(super) sketch: SlotKey,
    /// The regions: closed contours of the sketch, each the area inside it minus its direct children.
    pub(super) profiles: SlotKey,
    /// The fact the tool holds while regions are picked on the flat sheet.
    flat: FactKey,
    /// The fact the tool holds while its regions are faces of bodies alone: no sketch is then asked for.
    faces_only: FactKey,
    /// Whether the regions may be of several sketches in one plane.
    sketches: Sketches,
}

/// Whether the regions of a profile may be of several sketches: an extrusion's and a sweep's may, lying in one plane;
/// a revolve's, whose axis is read in its sketch, may not.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Sketches {
    /// Regions of several sketches lying in one plane.
    InOnePlane,
    /// Regions of one sketch.
    One,
}

/// Whether the regions of a profile may be flat faces of bodies beside the contours of a sketch: an extrusion's and a
/// sweep's may, a revolve's (whose axis is of its sketch) may not.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum FaceRegions {
    /// A flat face of a body is a region too.
    Taken,
    /// Only the contours of a sketch are regions.
    Left,
}

/// What the two slots of a profile ask while they wait.
#[derive(Clone, Copy, Debug)]
pub(super) struct Asks {
    /// The words of the sketch slot.
    pub(super) sketch: Key,
    /// The words of the regions slot.
    pub(super) regions: Key,
}

/// Where a tool of a profile stands: picking regions on the sheet shown flat, or setting the sizes in the view as the
/// person left it - opened there, or brought there by Enter from the picker. Kept in the tool's own record, one byte.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Picking {
    /// The regions, on the flat sheet.
    Regions,
    /// The sizes, in the view, as the tool opened.
    Sizes,
    /// The sizes, in the view, reached by Enter from the picker: the tool tells how to set them.
    Stepped,
}

impl Picking {
    /// The byte of the tool's record that holds the picker.
    const REGIONS: u8 = 1;
    /// The byte of the tool's record that holds the sizes reached by Enter.
    const STEPPED: u8 = 2;

    /// What the tool's record holds.
    fn of(memo: &Memo) -> Picking {
        match memo.bytes().first() {
            Some(&Picking::REGIONS) => Picking::Regions,
            Some(&Picking::STEPPED) => Picking::Stepped,
            Some(_) | None => Picking::Sizes,
        }
    }

    /// The tool's record holding it.
    fn memo(self) -> Memo {
        match self {
            Picking::Regions => Memo::of(vec![Picking::REGIONS]),
            Picking::Sizes => Memo::empty(),
            Picking::Stepped => Memo::of(vec![Picking::STEPPED]),
        }
    }
}

impl Regions {
    /// The slots' keys and the fact of the flat sheet.
    pub(super) fn new(sketches: Sketches) -> Result<Regions, PartFault> {
        Ok(Regions {
            sketch: SlotKey::new("sketch")?,
            profiles: SlotKey::new("profiles")?,
            flat: FactKey::new("picking-regions")?,
            faces_only: FactKey::new("faces-only")?,
            sketches,
        })
    }

    /// The state of a fresh take settled ([`Regions::settle`]) and, for a new shape over a sketch of two or more
    /// closed contours none of which is taken, opened in the region picker.
    ///
    /// A sketch with no closed contour selected before the take is let go and the tool waits for another, as the
    /// released command let it go (`start_sketch_cmd`).
    pub(super) fn start(&self, mut state: ToolState, doc: DocView<'_>) -> ToolState {
        let open = |value: &SlotValue| open_sketch(value, doc);
        if state.values(&self.sketch).iter().any(open) {
            let kept: Vec<SlotValue> = state.values(&self.sketch).iter().copied().filter(|v| !open(v)).collect();
            state.slots.insert(self.sketch.clone(), SlotFill::of(kept));
        }
        let mut state = self.settle(state, doc);
        let choice = self.sketch_of(&state).is_some_and(|sketch| closed_contours(doc, sketch).len() > 1);
        if state.editing.kind() == EditingKind::New && choice && self.contours(&state).is_empty() {
            self.set_picking(&mut state, Picking::Regions);
        }
        state
    }

    /// Where the tool stands written into its record, and the fact of the flat sheet with it, so a condition of the
    /// spec reads it.
    fn set_picking(&self, state: &mut ToolState, picking: Picking) {
        state.memo = picking.memo();
        state.set_fact(&self.flat, Found::from(picking == Picking::Regions));
    }

    /// The refusal of a click that found nothing the tool takes: past every region of the sketch held it is "Missed -
    /// click a contour", as the released click in the view refused it (`profile_click_3d`: `msg-miss-contour`), the
    /// regions taken kept; with no sketch held, the usual words.
    pub(super) fn missed(&self, state: &ToolState) -> Option<Refusal> {
        self.sketch_of(state).map(|_| refused(key!("msg-miss-contour"), RefusalPlace::Whole))
    }

    /// What Enter does before it applies: over the flat sheet of a new shape with regions taken it gives the view back
    /// for the sizes and the tool stays in hand, the next Enter applies. A shape reopened, or one with no region taken,
    /// is not stepped.
    pub(super) fn forward(&self, state: &ToolState) -> Option<ToolState> {
        let stepped = Picking::of(&state.memo) == Picking::Regions
            && state.editing.kind() == EditingKind::New
            && !self.contours(state).is_empty();
        stepped.then(|| {
            let mut next = state.clone();
            self.set_picking(&mut next, Picking::Stepped);
            next
        })
    }

    /// Whether the sizes were reached by Enter from the picker with regions taken: the released command said then
    /// "Drag the arrow or type a size, then Enter" (`CommandTool::apply`, `in-drag-or-type`).
    pub(super) fn stepped(&self, state: &ToolState) -> bool {
        Picking::of(&state.memo) == Picking::Stepped && !self.contours(state).is_empty()
    }

    /// The view the tool borrows: the sheet of the sketch held, flat, while regions are picked.
    pub(super) fn borrows(&self, state: &ToolState) -> Borrows {
        match (Picking::of(&state.memo), self.sketch_of(state)) {
            (Picking::Regions, Some(sketch)) => Borrows::View(ViewRequest::Flat(sketch)),
            (Picking::Regions | Picking::Sizes | Picking::Stepped, _) => Borrows::Nothing,
        }
    }

    /// The two slots: the sketch, a row of the tree or a region of it clicked in the view, asked with `asks.sketch`;
    /// then the regions, many, with a reset - the person picks the regions again from nothing - asked with
    /// `asks.regions`, the words Enter is refused with while none is taken (the released extrusion and revolution:
    /// "Click inside the contours to extrude - the sketch has several, and none is taken").
    ///
    /// The sketch slot is the one a fresh take with nothing selected waits for, and the picker filters by the wish of
    /// the slot waited for, so that wish takes a region of the view. A region put into it is read as the pick of that
    /// region ([`Regions::hit`], [`Regions::settle`]): its sketch held, the region among the profiles. Reported
    /// behaviour: with nothing selected, a click on the region of a finished sketch reached nothing and Enter made no
    /// extrusion.
    /// With `faces` taken, a flat face of a body clicked is a region as well, and while the regions are faces alone
    /// the sketch slot is not asked for: a face is extruded without a sketch drawn on it.
    pub(super) fn slots(&self, asks: Asks, faces: FaceRegions) -> Vec<SlotSpec> {
        let words = SlotWords { ask: asks.sketch, readout: key!("opt-selected-n") };
        let mut sketch = slot(self.sketch.clone(), words, vec![WantKind::Contour]);
        sketch.rows = vec![RowKind::Sketch];
        let kinds = match faces {
            FaceRegions::Taken => {
                sketch.shown = Shown::When(Condition::Not(Box::new(Condition::Fact(self.faces_only.clone()))));
                vec![WantKind::Contour, WantKind::Face]
            }
            FaceRegions::Left => vec![WantKind::Contour],
        };
        let mut profiles = SlotSpec {
            takes: Takes::Many { max: None },
            reset: Reset::Offered,
            ..slot(
                self.profiles.clone(),
                // read as the released bar counted them: "Profiles: n"
                SlotWords { ask: asks.regions, readout: key!("cmd-profiles-n") },
                kinds,
            )
        };
        // a sketch drawn beside the part (in the assembly, in a part next to it) is a profile, and a face of another
        // part seen in context is a region too ([`crate::common::foreign_pick`]): the profiles look at all that is
        // shown, and so does the sketch slot the first click aims at - the picker asks with the scope of the slot aimed
        // at, for every tool of regions alike
        profiles.wants.scope = qymcad_pick::PickScope::AnyVisible;
        sketch.wants.scope = qymcad_pick::PickScope::AnyVisible;
        vec![sketch, profiles]
    }

    /// The sketch held.
    pub(super) fn sketch_of(&self, state: &ToolState) -> Option<Id<SketchRec>> {
        state.values(&self.sketch).iter().find_map(SlotValue::sketch)
    }

    /// The regions held, in the order picked.
    pub(super) fn contours(&self, state: &ToolState) -> Vec<Id<ContourRec>> {
        state.values(&self.profiles).iter().filter_map(contour_value).collect()
    }

    /// The faces of bodies held as regions, in the order picked.
    pub(super) fn faces(&self, state: &ToolState, read: &ToolRead<'_>) -> Vec<FaceRef> {
        self.held_faces(state).iter().filter_map(element_of).map(|element| face_ref(read, element)).collect()
    }

    /// The slot values of the faces of bodies held among the regions.
    fn held_faces(&self, state: &ToolState) -> Vec<SlotValue> {
        state.values(&self.profiles).iter().copied().filter(is_face).collect()
    }

    /// Whether the region `value` - a flat face, or a contour of a sketch - lies off the plane the regions held stand
    /// on: the plane of the sketch held, else of the first face held. A region already held is never off it - clicked
    /// again, it is let go.
    fn off_profile(&self, state: &ToolState, value: &SlotValue, read: &ToolRead<'_>) -> bool {
        let faces = self.held_faces(state);
        if faces.contains(value) || state.values(&self.profiles).contains(value) {
            return false;
        }
        let contour_plane = contour_value(value)
            .and_then(|contour| read.doc.sketch_of(AnyId::Contour(contour)))
            .and_then(|sketch| read.facts.sketch_plane(sketch));
        let Some(at) = contour_plane.or_else(|| face_frame(value, read)) else { return false };
        let held = self
            .sketch_of(state)
            .and_then(|sketch| read.facts.sketch_plane(sketch))
            .or_else(|| faces.iter().find_map(|face| face_frame(face, read)));
        held.is_some_and(|on| !on.plane().holds(at.plane(), tol::SKETCH_WELD))
    }

    /// A region the sketch slot took (a region selected before the take, sorted into the first slot whose wish takes
    /// it) moved among the profiles, first, so the sketch slot holds sketches only and the region brings its sketch.
    fn region_as_profile(&self, state: &mut ToolState) {
        let held = state.values(&self.sketch).to_vec();
        let regions: Vec<SlotValue> = held.iter().copied().filter(|value| contour_value(value).is_some()).collect();
        if regions.is_empty() {
            return;
        }
        let sketches: Vec<SlotValue> = held.into_iter().filter(|value| contour_value(value).is_none()).collect();
        let others = state.values(&self.profiles).iter().copied().filter(|value| !regions.contains(value));
        let profiles: Vec<SlotValue> = regions.iter().copied().chain(others).collect();
        state.slots.insert(self.sketch.clone(), SlotFill::of(sketches));
        state.slots.insert(self.profiles.clone(), SlotFill::of(profiles));
    }

    /// The state with its profile settled: the sketch of the first region held when no sketch is held, only the
    /// regions of the sketch held, and the one closed contour of the sketch when no region is held and it has exactly
    /// one.
    pub(super) fn settle(&self, mut state: ToolState, doc: DocView<'_>) -> ToolState {
        self.region_as_profile(&mut state);
        let contours = self.contours(&state);
        // the faces of bodies held stay among the regions whatever the sketch; held alone, no sketch is asked for
        let faces = self.held_faces(&state);
        state.set_fact(&self.faces_only, Found::from(contours.is_empty() && !faces.is_empty()));
        let of_first = contours.first().and_then(|c| doc.sketch_of(AnyId::Contour(*c)));
        let Some(sketch) = self.sketch_of(&state).or(of_first) else { return state };
        state.slots.insert(self.sketch.clone(), SlotFill::of(vec![sketch_item(sketch)]));
        // regions of several sketches stay where they may lie in one plane; the rebuild judges the plane
        let kept: Vec<SlotValue> = contours
            .into_iter()
            .filter(|c| self.sketches == Sketches::InOnePlane || doc.sketch_of(AnyId::Contour(*c)) == Some(sketch))
            .map(contour_item)
            .collect();
        let filled = if kept.is_empty() && faces.is_empty() {
            match closed_contours(doc, sketch).as_slice() {
                [one] => vec![contour_item(*one)],
                _ => Vec::new(),
            }
        } else {
            kept
        };
        let values = filled.into_iter().chain(faces).collect();
        state.slots.insert(self.profiles.clone(), SlotFill::of(values));
        state
    }

    /// A pick of the tool: the usual rule, then the profile settled when the pick changed the sketch (a sketch picked
    /// brings its one contour, a region of another sketch brings its sketch); a new sketch of a new shape opens the
    /// region picker as a fresh take does. A region of the sketch held is put by the host as any pick is: a click on
    /// it again lets it go.
    ///
    /// A sketch with no closed contour is refused "The sketch has no closed contour" and the tool waits on for another,
    /// as the released command let it go (`start_sketch_cmd`: `msg-no-closed-contour`).
    pub(super) fn hit(&self, spec: &ToolSpec, state: &ToolState, pick: &Pick, read: &ToolRead<'_>) -> HitAnswer {
        let doc = read.doc;
        // a face that is not flat is refused at the click: its outline lies on no plane
        let answer = flat_plane_hit(usual::fill_by_wants(spec, state, pick), &self.profiles, read);
        // a face of another part is taken in context only, as a sketch on it is
        if let Some(refused) = crate::common::foreign_refused(&answer, read, crate::common::Foreign::Face) {
            return refused;
        }
        if let HitAnswer::Fill(put) | HitAnswer::Toggle(put) = &answer
            && put.slot == self.profiles
            && is_face(&put.value)
        {
            // a face off the plane of the regions held makes no one profile with them
            if self.off_profile(state, &put.value, read) {
                return HitAnswer::Refuse(refused(key!("rebuild-face-off-profile"), RefusalPlace::Whole));
            }
            // a face clicked again lets it go: the host's toggle is done here, as the faces-only fact is settled with
            // the slot
            let mut next = state.clone();
            next.toggle(&self.profiles, put.value);
            return HitAnswer::Replace(Box::new(self.settle(next, doc)));
        }
        if let HitAnswer::Fill(put) | HitAnswer::Toggle(put) = &answer
            && put.slot == self.sketch
            && open_sketch(&put.value, doc)
        {
            return HitAnswer::Refuse(refused(key!("msg-no-closed-contour"), RefusalPlace::Whole));
        }
        let (HitAnswer::Fill(put) | HitAnswer::Toggle(put)) = &answer else { return answer };
        // A region the empty sketch slot took is the pick of that region: put as the profiles take it.
        let region = SlotPut { slot: self.profiles.clone(), value: put.value };
        let put = if put.slot == self.sketch && contour_value(&put.value).is_some() { &region } else { put };
        let mut next = state.clone();
        if put.slot == self.sketch {
            next.slots.insert(self.sketch.clone(), SlotFill::of(vec![put.value]));
            if self.sketch_of(&next) != self.sketch_of(state) {
                // another sketch drops the regions of the one before; the faces held stay
                next.slots.insert(self.profiles.clone(), SlotFill::of(self.held_faces(state)));
            }
        } else if put.slot == self.profiles
            && self.sketches == Sketches::InOnePlane
            && self.sketch_of(state).is_some()
            && contour_value(&put.value).is_some()
        {
            // a region of another sketch joins the regions held when it lies in their plane
            if self.off_profile(state, &put.value, read) {
                return HitAnswer::Refuse(refused(key!("profile-region-off-plane"), RefusalPlace::Whole));
            }
            return answer;
        } else if put.slot == self.profiles
            && let SlotValue::Item(picked) = put.value
            && let ItemRef::Record(AnyId::Contour(contour)) = picked.item
            && let Some(of) = doc.sketch_of(AnyId::Contour(contour))
            && self.sketch_of(state) != Some(of)
        {
            next.slots.insert(self.sketch.clone(), SlotFill::of(vec![sketch_item(of)]));
            let values = core::iter::once(put.value).chain(self.held_faces(state)).collect();
            next.slots.insert(self.profiles.clone(), SlotFill::of(values));
        } else {
            // A region of the sketch held, or any other slot: the host puts it as it puts any pick.
            return answer;
        }
        let settled = if self.sketch_of(&next) == self.sketch_of(state) || next.editing.kind() != EditingKind::New {
            self.settle(next, doc)
        } else {
            self.start(next, doc)
        };
        HitAnswer::Replace(Box::new(settled))
    }

    /// The profile of a record reopened put back into its slots: the contours, then the faces of bodies.
    pub(super) fn put_back(&self, state: &mut ToolState, profile: Held<'_>, doc: DocView<'_>) {
        let Held { contours, faces } = profile;
        if let Some(sketch) = contours.first().and_then(|c| doc.sketch_of(AnyId::Contour(*c))) {
            state.slots.insert(self.sketch.clone(), SlotFill::of(vec![sketch_item(sketch)]));
        }
        let values = contours.iter().copied().map(contour_item).collect();
        state.slots.insert(self.profiles.clone(), SlotFill::of(values));
        for held in faces {
            put_ref(state, &self.profiles, held.body, &held.face, TopoKind::Face);
        }
        state.set_fact(&self.faces_only, Found::from(contours.is_empty() && !faces.is_empty()));
    }
}

/// The regions a record holds: its contours and its faces of bodies.
#[derive(Clone, Copy)]
pub(super) struct Held<'a> {
    /// The contours.
    pub(super) contours: &'a [Id<ContourRec>],
    /// The faces of bodies.
    pub(super) faces: &'a [FaceRef],
}

/// Where the face a slot value holds stood when its body was last built, in world space.
fn face_frame(value: &SlotValue, read: &ToolRead<'_>) -> Option<Frame3> {
    let element = element_of(value).filter(|element| element.sub.kind() == TopoKind::Face)?;
    read.facts.face_place(element.sub.body(), &bare(element.sub.name())).map(|place| place.frame)
}

/// Whether `value` is a sketch with no closed contour: no profile or section can be made of it, and the tool lets it
/// go.
pub(super) fn open_sketch(value: &SlotValue, doc: DocView<'_>) -> bool {
    value.sketch().is_some_and(|sketch| closed_contours(doc, sketch).is_empty())
}

/// The closed contours of a sketch, in the order the sketch holds them.
pub(super) fn closed_contours(doc: DocView<'_>, sketch: Id<SketchRec>) -> Vec<Id<ContourRec>> {
    doc.sketch(sketch).map_or_else(Vec::new, |s| {
        s.contours.iter().filter(|c| c.closure == ContourClosure::Closed).map(|c| c.id).collect()
    })
}

/// THE WORDS OF THE PICK OF A CONTOUR among `candidates`, `words` with the place of `held` among them and their count,
/// "contour 2/3 - pick" as the released bar named it (`cmd-pick-contour-n`, `cmd-pick-contour-short`); the first
/// place while none of them is held.
pub(super) fn contour_of_n(words: Key, candidates: &[Id<ContourRec>], held: Option<Id<ContourRec>>) -> Phrase {
    let at = held.and_then(|held| candidates.iter().position(|c| *c == held)).map_or(1, |at| at + 1);
    Phrase::new(words).with("cur", Arg::count(at)).with("total", Arg::count(candidates.len()))
}

/// The contour a value of a slot names.
pub(super) fn contour_value(value: &SlotValue) -> Option<Id<ContourRec>> {
    match value {
        SlotValue::Item(Picked { item: ItemRef::Record(AnyId::Contour(contour)), sub: _ }) => Some(*contour),
        SlotValue::Item(_) | SlotValue::Plane(_) | SlotValue::Axis(_) | SlotValue::Space(_) | SlotValue::Sheet(_) => {
            None
        }
    }
}

/// A sketch as a value of a slot: its row of the tree.
pub(super) fn sketch_item(sketch: Id<SketchRec>) -> SlotValue {
    SlotValue::Item(Picked::whole(ItemRef::Record(AnyId::Sketch(sketch))))
}

/// A contour as a value of a slot.
pub(super) fn contour_item(contour: Id<ContourRec>) -> SlotValue {
    SlotValue::Item(Picked::whole(ItemRef::Record(AnyId::Contour(contour))))
}
