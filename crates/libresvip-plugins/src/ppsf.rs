//! Piapro Studio project file (`ppsf`) — port of `libresvip.plugins.ppsf`.
//!
//! Two container variants exist:
//!
//! * the modern format: a ZIP archive holding `ppsf.json` (JSON model of the
//!   NT project) — see [`model`], [`parser`] and [`generator`];
//! * the legacy binary `PPSF` chunk format — see [`legacy`] and
//!   [`legacy_generator`].

pub(crate) mod audio;
pub(crate) mod generator;
pub(crate) mod interval_dict;
pub(crate) mod legacy;
pub(crate) mod legacy_generator;
pub(crate) mod model;
pub(crate) mod parser;
pub(crate) mod portamento;
pub(crate) mod util;
pub(crate) mod xsampa;

use std::io::{Cursor, Read};
use std::path::Path;

use libresvip_core::error::{IoContext, LibreSvipError, Result};
use libresvip_core::model::base::Project;
use libresvip_core::options::{EnumVariant, OptionFieldDef, Options};
use libresvip_core::plugin::{PluginInfo, SvsPlugin};

use crate::plugin_infos;

/// `PpsfProjectVersionCompatibility` (IntEnum).
pub mod version_compatibility {
    /// Very old Piapro Studio: the legacy binary container.
    pub const LEGACY_PPSF: i64 = 100;
    /// Piapro Studio NT2 1.2.2.2 and below.
    pub const BELOW_1_3_0: i64 = 1222;
    /// Piapro Studio NT2 1.3.0 and up.
    pub const ABOVE_1_3_0: i64 = 1300;
}

static PPSF_VERSION_VARIANTS: &[EnumVariant] = &[
    EnumVariant {
        name: "LEGACY_PPSF",
        value: "100",
        title: "Legacy binary format",
    },
    EnumVariant {
        name: "BELOW_1_3_0",
        value: "1222",
        title: "Compatible with Piapro Studio NT2 1.2.2.2 and below",
    },
    EnumVariant {
        name: "ABOVE_1_3_0",
        value: "1300",
        title: "Compatible with Piapro Studio NT2 1.3.0 and up",
    },
];

/// Reads the `version_compatibility` option (an int-enum, so the value may be
/// the number, the member name or a string holding either).
pub fn version_compatibility(options: &Options) -> i64 {
    let raw = options.str("version_compatibility", "1222");
    let raw = raw.trim();
    if let Ok(number) = raw.parse::<i64>() {
        return number;
    }
    match raw {
        "LEGACY_PPSF" => version_compatibility::LEGACY_PPSF,
        "ABOVE_1_3_0" => version_compatibility::ABOVE_1_3_0,
        _ => version_compatibility::BELOW_1_3_0,
    }
}

pub struct PpsfPlugin;

pub static PLUGIN: PpsfPlugin = PpsfPlugin;

/// Entry name of the JSON document inside the modern container.
pub const PPSF_JSON_ENTRY: &str = "ppsf.json";

impl SvsPlugin for PpsfPlugin {
    fn info(&self) -> &'static PluginInfo {
        &plugin_infos::INFO_PPSF
    }

    fn version(&self) -> &'static str {
        plugin_infos::INFO_PPSF_VERSION
    }

    /// `InputOptions(EnableInstrumentalTrackImportationMixin,
    /// EnablePitchImportationMixin, BaseModel)`.
    fn input_options(&self) -> Vec<OptionFieldDef> {
        vec![
            libresvip_core::options::enable_pitch_importation(),
            libresvip_core::options::enable_instrumental_track_importation(),
        ]
    }

    /// `OutputOptions(version_compatibility=BELOW_1_3_0)`.
    fn output_options(&self) -> Vec<OptionFieldDef> {
        let mut field = OptionFieldDef::enumerated(
            "version_compatibility",
            "Project file version",
            "PpsfProjectVersionCompatibility",
            PPSF_VERSION_VARIANTS,
            "BELOW_1_3_0",
        )
        .with_description(
            "Pick the Piapro Studio version you will open the project with. The project layout \
             below 1.3.0 is also readable by 1.3.0 and keeps the pitch closer to the imported \
             curve; the 1.3.0 layout stores the pitch as per-note f0 points and lets the engine \
             smooth it more. The legacy binary format targets very old versions.",
        );
        // `str(IntEnum.MEMBER)` prints the integer value.
        field.default_repr = None;
        vec![field]
    }

    fn load(&self, path: &Path, options: &Options) -> Result<Project> {
        let content = libresvip_core::io::read(path).at_path(path)?;
        if content.starts_with(b"PK") {
            let text = read_ppsf_json(&content)?;
            let ppsf_project = model::PpsfProject::from_json(&text)?;
            parser::PiaproStudioNtParser::new(options).parse_project(ppsf_project)
        } else if content.starts_with(b"PPSF") {
            legacy::parse_legacy_project(
                &content,
                legacy::LegacyInputOptions {
                    import_pitch: options.bool("import_pitch", true),
                },
            )
        } else {
            Err(LibreSvipError::InvalidFileType)
        }
    }

    fn dump(&self, path: &Path, project: &Project, options: &Options) -> Result<()> {
        if version_compatibility(options) == version_compatibility::LEGACY_PPSF {
            let bytes = legacy_generator::generate_legacy_project(project)?;
            libresvip_core::io::write(path, bytes).at_path(path)?;
            return Ok(());
        }
        let ppsf_project = generator::PiaproStudioGenerator::new(options).generate_project(project)?;
        let text = ppsf_project.to_json()?;
        let buffer = write_stored_zip(PPSF_JSON_ENTRY, text.as_bytes());
        libresvip_core::io::write(path, buffer).at_path(path)?;
        Ok(())
    }
}

/// Reads `ppsf.json` from an in-memory ZIP container.
fn read_ppsf_json(content: &[u8]) -> Result<String> {
    let mut archive = zip::ZipArchive::new(Cursor::new(content))
        .map_err(|error| LibreSvipError::Validation(format!("invalid zip archive: {error}")))?;
    let mut entry = archive
        .by_name(PPSF_JSON_ENTRY)
        .map_err(|error| LibreSvipError::Validation(format!("missing {PPSF_JSON_ENTRY}: {error}")))?;
    let mut text = String::new();
    entry
        .read_to_string(&mut text)
        .map_err(|error| LibreSvipError::Validation(format!("cannot read {PPSF_JSON_ENTRY}: {error}")))?;
    Ok(text)
}

fn write_u16(output: &mut Vec<u8>, value: u16) {
    output.extend_from_slice(&value.to_le_bytes());
}

fn write_u32(output: &mut Vec<u8>, value: u32) {
    output.extend_from_slice(&value.to_le_bytes());
}

/// Writes a single stored entry the way `zipfile.ZipFile(buffer, "w")` +
/// `zf.writestr(name, bytes)` does: no flags, no extra field, DOS timestamp,
/// `create_system = 0` and `external_attr = 0o600 << 16`.
fn write_stored_zip(name: &str, data: &[u8]) -> Vec<u8> {
    let (date, time) = crate::ps_project::zip_aes::dos_date_time();
    let crc = crc32fast::hash(data);
    let name_bytes = name.as_bytes();
    let size = data.len() as u32;
    let mut output = Vec::with_capacity(30 + name_bytes.len() + data.len() + 46 + name_bytes.len() + 22);
    write_u32(&mut output, 0x0403_4b50);
    write_u16(&mut output, 20);
    write_u16(&mut output, 0);
    write_u16(&mut output, 0);
    write_u16(&mut output, time);
    write_u16(&mut output, date);
    write_u32(&mut output, crc);
    write_u32(&mut output, size);
    write_u32(&mut output, size);
    write_u16(&mut output, name_bytes.len() as u16);
    write_u16(&mut output, 0);
    output.extend_from_slice(name_bytes);
    output.extend_from_slice(data);
    let central_offset = output.len() as u32;
    write_u32(&mut output, 0x0201_4b50);
    write_u16(&mut output, 20);
    write_u16(&mut output, 20);
    write_u16(&mut output, 0);
    write_u16(&mut output, 0);
    write_u16(&mut output, time);
    write_u16(&mut output, date);
    write_u32(&mut output, crc);
    write_u32(&mut output, size);
    write_u32(&mut output, size);
    write_u16(&mut output, name_bytes.len() as u16);
    write_u16(&mut output, 0);
    write_u16(&mut output, 0);
    write_u16(&mut output, 0);
    write_u16(&mut output, 0);
    write_u32(&mut output, 0o600 << 16);
    write_u32(&mut output, 0);
    output.extend_from_slice(name_bytes);
    let central_size = output.len() as u32 - central_offset;
    write_u32(&mut output, 0x0605_4b50);
    write_u16(&mut output, 0);
    write_u16(&mut output, 0);
    write_u16(&mut output, 1);
    write_u16(&mut output, 1);
    write_u32(&mut output, central_size);
    write_u32(&mut output, central_offset);
    write_u16(&mut output, 0);
    output
}
