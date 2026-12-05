//! VoiSona Mobile project file (`.tsmsln`) plugin — port of
//! `libresvip.plugins.tsmsln`.
//!
//! The container is the same JUCE `ValueTree` dump as `.tssln`, only the root
//! node and the model layout differ. `load` decodes the tree into the
//! pydantic-equivalent model in [`model`] and runs [`parser`]; `dump` builds the
//! tree from the internal [`Project`] with [`generator`] and serialises it with
//! [`value_tree`].

pub mod audio;
pub mod constants;
pub mod generator;
pub mod model;
pub mod parser;
pub mod pitch;
pub mod value_tree;

use std::path::Path;

use libresvip_core::error::{IoContext, Result};
use libresvip_core::model::base::Project;
use libresvip_core::options::{
    enable_instrumental_track_importation, enable_pitch_importation, extract_embedded_audio,
    select_single_track, OptionFieldDef, Options,
};
use libresvip_core::plugin::{PluginInfo, SvsPlugin};

use crate::plugin_infos;

pub struct TsmslnPlugin;

pub static PLUGIN: TsmslnPlugin = TsmslnPlugin;

impl SvsPlugin for TsmslnPlugin {
    fn info(&self) -> &'static PluginInfo {
        &plugin_infos::INFO_TSMSLN
    }

    fn version(&self) -> &'static str {
        plugin_infos::INFO_TSMSLN_VERSION
    }

    /// `InputOptions(EnableInstrumentalTrackImportationMixin,
    /// EnablePitchImportationMixin, ExtractEmbededAudioMixin, BaseModel)` —
    /// pydantic collects mixin fields in reverse MRO order.
    fn input_options(&self) -> Vec<OptionFieldDef> {
        vec![
            extract_embedded_audio(),
            enable_pitch_importation(),
            enable_instrumental_track_importation(),
        ]
    }

    /// `OutputOptions(SelectSingleTrackMixin, BaseModel)`.
    fn output_options(&self) -> Vec<OptionFieldDef> {
        vec![select_single_track()]
    }

    fn load(&self, path: &Path, options: &Options) -> Result<Project> {
        let bytes = libresvip_core::io::read(path).at_path(path)?;
        let root = value_tree::parse(&bytes)?;
        let voisona_project = model::project_from_node(&root)?;
        let extract_audio = options.bool("extract_audio", false);
        let import_instrumental = options.bool("import_instrumental_track", true);
        // The embedded audio is only materialised when someone is going to use
        // it, but the paths are always computed so the tracks can point at them.
        let audio_file_paths = if extract_audio || import_instrumental {
            let audio_data: Vec<String> = voisona_project
                .mobile_audio
                .iter()
                .map(|audio| audio.mobile_audio_data.clone())
                .collect();
            audio::extract_audio_files(path, &audio_data, extract_audio)?
        } else {
            Vec::new()
        };
        parser::parse_project_with_audio(&voisona_project, options, &audio_file_paths)
    }

    fn dump(&self, path: &Path, project: &Project, options: &Options) -> Result<()> {
        let root = generator::generate_project(project, options)?;
        let bytes = value_tree::build(&root)?;
        libresvip_core::io::write(path, bytes).at_path(path)?;
        Ok(())
    }
}
