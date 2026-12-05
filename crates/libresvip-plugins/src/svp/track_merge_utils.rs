//! Port of `libresvip.plugins.svp.track_merge_utils`.
//!
//! Merging a group into its main track replaces the main parameter curves over
//! the tick ranges the group covers. 2.9.3 rewrote both helpers around binary
//! search: the old code walked the point lists with `find_index` /
//! `find_last_index` and, worse, rebuilt the curve from a filtered slice that
//! dropped every point between the two cut indexes.

use libresvip_core::model::base::{Note, ParamCurve, Params, SingingTrack};
use libresvip_core::model::point::Point;

use crate::svp::math_utils::{py_round, Interpolation, RangeInterval};

/// `_value_at_cut` — the interpolated value of `points` at `x`, using the
/// segment `[points[index - 1], points[index]]`, unless either end is the
/// interruption sentinel.
fn value_at_cut(points: &[Point], index: usize, x: i64, interruption: Option<i64>) -> Option<i64> {
    if index == 0 || index >= points.len() {
        return None;
    }
    let left = points[index - 1];
    let right = points[index];
    if Some(left.y) == interruption || Some(right.y) == interruption {
        return None;
    }
    Some(py_round(Interpolation::Linear.interpolate(
        x as f64,
        (left.x as f64, left.y as f64),
        (right.x as f64, right.y as f64),
    )))
}

/// `param_curve_override_with`.
pub fn param_curve_override_with(
    main_curve: &mut ParamCurve,
    override_curve: &ParamCurve,
    start: i64,
    end: i64,
    interruption: Option<i64>,
) {
    let override_points = override_curve.points.clone();
    if override_points.is_empty() {
        return;
    }
    let main_left = main_curve.points.partition_point(|point| point.x < start);
    let main_right = main_curve.points.partition_point(|point| point.x <= end);
    let override_left = override_points.partition_point(|point| point.x < start);
    let override_right = override_points.partition_point(|point| point.x <= end);
    let replacement: Vec<Point> = override_points[override_left.min(override_points.len())
        ..override_right.min(override_points.len())]
        .to_vec();
    if main_left == main_right
        && replacement.is_empty()
        && main_curve.points[main_left.saturating_sub(1)..(main_left + 1).min(main_curve.points.len())]
            == override_points[override_left.saturating_sub(1)
                ..(override_left + 1).min(override_points.len())]
    {
        return;
    }

    let cut_points = |x: i64,
                      main_index: usize,
                      override_index: usize,
                      edge: Option<Point>|
     -> Vec<Point> {
        let outside = value_at_cut(&main_curve.points, main_index, x, interruption);
        let exact = edge.map(|point| point.x == x).unwrap_or(false);
        let inside = match edge {
            Some(point) if exact => Some(point.y),
            _ => value_at_cut(&override_points, override_index, x, interruption),
        };
        if outside.is_none() && (inside.is_none() || inside == interruption) {
            return Vec::new();
        }
        let fallback = interruption.unwrap_or(0);
        let outside = outside.unwrap_or(fallback);
        let inside = inside.unwrap_or(fallback);
        if exact {
            return if outside != inside {
                vec![Point::new(x, outside)]
            } else {
                Vec::new()
            };
        }
        if outside != inside {
            vec![Point::new(x, outside), Point::new(x, inside)]
        } else {
            vec![Point::new(x, inside)]
        }
    };

    let left = cut_points(
        start,
        main_left,
        override_left,
        replacement.first().copied(),
    );
    let right = cut_points(end, main_right, override_right, replacement.last().copied());
    let mut spliced: Vec<Point> = Vec::new();
    spliced.extend(left);
    spliced.extend(replacement);
    spliced.extend(right.into_iter().rev());
    main_curve.points.splice(main_left..main_right, spliced);
}

/// `params_override_with`.
pub fn params_override_with(
    main_params: &mut Params,
    override_params: &Params,
    start: i64,
    end: i64,
) {
    // The pitch curve uses -100 as its "no pitch" sentinel.
    param_curve_override_with(&mut main_params.pitch, &override_params.pitch, start, end, Some(-100));
    param_curve_override_with(&mut main_params.volume, &override_params.volume, start, end, None);
    param_curve_override_with(&mut main_params.breath, &override_params.breath, start, end, None);
    param_curve_override_with(&mut main_params.gender, &override_params.gender, start, end, None);
    param_curve_override_with(
        &mut main_params.strength,
        &override_params.strength,
        start,
        end,
        None,
    );
}

/// `track_override_with`.
pub fn track_override_with(
    track: &mut SingingTrack,
    note_list: &[Note],
    params: &Params,
    first_bar_tick: i64,
) {
    let main_notes = &track.note_list;
    let mut ranges: Vec<(i64, i64)> = Vec::with_capacity(note_list.len());
    for note in note_list {
        let index = main_notes.partition_point(|main| main.start_pos <= note.start_pos);
        let mut start = note.start_pos - 120;
        let mut end = note.end_pos() + 120;
        if index > 0 && main_notes[index - 1].end_pos() >= start {
            start = (main_notes[index - 1].end_pos() + note.start_pos).div_euclid(2);
        }
        if index < main_notes.len() && main_notes[index].start_pos <= end {
            end = (note.end_pos() + main_notes[index].start_pos).div_euclid(2);
        }
        ranges.push((start, end));
    }
    track.note_list.extend(note_list.iter().cloned());
    track.note_list.sort_by_key(|note| note.start_pos);
    let interval = RangeInterval::from_pairs(ranges);
    for (start, end) in interval.shift(first_bar_tick).sub_ranges() {
        params_override_with(&mut track.edited_params, params, start, end);
    }
}
