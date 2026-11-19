//! The basis functions of a B-spline at one parameter, the one evaluation the point, the derivatives and the fits of
//! [`super::BSpline`] are built on: those of [`qymcad_math::basis`], which the fitted surfaces read too.

pub(super) use qymcad_math::basis::{SpanAt, functions};
