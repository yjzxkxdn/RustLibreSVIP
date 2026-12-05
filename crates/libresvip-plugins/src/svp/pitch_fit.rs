//! Port of `libresvip.plugins.svp.pitch_fit`.
//!
//! Fits the whole piecewise-linear pitch curve — including its guard points —
//! with cubic segments while keeping every sample within five cents. The result
//! is what Synthesizer V 1.x reads as a `cubic` automation curve, so a legacy
//! project can carry the full-resolution pitch instead of the sampled one.

use std::collections::{HashMap, HashSet, VecDeque};

use super::cubic::cubic_segment;
use super::model::SVPoint;

/// Largest accepted deviation between the source polyline and the fit, in cents.
const TOLERANCE: f64 = 5.0;
/// How many points apart the initial knots are placed.
const SEED_STRIDE: usize = 64;

/// `fit_pitch_curve` — `None` when the points are not strictly increasing in
/// time or when the tolerance cannot be met.
pub fn fit_pitch_curve(points: &[SVPoint], protected: &HashSet<i64>) -> Option<Vec<SVPoint>> {
    if points.len() < 2 {
        return Some(points.to_vec());
    }
    if points
        .windows(2)
        .any(|pair| pair[0].offset >= pair[1].offset)
    {
        return None;
    }
    let xs: Vec<i64> = points.iter().map(|point| point.offset).collect();

    // Initial knots: both ends, every SEED_STRIDE-th point, and everything the
    // caller marked as protected.
    let mut selected: Vec<usize> = vec![0, points.len() - 1];
    selected.extend((0..points.len()).step_by(SEED_STRIDE));
    selected.extend(
        points
            .iter()
            .enumerate()
            .filter(|(_, point)| protected.contains(&point.offset))
            .map(|(index, _)| index),
    );
    selected.sort_unstable();
    selected.dedup();

    let mut values: HashMap<i64, f64> = HashMap::new();
    for index in &selected {
        values.insert(points[*index].offset, points[*index].value);
    }
    let mut following: HashMap<i64, i64> = HashMap::new();
    for pair in selected.windows(2) {
        following.insert(points[pair[0]].offset, points[pair[1]].offset);
    }
    let mut previous: HashMap<i64, i64> = HashMap::new();
    for (left, right) in &following {
        previous.insert(*right, *left);
    }
    let mut pending: VecDeque<i64> = following.keys().copied().collect();

    while let Some(left) = pending.pop_front() {
        let Some(&right) = following.get(&left) else {
            continue;
        };
        // The cubic segment needs the surrounding knots, so build a local
        // window: [previous, left, right, next].
        let mut local: Vec<(i64, f64)> = Vec::new();
        if let Some(&before) = previous.get(&left) {
            local.push((before, values[&before]));
        }
        let index = local.len();
        local.push((left, values[&left]));
        local.push((right, values[&right]));
        if let Some(&after) = following.get(&right) {
            local.push((after, values[&after]));
        }
        let (a, b, c, d) = cubic_segment(&local, index);
        let width = (right - left) as f64;
        let mut worst_error = TOLERANCE;
        let mut worst_x: Option<f64> = None;
        let start = xs.partition_point(|x| *x <= left).saturating_sub(1);
        let end = xs.partition_point(|x| *x <= right).min(points.len() - 1);
        for i in start..end {
            let p = points[i];
            let q = points[i + 1];
            let lo = left.max(p.offset);
            let hi = right.min(q.offset);
            if lo >= hi {
                continue;
            }
            let slope = (q.value - p.value) / (q.offset - p.offset) as f64;
            let mut candidates = vec![
                (lo - left) as f64 / width,
                (hi - left) as f64 / width,
            ];
            // The difference from each source line is cubic; check its
            // stationary points, using the product of the roots for the one
            // prone to cancellation.
            let aa = 3.0 * a;
            let bb = 2.0 * b;
            let cc = c - slope * width;
            if aa == 0.0 {
                if bb != 0.0 {
                    candidates.push(-cc / bb);
                }
            } else {
                let discriminant = bb * bb - 4.0 * aa * cc;
                if discriminant >= 0.0 {
                    let root = -(bb + discriminant.sqrt().copysign(bb)) / 2.0;
                    if root != 0.0 {
                        candidates.push(root / aa);
                        candidates.push(cc / root);
                    }
                }
            }
            for t in candidates {
                let x = left as f64 + t * width;
                if x >= lo as f64 && x <= hi as f64 {
                    let actual = p.value + slope * (x - p.offset as f64);
                    let error = (((a * t + b) * t + c) * t + d - actual).abs();
                    if error > worst_error {
                        worst_error = error;
                        worst_x = Some(x);
                    }
                }
            }
        }
        let Some(worst_x) = worst_x else {
            continue;
        };
        if right - left <= 1 {
            return None;
        }
        let x = worst_x.round().clamp(
            (left + 1) as f64,
            (right - 1) as f64,
        ) as i64;
        // Insert the source value at `x` as a new knot.
        let i = xs.partition_point(|value| *value <= x).saturating_sub(1);
        let i = i.min(points.len() - 2);
        let p = points[i];
        let q = points[i + 1];
        values.insert(
            x,
            p.value + (q.value - p.value) * (x - p.offset) as f64 / (q.offset - p.offset) as f64,
        );
        following.insert(left, x);
        previous.insert(x, left);
        following.insert(x, right);
        previous.insert(right, x);
        if let Some(&before) = previous.get(&left) {
            pending.push_back(before);
        }
        pending.push_back(left);
        pending.push_back(x);
        if following.contains_key(&right) {
            pending.push_back(right);
        }
    }

    let mut result: Vec<SVPoint> = Vec::new();
    let mut x = points[0].offset;
    loop {
        result.push(SVPoint::new(x, values[&x]));
        match following.get(&x) {
            Some(next) => x = *next,
            None => return Some(result),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn line(from: i64, to: i64, step: i64) -> Vec<SVPoint> {
        (from..=to)
            .step_by(step as usize)
            .map(|x| SVPoint::new(x, 60.0 + (x as f64) * 0.01))
            .collect()
    }

    /// A straight line is reproduced exactly, so the fit must succeed.
    #[test]
    fn a_straight_line_fits() {
        let points = line(0, 640, 4);
        let protected = HashSet::new();
        let fitted = fit_pitch_curve(&points, &protected).expect("fits");
        // Every knot of the fit lies on the line.
        for point in &fitted {
            let expected = 60.0 + point.offset as f64 * 0.01;
            assert!((point.value - expected).abs() < 1e-9, "{point:?}");
        }
        assert!(fitted.len() >= 2);
    }

    /// Points that are not strictly increasing in time cannot be fitted.
    #[test]
    fn duplicate_offsets_are_rejected() {
        let points = vec![SVPoint::new(0, 60.0), SVPoint::new(0, 61.0)];
        assert!(fit_pitch_curve(&points, &HashSet::new()).is_none());
    }

    /// A single point is returned unchanged.
    #[test]
    fn a_single_point_is_returned_as_is() {
        let points = vec![SVPoint::new(10, 60.0)];
        let fitted = fit_pitch_curve(&points, &HashSet::new()).expect("passes through");
        assert_eq!(fitted.len(), 1);
    }

    /// Protected offsets must survive as knots.
    #[test]
    fn protected_offsets_are_kept() {
        let points = line(0, 640, 4);
        let mut protected = HashSet::new();
        protected.insert(points[10].offset);
        let fitted = fit_pitch_curve(&points, &protected).expect("fits");
        assert!(
            fitted.iter().any(|point| point.offset == points[10].offset),
            "protected offset {} missing from the fit",
            points[10].offset
        );
    }
}
