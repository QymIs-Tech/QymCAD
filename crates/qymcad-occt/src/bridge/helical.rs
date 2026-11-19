//! A helical groove or rib cut from or united with a body: threads and augers. Wraps the entry of `helical.cpp`.

#![expect(unsafe_code, reason = "the helical entry of `crate::ffi`, called with a request that lives for the call")]

use qymcad_kernel_port::{Hand, HelicalAsk, HelixKind};

use crate::ffi::{Code, QymHand, QymHelicalAsk, QymHelixKind, QymHelixPitch, QymHelixRun, qym_build_helical};

use super::handles::shape_out;
use super::status::Refused;
use super::{Context, Shape, WireStore, axis_record};

/// The helix `ask` asks of `source`: edge `e` of the profile, start `s` labels its faces `ThreadGroove`.
pub(crate) fn helical(cx: &Context, source: &Shape, ask: &HelicalAsk) -> Result<Shape, Refused> {
    let profile = WireStore::of(&ask.profile);
    let record = QymHelicalAsk {
        source: source.ptr(),
        axis: axis_record(ask.axis),
        radius: ask.radius.mm,
        profile: profile.record(),
        pitch: QymHelixPitch {
            lead: ask.pitch.lead.mm,
            starts: ask.pitch.starts,
            hand: Code::of(match ask.pitch.hand {
                Hand::Right => QymHand::Right,
                Hand::Left => QymHand::Left,
            }),
        },
        run: QymHelixRun { length: ask.run.length.mm, lead_in: ask.run.lead_in.mm, lead_out: ask.run.lead_out.mm },
        kind: Code::of(match ask.kind {
            HelixKind::Groove => QymHelixKind::Groove,
            HelixKind::Rib => QymHelixKind::Rib,
        }),
        crest_relief: ask.crest_relief.mm,
    };
    shape_out("helical/build", |out| {
        // SAFETY: the request, the store its profile points into and the shape it names live for the call; `out`
        // points at a local the entry writes once.
        unsafe { qym_build_helical(cx.record(), &raw const record, out) }
    })
}
