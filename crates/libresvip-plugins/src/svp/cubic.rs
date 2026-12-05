//! Port of `libresvip.plugins.svp.cubic`.
//!
//! Synthesizer V automation curves are cubic Hermite segments whose end tangents
//! are taken from the neighbouring points, with each endpoint extended by a
//! constant knot exactly one blick away when there is no neighbour.

/// `cubic_segment` — the coefficients `(a, b, c, d)` of the segment starting at
/// `points[i]`, in normalised segment time. Positions are blicks.
pub fn cubic_segment(points: &[(i64, f64)], i: usize) -> (f64, f64, f64, f64) {
    let (x0, y0) = points[i];
    let (x1, y1) = points[i + 1];
    // SynthV extends each endpoint with a constant knot exactly one blick away.
    let (prev_x, prev_y) = if i > 0 {
        points[i - 1]
    } else {
        (x0 - 1, y0)
    };
    let (next_x, next_y) = if i + 2 < points.len() {
        points[i + 2]
    } else {
        (x1 + 1, y1)
    };
    let width = (x1 - x0) as f64;
    let m0 = (y1 - prev_y) * width / (x1 - prev_x) as f64;
    let m1 = (next_y - y0) * width / (next_x - x0) as f64;
    let delta = y1 - y0;
    (m0 + m1 - 2.0 * delta, 3.0 * delta - 2.0 * m0 - m1, m0, y0)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The endpoint knots are *constant* extensions, so even collinear points do
    /// not produce a straight ramp: the tangents are secants towards a knot one
    /// blick away, which flattens the ends slightly.
    #[test]
    fn collinear_points_are_flattened_at_the_ends() {
        let points = [(0i64, 60.0f64), (10, 61.0), (20, 62.0)];
        let (a, b, c, d) = cubic_segment(&points, 0);
        assert!((d - 60.0).abs() < 1e-12);
        assert!((a + b + c + d - 61.0).abs() < 1e-12);
        // m0 = 10/11, m1 = 1 => a = m0 + m1 - 2 (negative), c = m0.
        assert!((c - 10.0 / 11.0).abs() < 1e-12);
        assert!((a - (10.0 / 11.0 + 1.0 - 2.0)).abs() < 1e-12);
    }

    /// At the segment ends the polynomial reproduces the sample values, and the
    /// endpoint knot only influences the tangents.
    #[test]
    fn the_segment_interpolates_its_endpoints() {
        let points = [(0i64, 60.0f64), (10, 62.0), (20, 60.0)];
        let (a, b, c, d) = cubic_segment(&points, 0);
        assert!((d - 60.0).abs() < 1e-12);
        assert!((a + b + c + d - 62.0).abs() < 1e-12);
        let (a1, b1, c1, d1) = cubic_segment(&points, 1);
        assert!((d1 - 62.0).abs() < 1e-12);
        assert!((a1 + b1 + c1 + d1 - 60.0).abs() < 1e-12);
    }

    /// A single-point edge case must not divide by zero: the extended knots sit
    /// one blick away, so the tangents stay finite.
    #[test]
    fn two_points_have_finite_coefficients() {
        let points = [(0i64, 60.0f64), (4, 61.0)];
        let (a, b, c, d) = cubic_segment(&points, 0);
        assert!(a.is_finite() && b.is_finite() && c.is_finite() && d.is_finite());
    }
}
