//! Port of `libresvip.plugins.ppsf.ppsf_interval_dict`.
//!
//! Python builds a `portion.IntervalDict` mapping tick ranges to either a
//! constant note number or an interpolation between two note numbers.
//! `IntervalDict.__setitem__` overwrites the parts of earlier ranges that it
//! covers, so for point lookups the *last* inserted range containing a tick
//! wins; this implementation reproduces that with an insertion-ordered list.
//!
//! 2.9.3 moved the glide shape into `portamento.py`: the interpolation is chosen
//! per note from its `portamento_type` instead of always being a cosine.

use super::model::{PpsfDvlTrackEvent, PpsfNote};
use super::portamento::{glide_interpolation, portamento_span};
use crate::svp::math_utils::Interpolation;

/// Value stored for a tick range.
#[derive(Clone, Copy, Debug)]
pub enum IntervalValue {
    Constant(f64),
    /// A glide between two note numbers, shaped by the note's portamento type.
    Interpolation {
        shape: Interpolation,
        x0: f64,
        y0: f64,
        x1: f64,
        y1: f64,
    },
}

impl IntervalValue {
    pub fn evaluate(self, x: f64) -> f64 {
        match self {
            IntervalValue::Constant(value) => value,
            IntervalValue::Interpolation {
                shape,
                x0,
                y0,
                x1,
                y1,
            } => {
                if x1 == x0 {
                    return y0;
                }
                shape.interpolate(x, (x0, y0), (x1, y1))
            }
        }
    }
}

#[derive(Clone, Copy, Debug)]
struct Interval {
    start: f64,
    end: f64,
    value: IntervalValue,
}

/// `PiecewiseIntervalDict` specialised to numeric keys.
#[derive(Clone, Debug, Default)]
pub struct KeyIntervalDict {
    intervals: Vec<Interval>,
}

impl KeyIntervalDict {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn insert(&mut self, start: f64, end: f64, value: IntervalValue) {
        self.intervals.push(Interval { start, end, value });
    }

    /// `interval_dict.get(pos)`: `None` when no interval covers the tick.
    pub fn get(&self, pos: i64) -> Option<f64> {
        let key = pos as f64;
        self.intervals
            .iter()
            .rev()
            .find(|interval| interval.start <= key && key < interval.end)
            .map(|interval| interval.value.evaluate(key))
    }
}

/// `_note_span(event, note)`: the glide into `event.pos`, offset and length
/// taken from the note.
fn note_span(event: &PpsfDvlTrackEvent, note: &PpsfNote) -> (i64, i64) {
    portamento_span(
        event.pos,
        note.portamento_offset.unwrap_or(0),
        note.portamento_length.unwrap_or(0),
    )
}

/// `ppsf_key_interval_dict(event_list, note_list)`.
///
/// Note the (confusing but faithful) naming in the Python source: the
/// `PpsfDvlTrackEvent` supplies positions and note numbers, while the
/// `PpsfNote` supplies the portamento settings.
pub fn ppsf_key_interval_dict(
    event_list: &[PpsfDvlTrackEvent],
    note_list: &[PpsfNote],
) -> KeyIntervalDict {
    let mut interval_dict = KeyIntervalDict::new();
    if event_list.len() == 1 {
        interval_dict.insert(
            0.0,
            f64::INFINITY,
            IntervalValue::Constant(event_list[0].note_number as f64),
        );
        return interval_dict;
    }
    let count = event_list.len().min(note_list.len());
    if count < 2 {
        return interval_dict;
    }
    for index in 0..count - 1 {
        let prev_event = &event_list[index];
        let prev_note = &note_list[index];
        let next_event = &event_list[index + 1];
        let next_note = &note_list[index + 1];
        let (_, prev_end) = note_span(prev_event, prev_note);
        if index == 0 {
            interval_dict.insert(
                0.0,
                prev_end as f64,
                IntervalValue::Constant(prev_event.note_number as f64),
            );
        }
        if next_note
            .portamento_length
            .is_some_and(|length| length != 0)
        {
            let (next_start, next_end) = note_span(next_event, next_note);
            if prev_end < next_start {
                interval_dict.insert(
                    prev_end as f64,
                    next_start as f64,
                    IntervalValue::Constant(prev_event.note_number as f64),
                );
            }
            interval_dict.insert(
                next_start as f64,
                next_end as f64,
                IntervalValue::Interpolation {
                    shape: glide_interpolation(next_event.portamento_type),
                    x0: next_start as f64,
                    y0: prev_event.note_number as f64,
                    x1: next_end as f64,
                    y1: next_event.note_number as f64,
                },
            );
        } else if prev_end < prev_event.end_pos() {
            interval_dict.insert(
                prev_end as f64,
                prev_event.end_pos() as f64,
                IntervalValue::Constant(prev_event.note_number as f64),
            );
        }
        if index + 2 == count {
            let (_, last_end) = note_span(next_event, next_note);
            interval_dict.insert(
                last_end as f64,
                f64::INFINITY,
                IntervalValue::Constant(next_event.note_number as f64),
            );
        }
    }
    interval_dict
}
