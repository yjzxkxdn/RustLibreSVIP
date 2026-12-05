//! Port of `libresvip.model.synthv_pitch` —the pitch simulator used by the
//! SynthV Studio plugin.

use std::cell::Cell;

use libresvip_core::core::time_sync::TimeSynchronizer;

use crate::acep::music_math::HermiteInterpolator;

use crate::svp::math_utils::{
    bisect_left_f64, bisect_right, bisect_right_f64, py_round, RangeInterval,
};

const MAX_BREAK: f64 = 0.01;
const PORTAMENTO_HALFWIDTH_RATIO: f64 = 0.3;
const HALFWIDTH_FLOOR_SECS: f64 = 1.0 / 256.0;
const SIGMOID_EDGE_RESIDUAL_CENTS: f64 = 1.0;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct NoteStruct {
    pub key: i64,
    pub start: f64,
    pub end: f64,
    pub portamento_offset: f64,
    pub portamento_left: f64,
    pub portamento_right: f64,
    pub depth_left: f64,
    pub depth_right: f64,
    pub vibrato_start: f64,
    pub vibrato_left: f64,
    pub vibrato_right: f64,
    pub vibrato_depth: f64,
    pub vibrato_frequency: f64,
    pub vibrato_phase: f64,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct PitchControlPoint {
    pub offset: i64,
    pub value: f64,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct PitchControl {
    pub pos: i64,
    pub pitch: f64,
    pub type_name: String,
    pub points: Vec<PitchControlPoint>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct PitchControlCurve {
    pub ticks: Vec<i64>,
    pub values: Vec<f64>,
}

impl PitchControlCurve {
    pub fn value_at_ticks(&self, ticks: i64) -> Option<f64> {
        let index = bisect_right(&self.ticks, &ticks).checked_sub(1)?;
        let current_tick = self.ticks[index];
        let current_value = self.values[index];
        if current_tick == ticks {
            return Some(current_value);
        }
        let next_index = index + 1;
        if next_index >= self.ticks.len() {
            return None;
        }
        let next_tick = self.ticks[next_index];
        if ticks > next_tick {
            return None;
        }
        let next_value = self.values[next_index];
        Some(
            current_value
                + (next_value - current_value) * (ticks - current_tick) as f64
                    / (next_tick - current_tick) as f64,
        )
    }

    pub fn domain(&self) -> RangeInterval {
        if self.ticks.is_empty() {
            return RangeInterval::new();
        }
        RangeInterval::from_pairs([(
            self.ticks[0],
            *self.ticks.last().unwrap_or(&self.ticks[0]),
        )])
    }
}

/// `PitchControlAnchorCurve` — drawn single points, joined by a Hermite spline
/// whose tangents come from 2.9.3's `HermiteInterpolator` (TuneLab's algorithm)
/// instead of the previous time-dependent "smart anchor" blend.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct PitchControlAnchorCurve {
    pub ticks: Vec<i64>,
    pub values: Vec<f64>,
    slopes: Vec<f64>,
}

impl PitchControlAnchorCurve {
    pub fn new(ticks: Vec<i64>, values: Vec<f64>) -> Self {
        let points: Vec<(f64, f64)> = ticks
            .iter()
            .zip(values.iter())
            .map(|(tick, value)| (*tick as f64, *value))
            .collect();
        let interpolator = HermiteInterpolator::new(points);
        let slopes = (0..ticks.len())
            .map(|index| interpolator.slope_at(index))
            .collect();
        Self {
            ticks,
            values,
            slopes,
        }
    }

    /// `_interpolate`: linear with exactly two points, Hermite otherwise.
    fn interpolate(&self, index: usize, ticks: i64) -> f64 {
        let span = (self.ticks[index + 1] - self.ticks[index]) as f64;
        if self.ticks.len() == 2 {
            let t = (ticks - self.ticks[index]) as f64 / span;
            return self.values[index] + (self.values[index + 1] - self.values[index]) * t;
        }
        let t = (ticks - self.ticks[index]) as f64 / span;
        hermite_interpolate(
            t,
            self.values[index],
            self.values[index + 1],
            self.slopes[index] * span,
            self.slopes[index + 1] * span,
        )
    }

    pub fn value_at_ticks(&self, ticks: i64) -> Option<f64> {
        let index = bisect_right(&self.ticks, &ticks).checked_sub(1)?;
        if self.ticks[index] == ticks {
            return Some(self.values[index]);
        }
        let next_index = index + 1;
        if next_index >= self.ticks.len() {
            return None;
        }
        if ticks > self.ticks[next_index] {
            return None;
        }
        Some(self.interpolate(index, ticks))
    }

    pub fn domain(&self) -> RangeInterval {
        if self.ticks.is_empty() {
            return RangeInterval::new();
        }
        RangeInterval::from_pairs([(
            self.ticks[0],
            *self.ticks.last().unwrap_or(&self.ticks[0]),
        )])
    }
}

fn hermite_interpolate(t: f64, p0: f64, p1: f64, m0: f64, m1: f64) -> f64 {
    let t2 = t * t;
    let t3 = t2 * t;
    (2.0 * t3 - 3.0 * t2 + 1.0) * p0
        + (-2.0 * t3 + 3.0 * t2) * p1
        + (t3 - 2.0 * t2 + t) * m0
        + (t3 - t2) * m1
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct PitchControlIntervalMap {
    pub curves: Vec<PitchControlCurve>,
    domain: RangeInterval,
}

impl PitchControlIntervalMap {
    /// Sort the curves by their first tick (the reference does this for the
    /// anchor maps so the reverse lookup sees the nearest section).
    pub fn sort_curves(&mut self) {
        self.curves
            .sort_by_key(|curve| curve.ticks.first().copied().unwrap_or(i64::MAX));
    }

    pub fn append_curve(&mut self, curve: PitchControlCurve) {
        if curve.ticks.is_empty() {
            return;
        }
        let curve_domain = curve.domain();
        self.domain.union_with(&curve_domain);
        self.curves.push(curve);
    }

    pub fn get(&self, ticks: i64) -> Option<f64> {
        for curve in self.curves.iter().rev() {
            if let (Some(start), Some(end)) = (curve.ticks.first(), curve.ticks.last()) {
                if *start <= ticks && ticks <= *end {
                    if let Some(value) = curve.value_at_ticks(ticks) {
                        return Some(value);
                    }
                }
            }
        }
        None
    }

    pub fn domain(&self) -> RangeInterval {
        self.domain.clone()
    }
}

/// A list of [`PitchControlAnchorCurve`]s with the same reverse lookup as
/// [`PitchControlIntervalMap`].
#[derive(Clone, Debug, Default, PartialEq)]
pub struct AnchorIntervalMap {
    pub curves: Vec<PitchControlAnchorCurve>,
    domain: RangeInterval,
}

impl AnchorIntervalMap {
    pub fn append_curve(&mut self, curve: PitchControlAnchorCurve) {
        if curve.ticks.is_empty() {
            return;
        }
        self.domain.union_with(&curve.domain());
        self.curves.push(curve);
    }

    /// Sort the curves by their first tick, like the reference does before the
    /// binary lookup.
    pub fn sort_curves(&mut self) {
        self.curves
            .sort_by_key(|curve| curve.ticks.first().copied().unwrap_or(i64::MAX));
    }

    pub fn get(&self, ticks: i64) -> Option<f64> {
        for curve in self.curves.iter().rev() {
            if let (Some(start), Some(end)) = (curve.ticks.first(), curve.ticks.last()) {
                if *start <= ticks && ticks <= *end {
                    if let Some(value) = curve.value_at_ticks(ticks) {
                        return Some(value);
                    }
                }
            }
        }
        None
    }

    pub fn domain(&self) -> RangeInterval {
        self.domain.clone()
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct PitchControlLayerGenerator {
    /// Drawn curves (`PitchControl.type == "curve"`), read first.
    pub interval_dict: PitchControlIntervalMap,
    /// Drawn single points grouped per note range, as an offset from the base
    /// pitch layer.
    pub anchor_offsets: AnchorIntervalMap,
    /// Drawn single points grouped per individual note, as an absolute pitch.
    pub anchor_absolute: AnchorIntervalMap,
}

impl PitchControlLayerGenerator {
    /// `PitchControlLayerGenerator.__post_init__`.
    ///
    /// `note_ranges` are the merged note spans (notes closer than 0.1 s are
    /// joined) and `individual_notes` the per-note spans; both are in ticks.
    pub fn new(
        pitch_controls: &[PitchControl],
        note_ranges: &[(i64, i64)],
        base_pitch_at_tick: &dyn Fn(i64) -> f64,
        individual_notes: &[(i64, i64)],
    ) -> Self {
        let mut result = Self::default();
        let mut anchors: Vec<(i64, f64)> = Vec::new();
        for pitch_control in pitch_controls {
            if pitch_control.type_name == "curve" && !pitch_control.points.is_empty() {
                let mut ticks: Vec<i64> = Vec::new();
                let mut values: Vec<f64> = Vec::new();
                for point in &pitch_control.points {
                    let point_ticks = point.offset + pitch_control.pos;
                    let point_value = (pitch_control.pitch + point.value) * 100.0;
                    if let Some(last) = ticks.last() {
                        if *last == point_ticks {
                            if let Some(value) = values.last_mut() {
                                *value = point_value;
                            }
                            continue;
                        }
                    }
                    ticks.push(point_ticks);
                    values.push(point_value);
                }
                result
                    .interval_dict
                    .append_curve(PitchControlCurve { ticks, values });
            } else if pitch_control.type_name == "point" {
                anchors.push((pitch_control.pos, pitch_control.pitch * 100.0));
            }
        }
        if anchors.is_empty() {
            return result;
        }
        // `dict(sorted(anchors))`: later duplicates win.
        anchors.sort_by_key(|(tick, _)| *tick);
        let mut values_by_tick: Vec<(i64, f64)> = Vec::new();
        for (tick, value) in anchors {
            match values_by_tick.last_mut() {
                Some((last_tick, last_value)) if *last_tick == tick => *last_value = value,
                _ => values_by_tick.push((tick, value)),
            }
        }
        let ticks: Vec<i64> = values_by_tick.iter().map(|(tick, _)| *tick).collect();
        let value_at = |tick: i64| -> f64 {
            let index = ticks.partition_point(|candidate| *candidate <= tick);
            values_by_tick[index.saturating_sub(1)].1
        };

        let mut assigned: std::collections::HashSet<i64> = std::collections::HashSet::new();
        for (index, (start, end)) in note_ranges.iter().enumerate() {
            let mut left_bound = start - 240;
            let mut right_bound = end + 240;
            if index > 0 {
                left_bound = left_bound.max((note_ranges[index - 1].1 + start).div_euclid(2) + 1);
            }
            if index + 1 < note_ranges.len() {
                right_bound = right_bound.min((end + note_ranges[index + 1].0).div_euclid(2));
            }
            let left = ticks.partition_point(|tick| *tick < left_bound);
            let right = ticks.partition_point(|tick| *tick <= right_bound);
            let mut section: Vec<i64> = ticks[left.min(ticks.len())..right.min(ticks.len())].to_vec();
            if section.is_empty() {
                continue;
            }
            assigned.extend(section.iter().copied());
            let mut values: Vec<f64> = section
                .iter()
                .map(|tick| value_at(*tick) - base_pitch_at_tick(*tick))
                .collect();
            if right < ticks.len() && section[section.len() - 1] < *end {
                section.push(*end);
                values.push(*values.last().unwrap_or(&0.0));
            }
            result.anchor_offsets.append_curve(PitchControlAnchorCurve::new(
                section, values,
            ));
        }
        for (tick, value) in &values_by_tick {
            if assigned.contains(tick) {
                continue;
            }
            result
                .anchor_offsets
                .append_curve(PitchControlAnchorCurve::new(
                    vec![*tick],
                    vec![*value - base_pitch_at_tick(*tick)],
                ));
        }
        for (start, end) in individual_notes {
            let left = ticks.partition_point(|tick| *tick < *start);
            let right = ticks.partition_point(|tick| *tick <= *end);
            let section: Vec<i64> = ticks[left.min(ticks.len())..right.min(ticks.len())].to_vec();
            if section.len() >= 2 {
                let values = section.iter().map(|tick| value_at(*tick)).collect();
                result
                    .anchor_absolute
                    .append_curve(PitchControlAnchorCurve::new(section, values));
            }
        }
        for pair in individual_notes.windows(2) {
            let ((start, end), (next_start, next_end)) = (pair[0], pair[1]);
            if end >= next_start {
                continue;
            }
            // Only notes inside one merged range may be bridged.
            if !note_ranges
                .iter()
                .any(|(range_start, range_end)| *range_start <= end && next_start <= *range_end)
            {
                continue;
            }
            let left = ticks.partition_point(|tick| *tick <= end);
            let right = ticks.partition_point(|tick| *tick < next_start);
            if left == 0 {
                continue;
            }
            let left = left - 1;
            if right < ticks.len()
                && right == left + 1
                && start <= ticks[left]
                && ticks[right] <= next_end
            {
                let section = vec![ticks[left], ticks[right]];
                let values = section.iter().map(|tick| value_at(*tick)).collect();
                result
                    .anchor_absolute
                    .append_curve(PitchControlAnchorCurve::new(section, values));
            }
        }
        result.anchor_offsets.sort_curves();
        result.anchor_absolute.sort_curves();
        result
    }

    pub fn domain(&self) -> RangeInterval {
        let mut result = self.interval_dict.domain();
        result.union_with(&self.anchor_offsets.domain());
        result.union_with(&self.anchor_absolute.domain());
        result
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct SigmoidNode {
    pub start: f64,
    pub end: f64,
    pub center: f64,
    pub key_left: i64,
    pub key_right: i64,
    h: f64,
    base: f64,
    k: f64,
}

impl SigmoidNode {
    pub fn new(
        center: f64,
        half_left: f64,
        half_right: f64,
        key_left: i64,
        key_right: i64,
    ) -> Self {
        let h = (key_right - key_left) as f64 * 100.0;
        let base = key_left as f64 * 100.0;
        let k = 3.0 / (half_left + half_right);
        let margin = ((h.abs() / SIGMOID_EDGE_RESIDUAL_CENTS - 1.0).max(1.0)).ln() / k;
        Self {
            start: center - margin,
            end: center + margin,
            center,
            key_left,
            key_right,
            h,
            base,
            k,
        }
    }

    pub fn value_at_secs(&self, secs: f64) -> f64 {
        let arg = self.k * (secs - self.center);
        if arg >= 10.0 {
            return self.base + self.h;
        }
        if arg <= -10.0 {
            return self.base;
        }
        self.base + self.h / (1.0 + (-arg).exp())
    }

    pub fn slope_at_secs(&self, secs: f64) -> f64 {
        let arg = self.k * (secs - self.center);
        if arg >= 10.0 || arg <= -10.0 {
            return 0.0;
        }
        let e = (-arg).exp();
        self.h * self.k * e / ((1.0 + e) * (1.0 + e))
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct BaseLayerGenerator {
    pub note_list: Vec<NoteStruct>,
    pub sigmoid_nodes: Vec<SigmoidNode>,
    starts: Vec<f64>,
    ends: Vec<f64>,
    note_starts: Vec<f64>,
    note_ends: Vec<f64>,
    last_note_index: Cell<Option<usize>>,
}

impl BaseLayerGenerator {
    pub fn new(note_list: &[NoteStruct]) -> Self {
        let mut result = Self {
            note_list: note_list.to_vec(),
            ..Default::default()
        };
        if note_list.is_empty() {
            return result;
        }
        for pair in note_list.windows(2) {
            let current_note = &pair[0];
            let next_note = &pair[1];
            if current_note.key == next_note.key {
                continue;
            }
            if next_note.start - current_note.end > MAX_BREAK {
                continue;
            }
            let half_left =
                (next_note.portamento_left * PORTAMENTO_HALFWIDTH_RATIO).max(HALFWIDTH_FLOOR_SECS);
            let half_right =
                (current_note.portamento_right * PORTAMENTO_HALFWIDTH_RATIO).max(HALFWIDTH_FLOOR_SECS);
            let mid = (current_note.end + next_note.start) / 2.0 + next_note.portamento_offset;
            result.sigmoid_nodes.push(SigmoidNode::new(
                mid,
                half_left,
                half_right,
                current_note.key,
                next_note.key,
            ));
        }
        result.starts = result.sigmoid_nodes.iter().map(|node| node.start).collect();
        result.ends = result.sigmoid_nodes.iter().map(|node| node.end).collect();
        result.note_starts = result.note_list.iter().map(|note| note.start).collect();
        result.note_ends = result.note_list.iter().map(|note| note.end).collect();
        result
    }

    pub fn pitch_at_secs(&self, secs: f64) -> f64 {
        if self.note_list.is_empty() {
            return 0.0;
        }
        let left_index = bisect_right_f64(&self.ends, secs);
        let right_index = bisect_right_f64(&self.starts, secs);
        let query_count = right_index as isize - left_index as isize;
        if query_count <= 0 {
            if let Some(note_index) = self.find_note_index(secs) {
                return self.note_list[note_index].key as f64 * 100.0;
            }
            let nearest = self.nearest_note_index(secs);
            return self.note_list[nearest].key as f64 * 100.0;
        }
        if query_count == 1 {
            return self.sigmoid_nodes[left_index].value_at_secs(secs);
        }
        let first = &self.sigmoid_nodes[left_index];
        let last = &self.sigmoid_nodes[right_index - 1];
        let width = first.end - last.start;
        let bottom = first.value_at_secs(last.start);
        let top = last.value_at_secs(first.end);
        let diff1 = first.slope_at_secs(last.start);
        let diff2 = last.slope_at_secs(first.end);
        let x = secs - last.start;
        let a = (2.0 * (bottom - top) + (diff1 + diff2) * width) / width.powi(3);
        let b = (3.0 * (top - bottom) - 2.0 * diff1 * width - diff2 * width) / width.powi(2);
        a * x.powi(3) + b * x.powi(2) + diff1 * x + bottom
    }

    fn find_note_index(&self, secs: f64) -> Option<usize> {
        if let Some(last_index) = self.last_note_index.get() {
            let note = &self.note_list[last_index];
            if note.start <= secs && secs < note.end {
                return Some(last_index);
            }
            let next_index = last_index + 1;
            if next_index < self.note_list.len() {
                let next_note = &self.note_list[next_index];
                if next_note.start <= secs && secs < next_note.end {
                    self.last_note_index.set(Some(next_index));
                    return Some(next_index);
                }
            }
            if let Some(prev_index) = last_index.checked_sub(1) {
                let prev_note = &self.note_list[prev_index];
                if prev_note.start <= secs && secs < prev_note.end {
                    self.last_note_index.set(Some(prev_index));
                    return Some(prev_index);
                }
            }
        }
        let index = bisect_right_f64(&self.note_starts, secs).checked_sub(1);
        if let Some(index) = index {
            if secs < self.note_ends[index] {
                self.last_note_index.set(Some(index));
                return Some(index);
            }
        }
        self.last_note_index.set(None);
        None
    }

    fn nearest_note_index(&self, secs: f64) -> usize {
        let insert_index = bisect_left_f64(&self.note_starts, secs);
        let mut candidates: Vec<usize> = Vec::new();
        if insert_index < self.note_list.len() {
            candidates.push(insert_index);
        }
        if insert_index > 0 {
            candidates.push(insert_index - 1);
        }
        if candidates.is_empty() {
            return 0;
        }
        let mut best = candidates[0];
        let mut best_distance = f64::INFINITY;
        for index in candidates {
            let distance = (self.note_list[index].start - secs)
                .abs()
                .min((secs - self.note_list[index].end).abs());
            if distance < best_distance {
                best_distance = distance;
                best = index;
            }
        }
        best
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct GaussianNode {
    pub origin: f64,
    pub sigma: f64,
    pub depth: f64,
    pub start: f64,
    pub end: f64,
}

impl GaussianNode {
    pub fn new(origin: f64, sigma: f64, depth: f64) -> Self {
        Self {
            origin,
            sigma,
            depth,
            start: origin - 5.0 * sigma,
            end: origin + 5.0 * sigma,
        }
    }

    pub fn value_at_secs(&self, secs: f64) -> f64 {
        self.depth * (-0.5 * ((secs - self.origin) / self.sigma).powi(2)).exp()
    }
}

fn portamento_sigma(portamento: f64) -> f64 {
    (portamento * PORTAMENTO_HALFWIDTH_RATIO).max(HALFWIDTH_FLOOR_SECS)
}

/// `_ActiveRangeMixin._range_matches`.
fn range_matches(
    starts: &[f64],
    ends: &[f64],
    secs: f64,
    left_index: usize,
    right_index: usize,
) -> bool {
    let left_boundary = if left_index > 0 {
        ends[left_index - 1]
    } else {
        f64::NEG_INFINITY
    };
    let right_boundary = if right_index > left_index {
        if left_index < ends.len() {
            ends[left_index]
        } else {
            f64::INFINITY
        }
    } else if right_index < starts.len() {
        starts[right_index]
    } else {
        f64::INFINITY
    };
    left_boundary < secs && secs < right_boundary
}

/// `_ActiveRangeMixin._active_range`.
fn active_range(
    starts: &[f64],
    ends: &[f64],
    last_range: &Cell<Option<(usize, usize)>>,
    secs: f64,
) -> (usize, usize) {
    if let Some((left_index, right_index)) = last_range.get() {
        if range_matches(starts, ends, secs, left_index, right_index) {
            return (left_index, right_index);
        }
    }
    let left_index = bisect_right_f64(ends, secs);
    let right_index = bisect_right_f64(starts, secs);
    last_range.set(Some((left_index, right_index)));
    (left_index, right_index)
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct GaussianLayerGenerator {
    pub gaussian_nodes: Vec<GaussianNode>,
    starts: Vec<f64>,
    ends: Vec<f64>,
    last_range: Cell<Option<(usize, usize)>>,
}

impl GaussianLayerGenerator {
    pub fn new(note_list: &[NoteStruct]) -> Self {
        let mut result = Self::default();
        if note_list.is_empty() {
            return result;
        }
        let first_note = &note_list[0];
        let sigma_first = portamento_sigma(first_note.portamento_left);
        result.gaussian_nodes.push(GaussianNode::new(
            first_note.start + 1.5 * sigma_first,
            sigma_first,
            -first_note.depth_left * 100.0,
        ));
        for pair in note_list.windows(2) {
            let current_note = &pair[0];
            let next_note = &pair[1];
            let sigma_l = portamento_sigma(current_note.portamento_right);
            let sigma_r = portamento_sigma(next_note.portamento_left);
            if next_note.start - current_note.end > MAX_BREAK {
                result.gaussian_nodes.push(GaussianNode::new(
                    current_note.end - 1.5 * sigma_l,
                    sigma_l,
                    -current_note.depth_right * 100.0,
                ));
                result.gaussian_nodes.push(GaussianNode::new(
                    next_note.start + 1.5 * sigma_r,
                    sigma_r,
                    -next_note.depth_left * 100.0,
                ));
                continue;
            }
            let center = (current_note.end + next_note.start) / 2.0 + next_note.portamento_offset;
            let mut depth_left = current_note.depth_right * 100.0;
            let mut depth_right = next_note.depth_left * 100.0;
            if next_note.key <= current_note.key {
                depth_right = -depth_right;
            } else {
                depth_left = -depth_left;
            }
            result.gaussian_nodes.push(GaussianNode::new(
                center - 1.5 * sigma_l,
                sigma_l,
                depth_left,
            ));
            result.gaussian_nodes.push(GaussianNode::new(
                center + 1.5 * sigma_r,
                sigma_r,
                depth_right,
            ));
        }
        let last_note = &note_list[note_list.len() - 1];
        let sigma_last = portamento_sigma(last_note.portamento_right);
        result.gaussian_nodes.push(GaussianNode::new(
            last_note.end - 1.5 * sigma_last,
            sigma_last,
            -last_note.depth_right * 100.0,
        ));
        result.starts = result
            .gaussian_nodes
            .iter()
            .map(|node| node.start)
            .collect();
        result.ends = result.gaussian_nodes.iter().map(|node| node.end).collect();
        result
    }

    pub fn pitch_diff_at_secs(&self, secs: f64) -> f64 {
        let (left_index, right_index) = active_range(&self.starts, &self.ends, &self.last_range, secs);
        let mut sum = 0.0;
        for index in left_index..right_index {
            sum += self.gaussian_nodes[index].value_at_secs(secs);
        }
        sum
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct VibratoNode {
    pub start: f64,
    pub end: f64,
    pub fade_left: f64,
    pub fade_right: f64,
    pub amplitude: f64,
    pub frequency: f64,
    pub phase: f64,
}

impl VibratoNode {
    pub fn value_at_secs(&self, secs: f64) -> f64 {
        let zoom = if self.end - self.start >= self.fade_left + self.fade_right {
            if self.fade_left > 0.0 && secs < self.start + self.fade_left {
                (secs - self.start) / self.fade_left
            } else if self.fade_right > 0.0 && secs > self.end - self.fade_right {
                (self.end - secs) / self.fade_right
            } else {
                1.0
            }
        } else {
            let fade_sum = self.fade_left + self.fade_right;
            let mid = if fade_sum <= 0.0 {
                self.start
            } else {
                (self.start * self.fade_right + self.end * self.fade_left) / fade_sum
            };
            if self.fade_left > 0.0 && secs < mid {
                (secs - self.start) / self.fade_left
            } else if self.fade_right > 0.0 {
                (self.end - secs) / self.fade_right
            } else {
                1.0
            }
        };
        self.amplitude
            * zoom
            * 100.0
            * (std::f64::consts::TAU * self.frequency * (secs - self.start) + self.phase).sin()
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct VibratoLayerGenerator {
    pub vibrato_nodes: Vec<VibratoNode>,
    starts: Vec<f64>,
    ends: Vec<f64>,
    last_range: Cell<Option<(usize, usize)>>,
}

impl VibratoLayerGenerator {
    pub fn new(note_list: &[NoteStruct]) -> Self {
        let mut result = Self::default();
        for index in 0..note_list.len() {
            let start = note_list[index].start;
            let mut end = note_list[index].end;
            if end - start <= note_list[index].vibrato_start {
                continue;
            }
            if index < note_list.len() - 1 && note_list[index + 1].start - end < MAX_BREAK {
                let next = &note_list[index + 1];
                end += next
                    .portamento_offset
                    .max(0.0)
                    .min(next.vibrato_start.min(next.end - next.start));
            }
            if start >= end {
                continue;
            }
            result.vibrato_nodes.push(VibratoNode {
                start: start + note_list[index].vibrato_start,
                end,
                fade_left: note_list[index].vibrato_left,
                fade_right: note_list[index].vibrato_right,
                amplitude: note_list[index].vibrato_depth / 2.0,
                frequency: note_list[index].vibrato_frequency,
                phase: note_list[index].vibrato_phase,
            });
        }
        result.starts = result
            .vibrato_nodes
            .iter()
            .map(|node| node.start)
            .collect();
        result.ends = result
            .vibrato_nodes
            .iter()
            .map(|node| node.end)
            .collect();
        result
    }

    pub fn pitch_diff_at_secs(&self, secs: f64) -> f64 {
        let (left_index, right_index) = active_range(&self.starts, &self.ends, &self.last_range, secs);
        let mut sum = 0.0;
        for index in left_index..right_index {
            sum += self.vibrato_nodes[index].value_at_secs(secs);
        }
        sum
    }
}

#[derive(Clone, Debug)]
pub struct SynthVPitchSimulator {
    pub synchronizer: TimeSynchronizer,
    pub base_layer: BaseLayerGenerator,
    pub gaussian_layer: GaussianLayerGenerator,
    pub vibrato_layer: VibratoLayerGenerator,
    pub pitch_control_layer: Option<PitchControlLayerGenerator>,
}

impl SynthVPitchSimulator {
    pub fn new(
        synchronizer: TimeSynchronizer,
        note_list: &[NoteStruct],
        pitch_controls: Option<&[PitchControl]>,
    ) -> Self {
        let base_layer = BaseLayerGenerator::new(note_list);
        let pitch_control_layer = pitch_controls
            .filter(|controls| !controls.is_empty())
            .map(|controls| {
                // Merged note ranges: consecutive notes closer than 0.1 s are
                // joined, and every note keeps its own span for the absolute
                // anchor sections.
                let mut note_ranges: Vec<(i64, i64)> = Vec::new();
                let mut individual_notes: Vec<(i64, i64)> = Vec::new();
                for (index, note) in note_list.iter().enumerate() {
                    let start = py_round(synchronizer.get_actual_ticks_from_secs(note.start));
                    let end = py_round(synchronizer.get_actual_ticks_from_secs(note.end));
                    individual_notes.push((start, end));
                    if index > 0 && note.start - note_list[index - 1].end <= 0.1 {
                        if let Some(last) = note_ranges.last_mut() {
                            last.1 = end;
                        }
                    } else {
                        note_ranges.push((start, end));
                    }
                }
                let base_pitch_at_tick = |tick: i64| {
                    base_layer
                        .pitch_at_secs(synchronizer.get_actual_secs_from_ticks(tick))
                };
                PitchControlLayerGenerator::new(
                    controls,
                    &note_ranges,
                    &base_pitch_at_tick,
                    &individual_notes,
                )
            });
        Self {
            synchronizer,
            base_layer,
            gaussian_layer: GaussianLayerGenerator::new(note_list),
            vibrato_layer: VibratoLayerGenerator::new(note_list),
            pitch_control_layer,
        }
    }

    pub fn pitch_at_ticks(&self, ticks: i64) -> f64 {
        self.pitch_at_secs(self.synchronizer.get_actual_secs_from_ticks(ticks), Some(ticks))
    }

    pub fn pitch_at_secs(&self, secs: f64, ticks: Option<i64>) -> f64 {
        let ticks = ticks.unwrap_or_else(|| {
            py_round(self.synchronizer.get_actual_ticks_from_secs(secs))
        });
        if let Some(layer) = &self.pitch_control_layer {
            // Drawn curve wins, then an absolute anchor section, then a drawn
            // point expressed as an offset from the base layer.
            if let Some(value) = layer.interval_dict.get(ticks) {
                return value;
            }
            if let Some(value) = layer.anchor_absolute.get(ticks) {
                return value;
            }
            if let Some(offset) = layer.anchor_offsets.get(ticks) {
                return self.base_layer.pitch_at_secs(secs) + offset;
            }
        }
        if self.base_layer.note_list.is_empty() {
            return 0.0;
        }
        self.base_layer.pitch_at_secs(secs)
            + self.vibrato_layer.pitch_diff_at_secs(secs)
            + self.gaussian_layer.pitch_diff_at_secs(secs)
    }
}
