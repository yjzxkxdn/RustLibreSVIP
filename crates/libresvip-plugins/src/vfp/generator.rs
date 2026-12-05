//! Port of `libresvip.plugins.vfp.vox_factory_generator`.

use std::path::{Path, PathBuf};

use libresvip_core::core::constants::DEFAULT_PHONEME;
use libresvip_core::core::time_sync::TimeSynchronizer;
use libresvip_core::error::{LibreSvipError, Result};
use libresvip_core::model::base::{Note, ParamCurve, Params, Project, Track, TICKS_IN_BEAT};
use libresvip_core::options::Options;

use super::audio::audio_track_info;
use super::model::{VoxAudioData, VoxClip, VoxMaster, VoxNote, VoxPitchPoint, VoxProject, VoxTrack};

/// Length of one vocal clip, in quarter notes (32 = eight bars of 4/4).
const CLIP_LENGTH_QUARTERS: i64 = 32;
/// Sampling interval of the drawn pitch curve, in ticks.
const PITCH_SAMPLE_TICKS: i64 = 20;
/// Length of the project loop region, in quarter notes.
const DEFAULT_LOOP_LENGTH_QUARTERS: i64 = 16;

pub struct VOXFactoryGenerator<'a> {
    #[allow(dead_code)]
    options: &'a Options,
    prefix: String,
    pub audio_paths: indexmap::IndexMap<String, PathBuf>,
    synchronizer: Option<TimeSynchronizer>,
    first_bar_length: i64,
}

impl<'a> VOXFactoryGenerator<'a> {
    pub fn new(options: &'a Options) -> Self {
        Self {
            options,
            prefix: String::new(),
            audio_paths: indexmap::IndexMap::new(),
            synchronizer: None,
            first_bar_length: 0,
        }
    }

    pub fn generate_project(&mut self, project: &Project) -> Result<VoxProject> {
        self.prefix = random_prefix();
        let first = project
            .time_signature_list
            .first()
            .ok_or_else(|| LibreSvipError::msg("missing time signature"))?;
        self.first_bar_length = first.bar_length() as i64;
        self.synchronizer = Some(TimeSynchronizer::new(
            &project.song_tempo_list,
            0,
            false,
            60.0,
        ));
        let (track_bank, audio_data_bank) = self.generate_tracks(&project.track_list)?;
        let mut track_order: Vec<String> = track_bank.keys().cloned().collect();
        track_order.sort();
        Ok(VoxProject {
            version: "0.17.0".to_owned(),
            tempo: project
                .song_tempo_list
                .first()
                .map(|tempo| tempo.bpm)
                .unwrap_or(120.0),
            time_signature: project
                .time_signature_list
                .first()
                .map(|signature| vec![signature.numerator, signature.denominator])
                .unwrap_or_else(|| vec![4, 4]),
            loop_: Some(vec![0.0, DEFAULT_LOOP_LENGTH_QUARTERS as f64]),
            master: VoxMaster::default(),
            track_bank,
            track_order,
            audio_data_bank,
            ..Default::default()
        })
    }

    fn generate_tracks(
        &mut self,
        tracks: &[Track],
    ) -> Result<(
        indexmap::IndexMap<String, VoxTrack>,
        indexmap::IndexMap<String, VoxAudioData>,
    )> {
        let mut track_bank = indexmap::IndexMap::new();
        let mut audio_data_bank = indexmap::IndexMap::new();
        for (i, track) in tracks.iter().enumerate() {
            match track {
                Track::Instrumental(instrumental) => {
                    let audio_path = Path::new(&instrumental.audio_file_path);
                    let Some(track_info) = audio_track_info(audio_path) else {
                        continue;
                    };
                    let extension = audio_path
                        .extension()
                        .map(|extension| format!(".{}", extension.to_string_lossy()))
                        .unwrap_or_default();
                    let source_audio_data_key = format!("{}-au{i}{extension}", self.prefix);
                    self.audio_paths
                        .insert(source_audio_data_key.clone(), audio_path.to_path_buf());
                    audio_data_bank.insert(
                        source_audio_data_key.clone(),
                        VoxAudioData {
                            sample_rate: track_info.sample_rate,
                            sample_length: (track_info.duration * track_info.sample_rate as f64)
                                as i64,
                            number_of_channels: track_info.channels,
                            ..Default::default()
                        },
                    );
                    let clip_key = format!("{}-cl0", self.prefix);
                    let clip = VoxClip {
                        name: audio_path
                            .file_stem()
                            .map(|stem| stem.to_string_lossy().into_owned())
                            .unwrap_or_default(),
                        start_quarter: instrumental.offset as f64 / TICKS_IN_BEAT as f64,
                        offset_quarter: 0.0,
                        length: track_info.duration,
                        source_audio_data_key: Some(source_audio_data_key),
                        type_: "audio".to_owned(),
                        length_type: "time".to_owned(),
                        ..Default::default()
                    };
                    let mut clip_bank = indexmap::IndexMap::new();
                    clip_bank.insert(clip_key.clone(), clip);
                    track_bank.insert(
                        format!("{}-tr{i}", self.prefix),
                        VoxTrack {
                            clip_bank,
                            clip_order: vec![clip_key],
                            name: instrumental.title.clone(),
                            mute: instrumental.mute,
                            solo: instrumental.solo,
                            pan: instrumental.pan,
                            type_: "audio".to_owned(),
                            ..Default::default()
                        },
                    );
                }
                Track::Singing(singing) => {
                    let clip_bank = self.generate_notes(&singing.note_list, &singing.edited_params);
                    let mut clip_order: Vec<String> = clip_bank.keys().cloned().collect();
                    clip_order.sort();
                    track_bank.insert(
                        format!("{}-tr{i}", self.prefix),
                        VoxTrack {
                            clip_bank,
                            clip_order,
                            name: singing.title.clone(),
                            mute: singing.mute,
                            solo: singing.solo,
                            pan: singing.pan,
                            type_: "vocal".to_owned(),
                            ..Default::default()
                        },
                    );
                }
            }
        }
        Ok((track_bank, audio_data_bank))
    }

    fn generate_notes(
        &self,
        notes: &[Note],
        params: &Params,
    ) -> indexmap::IndexMap<String, VoxClip> {
        let mut note_bank = indexmap::IndexMap::new();
        for (i, note) in notes.iter().enumerate() {
            note_bank.insert(format!("{}-no{i}", self.prefix), self.generate_note(note));
        }
        let note_keys: Vec<String> = note_bank.keys().cloned().collect();
        let pitch_samples = self.generate_pitch_samples(&params.pitch);
        let clip_span = CLIP_LENGTH_QUARTERS * TICKS_IN_BEAT;
        let max_ticks = notes.iter().map(Note::end_pos).max().unwrap_or(0);
        let clip_count = if max_ticks <= 0 {
            0
        } else {
            (max_ticks + clip_span - 1) / clip_span
        };
        let mut clip_bank = indexmap::IndexMap::new();
        for i in 0..clip_count {
            let start_ticks = i * clip_span;
            let end_ticks = start_ticks + clip_span;
            let keys: Vec<String> = note_keys
                .iter()
                .zip(notes.iter())
                .filter(|(_, note)| start_ticks <= note.start_pos && note.start_pos < end_ticks)
                .map(|(key, _)| key.clone())
                .collect();
            let (pitch_bank, pitch_order) =
                self.generate_pitch_points(&pitch_samples, i, start_ticks, end_ticks);
            clip_bank.insert(
                format!("{}-cl{i}", self.prefix),
                VoxClip {
                    start_quarter: CLIP_LENGTH_QUARTERS as f64 * i as f64,
                    offset_quarter: CLIP_LENGTH_QUARTERS as f64 * i as f64,
                    length: CLIP_LENGTH_QUARTERS as f64,
                    // A vocal clip with `useSource` plays its rendered take
                    // instead of the notes, and an exported project has no take.
                    use_source: false,
                    note_bank: keys
                        .iter()
                        .map(|key| (key.clone(), note_bank[key].clone()))
                        .collect(),
                    note_order: keys,
                    pitch_point_bank: pitch_bank,
                    pitch_point_order: pitch_order,
                    ..Default::default()
                },
            );
        }
        clip_bank
    }

    fn generate_note(&self, note: &Note) -> VoxNote {
        let (time, duration) = match self.synchronizer.as_ref() {
            Some(synchronizer) => (
                synchronizer.get_actual_secs_from_ticks(note.start_pos),
                synchronizer.get_duration_secs_from_ticks(note.start_pos, note.end_pos()),
            ),
            None => (0.0, 0.0),
        };
        VoxNote {
            time,
            duration,
            ticks: note.start_pos as f64,
            duration_ticks: note.length as f64,
            midi: note.key_number,
            name: note.lyric.clone(),
            syllable: match &note.pronunciation {
                Some(value) if !value.is_empty() => value.clone(),
                _ => DEFAULT_PHONEME.to_owned(),
            },
            ..Default::default()
        }
    }

    /// Drawn pitch as `(song tick, semitone, connects to the next point)`.
    ///
    /// The app interpolates between adjacent pitch points only while the left
    /// one is `connected`, and a `-100` point in the internal curve marks a gap
    /// in the drawn line, so each run ends with a point that does not connect.
    fn generate_pitch_samples(&self, pitch: &ParamCurve) -> Vec<(i64, f64, bool)> {
        let reduced = pitch.reduce_sample_rate(PITCH_SAMPLE_TICKS, -100);
        let mut samples: Vec<(i64, f64, bool)> = Vec::new();
        let mut run: Vec<(i64, f64)> = Vec::new();
        let close = |run: &mut Vec<(i64, f64)>, samples: &mut Vec<(i64, f64, bool)>| {
            let last = run.len().saturating_sub(1);
            samples.extend(
                run.iter()
                    .enumerate()
                    .map(|(index, (tick, value))| (*tick, *value, index < last)),
            );
            run.clear();
        };
        for point in &reduced.points {
            let tick = point.x - self.first_bar_length;
            if point.y == -100 || tick < 0 {
                if !run.is_empty() {
                    close(&mut run, &mut samples);
                }
            } else {
                run.push((tick, point.y as f64 / 100.0));
            }
        }
        if !run.is_empty() {
            close(&mut run, &mut samples);
        }
        samples
    }

    fn generate_pitch_points(
        &self,
        samples: &[(i64, f64, bool)],
        clip_index: i64,
        start_ticks: i64,
        end_ticks: i64,
    ) -> (indexmap::IndexMap<String, VoxPitchPoint>, Vec<String>) {
        let mut pitch_bank = indexmap::IndexMap::new();
        let mut pitch_order = Vec::new();
        for (tick, value, connected) in samples {
            if !(*tick >= start_ticks && *tick < end_ticks) {
                continue;
            }
            let key = format!("{}-pp{clip_index}-{}", self.prefix, pitch_order.len());
            pitch_bank.insert(
                key.clone(),
                VoxPitchPoint {
                    quarter: *tick as f64 / TICKS_IN_BEAT as f64,
                    pitch: *value,
                    connected: *connected,
                },
            );
            pitch_order.push(key);
        }
        (pitch_bank, pitch_order)
    }
}

/// `secrets.token_hex(5)` — ten random hex characters.
fn random_prefix() -> String {
    let uuid = libresvip_core::utils::text::uuid_str();
    uuid.chars()
        .filter(|character| *character != '-')
        .take(10)
        .collect()
}
