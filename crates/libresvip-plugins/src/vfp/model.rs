//! VOX Factory project model (`vfp`), port of `libresvip.plugins.vfp.model`.

use indexmap::IndexMap;
use serde::{Deserialize, Serialize};

fn default_true() -> bool {
    true
}

fn default_duration() -> f64 {
    0.25
}

fn default_velocity() -> i64 {
    1
}

/// `VoxFactoryVibratoParam` — the fade defaults follow the app's own note
/// template (`mc` in its bundle), which is 0.2 rather than 0.
fn default_vibrato_fade() -> f64 {
    0.2
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct VoxVibratoParam {
    pub start: f64,
    pub phase: f64,
    #[serde(default = "default_frequency")]
    pub frequency: f64,
    pub amplitude: f64,
    #[serde(rename = "fadeIn", alias = "fade_in", default = "default_vibrato_fade")]
    pub fade_in: f64,
    #[serde(rename = "fadeOut", alias = "fade_out", default = "default_vibrato_fade")]
    pub fade_out: f64,
}

impl Default for VoxVibratoParam {
    fn default() -> Self {
        Self {
            start: 0.0,
            phase: 0.0,
            frequency: default_frequency(),
            amplitude: 0.0,
            fade_in: default_vibrato_fade(),
            fade_out: default_vibrato_fade(),
        }
    }
}

fn default_frequency() -> f64 {
    5.0
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct VoxGrowlParam {
    pub start: f64,
    pub duration: f64,
}

/// `VoxFactoryCorrectionParam` — `modulation` defaults to the app's 1, not 0.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct VoxCorrectionParam {
    pub modulation: f64,
    pub center: f64,
}

impl Default for VoxCorrectionParam {
    fn default() -> Self {
        Self {
            modulation: 1.0,
            center: 0.0,
        }
    }
}

/// `VoxFactoryPitchPoint` — a drawn pitch point, in clip content quarters and
/// absolute semitones.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct VoxPitchPoint {
    pub quarter: f64,
    pub pitch: f64,
    #[serde(default = "default_true")]
    pub connected: bool,
}

impl Default for VoxPitchPoint {
    fn default() -> Self {
        Self {
            quarter: 0.0,
            pitch: 0.0,
            connected: true,
        }
    }
}

/// `null` for one of the per-note processor blocks means "use the defaults",
/// because the app dereferences them unconditionally.
fn null_as_default<'de, D, T>(deserializer: D) -> Result<T, D::Error>
where
    D: serde::Deserializer<'de>,
    T: Default + Deserialize<'de>,
{
    Ok(Option::<T>::deserialize(deserializer)?.unwrap_or_default())
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct VoxNote {
    pub time: f64,
    pub midi: i64,
    pub name: String,
    pub syllable: String,
    pub ticks: f64,
    #[serde(rename = "durationTicks", alias = "duration_ticks")]
    pub duration_ticks: f64,
    #[serde(default = "default_duration")]
    pub duration: f64,
    #[serde(default = "default_velocity")]
    pub velocity: i64,
    #[serde(rename = "noteType", alias = "note_type")]
    pub note_type: Option<String>,
    #[serde(rename = "vibratoDepth", alias = "vibrato_depth")]
    pub vibrato_depth: Option<f64>,
    #[serde(rename = "preBend", alias = "pre_bend")]
    pub pre_bend: Option<f64>,
    #[serde(rename = "postBend", alias = "post_bend")]
    pub post_bend: Option<f64>,
    #[serde(rename = "harmonicRatio", alias = "harmonic_ratio")]
    pub harmonic_ratio: Option<f64>,
    /// Only read from projects older than VOX Factory 0.14 and never written:
    /// the current app keeps drawn pitch in the clip's pitch point bank, and
    /// pydantic excludes the field from the dump.
    #[serde(
        rename = "pitchBends",
        alias = "pitch_bends",
        default,
        skip_serializing
    )]
    pub pitch_bends: Vec<f64>,
    #[serde(
        rename = "vibratoParam",
        alias = "vibrato_param",
        deserialize_with = "null_as_default"
    )]
    pub vibrato_param: VoxVibratoParam,
    #[serde(
        rename = "growlParam",
        alias = "growl_param",
        deserialize_with = "null_as_default"
    )]
    pub growl_param: VoxGrowlParam,
    #[serde(
        rename = "correctionParam",
        alias = "correction_param",
        deserialize_with = "null_as_default"
    )]
    pub correction_param: VoxCorrectionParam,
}

impl Default for VoxNote {
    fn default() -> Self {
        Self {
            time: 0.0,
            midi: 0,
            name: String::new(),
            syllable: String::new(),
            ticks: 0.0,
            duration_ticks: 0.0,
            duration: default_duration(),
            velocity: default_velocity(),
            note_type: None,
            vibrato_depth: None,
            pre_bend: None,
            post_bend: None,
            harmonic_ratio: None,
            pitch_bends: Vec::new(),
            vibrato_param: VoxVibratoParam::default(),
            growl_param: VoxGrowlParam::default(),
            correction_param: VoxCorrectionParam::default(),
        }
    }
}

/// `VoxFactoryMetadata` — defaults match the app's own new-clip metadata.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct VoxMetadata {
    pub style: String,
    pub accent: String,
    pub transpose: i64,
    #[serde(rename = "harmonicRatio", alias = "harmonic_ratio")]
    pub harmonic_ratio: f64,
    #[serde(rename = "pitchDetection", alias = "pitch_detection")]
    pub pitch_detection: Option<String>,
    pub instrument: Option<String>,
}

impl Default for VoxMetadata {
    fn default() -> Self {
        Self {
            style: "Normal.A".to_owned(),
            accent: "en-us".to_owned(),
            transpose: 0,
            harmonic_ratio: 1.0,
            pitch_detection: Some("Accurate".to_owned()),
            instrument: None,
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct VoxClip {
    pub name: String,
    #[serde(rename = "startQuarter", alias = "start_quarter")]
    pub start_quarter: f64,
    #[serde(rename = "offsetQuarter", alias = "offset_quarter")]
    pub offset_quarter: f64,
    pub length: f64,
    #[serde(rename = "useSource", alias = "use_source", default = "default_true")]
    pub use_source: bool,
    #[serde(rename = "audioDataKey", alias = "audio_data_key")]
    pub audio_data_key: Option<String>,
    #[serde(rename = "audioDataOrder", alias = "audio_data_order")]
    pub audio_data_order: Vec<String>,
    #[serde(rename = "audioDataQuarter", alias = "audio_data_quarter")]
    pub audio_data_quarter: f64,
    #[serde(rename = "noteBank", alias = "note_bank")]
    pub note_bank: IndexMap<String, VoxNote>,
    #[serde(rename = "noteOrder", alias = "note_order")]
    pub note_order: Vec<String>,
    #[serde(rename = "pitchPointBank", alias = "pitch_point_bank")]
    pub pitch_point_bank: IndexMap<String, VoxPitchPoint>,
    #[serde(rename = "pitchPointOrder", alias = "pitch_point_order")]
    pub pitch_point_order: Vec<String>,
    #[serde(rename = "nextNoteIndex", alias = "next_note_index")]
    pub next_note_index: i64,
    #[serde(rename = "endOfTrackTicks", alias = "end_of_track_ticks")]
    pub end_of_track_ticks: Option<f64>,
    #[serde(rename = "thumbnailDataKey", alias = "thumbnail_data_key")]
    pub thumbnail_data_key: Option<String>,
    #[serde(rename = "pinnedAudioDataOrder", alias = "pinned_audio_data_order")]
    pub pinned_audio_data_order: Vec<String>,
    #[serde(deserialize_with = "null_as_default")]
    pub metadata: VoxMetadata,
    #[serde(rename = "sourceAudioDataKey", alias = "source_audio_data_key")]
    pub source_audio_data_key: Option<String>,
    #[serde(rename = "processKey", alias = "process_key")]
    pub process_key: Option<String>,
    #[serde(rename = "type")]
    pub type_: String,
    #[serde(rename = "lengthType", alias = "length_type")]
    pub length_type: String,
}

impl Default for VoxClip {
    fn default() -> Self {
        Self {
            name: String::new(),
            start_quarter: 0.0,
            offset_quarter: 0.0,
            length: 0.0,
            use_source: true,
            audio_data_key: None,
            audio_data_order: Vec::new(),
            audio_data_quarter: 0.0,
            note_bank: IndexMap::new(),
            note_order: Vec::new(),
            pitch_point_bank: IndexMap::new(),
            pitch_point_order: Vec::new(),
            next_note_index: 0,
            end_of_track_ticks: None,
            thumbnail_data_key: None,
            pinned_audio_data_order: Vec::new(),
            metadata: VoxMetadata::default(),
            source_audio_data_key: None,
            process_key: None,
            type_: "vocal".to_owned(),
            length_type: "quarter".to_owned(),
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct VoxAudioViewProperty {
    pub view: String,
    pub colormap: String,
    pub window: String,
    #[serde(rename = "windowSize", alias = "window_size")]
    pub window_size: i64,
    #[serde(rename = "hopSize", alias = "hop_size")]
    pub hop_size: i64,
    #[serde(rename = "fMin", alias = "f_min")]
    pub f_min: f64,
    #[serde(rename = "fMax", alias = "f_max")]
    pub f_max: Option<f64>,
    #[serde(rename = "levelMin", alias = "level_min")]
    pub level_min: Option<f64>,
    #[serde(rename = "levelMax", alias = "level_max")]
    pub level_max: Option<f64>,
    #[serde(rename = "levelScale", alias = "level_scale")]
    pub level_scale: String,
    #[serde(rename = "numBins", alias = "num_bins")]
    pub num_bins: i64,
    #[serde(rename = "binsPerOctave", alias = "bins_per_octave")]
    pub bins_per_octave: i64,
}

impl Default for VoxAudioViewProperty {
    fn default() -> Self {
        Self {
            view: "waveform".to_owned(),
            colormap: "Heated Metal".to_owned(),
            window: "Hann".to_owned(),
            window_size: 1024,
            hop_size: 256,
            f_min: 27.5,
            f_max: None,
            level_min: None,
            level_max: None,
            level_scale: "dB".to_owned(),
            num_bins: 230,
            bins_per_octave: 24,
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct VoxTrack {
    pub name: String,
    pub instrument: Option<String>,
    pub h: i64,
    pub color: String,
    pub volume: f64,
    pub pan: f64,
    pub solo: bool,
    pub mute: bool,
    pub arm: bool,
    #[serde(rename = "clipOrder", alias = "clip_order")]
    pub clip_order: Vec<String>,
    #[serde(rename = "deviceBank", alias = "device_bank")]
    pub device_bank: IndexMap<String, serde_json::Value>,
    #[serde(rename = "deviceOrder", alias = "device_order")]
    pub device_order: Vec<String>,
    #[serde(rename = "devicePreset", alias = "device_preset")]
    pub device_preset: Option<String>,    #[serde(rename = "audioViewProperty", alias = "audio_view_property")]
    pub audio_view_property: VoxAudioViewProperty,
    #[serde(rename = "type")]
    pub type_: String,
    #[serde(rename = "clipBank", alias = "clip_bank")]
    pub clip_bank: IndexMap<String, VoxClip>,
}

impl Default for VoxTrack {
    fn default() -> Self {
        Self {
            name: String::new(),
            instrument: None,
            h: 3,
            color: "#7878f1".to_owned(),
            volume: 1.0,
            pan: 0.0,
            solo: false,
            mute: false,
            arm: false,
            clip_order: Vec::new(),
            device_bank: IndexMap::new(),
            device_order: Vec::new(),
            device_preset: Some("leadVocal".to_owned()),
            audio_view_property: VoxAudioViewProperty::default(),
            type_: "vocal".to_owned(),
            clip_bank: IndexMap::new(),
        }
    }
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct VoxSelectedClipBankItem {
    #[serde(rename = "trackKey", alias = "track_key")]
    pub track_key: String,
    #[serde(rename = "clipKey", alias = "clip_key")]
    pub clip_key: String,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct VoxSelectedNoteBankItem {
    #[serde(rename = "trackKey", alias = "track_key")]
    pub track_key: String,
    #[serde(rename = "clipKey", alias = "clip_key")]
    pub clip_key: String,
    #[serde(rename = "noteKey", alias = "note_key")]
    pub note_key: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct VoxAudioData {
    #[serde(rename = "sampleRate", alias = "sample_rate")]
    pub sample_rate: i64,
    #[serde(rename = "numberOfChannels", alias = "number_of_channels")]
    pub number_of_channels: i64,
    #[serde(rename = "sampleLength", alias = "sample_length")]
    pub sample_length: i64,
    pub metadata: Option<VoxMetadata>,
    #[serde(rename = "pitchData", alias = "pitch_data")]
    pub pitch_data: Vec<f64>,
}

impl Default for VoxAudioData {
    fn default() -> Self {
        Self {
            sample_rate: 0,
            number_of_channels: 0,
            sample_length: 0,
            metadata: None,
            pitch_data: Vec::new(),
        }
    }
}

/// `VoxFactoryMaster`.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct VoxMaster {
    pub volume: f64,
    pub pan: f64,
}

impl Default for VoxMaster {
    fn default() -> Self {
        Self {
            volume: 1.0,
            pan: 0.0,
        }
    }
}

/// `VoxFactoryProject` — 0.13+ documents skip the app's legacy migration chain
/// entirely, so every field that chain used to fill in has to be written out.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct VoxProject {
    pub version: String,
    pub tempo: f64,
    #[serde(rename = "timeSignature", alias = "time_signature")]
    pub time_signature: Vec<i64>,
    #[serde(rename = "loop")]
    pub loop_: Option<Vec<f64>>,
    #[serde(rename = "projectType", alias = "project_type")]
    pub project_type: String,
    #[serde(rename = "projectName", alias = "project_name")]
    pub project_name: String,
    #[serde(rename = "trackBank", alias = "track_bank")]
    pub track_bank: IndexMap<String, VoxTrack>,
    #[serde(rename = "trackOrder", alias = "track_order")]
    pub track_order: Vec<String>,
    #[serde(rename = "selectedTrackBank", alias = "selected_track_bank")]
    pub selected_track_bank: Vec<String>,
    #[serde(rename = "selectedClipBank", alias = "selected_clip_bank")]
    pub selected_clip_bank: Vec<VoxSelectedClipBankItem>,
    #[serde(rename = "selectedNoteBank", alias = "selected_note_bank")]
    pub selected_note_bank: Vec<VoxSelectedNoteBankItem>,
    #[serde(rename = "selectedPitchPointBank", alias = "selected_pitch_point_bank")]
    pub selected_pitch_point_bank: Vec<serde_json::Value>,
    pub master: VoxMaster,
    #[serde(rename = "soloEnabled", alias = "solo_enabled")]
    pub solo_enabled: bool,
    #[serde(rename = "muteEnabled", alias = "mute_enabled")]
    pub mute_enabled: bool,
    #[serde(rename = "workingSoloTracks", alias = "working_solo_tracks")]
    pub working_solo_tracks: Vec<String>,
    #[serde(rename = "workingMuteTracks", alias = "working_mute_tracks")]
    pub working_mute_tracks: Vec<String>,
    #[serde(rename = "forceMonophonic", alias = "force_monophonic")]
    pub force_monophonic: bool,
    #[serde(rename = "refreshExpressions", alias = "refresh_expressions")]
    pub refresh_expressions: bool,
    #[serde(rename = "saveAllAudioDataBank", alias = "save_all_audio_data_bank")]
    pub save_all_audio_data_bank: bool,
    #[serde(rename = "isRomaji", alias = "is_romaji")]
    pub is_romaji: bool,
    #[serde(rename = "audioDataBank", alias = "audio_data_bank")]
    pub audio_data_bank: IndexMap<String, VoxAudioData>,
}

impl Default for VoxProject {
    fn default() -> Self {
        Self {
            version: "0.17.0".to_owned(),
            tempo: 120.0,
            time_signature: Vec::new(),
            loop_: None,
            project_type: "daw".to_owned(),
            project_name: "Untitled Project".to_owned(),
            track_bank: IndexMap::new(),
            track_order: Vec::new(),
            selected_track_bank: Vec::new(),
            selected_clip_bank: Vec::new(),
            selected_note_bank: Vec::new(),
            selected_pitch_point_bank: Vec::new(),
            master: VoxMaster::default(),
            solo_enabled: false,
            mute_enabled: false,
            working_solo_tracks: Vec::new(),
            working_mute_tracks: Vec::new(),
            force_monophonic: false,
            refresh_expressions: true,
            save_all_audio_data_bank: false,
            is_romaji: false,
            audio_data_bank: IndexMap::new(),
        }
    }
}
