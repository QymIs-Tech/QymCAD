//! A PREVIEW IS DRAWN IN THE SCHEME IN HAND AND IS SEEN: every colour of a tool's preview is read from the scheme the
//! drawing is done in, stands apart from the background of the 3D view, and the two states of a corner (the one a
//! further pick still moves, the one remembered) are told apart by that scheme.
//!
//! Reported behaviour: with the corner tool, holding Shift and naming a second corner, the lines of the preview were
//! not drawn at all: the colours were kept in the tool and left at a transparent default.
//!
//! A colour here is an `Rgb` with no alpha, so "transparent" cannot be said; "not seen" is a colour too near the
//! background. Every role x every built-in scheme is a row; the faults are gathered and reported together.

use qymcad_math::Rgb;
use qymcad_raster::{OverlayRole, role_colour};
use qymcad_scheme::{Palette, Role, builtin, dark, light};

/// A preview role of the display list and the role of the scheme that paints it.
struct PreviewRow {
    shown: OverlayRole,
    own: Role,
}

const PREVIEWS: &[PreviewRow] = &[
    PreviewRow { shown: OverlayRole::Preview, own: Role::Preview },
    PreviewRow { shown: OverlayRole::PreviewPrimitive, own: Role::PreviewPrim },
    PreviewRow { shown: OverlayRole::PreviewPattern, own: Role::PreviewArray },
    PreviewRow { shown: OverlayRole::PreviewAxis, own: Role::PreviewAxis },
    PreviewRow { shown: OverlayRole::PreviewHelper, own: Role::PreviewDatum },
    PreviewRow { shown: OverlayRole::CornerUnderPointer, own: Role::PreviewCornerNew },
    PreviewRow { shown: OverlayRole::CornerInSet, own: Role::PreviewCornerFixed },
    PreviewRow { shown: OverlayRole::Measure, own: Role::Measure },
    PreviewRow { shown: OverlayRole::CutLine, own: Role::CutLine },
];

/// A preview is seen when its farthest channel stands at least this far from the background of the view. In the dark
/// scheme every preview stands 194 to 229 from its background (26, 26, 26) so; 40 is a step a person still tells from
/// the ground.
const SEEN_APART: u8 = 40;

/// A colour no built-in scheme gives.
const PROBE: Rgb = Rgb { r: 1, g: 2, b: 3 };

/// A colour drawn over a background.
struct Over {
    drawn: Rgb,
    background: Rgb,
}

/// The largest step between the drawn colour and its background in one channel.
fn apart(over: &Over) -> u8 {
    let Over { drawn, background } = over;
    drawn.r.abs_diff(background.r).max(drawn.g.abs_diff(background.g)).max(drawn.b.abs_diff(background.b))
}

#[test]
fn every_preview_colour_of_every_scheme_is_the_schemes_own_and_stands_apart_from_the_view() {
    let mut wrong = Vec::new();
    for scheme in builtin() {
        let background = scheme.colour(Role::ViewportBg);
        for row in PREVIEWS {
            let drawn = role_colour(row.shown, &scheme);
            if drawn != scheme.colour(row.own) {
                wrong.push(format!("{}: {:?} is not drawn in the scheme's {:?}", scheme.id(), row.shown, row.own));
            }
            if apart(&Over { drawn, background }) < SEEN_APART {
                wrong.push(format!(
                    "{}: {:?} {drawn:?} stands within {SEEN_APART} of the background {background:?}",
                    scheme.id(),
                    row.shown
                ));
            }
        }
        let new = role_colour(OverlayRole::CornerUnderPointer, &scheme);
        let fixed = role_colour(OverlayRole::CornerInSet, &scheme);
        if new == fixed {
            let id = scheme.id();
            wrong.push(format!("{id}: a corner still moved and one remembered are drawn in one colour {new:?}"));
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

/// A SCHEME PUT DOWN AND TAKEN UP AGAIN CHANGES THE PREVIEW WITH IT: the colour is read where the drawing is done, not
/// remembered from the moment the tool was taken.
#[test]
fn another_scheme_draws_the_preview_in_its_own_colours() {
    let corner = OverlayRole::CornerUnderPointer;
    assert_ne!(
        role_colour(corner, &dark()),
        role_colour(corner, &light()),
        "the preview of a corner is drawn in the colour of the scheme the tool was taken in"
    );
    let mut wrong = Vec::new();
    for row in PREVIEWS {
        let mut own: Palette = dark().copy(&[], "probe").expect("a copy of the dark scheme");
        own.set_colour(row.own, PROBE).expect("an own scheme takes a colour");
        if role_colour(row.shown, &own) != PROBE {
            wrong.push(format!("{:?} does not follow {:?} changed in the scheme in hand", row.shown, row.own));
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}
