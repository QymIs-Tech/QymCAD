//! Every built-in scheme keeps the program readable: each mark against the surface it lies on, bodies as objects, the
//! interface against itself. The checks walk every role of every built-in scheme, not a remembered handful.

use qymcad_math::Rgb;
use qymcad_scheme::{
    Brightness, Hsl, InterfacePaint, Lift, Lighting, Palette, Role, RoleGroup, brighten, builtin, dark, light, lit,
    luminance, tint, toward_light,
};
use qymcad_value::{CellSide, grid_cell};

/// The colours parts get by default, in order: steel, brass, green, lilac, olive, light blue, terracotta, grey.
const PART_COLOURS: &[Rgb] = &[
    Rgb { r: 150, g: 170, b: 190 },
    Rgb { r: 200, g: 160, b: 110 },
    Rgb { r: 140, g: 180, b: 150 },
    Rgb { r: 180, g: 150, b: 175 },
    Rgb { r: 170, g: 175, b: 120 },
    Rgb { r: 130, g: 165, b: 195 },
    Rgb { r: 195, g: 145, b: 135 },
    Rgb { r: 160, g: 160, b: 170 },
];

fn title(palette: &Palette) -> &str {
    palette.id()
}

/// A translucent colour laid over a ground.
struct Layer {
    colour: Rgb,
    ground: Rgb,
    alpha: u8,
}

/// What the screen shows of a layer.
fn blend(layer: &Layer) -> Rgb {
    let Layer { colour, ground, alpha } = *layer;
    let k = f64::from(alpha) / 255.0;
    let mix = |over: u8, under: u8| {
        let value = (f64::from(over) * k + f64::from(under) * (1.0 - k)).round();
        u8::try_from(grid_cell(value, CellSide::UNIT).unwrap()).unwrap()
    };
    Rgb { r: mix(colour.r, ground.r), g: mix(colour.g, ground.g), b: mix(colour.b, ground.b) }
}

/// A role and the colour it must have.
struct Expect {
    role: Role,
    colour: Rgb,
}

/// A mark and the surface it lies on.
struct OnGround {
    mark: Role,
    ground: Role,
}

/// A mark, its surface, and the luminance difference it needs there.
struct Contrast {
    mark: Role,
    ground: Role,
    need: f32,
}

fn lift_of(palette: &Palette) -> Lift {
    palette.shading().body_lift
}

#[test]
fn the_dark_scheme_is_a_transcription() {
    let d = dark();
    assert_eq!(d.brightness(), Brightness::Dark);
    let rows = [
        Expect { role: Role::ViewportBg, colour: Rgb { r: 26, g: 26, b: 26 } },
        Expect { role: Role::ToolbarBg, colour: Rgb { r: 34, g: 40, b: 46 } },
        Expect { role: Role::SketchLine, colour: Rgb { r: 250, g: 230, b: 120 } },
        Expect { role: Role::Selected, colour: Rgb { r: 255, g: 170, b: 60 } },
        Expect { role: Role::Error, colour: Rgb { r: 255, g: 80, b: 70 } },
        Expect { role: Role::ConstraintOk, colour: Rgb { r: 46, g: 150, b: 74 } },
    ];
    for row in rows {
        assert_eq!(d.colour(row.role), row.colour, "{:?} changed in the dark scheme", row.role);
    }
}

#[test]
fn every_colour_is_legible_on_the_canvas() {
    // backgrounds, marks on their own backings, and surfaces read by shading are measured elsewhere
    let grounds = [
        Role::ViewportBg,
        Role::ToolbarBg,
        Role::PanelBg,
        Role::SplashBg,
        Role::ThumbnailBg,
        Role::Scrim,
        Role::GlyphText,
        Role::GlyphBacking,
        Role::PlateText,
        Role::ViewcubeFace,
        Role::ViewcubeEdge,
        Role::GhostTarget,
        Role::BodyFace,
        Role::BodyClash,
    ];
    let quiet =
        [Role::Grid, Role::GridMinor, Role::SketchAxisIdle, Role::PanelBorder, Role::DimHelperRing, Role::BodyGhost];
    for palette in builtin() {
        let canvas = luminance(palette.colour(Role::ViewportBg));
        for role in Role::ALL {
            if grounds.contains(role) || matches!(role.group(), RoleGroup::Ui | RoleGroup::Icons) {
                continue;
            }
            let diff = (luminance(palette.colour(*role)) - canvas).abs();
            let need = if quiet.contains(role) { 12.0 } else { 45.0 };
            assert!(diff >= need, "{}: {role:?} merges into the canvas ({diff:.0} < {need})", title(&palette));
        }
    }
}

#[test]
fn marks_are_legible_on_the_surface_they_lie_on() {
    let pairs = [
        OnGround { mark: Role::ViewcubeEdge, ground: Role::ViewcubeFace },
        OnGround { mark: Role::GlyphText, ground: Role::ConstraintOk },
        OnGround { mark: Role::GlyphText, ground: Role::Error },
        OnGround { mark: Role::PlateText, ground: Role::ViewcubeFace },
        OnGround { mark: Role::PlateText, ground: Role::Measure },
        OnGround { mark: Role::PlateText, ground: Role::CutLine },
        OnGround { mark: Role::TextStrong, ground: Role::PanelBg },
        OnGround { mark: Role::TextDim, ground: Role::PanelBg },
    ];
    for palette in builtin() {
        for pair in &pairs {
            let diff = (luminance(palette.colour(pair.mark)) - luminance(palette.colour(pair.ground))).abs();
            assert!(diff > 45.0, "{}: {:?} merges into {:?} ({diff:.0})", title(&palette), pair.mark, pair.ground);
        }
    }
}

#[test]
fn a_body_stays_a_readable_object_in_every_scheme() {
    for palette in builtin() {
        let canvas = luminance(palette.colour(Role::ViewportBg));
        let floor = palette.shading().floor_body;
        for colour in PART_COLOURS {
            let lifted = brighten(*colour, lift_of(&palette));
            let dim = luminance(tint(lifted, lit(Lighting { floor, turn: 0.0 })));
            let bright = luminance(tint(lifted, lit(Lighting { floor, turn: 1.0 })));
            assert!(bright - dim >= 30.0, "{}: the part {colour:?} is flat", title(&palette));
            assert!((bright - canvas).abs() >= 15.0, "{}: the lit face of {colour:?} is the canvas", title(&palette));
            match palette.brightness() {
                Brightness::Light => assert!(dim > 130.0, "{}: {colour:?} sinks into a silhouette", title(&palette)),
                Brightness::Dark => assert!(bright > canvas + 60.0, "{}: {colour:?} is not lighter", title(&palette)),
            }
        }
    }
}

#[test]
fn brightening_a_body_keeps_its_colour_instead_of_washing_it_out() {
    for palette in builtin() {
        for colour in PART_COLOURS {
            let out = brighten(*colour, lift_of(&palette));
            let before = Hsl::of(*colour);
            let after = Hsl::of(out);
            assert!(after.saturation >= before.saturation - 0.01, "{}: {colour:?} turned white", title(&palette));
            assert!(after.lightness >= before.lightness - 0.01, "{}: {colour:?} darkened", title(&palette));
            let turn = (before.hue - after.hue).abs().min(360.0 - (before.hue - after.hue).abs());
            assert!(turn < 6.0, "{}: the hue of {colour:?} drifted by {turn:.0} deg", title(&palette));
        }
    }
}

#[test]
fn the_dark_scheme_leaves_body_colours_untouched() {
    for colour in PART_COLOURS {
        assert_eq!(brighten(*colour, lift_of(&dark())), *colour);
    }
}

#[test]
fn the_dark_scheme_shades_exactly_as_the_painters_did() {
    let shading = dark().shading();
    for turn in [0.0f32, 0.25, 0.5, 0.75, 1.0] {
        assert!(
            (lit(Lighting { floor: shading.floor_body, turn }) - (0.4 + 0.6 * turn)).abs() < 1e-6,
            "bodies at {turn}"
        );
        assert!(
            (lit(Lighting { floor: shading.floor_mesh, turn }) - (45.0 + turn * 150.0) / 195.0).abs() < 1e-6,
            "mesh at {turn}"
        );
        assert!(
            (lit(Lighting { floor: shading.floor_viewcube, turn }) - (66.0 + turn * 169.0) / 235.0).abs() < 1e-6,
            "cube at {turn}"
        );
    }
    assert_eq!(tint(dark().colour(Role::BodyFace), 1.0), Rgb { r: 97, g: 195, b: 214 }, "full light changed it");
    assert_eq!(tint(dark().colour(Role::BodyFace), 0.5), Rgb { r: 48, g: 97, b: 107 }, "half light is not half");
}

#[test]
fn the_view_cube_is_not_a_grey_blob() {
    for palette in builtin() {
        let canvas = luminance(palette.colour(Role::ViewportBg));
        let floor = palette.shading().floor_viewcube;
        let face = palette.colour(Role::ViewcubeFace);
        let dim = luminance(tint(face, lit(Lighting { floor, turn: 0.0 })));
        let bright = luminance(tint(face, lit(Lighting { floor, turn: 1.0 })));
        assert!(bright - dim >= 25.0, "{}: the faces of the cube are one", title(&palette));
        if palette.brightness() == Brightness::Light {
            assert!(dim > canvas - 40.0, "{}: the cube is dark on a light canvas", title(&palette));
        }
    }
}

#[test]
fn a_ghost_fades_toward_the_canvas() {
    for palette in builtin() {
        let canvas = luminance(palette.colour(Role::ViewportBg));
        let target = luminance(palette.colour(Role::GhostTarget));
        let body = luminance(Rgb { r: 160, g: 160, b: 160 });
        assert!((target - canvas).abs() < (body - canvas).abs(), "{}: a ghost fades away", title(&palette));
    }
}

#[test]
fn every_glyph_is_legible_on_its_translucent_backing() {
    // the disc is drawn at this alpha by the joint and ground glyphs
    const DISC_ALPHA: u8 = 225;
    for palette in builtin() {
        let disc = blend(&Layer {
            colour: palette.colour(Role::GlyphBacking),
            ground: palette.colour(Role::ViewportBg),
            alpha: DISC_ALPHA,
        });
        for mark in [Role::Grounded, Role::Active, Role::JointHover, Role::JointIdle] {
            let diff = (luminance(palette.colour(mark)) - luminance(disc)).abs();
            assert!(diff > 60.0, "{}: {mark:?} merges into its disc ({diff:.0})", title(&palette));
        }
    }
}

#[test]
fn the_light_scheme_lightens_the_canvas_and_keeps_hues() {
    let d = dark();
    let l = light();
    assert!(luminance(l.colour(Role::ViewportBg)) > 200.0);
    assert!(luminance(l.colour(Role::ToolbarBg)) > 180.0);
    assert!(luminance(d.colour(Role::ViewportBg)) < 60.0);
    for role in [Role::SketchLine, Role::Error, Role::Ok, Role::Preview] {
        let before = Hsl::of(d.colour(role)).hue;
        let after = Hsl::of(l.colour(role)).hue;
        let turn = (before - after).abs().min(360.0 - (before - after).abs());
        assert!(turn < 12.0, "{role:?}: the hue turned by {turn:.0} deg");
    }
}

#[test]
fn the_light_rule_handles_a_colour_nobody_has_added_yet() {
    let canvas = luminance(light().colour(Role::ViewportBg));
    for colour in [
        Rgb { r: 255, g: 0, b: 255 },
        Rgb { r: 0, g: 255, b: 0 },
        Rgb { r: 255, g: 255, b: 0 },
        Rgb { r: 10, g: 10, b: 10 },
        Rgb { r: 250, g: 250, b: 250 },
        Rgb { r: 0, g: 128, b: 255 },
    ] {
        let out = toward_light(colour);
        assert!((luminance(out) - canvas).abs() > 45.0, "{colour:?} -> {out:?} merges into the light canvas");
    }
}

#[test]
fn greys_stay_grey_and_keep_their_order_on_a_light_canvas() {
    let greys = [20u8, 60, 135, 170, 230];
    let out: Vec<Rgb> = greys.iter().map(|g| toward_light(Rgb { r: *g, g: *g, b: *g })).collect();
    for colour in &out {
        let high = colour.r.max(colour.g).max(colour.b);
        let low = colour.r.min(colour.g).min(colour.b);
        assert!(high - low <= 2, "a grey became coloured: {colour:?}");
    }
    for pair in out.windows(2) {
        assert!(pair[0].r > pair[1].r, "the order of greys did not invert whole: {pair:?}");
    }
    assert!(out[0].r <= 190, "a near-black became a near-white");
    assert!(out[4].r <= 40, "a near-white did not become dark");
}

#[test]
fn the_interface_colours_are_legible_against_each_other() {
    let pairs = [
        Contrast { mark: Role::UiText, ground: Role::UiWindow, need: 60.0 },
        Contrast { mark: Role::UiTextDim, ground: Role::UiWindow, need: 40.0 },
        Contrast { mark: Role::UiText, ground: Role::UiField, need: 60.0 },
        Contrast { mark: Role::UiText, ground: Role::UiControl, need: 50.0 },
        Contrast { mark: Role::UiTextStrong, ground: Role::UiControlHover, need: 50.0 },
        Contrast { mark: Role::UiTextStrong, ground: Role::UiControlActive, need: 50.0 },
        Contrast { mark: Role::UiText, ground: Role::UiAccent, need: 40.0 },
        Contrast { mark: Role::UiControl, ground: Role::UiWindow, need: 8.0 },
        Contrast { mark: Role::UiOutline, ground: Role::UiWindow, need: 8.0 },
        Contrast { mark: Role::UiField, ground: Role::UiWindow, need: 4.0 },
    ];
    for palette in builtin() {
        for pair in &pairs {
            let diff = (luminance(palette.colour(pair.mark)) - luminance(palette.colour(pair.ground))).abs();
            assert!(
                diff >= pair.need,
                "{}: {:?} on {:?} ({diff:.0} < {})",
                title(&palette),
                pair.mark,
                pair.ground,
                pair.need
            );
        }
    }
}

#[test]
fn exactly_dracula_and_alucard_paint_the_interface() {
    let painting: Vec<String> = builtin()
        .into_iter()
        .filter(|palette| palette.interface() == InterfacePaint::Painted)
        .map(|palette| palette.id().to_owned())
        .collect();
    assert_eq!(painting, ["dracula", "alucard"]);
}
