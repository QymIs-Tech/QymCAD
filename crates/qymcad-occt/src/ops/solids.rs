//! The operations that carve or grow a solid from numbers and named faces: holes, helical grooves and ribs, shells
//! and plates. A shell refused is said for what it is: a wall thicker than the smallest rounding eats it whole, a body
//! of several shells is not shelled whole.

use qymcad_kernel_port::{
    FaceAxis, HelicalAsk, HoleAsk, InputBody, Joining, Named, OffsetCause, PlateJoin, RefusalReason, ShellAsk,
    ShellSide, ShellStage, SurfaceKind, ThickenAsk,
};
use qymcad_math::{Frame3, Length, tol};

use super::{Made, OpCx, on_faces, tool_volume};
use crate::bridge::{self, BodyKindOf, Combined, HoleTool, Plate, Precision, Refused, Shape, ShellWalls};
use crate::naming;

/// Holes: the drill of every site fused into one tool and cut by one boolean.
pub(super) fn hole(ocx: &mut OpCx<'_>, ask: &HoleAsk) -> Result<Made, Refused> {
    if ask.sites.is_empty() {
        return Err(Refused::of(RefusalReason::NothingNamed { what: Named::Sites }, "hole/sites"));
    }
    let source = ocx.source()?;
    let frames: Vec<Frame3> = ask.sites.iter().map(|s| s.frame).collect();
    let tool = bridge::hole_tool(ocx.cx, HoleTool { against: source, tool: ask.tool, sites: &frames })?;
    let volume = tool_volume(ocx.cx, &tool)?;
    let shape = bridge::boolean(ocx.cx, Combined { base: source, tool: &tool, joining: Joining::Cut })?;
    let mut made = Made::with_tool(shape, volume);
    made.sites = naming::site_names(&ask.sites);
    Ok(made)
}

/// A helical groove or rib.
pub(super) fn helical(ocx: &mut OpCx<'_>, ask: &HelicalAsk) -> Result<Made, Refused> {
    Ok(Made::plain(bridge::helical(ocx.cx, ocx.source()?, ask)?))
}

/// Why a shell did not come out, said after a real failure, never before the attempt: a wall thicker than the tightest
/// rounding it goes into - a convex one for a wall inward, a concave one outward, a hole a wall inward goes away from
/// not among them - turns it inside out; a body of several shells is not shelled whole; otherwise the refusal stands.
fn shell_refusal(ocx: &OpCx<'_>, source: &Shape, ask: &ShellAsk, refused: Refused) -> Refused {
    let step = "shell/diagnosis";
    let thickness = ask.thickness;
    // the wall each way it goes, signed below nought inward: a centred wall goes half its thickness either way
    let walls: Vec<Length> = match ask.side {
        ShellSide::Inward => vec![Length::mm(-thickness.mm)],
        ShellSide::Outward => vec![thickness],
        ShellSide::Centred => vec![Length::mm(-0.5 * thickness.mm), Length::mm(0.5 * thickness.mm)],
    };
    for wall in walls {
        if let Ok(Some(round)) = bridge::min_round(ocx.cx, source, wall)
            && wall.mm.abs() > round.mm + tol::SAME_POINT.mm
        {
            // the wall said is the one that went too far: half the thickness for a centred wall
            let thickness = Length::mm(wall.mm.abs());
            return Refused::of(RefusalReason::ShellThicknessOverRound { thickness, round }, step);
        }
    }
    if let Ok(kind) = bridge::kind(ocx.cx, source)
        && kind.shells > 1
    {
        return Refused::of(RefusalReason::ShellOfMultiShellBody { shells: kind.shells }, step);
    }
    refused
}

/// The refusal of a wall the kernel handed back as no wall - a sheet, or a body hollowed of nothing - at `step`.
fn no_wall(step: &'static str) -> Refused {
    Refused::of(RefusalReason::ShellNotBuilt { stage: ShellStage::Wall, cause: OffsetCause::Unsaid }, step)
}

/// A body walled by a shell: the body asked of, and the walled body made of it.
#[derive(Clone, Copy)]
struct Walled<'s> {
    /// The body asked of.
    source: &'s Shape,
    /// The walled body made.
    made: &'s Shape,
}

/// THE ROUND WALL A SHELL TURNS INSIDE OUT: the smallest radius of a round face kept closed whose wall the offset
/// carries past its axis - a shaft for an inward wall, a bore for an outward one, either for a centred wall at half the
/// thickness - told by the wall `made`: OCCT builds such a wall without a word, a shell of 6 inward of a cylinder of
/// radius 5 came back sound with a bore of radius 1 on the cylinder's axis where its inner wall turned through it, 12.6
/// mm^3 taken out of 785. A round of an edge the wall swallows leaves no bore on its axis - its wall meets sharp behind
/// it - and is no fault, the wall reaching its axis exactly too: a block with an upright edge rounded R2 walled 2
/// inward stands with a sharp inner corner there, as walled 1 and 3. A shaft walled exactly to its axis is judged by
/// the body built (its soundness, the volume it hollowed).
fn round_turned_over(ocx: &OpCx<'_>, walled: Walled<'_>, ask: &ShellAsk) -> Result<Option<Length>, Refused> {
    let Walled { source, made } = walled;
    let mut smallest: Option<Length> = None;
    for face in bridge::faces(ocx.cx, source)? {
        let Some(name) = face.label.name() else { continue };
        if face.kind != SurfaceKind::Cylinder || ask.open.contains(&name) {
            continue;
        }
        let FaceAxis::Axis { axis } = bridge::face_axis(ocx.cx, source, name)? else { continue };
        let out = face.at - axis.nearest(face.at);
        let radius = out.length();
        let reach = match (ask.side, out.dot(face.normal.get()) > 0.0) {
            (ShellSide::Inward, true) | (ShellSide::Outward, false) => ask.thickness.mm,
            (ShellSide::Centred, _) => 0.5 * ask.thickness.mm,
            (ShellSide::Inward, false) | (ShellSide::Outward, true) => continue,
        };
        let turned = reach - radius;
        if turned <= tol::SAME_POINT.mm || smallest.is_some_and(|r| radius >= r.mm) {
            continue;
        }
        if bore_on(ocx, made, BoreAt { axis, radius: Length::mm(turned), round: name })? {
            smallest = Some(Length::mm(radius));
        }
    }
    Ok(smallest)
}

/// Where a bore a wall turned inside out would stand: about the axis of the round face `round`, of `radius`.
#[derive(Clone, Copy)]
struct BoreAt {
    axis: qymcad_math::AxisLine,
    radius: Length,
    round: qymcad_kernel_port::NameId,
}

/// Whether `made` holds a round face of radius `radius` about the line `axis`: the bore a wall turned inside out
/// leaves, unnamed as the kernel made it (measured: the bore of radius 1 in a shaft of 5 walled 6 inward carried no
/// name), so told by its place - its middle `radius` off the line, its normal there along the line from the axis. The
/// round face itself, kept in the wall, is no bore: a wall of 2 over a rounding R1 turns it through exactly its own
/// radius, and the rounding left on the outside of the wall stands where the bore would.
fn bore_on(ocx: &OpCx<'_>, made: &Shape, at: BoreAt) -> Result<bool, Refused> {
    let BoreAt { axis, radius, round } = at;
    for face in bridge::faces(ocx.cx, made)? {
        if face.kind != SurfaceKind::Cylinder || face.label.name() == Some(round) {
            continue;
        }
        let out = face.at - axis.nearest(face.at);
        let off = (out.length() - radius.mm).abs() <= tol::SAME_POINT.mm;
        let radial = out.cross(face.normal.get()).length() <= tol::PARALLEL.sin() * out.length().max(1.0);
        let square = face.normal.get().dot(axis.direction.get()).abs() <= tol::PARALLEL.sin();
        if off && radial && square {
            return Ok(true);
        }
    }
    Ok(false)
}

/// A SHELL: the faces opened, walls of the thickness left, each inner wall named after the face it is the image of.
/// An inward shell that hollowed nothing is no shell (measured on a 30 x 18 x 12 box: at a thickness of 12 the kernel
/// returned the blank itself, and the node stood green), and is said as a shell refusal, not as the intent's.
pub(super) fn shell(ocx: &mut OpCx<'_>, ask: &ShellAsk) -> Result<Made, Refused> {
    let source = ocx.source()?;
    // a sheet has no inside to hollow: said for what it is before its faces are looked up, as a blend says it
    if bridge::kind(ocx.cx, source)?.body != BodyKindOf::Solid {
        return Err(Refused::of(RefusalReason::NeedsSolid, "shell/solid"));
    }
    let walls = ShellWalls { thickness: ask.thickness, side: ask.side, open: &ask.open, reach: ask.reach };
    let shape = on_faces(ocx.cx, source, &ask.open, || bridge::shell(ocx.cx, source, walls))
        .map_err(|refused| shell_refusal(ocx, source, ask, refused))?;
    // a wall is a solid: the offset of a block read from a file, its holed face opened and walls of 4.5 asked, came
    // back as faces with no inside, and a body made solid by every earlier node landed as a sheet
    if bridge::kind(ocx.cx, &shape)?.body != BodyKindOf::Solid {
        let wall = no_wall("shell/solid");
        return Err(shell_refusal(ocx, source, ask, wall));
    }
    if let Some(round) = round_turned_over(ocx, Walled { source, made: &shape }, ask)? {
        let step = "shell/round";
        return Err(Refused::of(RefusalReason::ShellThicknessOverRound { thickness: ask.thickness, round }, step));
    }
    if ask.side == ShellSide::Inward {
        let before = bridge::volume(ocx.cx, source, Precision::Exact)?;
        let after = bridge::volume(ocx.cx, &shape, Precision::Exact)?;
        if before.mm3 > tol::VOLUME_FLOOR.mm3 && after.mm3 >= before.mm3 - tol::VOLUME_FLOOR.mm3 {
            let wall = no_wall("shell/hollow");
            return Err(shell_refusal(ocx, source, ask, wall));
        }
    }
    Ok(Made::plain(shape))
}

/// A THICKENING: a face made a plate, joined into the part it was taken from when asked, so the part stays one body.
/// A plate grown into the body adds nothing and is refused by the intent (#301).
pub(super) fn thicken(ocx: &mut OpCx<'_>, ask: &ThickenAsk) -> Result<Made, Refused> {
    let source = ocx.source()?;
    let join = match ask.join {
        PlateJoin::Apart => None,
        PlateJoin::Into { body } => Some(ocx.held(body, InputBody::Join)?),
    };
    let plate = Plate { face: ask.face, thickness: ask.thickness, join };
    let shape = on_faces(ocx.cx, source, &[ask.face], || bridge::thicken(ocx.cx, source, plate))?;
    Ok(Made::plain(shape))
}
