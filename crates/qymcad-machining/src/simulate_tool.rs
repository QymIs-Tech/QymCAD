//! The tool "Simulate": a setup played without a machine. While it is in hand the stock as it is cut and the cutter
//! over it stand in the view in place of the parts, coloured as [`crate::sim_colours`] says; its bar holds the buttons
//! of a player and the track of the time with a mark where something goes wrong, its box the time, the setup and the
//! speed. It makes nothing and changes nothing. The one job owned here: the tool, its spec, its command and its
//! contract, and where its time stands; the run and what is drawn of it are [`crate::sim_view`]'s.

use std::sync::Arc;
use std::time::Duration;

use qymcad_cam::{CamSection, OperationId, PlanRow, SetupFor, SetupId, SimEventKind, SimStep, Simulation};
use qymcad_doc::{ItemRef, LaidRef, Refusal, ValueInput};
use qymcad_ops::DerivedFacts;
use qymcad_phrase::{Arg, Key, Measure, Notice, Phrase, Precision, Said, Tone, key};
use qymcad_post::AxisRates;
use qymcad_raster::OverlayList;
use qymcad_tool::IconId;
use qymcad_tool::kit::{KitFault, builtin, named_choice};
use qymcad_tool::{
    After, AfterApply, Animates, Back, BoxLayout, BoxOption, BoxPlace, BoxRow, BoxSection, ChoiceKey, CommandRow,
    Condition, Derived, Draft, Ends, FactKey, FieldAnchor, FieldCase, FieldDefault, FieldEntry, FieldKey, FieldOrigin,
    FieldSpec, FieldValue, Flow, Follow, Found, FrameHooks, Gesture, HitAnswer, ItemGlyph, LaidStands, Lit, Made, Memo,
    ModeCase, ModeChoice, ModeGroup, ModeIs, ModeKey, ModeOutcome, Moved, Naming, Outcome, Pick, PressAnswer, PressKey,
    PressSpec, PreviewKind, ProductKind, Remember, ReopenTarget, Shown, Stand, SwitchCase, SwitchIs, SwitchKey,
    SwitchLook, SwitchSpec, Tool, ToolContract, ToolLaid, ToolRead, ToolSpec, ToolStart, ToolState, Track, TrackMark,
    WorkbenchId, usual,
};
use qymcad_value::{NumberKind, Quantity, ValueSpec, ZeroRule};

use crate::command::{BarCommand, CamGroup, CommandHead, bar_row};
use crate::derived::Seen;
use crate::eyes::setup_item;
use crate::kept::OwnSection;
use crate::kit::{KitAt, RAPID_UNKNOWN, flying_of, machine_of};
use crate::laid::copy_of;
use crate::named::name_of_operation;
use crate::op_setup::SetupChoice;
use crate::picked::{OnePicked, PlanPicked};
use crate::row_state::said_in_setup;
use crate::section::told;
use crate::sim_colours::{COLOURS, Colouring, colouring};
use crate::sim_view::{PartsSeen, RunAsked, RunShown, run_seen};
use crate::stage::nothing_worked;
use crate::table::stand_in;
use crate::tool_parts::ContractOn;
use crate::tool_parts::field_range;

/// The code of the tool and of its command.
pub(crate) const TOOL: &str = "simulate";
/// The head of its command.
pub(crate) const HEAD: CommandHead = CommandHead {
    code: TOOL,
    word: key!("cam-simulate"),
    icon: IconId::MachiningSimulate,
    article: "machining/09-simulate",
};
/// The longest time the field takes, seconds: eleven days of work.
const LONGEST: f64 = 1.0e6;

/// A speed of playing.
struct Speed {
    /// The code of its choice.
    code: &'static str,
    /// Its word.
    word: Key,
    /// How many seconds of the work go by in one.
    times: f64,
}

/// The speed of a fresh take: a minute of work in six seconds.
const FIRST_SPEED: &str = "x10";

/// The speeds, how many seconds of work pass in one.
const SPEEDS: [Speed; 4] = [
    Speed { code: "x1", word: key!("cam-sim-speed-1"), times: 1.0 },
    Speed { code: "x10", word: key!("cam-sim-speed-10"), times: 10.0 },
    Speed { code: "x100", word: key!("cam-sim-speed-100"), times: 100.0 },
    Speed { code: "x1000", word: key!("cam-sim-speed-1000"), times: 1000.0 },
];

/// What a button of the player does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Does {
    /// Back to the start.
    Start,
    /// A step along the run.
    Step(SimStep),
    /// Plays on, from the start once at the end.
    Play,
    /// Stands.
    Pause,
    /// On to the end.
    End,
}

/// A button of the player.
struct Button {
    does: Does,
    code: &'static str,
    word: Key,
    glyph: ItemGlyph,
}

/// The buttons, in the order of the bar.
const BUTTONS: [Button; 8] = [
    Button { does: Does::Start, code: "to-start", word: key!("cam-sim-to-start"), glyph: ItemGlyph::ToStart },
    Button {
        does: Does::Step(SimStep::OperationBack),
        code: "operation-back",
        word: key!("cam-sim-operation-back"),
        glyph: ItemGlyph::Back,
    },
    Button {
        does: Does::Step(SimStep::MoveBack),
        code: "move-back",
        word: key!("cam-sim-move-back"),
        glyph: ItemGlyph::StepBack,
    },
    Button { does: Does::Play, code: "play", word: key!("cam-sim-play"), glyph: ItemGlyph::Play },
    Button { does: Does::Pause, code: "pause", word: key!("cam-sim-pause"), glyph: ItemGlyph::Pause },
    Button {
        does: Does::Step(SimStep::MoveOn),
        code: "move-on",
        word: key!("cam-sim-move-on"),
        glyph: ItemGlyph::StepOn,
    },
    Button {
        does: Does::Step(SimStep::OperationOn),
        code: "operation-on",
        word: key!("cam-sim-operation-on"),
        glyph: ItemGlyph::On,
    },
    Button { does: Does::End, code: "to-end", word: key!("cam-sim-to-end"), glyph: ItemGlyph::ToEnd },
];

/// Why there is nothing to play.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum SimulateSaid {
    /// No setup is made yet.
    NoSetup,
    /// The setup has no operation.
    NoOperations,
}

impl Said for SimulateSaid {
    fn phrase(&self) -> Phrase {
        match self {
            SimulateSaid::NoSetup => Phrase::new(key!("cam-sim-no-setup")),
            SimulateSaid::NoOperations => Phrase::new(key!("cam-sim-no-operations")),
        }
    }

    fn tone(&self) -> Tone {
        match self {
            SimulateSaid::NoSetup | SimulateSaid::NoOperations => Tone::Refusal,
        }
    }
}

/// What goes wrong, in words: a flight through material breaks the cutter, a gouge spoils the part, the shank or the
/// holder in the material and anything of the tool in a clamp break the tool or the clamp; a plunge of a cutter that
/// does not cut at its centre may break it.
fn event_said(kind: SimEventKind) -> Notice {
    let tone = match kind {
        SimEventKind::PlungeInStock => Tone::Warning,
        SimEventKind::RapidInStock
        | SimEventKind::Gouge
        | SimEventKind::ShankInStock
        | SimEventKind::HolderInStock
        | SimEventKind::CutterInFixture
        | SimEventKind::RapidInFixture
        | SimEventKind::HolderInFixture
        | SimEventKind::SpindleInStock
        | SimEventKind::SpindleInFixture => Tone::Error,
    };
    let phrase = match kind {
        SimEventKind::RapidInStock => key!("cam-sim-rapid-in-stock"),
        SimEventKind::Gouge => key!("cam-sim-gouge"),
        SimEventKind::PlungeInStock => key!("cam-sim-plunge-in-stock"),
        SimEventKind::ShankInStock => key!("cam-sim-shank-in-stock"),
        SimEventKind::HolderInStock => key!("cam-sim-holder-in-stock"),
        SimEventKind::CutterInFixture => key!("cam-sim-cutter-in-fixture"),
        SimEventKind::RapidInFixture => key!("cam-sim-rapid-in-fixture"),
        SimEventKind::HolderInFixture => key!("cam-sim-holder-in-fixture"),
        SimEventKind::SpindleInStock => key!("cam-sim-spindle-in-stock"),
        SimEventKind::SpindleInFixture => key!("cam-sim-spindle-in-fixture"),
    };
    Notice { tone, phrase: Phrase::new(phrase) }
}

/// The time `seconds` as the words say it.
pub(crate) fn clock(seconds: f64) -> Arg {
    Arg::Clock(Duration::try_from_secs_f64(seconds).unwrap_or_default())
}

/// The tool.
pub(crate) struct SimulateTool {
    spec: ToolSpec,
    section: OwnSection,
    setup: SetupChoice,
    time: FieldKey,
    speed: ModeKey,
    stops: SwitchKey,
    playing: FactKey,
}

/// What the tool opens on.
struct OpenedOn {
    /// The setup played; the active one where none.
    setup: Option<SetupId>,
    /// The operation its time stands at the start of.
    from: Option<OperationId>,
}

/// What an add-on lays that `item` is, when it is laid by one.
fn laid_of(item: ItemRef) -> Option<LaidRef> {
    if let ItemRef::Laid(laid) = item { Some(laid) } else { None }
}

/// The operation `state` waits to stand at the start of, its run not ready yet.
fn waits_for(state: &ToolState) -> Option<OperationId> {
    <[u8; 8]>::try_from(state.memo.bytes()).ok().map(|raw| OperationId::of_raw(u64::from_le_bytes(raw)))
}

/// What the tool shows as it stands.
struct Showing {
    section: Arc<CamSection>,
    /// The setup played.
    setup: SetupId,
    /// How its parts stand on the table of its machine.
    stand: Option<Stand>,
    /// Whether the rapids of its machine are known.
    rapids: AxisRates,
    run: Seen<Arc<RunShown>>,
}

/// What the bar and the view show a run from.
#[derive(Clone, Copy)]
struct ShownAt<'a> {
    showing: &'a Showing,
    shown: &'a Arc<RunShown>,
    read: &'a ToolRead<'a>,
}

/// A run and what its time is read from.
#[derive(Clone, Copy)]
struct At<'a> {
    run: &'a Simulation,
    read: &'a ToolRead<'a>,
}

/// The group of the speeds.
fn speed_group(speed: &ModeKey) -> Result<ModeGroup, KitFault> {
    let mut choices = Vec::new();
    for one in &SPEEDS {
        let key = ChoiceKey::new(one.code)?;
        choices.push(ModeChoice { key, word: builtin(one.word), icon: None, hint: None });
    }
    let first = ChoiceKey::new(FIRST_SPEED)?;
    let caption = Some(builtin(key!("cam-sim-speed")));
    Ok(ModeGroup { caption, ..ModeGroup::plain(speed.clone(), choices, first) })
}

/// The rows of the box of `spec` over the time: what is played and how, set once, so the bar keeps to the player on one
/// line, then what the stock is coloured by.
fn box_rows(spec: &ToolSpec, setup: &SetupChoice, speed: &ModeKey, stops: &SwitchKey) -> Vec<BoxRow> {
    let of = |caption: Key, group: &ModeKey| BoxRow::captioned(builtin(caption)).option(BoxOption::Mode(group.clone()));
    let mut rows = vec![
        of(key!("cam-op-setup"), setup.group()),
        of(key!("cam-sim-speed"), speed),
        BoxRow::bare().option(BoxOption::Switch(stops.clone())),
    ];
    rows.extend(crate::sim_colours::rows(spec));
    rows
}

/// The buttons of the player: "Play" while it stands, "Pause" while it plays.
fn presses(playing: &FactKey) -> Result<Vec<PressSpec>, KitFault> {
    let plays = || Condition::Fact(playing.clone());
    let mut presses = Vec::new();
    for button in &BUTTONS {
        let shown = match button.does {
            Does::Play => Shown::When(Condition::Not(Box::new(plays()))),
            Does::Pause => Shown::When(plays()),
            Does::Start | Does::Step(_) | Does::End => Shown::Always,
        };
        presses.push(PressSpec {
            key: PressKey::new(button.code)?,
            word: builtin(button.word),
            face: qymcad_tool::PressFace::Icon(qymcad_tool::IconRef::Glyph(button.glyph)),
            shown,
            hint: None,
        });
    }
    Ok(presses)
}

impl SimulateTool {
    /// The tool of the workbench `bench`.
    ///
    /// # Errors
    ///
    /// A code of the tool, its field, its groups or its buttons is no code: a fault of this crate's own data.
    pub(crate) fn new(bench: &WorkbenchId, section: &OwnSection) -> Result<SimulateTool, KitFault> {
        let time = FieldKey::new("time")?;
        let setup = SetupChoice::new()?;
        let speed = ModeKey::new("speed")?;
        let stops = SwitchKey::new("stops")?;
        let playing = FactKey::new("playing")?;
        let seconds = ValueSpec {
            quantity: Quantity::Time,
            range: field_range(0.0..=LONGEST),
            number: NumberKind::Real,
            zero: ZeroRule::Takes,
        };
        let mut spec = ToolSpec {
            id: qymcad_tool::kit::tool_id(bench, TOOL)?,
            head: HEAD.tool_head()?,
            flow: Flow::Command,
            modes: vec![setup.spec()?, speed_group(&speed)?],
            switches: vec![SwitchSpec {
                key: stops.clone(),
                word: builtin(key!("cam-sim-stops")),
                default: Lit::On,
                shown: Shown::Always,
                hint: Some(builtin(key!("cam-sim-stops-hint"))),
                look: SwitchLook::Tick,
            }],
            presses: presses(&playing)?,
            slots: Vec::new(),
            fields: vec![FieldSpec {
                key: time.clone(),
                caption: builtin(key!("cam-sim-time")),
                value: FieldValue::Own(seconds),
                default: FieldDefault::Number(0.0),
                anchor: FieldAnchor::InBox,
                naming: Naming::Plain,
                shown: Shown::Always,
            }],
            handles: Vec::new(),
            ends: Ends::Close,
            after_apply: AfterApply::Continue,
            product: ProductKind::Nothing,
            reopens: Vec::new(),
            remembers: Remember::Nothing,
            box_place: BoxPlace::ViewCorner,
            preview: PreviewKind::InputsOnly,
            layout: BoxLayout::default(),
        };
        crate::sim_colours::put_on(&mut spec)?;
        let rows = box_rows(&spec, &setup, &speed, &stops);
        spec.layout = BoxLayout { sections: vec![BoxSection::plain(rows)], foot: Vec::new() };
        Ok(SimulateTool { spec, section: section.clone(), setup, time, speed, stops, playing })
    }

    /// The section, one setup in it at least: with none there is nothing to play, and the tool says what to do first.
    fn with_setups(&self, read: &ToolRead<'_>) -> Result<Arc<CamSection>, Refusal> {
        let section = self.section.held_in(read.doc)?;
        if section.setups().next().is_none() {
            return Err(told(&SimulateSaid::NoSetup));
        }
        Ok(section)
    }

    /// What the tool shows in `state`: the run of the setup chosen, as the seat of derived values has it.
    fn showing(&self, state: &ToolState, read: &ToolRead<'_>) -> Result<Showing, Refusal> {
        let section = self.with_setups(read)?;
        let setup = self.setup.standing(state, &section)?;
        if section.worked_in(setup).next().is_none() {
            return Err(nothing_worked(&section, setup).unwrap_or_else(|| told(&SimulateSaid::NoOperations)));
        }
        let at = KitAt::of_read(read, &self.section, setup);
        // a setup whose controller is gone still plays: only what writes its program is lost
        let machine = machine_of(&section, at);
        let flying = flying_of(machine.as_deref())?;
        let stand = stand_in(&section, at);
        let facts: &dyn DerivedFacts = read.facts;
        let run = run_seen(RunAsked { setup, held: &section, from: at.from, flying: &flying }, facts)
            .map_err(|refusal| told(&refusal))?;
        Ok(Showing { section, setup, stand, rapids: flying.rapids.told, run })
    }

    /// The time the field holds, seconds, a formula worked out, held to the run `run`; the start while it does not
    /// read.
    fn time(&self, state: &ToolState, at: At<'_>) -> f64 {
        usual::field_number(state, &self.time, at.read).map_or(0.0, |time| time.clamp(0.0, at.run.total()))
    }

    /// `state` at `time`, whatever it waited to stand at.
    fn at(&self, state: &ToolState, time: f64) -> ToolState {
        let mut next = ToolState { memo: Memo::empty(), ..state.clone() };
        let entry = FieldEntry::of_input_shown(&ValueInput::Literal(time), FieldOrigin::Dragged, Some(Quantity::Time));
        next.fields.insert(self.time.clone(), entry);
        next
    }

    /// The setup the tool opens on by what of the plan is selected - that of the row, the setup itself, that of the
    /// part - and the operation it stands at the start of; nothing for nothing selected and for several things.
    fn opened_on(&self, section: &CamSection, start: &ToolStart) -> OpenedOn {
        // an element of a copy clicked in the view names its part, which is no row of the plan selected
        let clicked = || {
            let items = start.left.iter().map(|picked| picked.item);
            items.filter_map(laid_of).find_map(|laid| copy_of(laid, &self.section)).map(OnePicked::Part)
        };
        match PlanPicked::of(&start.left, &self.section).one().or_else(clicked) {
            Some(OnePicked::Setup(setup)) => OpenedOn { setup: Some(setup), from: None },
            Some(OnePicked::Row(row)) => {
                OpenedOn { setup: section.row(row.id).map(PlanRow::setup), from: crate::menu::is_cut(row) }
            }
            Some(OnePicked::Fixture(fixture)) => {
                OpenedOn { setup: section.fixture(fixture.id).map(|held| held.setup), from: None }
            }
            // of several setups of the part, none of them active, the first: the active one does not hold it
            Some(OnePicked::Part(part)) => {
                let setup = match section.setup_for(&[part]) {
                    SetupFor::One(setup) => Some(setup),
                    SetupFor::Several => section.setups_of(part).next(),
                    SetupFor::NoSetup | SetupFor::NotTogether => None,
                };
                OpenedOn { setup, from: None }
            }
            None => OpenedOn { setup: None, from: None },
        }
    }

    /// Whether the run plays.
    fn plays(&self, state: &ToolState) -> Found {
        Found::from(Condition::Fact(self.playing.clone()).holds(state))
    }

    /// The run played on by `since` of the clock of the window: to where something goes wrong first, when it stops
    /// there; standing once at the end.
    fn played(&self, state: &ToolState, at: At<'_>, since: Duration) -> ToolState {
        let run = at.run;
        let now = self.time(state, at);
        let chosen = state.choice(&self.speed).map(ChoiceKey::as_str);
        let speed = named_choice(&SPEEDS, |speed| speed.code, chosen).map_or(1.0, |speed| speed.times);
        let on = now + since.as_secs_f64() * speed;
        let stop = match state.lit(&self.stops) {
            Lit::On => run.events().iter().map(|event| event.time).find(|time| *time > now && *time <= on),
            Lit::Off => None,
        };
        let comes = stop.unwrap_or_else(|| on.min(run.total()));
        let mut next = self.at(state, comes);
        if stop.is_some() || comes >= run.total() {
            next.set_fact(&self.playing, Found::Not);
        }
        next
    }

    /// What the bar and the view show of a run at the time of `state`.
    fn shown(&self, state: &ToolState, at: ShownAt<'_>) -> Derived {
        let ShownAt { showing, shown, read } = at;
        let run = shown.run();
        let time = self.time(state, At { run, read });
        let Colouring { by, legend, says: greatest } = colouring(state, read, shown);
        let laid = shown.laid(time, &by, read.facts.threads());
        let named = |id: OperationId| name_of_operation(&showing.section, id);
        let mut bar_says =
            vec![Phrase::new(key!("cam-sim-time-of")).with("now", clock(time)).with("total", clock(run.total()))];
        bar_says.extend(run.cutter_at(time).and_then(|at| named(at.operation)));
        if !run.events().is_empty() {
            let count = qymcad_value::count32(run.events().len());
            bar_says.push(Phrase::new(key!("cam-sim-problems")).with("n", Arg::count(count)));
        }
        let mut says: Vec<Notice> = run.event_at(time).map(|event| event_said(event.kind)).into_iter().collect();
        says.extend(run.left_out().iter().filter_map(|left| {
            let why = Notice { tone: Tone::Warning, phrase: left.refusal.phrase() };
            Some(said_in_setup(named(left.operation)?, why))
        }));
        if showing.rapids == AxisRates::Unknown {
            let phrase = Phrase::new(key!("cam-sim-rapids-unknown"))
                .with("rate", Arg::Number(Measure { value: RAPID_UNKNOWN, precision: Precision::Whole }));
            says.push(Notice { tone: Tone::Info, phrase });
        }
        if shown.parts() == PartsSeen::Unread {
            says.push(Notice { tone: Tone::Warning, phrase: Phrase::new(key!("cam-sim-parts-unread")) });
        }
        says.extend(greatest);
        says.extend(laid.refused.map(|refusal| Notice::of(&refusal)));
        let marks = run.events().iter().map(|event| TrackMark { at: event.time, said: event_said(event.kind) });
        Derived {
            says,
            bar_says,
            inputs: OverlayList::default().with(shown.outline()),
            lays: Some(ToolLaid {
                bodies: laid.bodies,
                stands: LaidStands::InPlace,
                of: Some(setup_item(showing.setup)),
            }),
            stand: showing.stand,
            legend,
            track: Some(Track {
                field: self.time.clone(),
                at: time,
                most: run.total(),
                hint: Phrase::new(key!("cam-sim-track-hint")),
                marks: marks.collect(),
            }),
            animates: if self.plays(state) == Found::Holds || waits_for(state).is_some() {
                Animates::EveryFrame
            } else {
                Animates::Still
            },
            ..Derived::default()
        }
    }

    /// The run found ready, and `None` while it is computed or refused.
    fn ready(&self, state: &ToolState, read: &ToolRead<'_>) -> Option<Arc<RunShown>> {
        match self.showing(state, read).ok()?.run {
            Seen::Ready(shown) => Some(shown),
            Seen::Waiting | Seen::Refused(_) => None,
        }
    }
}

impl Tool for SimulateTool {
    fn spec(&self) -> &ToolSpec {
        &self.spec
    }

    /// Opens on the active setup, or on that of what is selected in the plan, at the start of the operation selected;
    /// with no setup made the tool is not taken, and says what to do first.
    fn start(&self, start: &ToolStart, read: &ToolRead<'_>) -> Result<ToolState, Refusal> {
        let section = self.with_setups(read)?;
        let state = usual::start_from_selection(&self.spec, start);
        let OpenedOn { setup, from } = self.opened_on(&section, start);
        let mut state = match setup {
            Some(setup) => self.setup.put(state, setup),
            None => state,
        };
        state.memo = from.map_or_else(Memo::empty, |operation| Memo::of(operation.raw().to_le_bytes().to_vec()));
        Ok(state)
    }

    /// The tool picks nothing: a click in the view is not its own.
    fn hit(&self, _state: &ToolState, _pick: &Pick, _read: &ToolRead<'_>) -> HitAnswer {
        HitAnswer::Pass
    }

    /// A button of the player. A jump stands where it comes to; "Play" at the end plays from the start.
    fn pressed(&self, state: &ToolState, press: &PressKey, read: &ToolRead<'_>) -> PressAnswer {
        let Some(button) = BUTTONS.iter().find(|button| button.code == press.as_str()) else {
            return PressAnswer::Pass;
        };
        let Some(shown) = self.ready(state, read) else { return PressAnswer::Pass };
        let run = shown.run();
        let now = self.time(state, At { run, read });
        let stands = |time: f64| {
            let mut next = self.at(state, time);
            next.set_fact(&self.playing, Found::Not);
            next
        };
        PressAnswer::Replace(Box::new(match button.does {
            Does::Start => stands(0.0),
            Does::Step(step) => stands(run.stepped(now, step)),
            Does::End => stands(run.total()),
            Does::Pause => stands(now),
            Does::Play => {
                let mut next = self.at(state, if now >= run.total() { 0.0 } else { now });
                next.set_fact(&self.playing, Found::Holds);
                next
            }
        }))
    }

    /// A frame of the view plays the run on; the first one with the run ready stands it at the start of the operation
    /// the tool was opened on, and where it stood when that one is not in the run.
    fn pointer(&self, state: &ToolState, at: &Pick, read: &ToolRead<'_>) -> Follow {
        let Gesture::Frame { since } = at.gesture else { return Follow::Nothing };
        let waits = waits_for(state);
        if self.plays(state) == Found::Not && waits.is_none() {
            return Follow::Nothing;
        }
        let Some(shown) = self.ready(state, read) else { return Follow::Nothing };
        let at = At { run: shown.run(), read };
        let state = match waits {
            Some(operation) => {
                let starts = at.run.runs().iter().find(|run| run.operation == operation).map(|run| run.start);
                self.at(state, starts.unwrap_or_else(|| self.time(state, at)))
            }
            None => self.played(state, at, since),
        };
        Follow::Moves(Box::new(Moved { state, ghost: OverlayList::default() }))
    }

    /// The stock and the cutter at the time of the field, the time on the bar, what goes wrong under it.
    fn derive(&self, state: &ToolState, read: &ToolRead<'_>) -> Derived {
        let choices: Vec<_> = self.setup.offered(state, read, &self.section).into_iter().collect();
        let refused = |notice| Derived { says: vec![notice], ..Derived::default() };
        let derived = match self.showing(state, read) {
            Ok(showing) => match &showing.run {
                Seen::Ready(shown) => self.shown(state, ShownAt { showing: &showing, shown, read }),
                Seen::Waiting => Derived {
                    bar_says: vec![Phrase::new(key!("cam-sim-computing"))],
                    // told of every frame while it waits to stand at an operation
                    animates: if waits_for(state).is_some() { Animates::EveryFrame } else { Animates::Still },
                    ..Derived::default()
                },
                Seen::Refused(phrase) => refused(Notice { tone: Tone::Refusal, phrase: phrase.clone() }),
            },
            Err(refusal) => refused(Notice::of(&refusal)),
        };
        // the setup played stands on its table as it is cut, whichever one is active
        self.setup.stood(Derived { choices, ..derived }, state, read, &self.section)
    }

    fn request(&self, state: &ToolState, _read: &ToolRead<'_>) -> Draft {
        usual::makes_nothing(&self.spec, state)
    }

    fn hooks(&self) -> Option<&dyn FrameHooks> {
        Some(self)
    }

    fn back(&self, state: &ToolState) -> Back {
        usual::release_every_pick(&self.spec, state)
    }

    /// Enter makes nothing and leaves the run where it stands.
    fn after(&self, state: &ToolState, _applied: &Made, _read: &ToolRead<'_>) -> After {
        After::Continue(Box::new(state.clone()))
    }

    fn reopen(&self, target: &ReopenTarget, read: &ToolRead<'_>) -> Result<ToolState, Refusal> {
        usual::reopen_from_values(&self.spec, target, read)
    }
}

impl FrameHooks for SimulateTool {
    /// A time given by the person, typed or taken on the track, stands the run there.
    fn typed(&self, state: &ToolState, field: &FieldKey) -> Option<ToolState> {
        let moves = self.plays(state) == Found::Holds || waits_for(state).is_some();
        (*field == self.time && moves).then(|| {
            let mut next = ToolState { memo: Memo::empty(), ..state.clone() };
            next.set_fact(&self.playing, Found::Not);
            next
        })
    }
}

impl SimulateTool {}

impl crate::command::Offered for SimulateTool {
    /// The command that takes the tool: on the bar of the Machining.
    ///
    /// # Errors
    ///
    /// A code of the command is no code.
    fn command(&self) -> Result<CommandRow, KitFault> {
        bar_row(&self.spec, &BarCommand { head: HEAD, hint: key!("cam-simulate-hint"), group: CamGroup::Check })
    }

    /// THE CONTRACT of the tool: over a block on its setup it is taken by its command and changes nothing.
    ///
    /// # Errors
    ///
    /// The code of the fixture is no code.
    fn contract(&self) -> Result<ToolContract, KitFault> {
        let mut modes = Vec::new();
        for speed in &SPEEDS {
            let mode = ModeIs { group: self.speed.clone(), choice: ChoiceKey::new(speed.code)? };
            modes.push(ModeCase { mode, outcome: ModeOutcome::Builds(Outcome::Unchanged) });
        }
        modes.extend(COLOURS.cases(&Outcome::Unchanged)?);
        let switches = vec![SwitchCase {
            switch: SwitchIs { key: self.stops.clone(), is: Lit::Off },
            mode: None,
            outcome: ModeOutcome::Builds(Outcome::Unchanged),
        }];
        let mut typical = vec![FieldCase { field: self.time.clone(), typical: 5.0, outcome: Outcome::Unchanged }];
        typical.push(crate::sim_colours::typical()?);
        let on = ContractOn { fixture: "block-on-setup", picks: Vec::new() };
        Ok(ToolContract { typical, modes, switches, ..crate::tool_parts::unchanged_contract(&self.spec, on)? })
    }
}
