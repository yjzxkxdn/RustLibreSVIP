//! Port of `libresvip.plugins.ppsf.portamento`.
//!
//! Piapro Studio stores the glide into a note as a type code plus an offset and
//! a length in ticks; the type selects the interpolation the engine uses between
//! the previous note's pitch and this note's pitch.

/// `PORTAMENTO_LINEAR`.
pub const PORTAMENTO_LINEAR: i64 = 0;
/// `PORTAMENTO_CUBIC`.
pub const PORTAMENTO_CUBIC: i64 = 1;
#[allow(dead_code)]
/// `PORTAMENTO_TRANSIENT`.
pub const PORTAMENTO_TRANSIENT: i64 = 2;
/// `PORTAMENTO_SINE`.
pub const PORTAMENTO_SINE: i64 = 3;
#[allow(dead_code)]
/// `PORTAMENTO_FREE`.
pub const PORTAMENTO_FREE: i64 = 4;
#[allow(dead_code)]
/// `PORTAMENTO_DEFAULT`.
pub const PORTAMENTO_DEFAULT: i64 = 5;
#[allow(dead_code)]
/// `PORTAMENTO_CUBIC_ORNAMENT_2A`.
pub const PORTAMENTO_CUBIC_ORNAMENT_2A: i64 = 6;
#[allow(dead_code)]
/// `PORTAMENTO_CUBIC_ORNAMENT_2B`.
pub const PORTAMENTO_CUBIC_ORNAMENT_2B: i64 = 7;

/// The type LibreSVIP writes into its own projects.
pub const EMITTED_PORTAMENTO_TYPE: i64 = PORTAMENTO_CUBIC;

/// `glide_interpolation` — the base-pitch interpolation of a portamento type.
///
/// Only the shape matters here, so the result is an [`Interpolation`] the curve
/// code can apply directly.
pub fn glide_interpolation(portamento_type: i64) -> crate::svp::math_utils::Interpolation {
    use crate::svp::math_utils::Interpolation;
    match portamento_type {
        PORTAMENTO_LINEAR => Interpolation::Linear,
        PORTAMENTO_SINE => Interpolation::Cosine,
        _ => Interpolation::QuadraticEaseInOut,
    }
}

/// `portamento_span` — the `[start, end)` tick span of the glide into `pos`.
pub fn portamento_span(pos: i64, offset: i64, length: i64) -> (i64, i64) {
    (pos + offset, pos + offset + length)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn spans_follow_the_offset_and_length() {
        assert_eq!(portamento_span(1000, -120, 180), (880, 1060));
        assert_eq!(portamento_span(0, 0, 0), (0, 0));
    }

    #[test]
    fn only_linear_and_sine_deviate_from_the_default() {
        assert!(matches!(
            glide_interpolation(PORTAMENTO_LINEAR),
            crate::svp::math_utils::Interpolation::Linear
        ));
        assert!(matches!(
            glide_interpolation(PORTAMENTO_SINE),
            crate::svp::math_utils::Interpolation::Cosine
        ));
        for other in [
            PORTAMENTO_CUBIC,
            PORTAMENTO_TRANSIENT,
            PORTAMENTO_FREE,
            PORTAMENTO_DEFAULT,
            PORTAMENTO_CUBIC_ORNAMENT_2A,
            PORTAMENTO_CUBIC_ORNAMENT_2B,
            99,
        ] {
            assert!(matches!(
                glide_interpolation(other),
                crate::svp::math_utils::Interpolation::QuadraticEaseInOut
            ));
        }
    }
}
