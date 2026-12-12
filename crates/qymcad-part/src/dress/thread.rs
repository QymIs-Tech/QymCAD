//! The thread, cut on a shaft or in a hole by a standard and a size, and the auger, its mode: a helical flight welded
//! onto a shaft. Both run along the axis of the round rim of the cylinder clicked, from the end nearest the click; the
//! size, the length and the auger's flight open on that cylinder.

use qymcad_curve2::thread::{Hand, ThreadSide, ThreadStandard};
use qymcad_doc::{
    AugerFeature, AugerSize, ByStandard, FeatureCode, FeatureField, FeatureKind, HelixRun, Refusal, RefusalPlace,
    ThreadFeature, ThreadPitch, ThreadSize, TopoKind, Value, ValueInput,
};
use qymcad_kernel_port::RefusalReason;
use qymcad_math::Length;
use qymcad_mesh::cylinders::CylinderSide;
use qymcad_ops::FaceAxis;
use qymcad_phrase::{Arg, Key, Phrase, Said, key};
use qymcad_pick::WantKind;
use qymcad_select::{Picked, SubRef};
use qymcad_tool::{
    BoxLayout, BoxRow, BoxSection, ChoiceKey, Condition, Derived, DraftRefusal, FieldDefault, FieldKey, FieldSet,
    HitAnswer, IconId, InputRef, Lit, ModeIs, ModeKey, Need, OpKind, Opens, Pick, ProductKind, ProductSet, Reopens,
    Shown, SlotFill, SlotKey, SlotPut, SlotValue, SpacePoint, SwitchKey, SwitchSpec, Takes, ToolRead, ToolSpec,
    ToolState, Wanted, WorkbenchId, usual,
};

use super::THREAD;
use super::kit::{self, FieldDraft, Recipe, SlotDraft, SpecBase};
use super::rim::{self, Rim};
mod contract;
mod says;

use crate::common::{Element, PartFault, bare, builtin, element_of, refused, seen_ref, tool_id};
pub(super) use contract::thread;

/// The numbers a cylinder of diameter d opens the fields on, as the old bar sized them to the cylinder picked: a
/// thread a length of 1.5 d, at least 10, never past the cylinder's own length; an auger's flight three times the
/// shaft across (at least 10 over it), its pitch 2 d (at least 10), its length 5 d (at least 30), a quarter of d thick
/// (at least 1), tapering in and out over d (at least 5). At d = 10 these are the fresh numbers of [`fresh`].
mod sized {
    /// The thread's length per diameter.
    pub(super) const LENGTH_PER_D: f64 = 1.5;
    /// The least length of a thread.
    pub(super) const LENGTH_LEAST: f64 = 10.0;
    /// The flight's outer diameter per shaft diameter.
    pub(super) const OUTER_PER_D: f64 = 3.0;
    /// The least the flight stands over the shaft, across.
    pub(super) const OUTER_OVER: f64 = 10.0;
    /// The flight's pitch per diameter.
    pub(super) const PITCH_PER_D: f64 = 2.0;
    /// The least pitch of a flight.
    pub(super) const PITCH_LEAST: f64 = 10.0;
    /// The flight's length per diameter.
    pub(super) const LENGTH_OF_FLIGHT_PER_D: f64 = 5.0;
    /// The least length of a flight.
    pub(super) const FLIGHT_LENGTH_LEAST: f64 = 30.0;
    /// The flight's thickness per diameter.
    pub(super) const THICKNESS_PER_D: f64 = 0.25;
    /// The least thickness of a flight.
    pub(super) const THICKNESS_LEAST: f64 = 1.0;
    /// The taper's length per diameter.
    pub(super) const TAPER_PER_D: f64 = 1.0;
    /// The least taper.
    pub(super) const TAPER_LEAST: f64 = 5.0;
    /// The longest taper of each end, as a share of the flight: the middle half keeps the full height.
    pub(super) const TAPER_SHARE: f64 = 0.25;
    /// The fewest turns a helix is laid by: the kernel refuses a helix of fewer (`HelixTooShort`).
    pub(super) const TURNS_LEAST: f64 = 2.0;
}

/// The numbers of a fresh take where the geometry does not give them: the old defaults for a rim of 10 across
/// (the size the old bar fell back to before a cylinder was picked).
mod fresh {
    /// The pitch of a fresh take: 0, the standard coarse pitch of the size (ISO 261 / ISO 2901), as the released
    /// field opened (`th-pitch-std`), so choosing the size is enough.
    pub(super) const PITCH: f64 = 0.0;
    /// The fit clearance per side; 0.1 to 0.4 mm suits 3D printing.
    pub(super) const FIT: f64 = 0.2;
    /// The run-in and run-out of a thread.
    pub(super) const RUN_OUT: f64 = 1.5;
    /// The crest and root roundings of a fresh take: 0, the standard's, as the released fields opened; a number of
    /// one's own overrides the table.
    pub(super) const ROUNDING: f64 = 0.0;
    /// The included angle of a custom profile, deg.
    pub(super) const PROFILE_ANGLE: f64 = 60.0;
    /// The depth of a custom profile before a cylinder is picked: 0.6 of the pitch 1.5 of a size 10; on a cylinder the
    /// field opens on the depth the thread would cut (`Helix::cut_depth`).
    pub(super) const PROFILE_DEPTH: f64 = 0.9;
    /// One start.
    pub(super) const STARTS: f64 = 1.0;
    /// The flight of an auger on a shaft of 10: outer 30, pitch 20, 50 long, 2.5 thick, sharp edges, tapering in
    /// and out over 10.
    pub(super) const AUGER_OUTER: f64 = 30.0;
    /// The advance of a flight per turn.
    pub(super) const AUGER_PITCH: f64 = 20.0;
    /// The length of a flight.
    pub(super) const AUGER_LENGTH: f64 = 50.0;
    /// The thickness of a flight.
    pub(super) const AUGER_FLIGHT: f64 = 2.5;
    /// The rounding of the flight's outer edges.
    pub(super) const AUGER_EDGE: f64 = 0.0;
    /// The taper at each end of a flight.
    pub(super) const AUGER_TAPER: f64 = 10.0;
}

/// The keys of the choices of the standard, in the order the list shows them, with their words.
struct Standards {
    metric: ChoiceKey,
    trapezoidal: ChoiceKey,
    acme: ChoiceKey,
    round: ChoiceKey,
    buttress: ChoiceKey,
    custom: ChoiceKey,
}

impl Standards {
    fn new() -> Result<Standards, PartFault> {
        Ok(Standards {
            metric: ChoiceKey::new("metric")?,
            trapezoidal: ChoiceKey::new("trapezoidal")?,
            acme: ChoiceKey::new("acme")?,
            round: ChoiceKey::new("round")?,
            buttress: ChoiceKey::new("buttress")?,
            custom: ChoiceKey::new("custom")?,
        })
    }

    /// The choice of a standard.
    fn key(&self, standard: ThreadStandard) -> &ChoiceKey {
        match standard {
            ThreadStandard::MetricIso => &self.metric,
            ThreadStandard::TrapezoidalTr => &self.trapezoidal,
            ThreadStandard::Acme => &self.acme,
            ThreadStandard::RoundRd => &self.round,
            ThreadStandard::Buttress => &self.buttress,
            ThreadStandard::Custom => &self.custom,
        }
    }

    /// The standard of a choice.
    fn of(&self, choice: Option<&ChoiceKey>) -> ThreadStandard {
        ThreadStandard::ALL.into_iter().find(|s| Some(self.key(*s)) == choice).unwrap_or(ThreadStandard::MetricIso)
    }

    /// The short word of a standard on its button, as the released bar showed it (`thread_form_word`); the full name
    /// ([`ThreadStandard::label`]) is said when the pointer rests on it. The six full names on the buttons made the bar of
    /// the thread wrap onto a second row at a window 1280 wide.
    fn short(standard: ThreadStandard) -> Key {
        match standard {
            ThreadStandard::MetricIso => key!("thread-std-short-metric"),
            ThreadStandard::TrapezoidalTr => key!("thread-std-short-trapezoidal"),
            ThreadStandard::Acme => key!("thread-std-short-acme"),
            ThreadStandard::RoundRd => key!("thread-std-short-round"),
            ThreadStandard::Buttress => key!("cmd-stop"),
            ThreadStandard::Custom => key!("cmd-custom"),
        }
    }
}

/// The fields of the thread.
struct ThreadFields {
    nominal: FieldKey,
    pitch: FieldKey,
    fit: FieldKey,
    crest: FieldKey,
    root: FieldKey,
    angle: FieldKey,
    depth: FieldKey,
    starts: FieldKey,
    length: FieldKey,
    lead_in: FieldKey,
    lead_out: FieldKey,
}

/// The fields of the auger.
struct AugerFields {
    pitch: FieldKey,
    outer: FieldKey,
    length: FieldKey,
    flight: FieldKey,
    edge: FieldKey,
    lead_in: FieldKey,
    lead_out: FieldKey,
}

/// The thread and the auger.
struct Helix {
    spec: ToolSpec,
    rim: SlotKey,
    kind: ModeKey,
    thread: ChoiceKey,
    auger: ChoiceKey,
    standard: ModeKey,
    standards: Standards,
    side: ModeKey,
    external: ChoiceKey,
    internal: ChoiceKey,
    left: SwitchKey,
    threads: ThreadFields,
    augers: AugerFields,
}

/// One field of the thread or the auger, as its table declares it.
struct Number<'a> {
    key: &'a FieldKey,
    caption: Key,
    node: FeatureCode,
    field: FeatureField,
    default: f64,
    shown: Shown,
}

impl Helix {
    fn new(bench: &WorkbenchId) -> Result<Helix, PartFault> {
        let threads = ThreadFields {
            nominal: FieldKey::new("nominal")?,
            pitch: FieldKey::new("pitch")?,
            fit: FieldKey::new("fit")?,
            crest: FieldKey::new("crest")?,
            root: FieldKey::new("root")?,
            angle: FieldKey::new("profile-angle")?,
            depth: FieldKey::new("profile-depth")?,
            starts: FieldKey::new("starts")?,
            length: FieldKey::new("length")?,
            lead_in: FieldKey::new("lead-in")?,
            lead_out: FieldKey::new("lead-out")?,
        };
        let augers = AugerFields {
            pitch: FieldKey::new("auger-pitch")?,
            outer: FieldKey::new("outer")?,
            length: FieldKey::new("auger-length")?,
            flight: FieldKey::new("flight")?,
            edge: FieldKey::new("edge")?,
            lead_in: FieldKey::new("taper-in")?,
            lead_out: FieldKey::new("taper-out")?,
        };
        let mut tool = Helix {
            spec: kit::spec(SpecBase {
                id: tool_id(bench, THREAD)?,
                name: key!("cmd-thread"),
                icon: IconId::PartThread,
                help: "part/10-thread",
                node: FeatureCode::Thread,
                by: SlotKey::new("cylinder")?,
            })?,
            rim: SlotKey::new("cylinder")?,
            kind: ModeKey::new("kind")?,
            thread: ChoiceKey::new("thread")?,
            auger: ChoiceKey::new("auger")?,
            standard: ModeKey::new("standard")?,
            standards: Standards::new()?,
            side: ModeKey::new("side")?,
            external: ChoiceKey::new("external")?,
            internal: ChoiceKey::new("internal")?,
            left: SwitchKey::new("left")?,
            threads,
            augers,
        };
        tool.declare_bar();
        tool.declare_fields();
        // The tool makes a thread or, in the auger's mode, an auger: both kinds of node, a draft at a time, so the
        // fields of the auger write numbers of a kind the tool makes.
        let made = |code| ProductKind::Operation(OpKind::Feature(code));
        let kinds =
            ProductSet::of(vec![made(FeatureCode::Thread), made(FeatureCode::Auger)]).map_err(PartFault::from)?;
        tool.spec.product = ProductKind::Several(kinds);
        Ok(tool)
    }

    /// Shown while the mode is a thread, and every further condition holds.
    fn threading(&self, more: Vec<Condition>) -> Shown {
        let mut all = vec![Condition::Mode(ModeIs { group: self.kind.clone(), choice: self.thread.clone() })];
        all.extend(more);
        Shown::When(Condition::All(all))
    }

    /// The modes, switches and slot of the spec.
    fn declare_bar(&mut self) {
        let on_thread = self.threading(Vec::new());
        let mut standard = kit::modes(
            &self.standard,
            &self.standards.metric,
            ThreadStandard::ALL
                .into_iter()
                .map(|s| {
                    qymcad_tool::kit::hinted(
                        qymcad_tool::kit::choice(self.standards.key(s), builtin(Standards::short(s))),
                        s.label().key,
                    )
                })
                .collect(),
        );
        standard.shown = on_thread.clone();
        standard = kit::captioned(key!("cmd-standard"), standard);
        let mut side = kit::modes(
            &self.side,
            &self.external,
            vec![
                qymcad_tool::kit::hinted(
                    kit::choice(&self.external, builtin(key!("cmd-thread-external"))),
                    builtin(key!("cmd-on-cylinder")),
                ),
                qymcad_tool::kit::hinted(
                    kit::choice(&self.internal, builtin(key!("cmd-thread-internal"))),
                    builtin(key!("cmd-in-hole")),
                ),
            ],
        );
        side.shown = on_thread.clone();
        side = kit::captioned(key!("cmd-kind"), side);
        self.spec.modes = vec![
            kit::modes(
                &self.kind,
                &self.thread,
                vec![
                    kit::choice(&self.thread, builtin(key!("cmd-thread-btn"))),
                    qymcad_tool::kit::hinted(
                        kit::choice(&self.auger, builtin(key!("cmd-auger-btn"))),
                        builtin(key!("cmd-auger-hint")),
                    ),
                ],
            ),
            standard,
            side,
        ];
        // The bar of the released thread: the kind, the hand, thread or auger, the standard. The pitch and the
        // roundings are fields of the box, 0 standing for the standard's (`set_thread_params`): two switches for them
        // on the bar made it wrap onto a second row at a window 1280 wide and moved the view 20 points down.
        // the hand, worded "Left-hand" and explained under the pointer, as the released switch (`cmd-left-thread`,
        // hinted by `cmd-thread-left`)
        let left = kit::switch(&self.left, key!("cmd-left-thread"));
        self.spec.switches = vec![SwitchSpec { hint: Some(builtin(key!("cmd-thread-left"))), ..left }];
        // The cylinder is clicked; its round rim is taken too, as the thread's node holds the rim.
        self.spec.slots = vec![kit::slot(SlotDraft {
            key: self.rim.clone(),
            ask: key!("cmd-thread-pick-hint"),
            readout: key!("opt-selected-n"),
            kinds: vec![WantKind::Face, WantKind::Edge],
            takes: Takes::One,
            need: Need::Required,
            shown: Shown::Always,
        })];
        self.spec.reopens.push(Reopens::Node(FeatureCode::Auger));
    }

    /// The fields of the thread and of the auger, each shown in its mode.
    fn declare_fields(&mut self) {
        let on_thread = self.threading(Vec::new());
        let on_auger = kit::when_mode(&self.kind, &self.auger);
        let custom = Condition::Mode(ModeIs { group: self.standard.clone(), choice: self.standards.custom.clone() });
        let t = &self.threads;
        let a = &self.augers;
        let rows = vec![
            thread_number(&t.nominal, key!("th-nominal-d"), FeatureField::Nominal, 0.0, on_thread.clone()),
            thread_number(&t.pitch, key!("th-pitch-std"), FeatureField::Pitch, fresh::PITCH, on_thread.clone()),
            thread_number(&t.fit, key!("th-fit-clearance"), FeatureField::Fit, fresh::FIT, on_thread.clone()),
            thread_number(
                &t.crest,
                key!("th-crest-fillet"),
                FeatureField::CrestRadius,
                fresh::ROUNDING,
                on_thread.clone(),
            ),
            thread_number(
                &t.root,
                key!("th-root-fillet"),
                FeatureField::RootRadius,
                fresh::ROUNDING,
                on_thread.clone(),
            ),
            thread_number(
                &t.angle,
                key!("th-profile-angle"),
                FeatureField::ProfileAngle,
                fresh::PROFILE_ANGLE,
                self.threading(vec![custom.clone()]),
            ),
            thread_number(
                &t.depth,
                key!("th-depth"),
                FeatureField::ThreadDepth,
                fresh::PROFILE_DEPTH,
                self.threading(vec![custom]),
            ),
            thread_number(&t.starts, key!("cmd-starts"), FeatureField::Starts, fresh::STARTS, Shown::Always),
            thread_number(&t.length, key!("f-length"), FeatureField::Length, 0.0, on_thread.clone()),
            thread_number(&t.lead_in, key!("th-lead-in"), FeatureField::LeadIn, fresh::RUN_OUT, on_thread.clone()),
            thread_number(&t.lead_out, key!("th-lead-out"), FeatureField::LeadOut, fresh::RUN_OUT, on_thread),
            auger_number(&a.outer, key!("th-outer-d"), FeatureField::OuterDiameter, fresh::AUGER_OUTER, &on_auger),
            auger_number(&a.pitch, key!("th-pitch"), FeatureField::Pitch, fresh::AUGER_PITCH, &on_auger),
            auger_number(&a.length, key!("th-length"), FeatureField::Length, fresh::AUGER_LENGTH, &on_auger),
            auger_number(
                &a.flight,
                key!("th-flight-thickness"),
                FeatureField::FlightThickness,
                fresh::AUGER_FLIGHT,
                &on_auger,
            ),
            auger_number(&a.edge, key!("th-edge-fillet"), FeatureField::EdgeRadius, fresh::AUGER_EDGE, &on_auger),
            auger_number(&a.lead_in, key!("th-taper-in"), FeatureField::LeadIn, fresh::AUGER_TAPER, &on_auger),
            auger_number(&a.lead_out, key!("th-taper-out"), FeatureField::LeadOut, fresh::AUGER_TAPER, &on_auger),
        ];
        let rim = self.rim.clone();
        self.spec.fields = rows
            .into_iter()
            .map(|n| {
                let mut field = kit::field(FieldDraft {
                    key: n.key.clone(),
                    caption: n.caption,
                    kind: n.node,
                    field: n.field,
                    default: n.default,
                    at: rim.clone(),
                    shown: n.shown,
                });
                if self.sized_by_cylinder(n.key) {
                    field.default = FieldDefault::Derived;
                }
                field
            })
            .collect();
        // the thread, how it begins and ends, the roundings of its profile - folded, as they are seldom touched - and
        // its starts
        let rows = |keys: &[&FieldKey]| keys.iter().copied().map(BoxRow::of).collect();
        self.spec.layout = BoxLayout {
            sections: vec![
                BoxSection::plain(rows(&[
                    &t.nominal, &a.outer, &t.pitch, &a.pitch, &t.angle, &t.depth, &a.flight, &t.length, &a.length,
                    &t.fit,
                ])),
                BoxSection::titled(
                    builtin(key!("box-ends")),
                    Opens::Open,
                    rows(&[&t.lead_in, &t.lead_out, &a.lead_in, &a.lead_out]),
                ),
                BoxSection::titled(builtin(key!("box-fillets")), Opens::Folded, rows(&[&t.crest, &t.root, &a.edge])),
                // the starts last, under the folded roundings, as the released box laid them
                BoxSection::plain(rows(&[&t.starts])),
            ],
            foot: Vec::new(),
        };
    }

    /// The depth a custom profile opens on: the depth the thread would cut with no depth typed - 0.6 of the pitch, as
    /// the released field opened (`sync_custom_params`: `geometry().depth`; the stand `thread_custom_depth`: 1.5 for
    /// M20, 0.9 for M10, 0.6 for M6, 2.4 for M36 at the standard pitch).
    fn cut_depth(&self, state: &ToolState, read: &ToolRead<'_>) -> Option<FieldSet> {
        let mut spec = self.spec_of(state, read)?;
        spec.standard = ThreadStandard::Custom;
        spec.custom.depth = None;
        let depth = spec.geometry().depth.mm;
        Some(FieldSet { field: self.threads.depth.clone(), input: ValueInput::Literal(depth) })
    }

    /// Whether a field opens on the cylinder picked rather than on a number of its own.
    fn sized_by_cylinder(&self, key: &FieldKey) -> bool {
        let a = &self.augers;
        [
            &self.threads.nominal,
            &self.threads.length,
            &self.threads.depth,
            &a.outer,
            &a.pitch,
            &a.length,
            &a.flight,
            &a.lead_in,
            &a.lead_out,
        ]
        .contains(&key)
    }

    /// The numbers the rim found opens the fields sized by the cylinder on ([`sized`]).
    fn sizes(&self, found: &Rim) -> Vec<FieldSet> {
        let d = 2.0 * found.radius;
        let span = found.face.map(|face| face.span.length().mm);
        // no run longer than the face it is cut on: past its end a thread or a flight would hang in air
        let on_face = |run: f64| span.map_or(run, |span| run.min(span));
        let length = on_face((sized::LENGTH_PER_D * d).max(sized::LENGTH_LEAST));
        let a = &self.augers;
        let flight_length = on_face((sized::LENGTH_OF_FLIGHT_PER_D * d).max(sized::FLIGHT_LENGTH_LEAST));
        // each end's taper a share of the flight, so a short flight keeps its full height along its middle
        let taper = (sized::TAPER_PER_D * d).max(sized::TAPER_LEAST).min(flight_length * sized::TAPER_SHARE);
        // the turns the kernel lays a helix by at the least: it refuses a helix under two turns
        let pitch = (sized::PITCH_PER_D * d).max(sized::PITCH_LEAST).min(flight_length / sized::TURNS_LEAST);
        let set = |field: &FieldKey, number: f64| FieldSet { field: field.clone(), input: ValueInput::Literal(number) };
        vec![
            // a hole is the tap drill of its thread: a hole of 17.5 is threaded M20, as a workshop taps it
            set(&self.threads.nominal, {
                let hole = found.face.and_then(|face| face.side) == Some(CylinderSide::Hole);
                let tapped = hole.then(|| qymcad_curve2::thread::metric_for_hole(Length::mm(d))).flatten();
                tapped.map_or(d, |nominal| nominal.mm)
            }),
            set(&self.threads.length, length),
            set(&a.outer, (sized::OUTER_PER_D * d).max(d + sized::OUTER_OVER)),
            set(&a.pitch, pitch),
            set(&a.length, flight_length),
            // the flight under half its pitch, so the turns stand apart on a short shaft too
            set(&a.flight, (sized::THICKNESS_PER_D * d).max(sized::THICKNESS_LEAST).min(pitch / 2.0)),
            set(&a.lead_in, taper),
            set(&a.lead_out, taper),
        ]
    }

    /// The side of thread a round face takes: inward on a hole, outward on a shaft, as the face's own triangles say
    /// ([`qymcad_ops::RoundFace::side`]); `None` when the face does not tell.
    fn side_read(read: &ToolRead<'_>, face: SubRef) -> Option<CylinderSide> {
        let facts = read.facts.face_facts(face.body()?, &bare(face.name()))?;
        let FaceAxis::Round(round) = facts.axis else { return None };
        round.side
    }

    /// The choice of side a hole or a shaft takes: inward on a hole, outward on a shaft.
    fn side_choice(&self, side: CylinderSide) -> &ChoiceKey {
        match side {
            CylinderSide::Hole => &self.internal,
            CylinderSide::Shaft => &self.external,
        }
    }

    /// The answer `put` filling the slot, the side of thread set by what the cylinder beside the rim is, where it tells
    /// and differs from the side held; an inner thread asked on a shaft is refused in words - it is cut in a hole, and
    /// the person who chose it is told so rather than given an outer one.
    fn with_side(&self, state: &ToolState, put: SlotPut, side: Option<CylinderSide>) -> HitAnswer {
        if side == Some(CylinderSide::Shaft) && state.choice(&self.side) == Some(&self.internal) {
            return HitAnswer::Refuse(refused(key!("th-inner-on-shaft"), RefusalPlace::Whole));
        }
        match side.map(|side| self.side_choice(side)) {
            Some(side) if state.choice(&self.side) != Some(side) => {
                let mut next = state.clone();
                next.slots.insert(self.rim.clone(), SlotFill::of(vec![put.value]));
                kit::set_mode(&mut next, &self.side, side);
                HitAnswer::Replace(Box::new(next))
            }
            Some(_) | None => HitAnswer::Fill(put),
        }
    }

    /// The rim the slot holds.
    fn rim_of(&self, state: &ToolState, read: &ToolRead<'_>) -> Option<Rim> {
        state.values(&self.rim).first().and_then(|value| rim::of_value(read, value))
    }

    /// A number the person sets, or the standard's when the field holds the plain number 0 (the released fields:
    /// "0 means the standard").
    fn by_standard(inputs: usual::Inputs<'_>, field: &FieldKey) -> Result<ByStandard, Wanted> {
        let value: Value = kit::value(inputs, field)?;
        Ok(if standing_for_standard(&value) { ByStandard::Standard } else { ByStandard::Given(value) })
    }
}

/// Whether a value stands for the standard's number: the plain number 0.
fn standing_for_standard(value: &Value) -> bool {
    value.input().plain_number() == Some(0.0)
}

/// The rim a helix runs from, as its node holds it: the edge with the place it stood at ([`seen_ref`]).
fn rim_ref(read: &ToolRead<'_>, found: &Rim) -> qymcad_doc::TopoRef {
    seen_ref(read, Element::edge(found.body, found.edge))
}

/// A field of the thread.
fn thread_number(key: &FieldKey, caption: Key, field: FeatureField, default: f64, shown: Shown) -> Number<'_> {
    Number { key, caption, node: FeatureCode::Thread, field, default, shown }
}

/// A field of the auger.
fn auger_number<'a>(key: &'a FieldKey, caption: Key, field: FeatureField, default: f64, shown: &Shown) -> Number<'a> {
    Number { key, caption, node: FeatureCode::Auger, field, default, shown: shown.clone() }
}

impl Recipe for Helix {
    fn spec(&self) -> &ToolSpec {
        &self.spec
    }

    /// A part with no body has no cylinder to cut: refused in the released words (`start_thread_cmd`).
    fn without_body(&self) -> Option<Key> {
        Some(key!("msg-no-cylinder"))
    }

    fn build(&self, inputs: usual::Inputs<'_>, read: &ToolRead<'_>) -> Result<FeatureKind, Wanted> {
        let found = inputs.items(&self.rim).first().and_then(|value| rim::of_value(read, value));
        let found = found.ok_or_else(|| Wanted::Slot(self.rim.clone()))?;
        let hand = match inputs.lit(&self.left) {
            Lit::On => Hand::Left,
            Lit::Off => Hand::Right,
        };
        let starts = kit::value(inputs, &self.threads.starts)?;
        if kit::chosen(inputs, &self.kind, &self.auger) {
            let a = &self.augers;
            return Ok(FeatureKind::Auger(AugerFeature {
                source: found.body,
                rim: rim_ref(read, &found),
                size: AugerSize {
                    pitch: kit::value(inputs, &a.pitch)?,
                    outer_diameter: kit::value(inputs, &a.outer)?,
                    flight_thickness: kit::value(inputs, &a.flight)?,
                    edge_radius: kit::value(inputs, &a.edge)?,
                    starts,
                    hand,
                },
                run: HelixRun {
                    length: kit::value(inputs, &a.length)?,
                    lead_in: kit::value(inputs, &a.lead_in)?,
                    lead_out: kit::value(inputs, &a.lead_out)?,
                },
            }));
        }
        let t = &self.threads;
        let standard = self.standards.of(inputs.choice(&self.standard));
        let pitch = match Helix::by_standard(inputs, &t.pitch)? {
            ByStandard::Given(pitch) => ThreadPitch::Given(pitch),
            ByStandard::Standard => ThreadPitch::Standard,
        };
        let depth = if standard == ThreadStandard::Custom {
            ByStandard::Given(kit::value(inputs, &t.depth)?)
        } else {
            ByStandard::Standard
        };
        let side =
            if kit::chosen(inputs, &self.side, &self.internal) { ThreadSide::Internal } else { ThreadSide::External };
        let profile_angle: Value = kit::value(inputs, &t.angle)?;
        Ok(FeatureKind::Thread(ThreadFeature {
            source: found.body,
            rim: rim_ref(read, &found),
            size: ThreadSize {
                standard,
                nominal: kit::value(inputs, &t.nominal)?,
                pitch,
                fit: kit::value(inputs, &t.fit)?,
                crest_radius: Helix::by_standard(inputs, &t.crest)?,
                root_radius: Helix::by_standard(inputs, &t.root)?,
                profile_angle,
                depth,
                starts,
                hand,
                side,
            },
            run: HelixRun {
                length: kit::value(inputs, &t.length)?,
                lead_in: kit::value(inputs, &t.lead_in)?,
                lead_out: kit::value(inputs, &t.lead_out)?,
            },
        }))
    }

    /// WHAT REFUSES THE THREAD BEFORE IT IS TRIED, said at its field, as the released command said it beside the field
    /// at once (`thread_refusal`): a size the face is not, at the nominal; a groove as deep as the shaft's radius, at
    /// the pitch, which sets the depth (at the depth of a profile of the person's own); a thread longer than its
    /// cylinder, at the length. The pitch cut too fine and too many turns are the document's own check
    /// ([`qymcad_ops`]). Nothing for an auger, before a rim is picked, or while a number of it does not evaluate: the
    /// document says why at that field first, and no number stands in for it here.
    fn check(&self, inputs: usual::Inputs<'_>, read: &ToolRead<'_>) -> Option<DraftRefusal> {
        let state = inputs.state();
        if state.choice(&self.kind) == Some(&self.auger) {
            return None;
        }
        let t = &self.threads;
        let numbers = [&t.nominal, &t.pitch, &t.fit, &t.starts, &t.crest, &t.root, &t.depth, &t.angle, &t.length];
        let unread = |field: &&FieldKey| state.input(field).is_some_and(|input| read.number(input).is_err());
        if numbers.iter().any(unread) {
            return None;
        }
        let rim = self.rim_of(state, read)?;
        let spec = self.spec_of(state, read)?;
        let at = |field: &FieldKey, phrase: Phrase| {
            Some(DraftRefusal {
                refusal: Refusal::said(phrase, RefusalPlace::Whole),
                at: InputRef::Field(field.clone()),
            })
        };
        // the words of the rebuild's refusal of the same thread, so the tool and the rebuild say one sentence
        let face = Length::mm(2.0 * rim.radius);
        if !spec.fits_face(face) {
            return at(&t.nominal, RefusalReason::ThreadNotOfFace { nominal: spec.nominal, face }.phrase());
        }
        let geometry = spec.geometry_in(Some(face));
        let radius = Length::mm(rim.radius);
        if spec.cut_too_deep(&geometry, radius) {
            let words = RefusalReason::ThreadTooDeep {
                depth: geometry.depth,
                radius,
                nominal: spec.nominal,
                pitch: geometry.pitch,
            };
            let set_by = if spec.standard == ThreadStandard::Custom { &t.depth } else { &t.pitch };
            return at(set_by, words.phrase());
        }
        let length = Length::mm(state.input(&t.length).and_then(|input| read.number(input).ok())?);
        let span = rim.face.map(|face| face.span.length())?;
        if qymcad_curve2::thread::runs_past(qymcad_curve2::thread::ThreadOnFace { length, face: span }) {
            return at(&t.length, RefusalReason::ThreadLongerThanFace { length, face: span }.phrase());
        }
        None
    }

    fn read_back(&self, kind: &FeatureKind, state: &mut ToolState) {
        let lit = |hand: Hand| match hand {
            Hand::Left => Lit::On,
            Hand::Right => Lit::Off,
        };
        if let FeatureKind::Thread(thread) = kind {
            crate::common::put_ref(state, &self.rim, thread.source, &thread.rim, TopoKind::Edge);
            kit::set_mode(state, &self.kind, &self.thread);
            kit::set_mode(state, &self.standard, self.standards.key(thread.size.standard));
            let side = match thread.size.side {
                ThreadSide::External => &self.external,
                ThreadSide::Internal => &self.internal,
            };
            kit::set_mode(state, &self.side, side);
            kit::set_switch(state, &self.left, lit(thread.size.hand));
        } else if let FeatureKind::Auger(auger) = kind {
            crate::common::put_ref(state, &self.rim, auger.source, &auger.rim, TopoKind::Edge);
            kit::set_mode(state, &self.kind, &self.auger);
            kit::set_switch(state, &self.left, lit(auger.size.hand));
        }
    }

    /// A face clicked is taken when it is a cylinder with a round rim of its own, the thread's side set by what the
    /// face is (a hole cut inward, a shaft outward, read off the face's own triangles), held with the point clicked (the rim
    /// nearest it is where the helix starts); clicked again at the same rim it is let go. A rim edge clicked is taken
    /// as it is when it is round. What is neither is refused in words.
    fn hit(&self, state: &ToolState, pick: &Pick, read: &ToolRead<'_>) -> HitAnswer {
        if let Some(click) = kit::face_click(pick) {
            let Some(body) = click.face.body() else { return HitAnswer::Pass };
            let found = match rim::on_face(read, body, click.face.name(), click.at) {
                Ok(found) => found,
                Err(miss) => return HitAnswer::Refuse(refused(miss.key(), RefusalPlace::Whole)),
            };
            if self.rim_of(state, read).is_some_and(|held| held.body == found.body && held.edge == found.edge) {
                return kit::let_go(state, &self.rim);
            }
            let value = SlotValue::Space(SpacePoint {
                at: click.at,
                on: Some(Picked { item: click.item, sub: Some(click.face) }),
                frame: None,
            });
            let side = Helix::side_read(read, click.face);
            return self.with_side(state, SlotPut { slot: self.rim.clone(), value }, side);
        }
        let answer = kit::fill_on_one_body(&self.spec, state, pick);
        if let HitAnswer::Fill(put) | HitAnswer::Toggle(put) = &answer {
            let Some(found) = rim::of_value(read, &put.value) else {
                return HitAnswer::Refuse(refused(rim::RimMiss::NoRim.key(), RefusalPlace::Whole));
            };
            // a rim edge clicked takes the side of the cylinder beside it, as a face clicked does: the released
            // geometry decided the side whatever was picked. Reported behaviour: M20 clicked at the rim of its tap
            // drill was taken for an outer M17.5 and took half the groove of the nut
            if let HitAnswer::Fill(put) = answer {
                return self.with_side(state, put, found.face.and_then(|face| face.side));
            }
        }
        answer
    }

    /// The fields sized by the cylinder open on the cylinder picked; the plate says the geometry of the size, what the
    /// mate is cut from, and a clearance or a groove the pitch has no room for ([`says`]).
    fn derive(&self, state: &ToolState, read: &ToolRead<'_>) -> Derived {
        let rim = self.rim_of(state, read);
        let mut defaults = rim.as_ref().map(|found| self.sizes(found)).unwrap_or_default();
        defaults.extend(self.cut_depth(state, read));
        // the rim taken named on the bar by the diameter the geometry has, as the released bar said
        // (`cmd-actual-diameter`: "Ø20.0 as the geometry has it", one decimal; here with the decimals the person set)
        let naming = usual::SlotNaming { slot: self.rim.clone(), words: key!("cmd-actual-diameter"), arg: "d" };
        let diameter = rim.map(|found| Arg::length_digits(2.0 * found.radius));
        let words = usual::slot_readout(state, &naming, diameter).into_iter().collect();
        Derived { defaults, says: self.says(state, read), words, ..Derived::default() }
    }

    /// A face or a rim taken from the selection sets the side of the thread as a click on it would: inward on a hole,
    /// outward on a shaft, a rim by the cylinder beside it.
    fn started(&self, mut state: ToolState, read: &ToolRead<'_>) -> ToolState {
        let taken = state.values(&self.rim).first().copied();
        let side = taken.and_then(|value| match element_of(&value).map(|e| e.sub) {
            Some(face) if face.kind() == TopoKind::Face => Helix::side_read(read, face),
            Some(_) | None => rim::of_value(read, &value).and_then(|found| found.face).and_then(|face| face.side),
        });
        if let Some(side) = side {
            let side = self.side_choice(side).clone();
            kit::set_mode(&mut state, &self.side, &side);
        }
        state
    }
}
