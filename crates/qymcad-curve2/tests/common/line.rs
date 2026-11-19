//! The line from one point to another written short, for the probes that draw lines.

/// The line from one point to another.
macro_rules! line {
    ($from:expr => $to:expr) => {
        Curve::Line(Segment2 { from: $from, to: $to })
    };
}
