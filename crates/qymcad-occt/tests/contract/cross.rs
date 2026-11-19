//! THE CROSS MATRIX: every [`Work`](qymcad_kernel_port::Work) variant on every body family of [`super::bodies`], at a
//! small, a middle and a large size (shares of the body's smallest extent). Every row is located by what the kernel
//! answers of the body - its faces, edges, box, mesh - so one row runs on a block, a sphere, a read STEP file and a
//! recognised mesh alike. After every row: the bodies it read are byte for byte unchanged, a landing is a sound body of
//! the volume its row bounds, every face tessellated, the mesh holding the volume within its sag, and no two
//! neighbouring faces on one surface. A small size on a body the row applies to must land; any size may be refused,
//! but never as a fault of the kernel. Every fault of every row is collected and told together.

use std::collections::BTreeSet;

use qymcad_kernel_port::{
    Answer, BodyKey, BodyKind, Intent, KernelRefusal, Landed, OpKind, Question, RefusalReason, Work,
};

use super::bodies::{BASE, Facts, Family, facts, families};
use super::cross_faces;
use super::cross_shapes;
use super::fixture::{Ask, Kernel, Lands};
use super::invariant::{Held, Neighbours, faults};
use super::reasons::tag;

/// The body a row lands.
pub(crate) const OUT: u64 = 100;
/// The first key a row may hold a body of its own under: a tool, a sheet, a piece.
pub(crate) const AUX: u64 = 101;
/// The last key a row may use; every key from [`OUT`] to it is let go after the row.
const LAST: u64 = 110;

/// How big a row is asked, as a share of the smallest extent of its body.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum Rank {
    /// 5 per cent: every row a body applies to lands.
    Small,
    /// 20 per cent.
    Middle,
    /// 45 per cent: a blend or a wall may outgrow the body and be refused.
    Large,
}

/// A size of a row.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Size {
    /// Which size.
    pub(crate) rank: Rank,
    /// The length: the share of the body's smallest extent.
    pub(crate) length: f64,
}

impl Size {
    /// The share of the body's smallest extent.
    fn share(rank: Rank) -> f64 {
        match rank {
            Rank::Small => 0.05,
            Rank::Middle => 0.2,
            Rank::Large => 0.45,
        }
    }
}

/// Whether a row runs at every size or once.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Sizes {
    /// At every [`Rank`].
    Ranged,
    /// Once, at [`Rank::Small`]: the row has no size of its own.
    Once,
}

/// Whether a refusal of a row at the small size is a fault.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Must {
    /// The row lands at the small size on every body it applies to.
    Land,
    /// The row may be refused at any size, in its own words.
    LandOrRefuse,
}

/// What a landed row is.
#[derive(Clone, Copy, Debug)]
pub(crate) enum Expect {
    /// A solid of a volume between two bounds, mm^3.
    Between {
        /// The least.
        least: f64,
        /// The most.
        most: f64,
    },
    /// A sheet.
    Sheet,
}

impl Expect {
    /// A solid of `mm3` within a millionth of it.
    pub(crate) fn about(mm3: f64) -> Expect {
        let room = 1e-6 * mm3.abs().max(1.0);
        Expect::Between { least: mm3 - room, most: mm3 + room }
    }

    /// A solid strictly less than the body before, no less than the bound.
    pub(crate) fn less(change: Bound) -> Expect {
        let Bound { before, limit } = change;
        Expect::Between { least: limit - margin(before), most: before - margin(before) }
    }

    /// A solid strictly more than the body before, no more than the bound.
    pub(crate) fn more(change: Bound) -> Expect {
        let Bound { before, limit } = change;
        Expect::Between { least: before + margin(before), most: limit + margin(before) }
    }
}

/// The volume of a body before a row and the bound of what the row leaves of it, mm^3.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Bound {
    /// The volume before.
    pub(crate) before: f64,
    /// The least or the most the row leaves.
    pub(crate) limit: f64,
}

/// The least change of a volume that counts as one, mm^3: a millionth of it.
pub(crate) fn margin(volume: f64) -> f64 {
    1e-6 * volume.abs().max(1.0)
}

/// One row asked of one body: the operation, the bodies it reads besides the base, what it lands, whether it must.
pub(crate) struct Plan {
    /// The operation, landing as [`OUT`].
    pub(crate) ask: Ask,
    /// The bodies it reads besides [`BASE`], checked unchanged after it.
    pub(crate) reads: Vec<u64>,
    /// What it lands.
    pub(crate) expect: Expect,
    /// Whether its faces may lie on one surface side by side.
    pub(crate) neighbours: Neighbours,
    /// Whether a refusal at the small size is a fault.
    pub(crate) must: Must,
}

impl Plan {
    /// A row of `work` on the base, meaning `intent`, that must land small and leaves one face per surface.
    pub(crate) fn on(work: Work, intent: Intent, expect: Expect) -> Plan {
        Plan::of(Ask::on(Lands { body: OUT, from: BASE }, work, intent), expect)
    }

    /// A row of `ask`, that must land small and leaves one face per surface.
    pub(crate) fn of(ask: Ask, expect: Expect) -> Plan {
        Plan { ask, reads: Vec::new(), expect, neighbours: Neighbours::OneFacePerSurface, must: Must::Land }
    }

    /// A row of `work` that makes a body from nothing.
    pub(crate) fn made(work: Work, expect: Expect) -> Plan {
        Plan::of(Ask { intent: Intent::ChangesFaces, ..Ask::new_body(OUT, work) }, expect)
    }

    /// The row reading `bodies` besides the base.
    pub(crate) fn reading(self, bodies: &[u64]) -> Plan {
        Plan { reads: bodies.to_vec(), ..self }
    }

    /// The row that may be refused at any size.
    pub(crate) fn may_refuse(self) -> Plan {
        Plan { must: Must::LandOrRefuse, ..self }
    }

    /// The row whose faces lie on one surface side by side on purpose.
    pub(crate) fn split_on_purpose(self) -> Plan {
        Plan { neighbours: Neighbours::SplitOnPurpose, ..self }
    }
}

/// A row of the matrix: what it is, the kind it checks, at which sizes, and how it is asked of a body.
pub(crate) struct Probe {
    /// The name a fault is told under.
    pub(crate) name: &'static str,
    /// The kind of work it checks.
    pub(crate) kind: OpKind,
    /// At which sizes it runs.
    pub(crate) sizes: Sizes,
    /// Its plan on a body, or `None` where the body has nothing it applies to (a sphere has no flat face).
    pub(crate) plan: fn(&mut Kernel, &Facts, Size) -> Option<Plan>,
}

/// Every row: the shape rows and the face rows.
fn probes() -> Vec<Probe> {
    let mut all = cross_shapes::probes();
    all.extend(cross_faces::probes());
    all
}

/// What every row of a run came to.
#[derive(Default)]
struct Tally {
    /// The faults, each with its family, row and size.
    faults: Vec<String>,
    /// How many rows ran.
    ran: usize,
}

/// One row on one family: run, checked, its faults told.
fn run_row(k: &mut Kernel, plan: Plan, size: Size) -> Vec<String> {
    let mut read = vec![BASE];
    read.extend(&plan.reads);
    let held = Held::read(k, &read);
    let outcome: Result<Landed, KernelRefusal> = k.apply(plan.ask);
    let notes = k.notes();
    let mut found = Vec::new();
    found.extend(held.changed(k));
    match outcome {
        Err(refusal) => {
            let fault = matches!(refusal.reason, RefusalReason::KernelFault);
            if fault || (size.rank == Rank::Small && plan.must == Must::Land) {
                found.push(format!(
                    "refused {} ({:?}); the kernel noted {notes:?}",
                    tag(&refusal.reason),
                    refusal.reason
                ));
            }
        }
        Ok(landed) => {
            found.extend(expected(k, &landed, plan.expect));
            found.extend(counted(k, &landed));
            found.extend(faults(k, &landed, plan.neighbours));
        }
    }
    found
}

/// Whether the count of the solids of `landed` is the number of solids the kernel lists for it.
fn counted(k: &Kernel, landed: &Landed) -> Option<String> {
    let count = k.ask(&Question::SolidCount { body: landed.body });
    let listed = k.ask(&Question::Solids { body: landed.body });
    match (count, listed) {
        (Answer::SolidCount(count), Answer::Solids(list)) if usize::try_from(count) == Ok(list.len()) => None,
        (count, listed) => Some(format!("solids counted {count:?}, listed {listed:?}")),
    }
}

/// Whether `landed` is what the row expects.
fn expected(k: &Kernel, landed: &Landed, expect: Expect) -> Option<String> {
    let kind = k.ask(&Question::Kind { body: landed.body });
    match (expect, kind) {
        (Expect::Sheet, Answer::Kind(BodyKind::Sheet)) => None,
        (Expect::Between { least, most }, Answer::Kind(BodyKind::Solid)) => {
            let got = k.volume(landed.body.bits());
            (got < least || got > most).then(|| format!("volume {got:.6}, expected {least:.6} ..= {most:.6}"))
        }
        (want, got) => Some(format!("landed {got:?}, expected {want:?}")),
    }
}

/// Every row on the families named `names`, each family on a kernel of its own.
fn run_families(names: &[&str]) -> Tally {
    let probes = probes();
    let mut tally = Tally::default();
    let chosen: Vec<Family> = families().into_iter().filter(|f| names.contains(&f.name)).collect();
    assert_eq!(chosen.len(), names.len(), "a family named here is not among the families of the matrix: {names:?}");
    for family in chosen {
        let mut k = Kernel::new();
        if let Err(refusal) = (family.build)(&mut k) {
            tally.faults.push(format!("{}: the family was not built: {refusal:?} {:?}", family.name, k.notes()));
            continue;
        }
        let facts = facts(&mut k, BASE);
        for probe in &probes {
            let ranks: &[Rank] = match probe.sizes {
                Sizes::Ranged => &[Rank::Small, Rank::Middle, Rank::Large],
                Sizes::Once => &[Rank::Small],
            };
            for rank in ranks {
                let size = Size { rank: *rank, length: Size::share(*rank) * facts.size() };
                let Some(plan) = (probe.plan)(&mut k, &facts, size) else { continue };
                tally.ran += 1;
                let found = run_row(&mut k, plan, size);
                for fault in found {
                    tally.faults.push(format!("{} / {} / {rank:?}: {fault}", family.name, probe.name));
                }
                for key in OUT..=LAST {
                    k.session().drop_body(BodyKey::from_bits(key));
                }
            }
        }
    }
    tally
}

/// Every row on the families named `names` lands sound or is refused in its own words.
fn lands_sound_on(names: &[&str]) {
    let tally = run_families(names);
    assert!(
        tally.faults.is_empty(),
        "{} rows ran; {} faults:\n{}",
        tally.ran,
        tally.faults.len(),
        tally.faults.join("\n")
    );
}

// THE MATRIX RUNS IN PARTS BY FAMILY: whole, it took 648-1142 s of a debug build (load 2-30), past the ten minutes a
// run of one check is given. Measured by family (debug, load 2-8): block 38 s, cylinder 25, sphere 171, filleted
// block 15, shell 18, holed block 157, ring 39, holed block read from STEP 179, recognised box 27, cylinder 5 - the
// parts below come to 234, 33, 196, 179 and 32 s, and they run side by side.

/// The block, the cylinder and the sphere.
const PLAIN: &[&str] = &["block", "cylinder", "sphere"];
/// The bodies of a blend and of a shell.
const WORKED: &[&str] = &["filleted block", "shell"];
/// The bodies with a hole through them.
const HOLED: &[&str] = &["holed block", "revolved ring"];
/// The body read from a file of exchange.
const READ: &[&str] = &["holed block read from STEP"];
/// The bodies recognised in a mesh.
const RECOGNISED: &[&str] = &["recognised box mesh", "recognised cylinder mesh"];
/// Every part.
const PARTS: [&[&str]; 5] = [PLAIN, WORKED, HOLED, READ, RECOGNISED];

#[test]
fn every_work_on_the_plain_solids_lands_sound_or_is_refused_in_words() {
    lands_sound_on(PLAIN);
}

#[test]
fn every_work_on_the_filleted_and_the_shelled_block_lands_sound_or_is_refused_in_words() {
    lands_sound_on(WORKED);
}

#[test]
fn every_work_on_the_holed_block_and_the_ring_lands_sound_or_is_refused_in_words() {
    lands_sound_on(HOLED);
}

#[test]
fn every_work_on_a_block_read_from_step_lands_sound_or_is_refused_in_words() {
    lands_sound_on(READ);
}

#[test]
fn every_work_on_the_recognised_meshes_lands_sound_or_is_refused_in_words() {
    lands_sound_on(RECOGNISED);
}

#[test]
fn every_family_is_in_one_part_of_the_cross_matrix() {
    let named: Vec<&str> = PARTS.iter().flat_map(|p| p.iter().copied()).collect();
    let every: Vec<&str> = families().iter().map(|f| f.name).collect();
    let left: Vec<&&str> = every.iter().filter(|f| named.iter().filter(|n| n == f).count() != 1).collect();
    assert!(left.is_empty(), "families in no part or in two: {left:?}");
}

/// THE MATRIX IS NOT BLIND: every row lands on some family. A row that must land lands at the small size on every
/// family its plan applies to - the parts above make a refusal there a fault - so it counts once it has a plan; a row
/// that may be refused at any size is run at the small size here, on every family, until it lands once.
#[test]
fn every_row_of_the_cross_matrix_lands_on_some_family() {
    let probes = probes();
    let mut landed: BTreeSet<&str> = BTreeSet::new();
    for family in families() {
        let mut k = Kernel::new();
        assert!((family.build)(&mut k).is_ok(), "{}: the family was not built: {:?}", family.name, k.notes());
        let facts = facts(&mut k, BASE);
        for probe in &probes {
            if landed.contains(probe.name) {
                continue;
            }
            let size = Size { rank: Rank::Small, length: Size::share(Rank::Small) * facts.size() };
            let Some(plan) = (probe.plan)(&mut k, &facts, size) else { continue };
            let lands = match plan.must {
                Must::Land => true,
                Must::LandOrRefuse => k.apply(plan.ask).is_ok(),
            };
            if lands {
                landed.insert(probe.name);
            }
            for key in OUT..=LAST {
                k.session().drop_body(BodyKey::from_bits(key));
            }
        }
    }
    let blind: Vec<&str> = probes.iter().map(|p| p.name).filter(|name| !landed.contains(name)).collect();
    assert!(blind.is_empty(), "rows that landed on no family: {blind:?}");
}

#[test]
fn every_work_variant_has_a_row_of_the_cross_matrix() {
    let rows: BTreeSet<OpKind> = probes().iter().map(|p| p.kind).collect();
    let builds: BTreeSet<OpKind> = OpKind::BUILDS.iter().copied().collect();
    let missing: Vec<_> = builds.difference(&rows).collect();
    assert!(missing.is_empty(), "work variants with no row of the cross matrix: {missing:?}");
}
