//! The section of the view, one tool for every workbench that shows bodies: a plane clicked - a base plane, a datum
//! plane or a flat face - hides the half of the model its normal points to, so the inside shows. The plane is shifted
//! along its normal by an offset, tilted about its two axes (to 89 deg either way) and flipped to show the other half.
//! The view only: no step of undo. The one job owned here: the section tool and the rule its plane is laid by; a
//! workbench registers it under its own id, icon and pick scope.
//!
//! The offset has an arrow along the normal of the plane laid, as the released section had (`draw_section_gizmo`,
//! `section.drag`): it stands where the centre of everything shown meets the plane, so it is in sight whatever plane
//! was picked, and dragging it shifts the plane.

use qymcad_doc::{AnyId, DatumNumber, ItemRef, Refusal, RefusalPlace, TopoKind, TopoRef};
use qymcad_math::{Angle, Plane, Rotation3, Unit3, Vec3};
use qymcad_notice::Notice;
use qymcad_ops::{DatumAt, datum_spec};
use qymcad_phrase::{Key, MessageKey, Phrase, Tone, key};
use qymcad_pick::{PickScope, PlaneRef, WantKind, Wants};
use qymcad_select::Picked;
use qymcad_value::{Range, ValueSpec, code};

use crate::{
    After, AfterApply, Back, BoxLayout, BoxPlace, BoxRow, BoxSection, Condition, Derived, Draft, Drives, Ends,
    FieldAnchor, FieldDefault, FieldKey, FieldSpec, FieldValue, Flow, Follow, FrameHooks, HandleKey, HandleKind,
    HandlePlace, HandleSpec, HitAnswer, Made, Naming, Need, Pick, PressAnswer, PressKey, PressSpec, PreviewKind,
    Product, ProductKind, Remember, ReopenTarget, Reset, RowKind, Shown, SlotKey, SlotSpec, SlotValue, Tag, Takes,
    TakesBefore, Tool, ToolHead, ToolId, ToolRead, ToolSpec, ToolStart, ToolState, Turned, ViewRequest, Wanted,
    turned_over, usual,
};

/// How far a section may be tilted either way, deg: at 90 deg the plane would lie along the line it was laid across
/// and show nothing new; the released command stopped its two tilts at 89.
const TILT_LIMIT: f64 = 89.0;

/// How far a section may be shifted either way, mm: the released command's range of the offset.
const OFFSET_LIMIT: f64 = 100_000.0;

/// Where a workbench's section stands among its tools: its id, its head, the scope its plane is picked in and the rows
/// of the tree that give a plane.
#[derive(Clone, Debug)]
pub struct SectionOf {
    /// The tool's id in its workbench.
    pub id: ToolId,
    /// Its head; the name on the bar is "Section" in every workbench.
    pub head: ToolHead,
    /// Where its plane is picked: the part worked in, or any part seen.
    pub scope: PickScope,
    /// The rows of the tree a plane is taken from.
    pub rows: Vec<RowKind>,
}

/// The section tool of the view.
pub struct ViewSection {
    spec: ToolSpec,
}

/// The plane slot of the section.
pub const SECTION_PLANE: SlotKey = SlotKey::of(code!("plane"));
/// The offset of the section along its normal, mm.
pub const SECTION_OFFSET: FieldKey = FieldKey::of(code!("offset"));
/// The first tilt of the section, deg.
pub const SECTION_TILT_FIRST: FieldKey = FieldKey::of(code!("tilt-1"));
/// The second tilt of the section, deg.
pub const SECTION_TILT_SECOND: FieldKey = FieldKey::of(code!("tilt-2"));
/// "Flip" of the section.
pub const SECTION_FLIP: PressKey = PressKey::of(code!("flip"));
/// The arrow of the offset, along the normal of the plane laid.
pub const SECTION_ARROW: HandleKey = HandleKey::of(code!("offset-arrow"));

/// The spec of a number of the section: the quantity of the number of a datum plane laid the same way (an offset is
/// a length, a tilt an angle), within `limit` either way. The section's own, as no operation stores it.
fn own_spec(number: DatumNumber, limit: f64) -> ValueSpec {
    let spec = datum_spec(number);
    // The limits are constants of this module and always make a range; were one to fail, the field would keep the
    // datum's own range rather than take none.
    Range::new(-limit..=limit).map_or(spec, |range| ValueSpec { range, ..spec })
}

/// A number of the section, in its box, starting at zero.
fn own_field(key: FieldKey, caption: Key, spec: ValueSpec) -> FieldSpec {
    FieldSpec {
        key,
        caption: MessageKey::Builtin(caption),
        value: FieldValue::Own(spec),
        default: FieldDefault::Number(0.0),
        anchor: FieldAnchor::InBox,
        naming: Naming::Plain,
        shown: Shown::Always,
    }
}

/// A refusal in the words of `phrase`.
fn refused(phrase: Key) -> Refusal {
    Refusal::said(Phrase::new(phrase), RefusalPlace::Whole)
}

/// The numbers a section is laid off its base by.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SectionBy {
    /// The shift along the tilted normal, mm.
    pub offset: f64,
    /// The turn about the base's first axis.
    pub tilt_first: Angle,
    /// The turn about the base's second axis.
    pub tilt_second: Angle,
}

/// THE PLANE THAT CUTS THE VIEW, laid off `base` by the released rule (`section_eff`): the base's first axis is the
/// world X crossed with its normal (the world Y when the normal lies within 26 deg of X, |n.x| >= 0.9), its second
/// the normal crossed with the first; the normal is turned about the first by the first tilt, then about the second
/// (as it stood before the first turn) by the second; the point is shifted along the turned normal by the offset. The
/// view hides the half the normal points to.
#[must_use]
pub fn section_plane(base: Plane, by: SectionBy) -> Plane {
    /// How far along X a normal may lean before the first axis is laid from Y instead, as the released rule did.
    const ALONG_X: f64 = 0.9;
    let n = base.normal;
    let helper = if n.get().x.abs() < ALONG_X { Unit3::X } else { Unit3::Y };
    let Some(u) = helper.get().cross(n.get()).unit() else { return base };
    let Some(v) = n.get().cross(u.get()).unit() else { return base };
    let first = Rotation3::about(u, by.tilt_first).apply_unit(n);
    let normal = Rotation3::about(v, by.tilt_second).apply_unit(first);
    let shift: Vec3 = normal.get() * by.offset;
    Plane { origin: base.origin + shift, normal }
}

/// THE PLANE A SLOT VALUE STANDS FOR, in the world, for every tool that reads one (the section of the view, the mirror
/// of a part), as the released program took a picked plane into the context (`plane_in_context`): a base plane of the
/// component worked in, where it stands, facing its frame's normal (for XZ that is X x Z = -Y, which the released
/// section's 60 measured rows confirm, `tests/data/released/section_eff.txt`), a datum plane where the last rebuild
/// placed it, picked as a plane or as its record, a flat face at its centre facing out. A mirror reflects the same
/// through either side. `None` for a datum not placed, a face not flat or not built, a value that is no plane.
#[must_use]
pub fn slot_plane(value: &SlotValue, read: &ToolRead<'_>) -> Option<Plane> {
    let datum = |plane| match read.facts.datum_at(AnyId::Plane(plane))? {
        DatumAt::Plane(plane) => Some(plane.frame.plane()),
        DatumAt::Axis(_) | DatumAt::Point(_) => None,
    };
    match value {
        // a base plane of the component worked in, where it stands
        SlotValue::Plane(PlaneRef::Base(base)) => Some(base.frame().moved(read.worked_world()).plane()),
        SlotValue::Plane(PlaneRef::Datum(plane))
        | SlotValue::Item(Picked { item: ItemRef::Record(AnyId::Plane(plane)), sub: _ }) => datum(*plane),
        SlotValue::Item(Picked { item: _, sub: Some(sub) }) if sub.kind() == TopoKind::Face => {
            let name = TopoRef::one(qymcad_doc::Picked { name: sub.name(), seen: None });
            let place = read.facts.face_place(sub.body()?, &name)?;
            Some(Plane { origin: place.origin, normal: place.normal })
        }
        SlotValue::Item(_) | SlotValue::Axis(_) | SlotValue::Space(_) | SlotValue::Sheet(_) => None,
    }
}

impl ViewSection {
    /// The section of a workbench.
    #[must_use]
    pub fn of(of: SectionOf) -> ViewSection {
        let slot = SlotSpec {
            key: SECTION_PLANE,
            ask: MessageKey::Builtin(key!("tb-section-pick")),
            readout: MessageKey::Builtin(key!("opt-selected-n")),
            wants: Wants { kinds: vec![WantKind::Plane, WantKind::Face], scope: of.scope },
            rows: of.rows,
            takes: Takes::One,
            need: Need::Required,
            before: TakesBefore::FromSelection,
            reset: Reset::Offered,
            shown: Shown::Always,
            picks: Shown::Always,
        };
        let tilt = own_spec(DatumNumber::TiltX, TILT_LIMIT);
        let spec = ToolSpec {
            id: of.id,
            head: of.head,
            flow: Flow::Command,
            modes: Vec::new(),
            switches: Vec::new(),
            // the flip is a press, as released (`section_flip`): each press turns the plane over and its offset with
            // it; it stands on the bar once a plane is picked
            presses: vec![PressSpec {
                key: SECTION_FLIP,
                word: MessageKey::Builtin(key!("sec-flip-btn")),
                face: crate::PressFace::Words,
                shown: Shown::When(Condition::Filled(SECTION_PLANE)),
                hint: Some(MessageKey::Builtin(key!("sec-flip-hint"))),
            }],
            slots: vec![slot],
            fields: vec![
                own_field(SECTION_OFFSET, key!("sec-offset"), own_spec(DatumNumber::Offset, OFFSET_LIMIT)),
                own_field(SECTION_TILT_FIRST, key!("sec-tilt1"), tilt),
                own_field(SECTION_TILT_SECOND, key!("sec-tilt2"), tilt),
            ],
            handles: vec![HandleSpec::of_command(&SECTION_ARROW, HandleKind::Arrow, Drives::Field(SECTION_OFFSET))],
            // Apply and Cancel while the plane is placed, as the released bar of the section (`plane_tool_described`)
            ends: Ends::ApplyCancel,
            after_apply: AfterApply::Continue,
            product: ProductKind::View,
            reopens: Vec::new(),
            remembers: Remember::Nothing,
            box_place: BoxPlace::BySlot(SECTION_PLANE),
            preview: PreviewKind::InputsOnly,
            // the offset, and the two tilts on one line after their numbers, as the released box (`section_layout`)
            layout: BoxLayout {
                sections: vec![BoxSection::plain(vec![
                    BoxRow::of(&SECTION_OFFSET),
                    BoxRow::captioned(MessageKey::Builtin(key!("box-tilts")))
                        .tagged(Tag::Number(1), &SECTION_TILT_FIRST)
                        .tagged(Tag::Number(2), &SECTION_TILT_SECOND),
                ])],
                foot: Vec::new(),
            },
        };
        ViewSection { spec }
    }

    /// The plane that cuts the view, laid off the plane picked by [`section_plane`], turned over by "Flip" (the
    /// base's normal reversed, the offset field already reading the number turned). A number typed as a formula is
    /// worked out over the document's names; a field that reads no number keeps the tool waiting on it.
    fn cut(state: &ToolState, base: Plane, read: &ToolRead<'_>) -> Result<Plane, Wanted> {
        let number =
            |field: &FieldKey| usual::field_number(state, field, read).ok_or_else(|| Wanted::Field(field.clone()));
        let by = SectionBy {
            offset: number(&SECTION_OFFSET)?,
            tilt_first: Angle::degrees(number(&SECTION_TILT_FIRST)?),
            tilt_second: Angle::degrees(number(&SECTION_TILT_SECOND)?),
        };
        let base = match Turned::of(&state.memo) {
            Turned::AsLaid => base,
            Turned::Over => Plane { origin: base.origin, normal: base.normal.reversed() },
        };
        Ok(section_plane(base, by))
    }

    /// The arrow of the offset where it stands: along the normal of the plane laid, at the centre of everything the
    /// document holds put onto the plane (the released `section_gizmo_geom` put the centre of the scene there),
    /// at the plane's own point while nothing is built. None before a plane is picked or while a number does not read.
    fn arrow(state: &ToolState, read: &ToolRead<'_>) -> Option<HandlePlace> {
        let base = state.values(&SECTION_PLANE).first().and_then(|value| slot_plane(value, read))?;
        let plane = ViewSection::cut(state, base, read).ok()?;
        let centre = read.facts.part_box(read.doc.root()).and_then(qymcad_math::Box3::centre);
        let at = centre.map_or(plane.origin, |centre| plane.project(centre));
        Some(HandlePlace {
            item: crate::HandleItem::Whole,
            rate: crate::HandleRate::AsDragged,
            handle: SECTION_ARROW,
            at,
            dir: plane.normal,
        })
    }
}

impl ViewSection {
    /// The plane cutting the view as the released section drew it (`draw_section_gizmo`): a square about the centre of
    /// what the document holds put onto the plane, of half side 0.55 of the diagonal of its box, filled 26 of 255 in
    /// the fill of a plane with its outline 1.5 points wide. Nothing before a plane is picked or while a number does
    /// not read; a document with nothing built draws the square about the plane's own point, 1 mm across.
    fn veil(state: &ToolState, read: &ToolRead<'_>) -> Vec<qymcad_raster::Overlay> {
        let Some(base) = state.values(&SECTION_PLANE).first().and_then(|value| slot_plane(value, read)) else {
            return Vec::new();
        };
        let Ok(plane) = ViewSection::cut(state, base, read) else { return Vec::new() };
        let whole = read.facts.part_box(read.doc.root());
        let centre = whole.and_then(qymcad_math::Box3::centre).map_or(plane.origin, |c| plane.project(c));
        let half = whole.map_or(0.0, qymcad_math::Box3::diagonal).max(1.0) * VEIL_SHARE;
        let normal = plane.normal;
        let u = normal.any_perpendicular().get();
        let v = normal.get().cross(u);
        let corner = |a: f64, b: f64| centre + u * (a * half) + v * (b * half);
        let corners = [corner(-1.0, -1.0), corner(1.0, -1.0), corner(1.0, 1.0), corner(-1.0, 1.0)];
        let look = qymcad_raster::VeilLook {
            fill: qymcad_raster::OverlayRole::PlaneFill,
            cover: qymcad_raster::Cover::Veil,
            outline: qymcad_raster::OverlayRole::Plane,
            width: VEIL_LINE,
        };
        qymcad_raster::plane_sheet(corners, look)
    }
}

/// The half side of the square of the plane cutting the view, as a share of the diagonal of the model's box.
const VEIL_SHARE: f64 = 0.55;
/// The width of the outline of the plane cutting the view, points.
const VEIL_LINE: f64 = 1.5;

impl Tool for ViewSection {
    fn hooks(&self) -> Option<&dyn FrameHooks> {
        Some(self)
    }

    fn spec(&self) -> &ToolSpec {
        &self.spec
    }

    fn start(&self, start: &ToolStart, _read: &ToolRead<'_>) -> Result<ToolState, Refusal> {
        Ok(usual::start_from_selection(&self.spec, start))
    }

    /// The plane picked clicked again is let go, as released (`section_pick_click`); a face that gives no plane (not
    /// flat, not built) is refused in the released words of a miss.
    fn hit(&self, state: &ToolState, pick: &Pick, read: &ToolRead<'_>) -> HitAnswer {
        if let Some(off) = usual::let_go_again(&self.spec, state, pick, &SECTION_PLANE) {
            return off;
        }
        let answer = usual::fill_by_wants(&self.spec, state, pick);
        if let HitAnswer::Fill(put) | HitAnswer::Toggle(put) = &answer
            && put.slot == SECTION_PLANE
            && slot_plane(&put.value, read).is_none()
        {
            return HitAnswer::Refuse(refused(key!("vp-miss-plane-datum-face")));
        }
        answer
    }

    /// "Flip" turns the plane over and its offset with it ([`turned_over`]).
    fn pressed(&self, state: &ToolState, press: &PressKey, read: &ToolRead<'_>) -> PressAnswer {
        if *press != SECTION_FLIP {
            return PressAnswer::Pass;
        }
        PressAnswer::Replace(Box::new(turned_over(state, &SECTION_OFFSET, read)))
    }

    fn pointer(&self, _state: &ToolState, _at: &Pick, _read: &ToolRead<'_>) -> Follow {
        Follow::Nothing
    }

    /// The words of the section as the released one said them: on after Enter (`vp-section-on`), off when it is
    /// cancelled, closed or its command pressed again (`tb-section-off`, `PlaneTools::cancel`, `toggle_section`);
    /// the arrow of the offset where it stands.
    fn derive(&self, state: &ToolState, read: &ToolRead<'_>) -> Derived {
        let told = |key: Key| Notice { tone: Tone::Info, phrase: Phrase::new(key) };
        let mut inputs = qymcad_raster::OverlayList::new();
        inputs.items.extend(ViewSection::veil(state, read));
        Derived {
            inputs,
            handles: ViewSection::arrow(state, read).into_iter().collect(),
            said_done: Some(told(key!("vp-section-on"))),
            said_cancelled: Some(told(key!("tb-section-off"))),
            said_pressed_again: Some(told(key!("tb-section-off"))),
            ..Derived::default()
        }
    }

    /// The view cut by the plane picked, as `ViewSection::cut` lays it; a datum or a face not built yet keeps the
    /// tool waiting on its slot.
    fn request(&self, state: &ToolState, read: &ToolRead<'_>) -> Draft {
        let inputs = match usual::inputs(&self.spec, state) {
            Ok(inputs) => inputs,
            Err(wanted) => return Draft::Waiting(wanted),
        };
        let Some(base) = inputs.items(&SECTION_PLANE).first().and_then(|value| slot_plane(value, read)) else {
            return Draft::Waiting(Wanted::Slot(SECTION_PLANE));
        };
        match ViewSection::cut(state, base, read) {
            Ok(plane) => Draft::Ready(Product::View(ViewRequest::Section(plane))),
            Err(wanted) => Draft::Waiting(wanted),
        }
    }

    fn back(&self, state: &ToolState) -> Back {
        usual::release_every_pick(&self.spec, state)
    }

    fn after(&self, state: &ToolState, _applied: &Made, _read: &ToolRead<'_>) -> After {
        After::Continue(Box::new(state.clone()))
    }

    fn reopen(&self, target: &ReopenTarget, read: &ToolRead<'_>) -> Result<ToolState, Refusal> {
        usual::reopen_from_values(&self.spec, target, read)
    }
}

impl FrameHooks for ViewSection {
    /// A click past every plane says the released words of a miss ("Missed - click a plane ...").
    fn missed(&self, _state: &ToolState) -> Option<Refusal> {
        Some(refused(key!("vp-miss-plane-datum-face")))
    }
}
