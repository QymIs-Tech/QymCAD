//! THE SPINNER OF DOTS, as the released program drew it by hand over a rebuilding view: eight dots round a circle, a
//! brightness running round them twice a second.

/// The dots of the spinner.
const DOTS: u32 = 8;
/// The dimmest a dot goes, out of 255.
const DIMMEST: f64 = 40.0;
/// How much brighter than the dimmest the brightest dot is, out of 255.
const BRIGHTER: f64 = 215.0;

/// The circle the dots of a spinner stand on and the size of a dot, points.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Ring {
    /// The radius the dots stand on.
    pub radius: f32,
    /// The radius of a dot.
    pub dot: f32,
}

/// The spinner over a view rebuilt quietly, as released: dots of 3 on a circle of 16.
pub const QUIET_RING: Ring = Ring { radius: 16.0, dot: 3.0 };

/// The spinner on the card of a loud rebuild, as released: dots of 2.6 on a circle of 13.
pub const CARD_RING: Ring = Ring { radius: 13.0, dot: 2.6 };

/// THE SPINNER painted by `painter` about `centre` on `ring`; the window is kept drawing while it shows.
pub fn spinner_at(painter: &egui::Painter, centre: egui::Pos2, ring: Ring) {
    let ctx = painter.ctx();
    let time = ctx.input(|input| input.time);
    let colour = ctx.global_style().visuals.strong_text_color();
    for dot in 0..DOTS {
        let share = f64::from(dot) / f64::from(DOTS);
        let angle = std::f64::consts::TAU * share;
        let phase = (time * 2.0 - share).rem_euclid(1.0);
        let alpha = DIMMEST + BRIGHTER * (1.0 - phase);
        let at = centre + egui::vec2(qymcad_math::single(angle.cos()), qymcad_math::single(angle.sin())) * ring.radius;
        let tint = colour.gamma_multiply(qymcad_math::single(alpha / 255.0));
        painter.circle_filled(at, ring.dot, tint);
    }
    ctx.request_repaint();
}
