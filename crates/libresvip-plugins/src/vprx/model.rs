//! Port of `libresvip.plugins.vprx.model`.
//!
//! VOCALOID7 kept the `.vpr` container (a ZIP archive with
//! `Project/sequence.json`) but reshaped the model: the voice moved from the
//! part to the track, tracks gained `soloState` / `isTrackOn` / `takeNumber`
//! and the project gained a `version` block per singer.
//!
//! Field order matters: the JSON is written with
//! `model_dump(mode="json", exclude_none=True, by_alias=True)`, so struct fields
//! are declared in pydantic order (bases first, in reverse MRO order) and every
//! `Option` is skipped when `None`.
//!
//! Models that are byte-for-byte identical to `vpr` are re-exported from there
//! instead of being duplicated; only the shapes that changed are defined here.

use serde::de::Error as DeError;
use serde::{Deserialize, Deserializer, Serialize, Serializer};

pub use crate::vpr::model::{
    language, track_type, PointValue, VocaloidAIVoice, VocaloidAutomation, VocaloidBasePos,
    VocaloidCompID, VocaloidControllers, VocaloidDVQM, VocaloidDVQMRelease, VocaloidEffects,
    VocaloidEnabled, VocaloidExp, VocaloidFolded, VocaloidGlobal, VocaloidLangID,
    VocaloidParameters, VocaloidPoint, VocaloidRegion, VocaloidSingingSkill, VocaloidTempo,
    VocaloidTimeSig, VocaloidTimeSigs, VocaloidVoice, VocaloidWeight, VocaloidWithDur,
};

/// `VocaloidSoloState`.
pub mod solo_state {
    pub const OFF: i64 = 0;
    pub const SOLO: i64 = 1;
    pub const SOLO_DEFEAT: i64 = 2;
}

// ---------------------------------------------------------------------------
// Value models that changed since `vpr`
// ---------------------------------------------------------------------------

/// `VocaloidAIExp` — 2.9.x dropped the `formant*` fields for VOCALOID7.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct VocaloidAIExp {
    #[serde(rename = "pitchFine", alias = "pitch_fine", skip_serializing_if = "Option::is_none")]
    pub pitch_fine: Option<f64>,
    #[serde(
        rename = "pitchDriftStart",
        alias = "pitch_drift_start",
        skip_serializing_if = "Option::is_none"
    )]
    pub pitch_drift_start: Option<f64>,
    #[serde(
        rename = "pitchDriftEnd",
        alias = "pitch_drift_end",
        skip_serializing_if = "Option::is_none"
    )]
    pub pitch_drift_end: Option<f64>,
    #[serde(
        rename = "pitchScalingCenter",
        alias = "pitch_scaling_center",
        skip_serializing_if = "Option::is_none"
    )]
    pub pitch_scaling_center: Option<f64>,
    #[serde(
        rename = "pitchScalingOrigin",
        alias = "pitch_scaling_origin",
        skip_serializing_if = "Option::is_none"
    )]
    pub pitch_scaling_origin: Option<f64>,
    #[serde(
        rename = "pitchTransitionStart",
        alias = "pitch_transition_start",
        skip_serializing_if = "Option::is_none"
    )]
    pub pitch_transition_start: Option<f64>,
    #[serde(
        rename = "pitchTransitionEnd",
        alias = "pitch_transition_end",
        skip_serializing_if = "Option::is_none"
    )]
    pub pitch_transition_end: Option<f64>,
    #[serde(
        rename = "amplitudeWhole",
        alias = "amplitude_whole",
        skip_serializing_if = "Option::is_none"
    )]
    pub amplitude_whole: Option<f64>,
    #[serde(
        rename = "amplitudeStart",
        alias = "amplitude_start",
        skip_serializing_if = "Option::is_none"
    )]
    pub amplitude_start: Option<f64>,
    #[serde(
        rename = "amplitudeEnd",
        alias = "amplitude_end",
        skip_serializing_if = "Option::is_none"
    )]
    pub amplitude_end: Option<f64>,
    #[serde(
        rename = "vibratoLeadingDepth",
        alias = "vibrato_leading_depth",
        skip_serializing_if = "Option::is_none"
    )]
    pub vibrato_leading_depth: Option<f64>,
    #[serde(
        rename = "vibratoFollowingDepth",
        alias = "vibrato_following_depth",
        skip_serializing_if = "Option::is_none"
    )]
    pub vibrato_following_depth: Option<f64>,
}

/// `VocaloidVersion` — VOCALOID7 writes `major = 7`.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct VocaloidVersion {
    #[serde(deserialize_with = "crate::vpr::model::lenient_i64")]
    pub major: i64,
    #[serde(deserialize_with = "crate::vpr::model::lenient_i64")]
    pub minor: i64,
    #[serde(deserialize_with = "crate::vpr::model::lenient_i64")]
    pub revision: i64,
}

impl Default for VocaloidVersion {
    fn default() -> Self {
        Self {
            major: 7,
            minor: 0,
            revision: 0,
        }
    }
}

/// `VocaloidVoices` — carries the voicebank version.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct VocaloidVoices {
    #[serde(rename = "compID", alias = "comp_id", skip_serializing_if = "Option::is_none")]
    pub comp_id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub version: Option<VocaloidVersion>,
}

/// `VocaloidVibrato` — VOCALOID7 replaced `duration` with `aiCurveModel` and
/// `beginRate`.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct VocaloidVibrato {
    #[serde(rename = "type", alias = "type_value", deserialize_with = "crate::vpr::model::lenient_i64")]
    pub type_value: i64,
    #[serde(
        rename = "aiCurveModel",
        alias = "ai_curve_model",
        deserialize_with = "crate::vpr::model::lenient_i64"
    )]
    pub ai_curve_model: i64,
    pub depths: Vec<VocaloidPoint>,
    pub rates: Vec<VocaloidPoint>,
    #[serde(
        rename = "beginRate",
        alias = "begin_rate",
        deserialize_with = "crate::vpr::model::lenient_opt_i64",
        skip_serializing_if = "Option::is_none"
    )]
    pub begin_rate: Option<i64>,
}

impl Default for VocaloidVibrato {
    fn default() -> Self {
        Self {
            type_value: 0,
            ai_curve_model: 0,
            depths: Vec::new(),
            rates: Vec::new(),
            begin_rate: None,
        }
    }
}

// ---------------------------------------------------------------------------
// Master track
// ---------------------------------------------------------------------------

/// `VocaloidMasterTrack` — gained `measureOffset`, `isAllAudioEffectsBypassed`
/// and the audio-effect chain.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct VocaloidMasterTrack {
    pub r#loop: VocaloidRegion,
    #[serde(
        rename = "measureOffset",
        alias = "measure_offset",
        deserialize_with = "crate::vpr::model::lenient_i64"
    )]
    pub measure_offset: i64,
    #[serde(
        rename = "samplingRate",
        alias = "sampling_rate",
        deserialize_with = "crate::vpr::model::lenient_i64"
    )]
    pub sampling_rate: i64,
    pub tempo: VocaloidTempo,
    #[serde(rename = "timeSig", alias = "time_sig")]
    pub time_sig: VocaloidTimeSigs,
    pub volume: VocaloidAutomation,
    #[serde(
        rename = "mainTuning",
        alias = "main_tuning",
        deserialize_with = "crate::vpr::model::lenient_f64"
    )]
    pub main_tuning: f64,
    #[serde(
        rename = "isAllAudioEffectsBypassed",
        alias = "is_all_audio_effects_bypassed",
        deserialize_with = "crate::vpr::model::lenient_bool"
    )]
    pub is_all_audio_effects_bypassed: bool,
    #[serde(rename = "audioEffects", alias = "audio_effects")]
    pub audio_effects: Vec<VocaloidEffects>,
}

impl Default for VocaloidMasterTrack {
    fn default() -> Self {
        Self {
            r#loop: VocaloidRegion::default(),
            measure_offset: 0,
            sampling_rate: 44100,
            tempo: VocaloidTempo::default(),
            time_sig: VocaloidTimeSigs::default(),
            volume: VocaloidAutomation::default(),
            main_tuning: 440.0,
            is_all_audio_effects_bypassed: false,
            audio_effects: Vec::new(),
        }
    }
}

// ---------------------------------------------------------------------------
// Parts
// ---------------------------------------------------------------------------

/// `VocaloidNotes` — gained `isMuted`, lost `isAiVibratoEnabled`.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct VocaloidNotes {
    #[serde(deserialize_with = "crate::vpr::model::lenient_i64")]
    pub pos: i64,
    #[serde(
        deserialize_with = "crate::vpr::model::lenient_opt_i64",
        skip_serializing_if = "Option::is_none"
    )]
    pub duration: Option<i64>,
    #[serde(
        rename = "langID",
        alias = "lang_id",
        deserialize_with = "crate::vpr::model::lenient_opt_i64",
        skip_serializing_if = "Option::is_none"
    )]
    pub lang_id: Option<i64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub exp: Option<VocaloidExp>,
    #[serde(rename = "aiExp", alias = "ai_exp", skip_serializing_if = "Option::is_none")]
    pub ai_exp: Option<VocaloidAIExp>,
    #[serde(
        rename = "directPitches",
        alias = "direct_pitches",
        skip_serializing_if = "Option::is_none"
    )]
    pub direct_pitches: Option<Vec<VocaloidPoint>>,
    #[serde(
        rename = "isMuted",
        alias = "is_muted",
        deserialize_with = "crate::vpr::model::lenient_bool"
    )]
    pub is_muted: bool,
    #[serde(
        rename = "isProtected",
        alias = "is_protected",
        deserialize_with = "crate::vpr::model::lenient_opt_bool",
        skip_serializing_if = "Option::is_none"
    )]
    pub is_protected: Option<bool>,
    pub lyric: String,
    #[serde(deserialize_with = "crate::vpr::model::lenient_i64")]
    pub number: i64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub phoneme: Option<String>,
    #[serde(
        rename = "phonemePositions",
        alias = "phoneme_positions",
        skip_serializing_if = "Option::is_none"
    )]
    pub phoneme_positions: Option<Vec<VocaloidBasePos>>,
    #[serde(
        rename = "singingSkill",
        alias = "singing_skill",
        skip_serializing_if = "Option::is_none"
    )]
    pub singing_skill: Option<VocaloidSingingSkill>,
    #[serde(deserialize_with = "crate::vpr::model::lenient_i64")]
    pub velocity: i64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub vibrato: Option<VocaloidVibrato>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub dvqm: Option<VocaloidDVQM>,
}

impl Default for VocaloidNotes {
    fn default() -> Self {
        Self {
            pos: 0,
            duration: None,
            lang_id: Some(language::SIMPLIFIED_CHINESE),
            exp: Some(VocaloidExp::default()),
            ai_exp: None,
            direct_pitches: None,
            is_muted: false,
            is_protected: Some(false),
            lyric: String::new(),
            number: 0,
            phoneme: None,
            phoneme_positions: None,
            singing_skill: Some(VocaloidSingingSkill::default()),
            velocity: 64,
            vibrato: Some(VocaloidVibrato::default()),
            dvqm: None,
        }
    }
}

impl VocaloidNotes {
    /// The fields the generator fills in, in model order.
    pub fn new(
        pos: i64,
        duration: i64,
        number: i64,
        lyric: String,
        phoneme: Option<String>,
        lang_id: i64,
    ) -> Self {
        Self {
            pos,
            duration: Some(duration),
            lang_id: Some(lang_id),
            lyric,
            number,
            phoneme,
            ..Self::default()
        }
    }
}

/// `VocaloidWav` — gained `processedName`.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct VocaloidWav {
    pub name: String,
    #[serde(
        rename = "originalName",
        alias = "original_name",
        skip_serializing_if = "Option::is_none"
    )]
    pub original_name: Option<String>,
    #[serde(
        rename = "processedName",
        alias = "processed_name",
        skip_serializing_if = "Option::is_none"
    )]
    pub processed_name: Option<String>,
}

/// `VocaloidVoicePart` — the voice moved to the track, `isMuted` arrived.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct VocaloidVoicePart {
    #[serde(deserialize_with = "crate::vpr::model::lenient_i64")]
    pub pos: i64,
    #[serde(
        deserialize_with = "crate::vpr::model::lenient_opt_i64",
        skip_serializing_if = "Option::is_none"
    )]
    pub duration: Option<i64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    #[serde(
        rename = "isMuted",
        alias = "is_muted",
        deserialize_with = "crate::vpr::model::lenient_bool"
    )]
    pub is_muted: bool,
    #[serde(rename = "audioEffects", alias = "audio_effects")]
    pub audio_effects: Vec<VocaloidEffects>,
    #[serde(rename = "midiEffects", alias = "midi_effects")]
    pub midi_effects: Vec<VocaloidEffects>,
    pub notes: Vec<VocaloidNotes>,
    #[serde(
        rename = "stylePresetID",
        alias = "style_preset_id",
        skip_serializing_if = "Option::is_none"
    )]
    pub style_preset_id: Option<String>,
    #[serde(rename = "styleName", alias = "style_name", skip_serializing_if = "Option::is_none")]
    pub style_name: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub controllers: Option<Vec<VocaloidControllers>>,
}

impl Default for VocaloidVoicePart {
    fn default() -> Self {
        Self {
            pos: 0,
            duration: None,
            name: Some(String::new()),
            is_muted: false,
            audio_effects: Vec::new(),
            midi_effects: Vec::new(),
            notes: Vec::new(),
            style_preset_id: None,
            style_name: Some("No Effect".to_owned()),
            controllers: None,
        }
    }
}

impl VocaloidVoicePart {
    /// `get_controller_events` — the `(pos, value)` pairs of one controller.
    pub fn get_controller_events(&self, name: &str) -> Vec<(i64, i64)> {
        let Some(controllers) = self.controllers.as_deref() else {
            return Vec::new();
        };
        controllers
            .iter()
            .filter(|controller| controller.name.as_deref() == Some(name))
            .flat_map(|controller| controller.events.iter())
            .filter_map(|event| Some((event.pos, event.value.as_ref()?.as_py_int()?)))
            .collect()
    }
}

/// `VocaloidWavPart` — gained `isMuted` / `midiEffects`.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct VocaloidWavPart {
    #[serde(deserialize_with = "crate::vpr::model::lenient_i64")]
    pub pos: i64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    #[serde(
        rename = "isMuted",
        alias = "is_muted",
        deserialize_with = "crate::vpr::model::lenient_bool"
    )]
    pub is_muted: bool,
    #[serde(rename = "audioEffects", alias = "audio_effects")]
    pub audio_effects: Vec<VocaloidEffects>,
    #[serde(rename = "midiEffects", alias = "midi_effects")]
    pub midi_effects: Vec<VocaloidEffects>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub region: Option<VocaloidRegion>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub wav: Option<VocaloidWav>,
    #[serde(
        rename = "voiceChanger",
        alias = "voice_changer",
        skip_serializing_if = "Option::is_none"
    )]
    pub voice_changer: Option<VocaloidCompID>,
}

impl Default for VocaloidWavPart {
    fn default() -> Self {
        Self {
            pos: 0,
            name: Some(String::new()),
            is_muted: false,
            audio_effects: Vec::new(),
            midi_effects: Vec::new(),
            region: None,
            wav: None,
            voice_changer: None,
        }
    }
}

// ---------------------------------------------------------------------------
// Tracks
// ---------------------------------------------------------------------------

/// `VocaloidVoice | VocaloidAIVoice` — the two serialise differently
/// (`{langID, compID}` vs `{compID, langIDs}`).
#[derive(Clone, Debug)]
pub enum VocaloidAnyVoice {
    Voice(VocaloidVoice),
    Ai(VocaloidAIVoice),
}

impl VocaloidAnyVoice {
    pub fn comp_id(&self) -> Option<&str> {
        match self {
            VocaloidAnyVoice::Voice(voice) => voice.comp_id.as_deref(),
            VocaloidAnyVoice::Ai(voice) => voice.comp_id.as_deref(),
        }
    }

    /// The language ids this voicebank supports, in file order.
    pub fn lang_ids(&self) -> Vec<i64> {
        match self {
            VocaloidAnyVoice::Voice(voice) => voice.lang_id.into_iter().collect(),
            VocaloidAnyVoice::Ai(voice) => voice
                .lang_ids
                .iter()
                .filter_map(|lang_id| lang_id.lang_id)
                .collect(),
        }
    }
}

impl Serialize for VocaloidAnyVoice {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        match self {
            VocaloidAnyVoice::Voice(voice) => voice.serialize(serializer),
            VocaloidAnyVoice::Ai(voice) => voice.serialize(serializer),
        }
    }
}

impl<'de> Deserialize<'de> for VocaloidAnyVoice {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let value = serde_json::Value::deserialize(deserializer)?;
        if value.get("langIDs").is_some() || value.get("lang_ids").is_some() {
            serde_json::from_value(value)
                .map(VocaloidAnyVoice::Ai)
                .map_err(|error| D::Error::custom(format!("invalid AI voice: {error}")))
        } else {
            serde_json::from_value(value)
                .map(VocaloidAnyVoice::Voice)
                .map_err(|error| D::Error::custom(format!("invalid voice: {error}")))
        }
    }
}

/// The `parts` list of a track: voice parts or WAV parts.
#[derive(Clone, Debug)]
pub enum VocaloidParts {
    Voice(Vec<VocaloidVoicePart>),
    Wav(Vec<VocaloidWavPart>),
}

impl Serialize for VocaloidParts {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        match self {
            VocaloidParts::Voice(parts) => parts.serialize(serializer),
            VocaloidParts::Wav(parts) => parts.serialize(serializer),
        }
    }
}

impl<'de> Deserialize<'de> for VocaloidParts {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        // The discriminant lives on the track, so the caller picks the variant.
        // Deserialising on our own means guessing from the first part.
        let value = serde_json::Value::deserialize(deserializer)?;
        let looks_like_wav = value
            .as_array()
            .and_then(|parts| parts.first())
            .map(|part| part.get("wav").is_some() || part.get("region").is_some())
            .unwrap_or(false);
        if looks_like_wav {
            serde_json::from_value(value)
                .map(VocaloidParts::Wav)
                .map_err(|error| D::Error::custom(format!("invalid WAV parts: {error}")))
        } else {
            serde_json::from_value(value)
                .map(VocaloidParts::Voice)
                .map_err(|error| D::Error::custom(format!("invalid voice parts: {error}")))
        }
    }
}

/// `VocaloidTracks` — one struct for the three pydantic subclasses: they only
/// differ in the element type of `parts` and the value of `type`.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct VocaloidTrack {
    #[serde(
        rename = "isFolded",
        alias = "is_folded",
        deserialize_with = "crate::vpr::model::lenient_opt_bool",
        skip_serializing_if = "Option::is_none"
    )]
    pub is_folded: Option<bool>,
    #[serde(
        rename = "busNo",
        alias = "bus_no",
        deserialize_with = "crate::vpr::model::lenient_opt_i64",
        skip_serializing_if = "Option::is_none"
    )]
    pub bus_no: Option<i64>,
    #[serde(
        deserialize_with = "crate::vpr::model::lenient_opt_i64",
        skip_serializing_if = "Option::is_none"
    )]
    pub color: Option<i64>,
    #[serde(
        deserialize_with = "crate::vpr::model::lenient_opt_f64",
        skip_serializing_if = "Option::is_none"
    )]
    pub height: Option<f64>,
    #[serde(
        rename = "isMuted",
        alias = "is_muted",
        deserialize_with = "crate::vpr::model::lenient_bool"
    )]
    pub is_muted: bool,
    #[serde(
        rename = "soloState",
        alias = "solo_state",
        deserialize_with = "crate::vpr::model::lenient_i64"
    )]
    pub solo_state: i64,
    #[serde(
        rename = "isTrackOn",
        alias = "is_track_on",
        deserialize_with = "crate::vpr::model::lenient_bool"
    )]
    pub is_track_on: bool,
    #[serde(
        rename = "takeNumber",
        alias = "take_number",
        deserialize_with = "crate::vpr::model::lenient_i64"
    )]
    pub take_number: i64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    pub panpot: VocaloidAutomation,
    pub volume: VocaloidAutomation,
    #[serde(
        rename = "lastScrollPositionNoteNumber",
        alias = "last_scroll_position_note_number",
        skip_serializing_if = "Option::is_none"
    )]
    pub last_scroll_position_note_number: Option<i64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub voice: Option<VocaloidAnyVoice>,
    #[serde(
        rename = "secondaryVoice",
        alias = "secondary_voice",
        skip_serializing_if = "Option::is_none"
    )]
    pub secondary_voice: Option<VocaloidAIVoice>,
    #[serde(rename = "voiceTypeID", alias = "voice_type_id", skip_serializing_if = "Option::is_none")]
    pub voice_type_id: Option<String>,
    #[serde(rename = "styleName", alias = "style_name", skip_serializing_if = "Option::is_none")]
    pub style_name: Option<String>,
    #[serde(
        rename = "stylePresetID",
        alias = "style_preset_id",
        skip_serializing_if = "Option::is_none"
    )]
    pub style_preset_id: Option<String>,
    #[serde(
        rename = "isAllAudioEffectsBypassed",
        alias = "is_all_audio_effects_bypassed",
        deserialize_with = "crate::vpr::model::lenient_bool"
    )]
    pub is_all_audio_effects_bypassed: bool,
    #[serde(rename = "audioEffects", alias = "audio_effects")]
    pub audio_effects: Vec<VocaloidEffects>,
    #[serde(rename = "midiEffects", alias = "midi_effects")]
    pub midi_effects: Vec<VocaloidEffects>,
    pub parts: VocaloidParts,
    #[serde(rename = "type", alias = "type_value", deserialize_with = "crate::vpr::model::lenient_i64")]
    pub type_value: i64,
}

impl Default for VocaloidTrack {
    fn default() -> Self {
        Self {
            is_folded: Some(true),
            bus_no: Some(0),
            color: Some(0),
            height: Some(0.0),
            is_muted: false,
            solo_state: solo_state::OFF,
            is_track_on: true,
            take_number: 0,
            name: Some(String::new()),
            panpot: VocaloidAutomation::default(),
            volume: VocaloidAutomation::default(),
            last_scroll_position_note_number: None,
            voice: None,
            secondary_voice: None,
            voice_type_id: None,
            style_name: None,
            style_preset_id: None,
            is_all_audio_effects_bypassed: false,
            audio_effects: Vec::new(),
            midi_effects: Vec::new(),
            parts: VocaloidParts::Voice(Vec::new()),
            type_value: track_type::STANDARD,
        }
    }
}

impl VocaloidTrack {
    pub fn voice_parts(&self) -> &[VocaloidVoicePart] {
        match &self.parts {
            VocaloidParts::Voice(parts) => parts,
            VocaloidParts::Wav(_) => &[],
        }
    }

    pub fn wav_parts(&self) -> &[VocaloidWavPart] {
        match &self.parts {
            VocaloidParts::Wav(parts) => parts,
            VocaloidParts::Voice(_) => &[],
        }
    }

    pub fn is_solo(&self) -> bool {
        self.solo_state == solo_state::SOLO
    }
}

// ---------------------------------------------------------------------------
// Project
// ---------------------------------------------------------------------------

/// `VocaloidProject` — the `vender` field is gone in VOCALOID7.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct VocaloidProject {
    #[serde(rename = "masterTrack", alias = "master_track")]
    pub master_track: VocaloidMasterTrack,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
    pub tracks: Vec<VocaloidTrack>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub version: Option<VocaloidVersion>,
    pub voices: Vec<VocaloidVoices>,
}

impl Default for VocaloidProject {
    fn default() -> Self {
        Self {
            master_track: VocaloidMasterTrack::default(),
            title: Some(String::new()),
            tracks: Vec::new(),
            version: Some(VocaloidVersion::default()),
            voices: Vec::new(),
        }
    }
}
