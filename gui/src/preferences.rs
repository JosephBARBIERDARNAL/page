use directories::ProjectDirs;
use page_validation::{SafetyLimits, ValidationProfile};
use serde::{Deserialize, Serialize};
use std::{io, path::PathBuf};
use tempfile::NamedTempFile;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, Serialize, Deserialize)]
pub enum Appearance {
    #[default]
    System,
    Light,
    Dark,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, Serialize, Deserialize)]
pub enum Format {
    #[default]
    Text,
    Json,
    Html,
    Csv,
}

impl Format {
    pub fn extension(self) -> &'static str {
        match self {
            Self::Text => "txt",
            Self::Json => "json",
            Self::Html => "html",
            Self::Csv => "csv",
        }
    }
}

// One definition drives both the settings form and the engine options.
macro_rules! limits {
    ($($label:literal => $get:ident, $set:ident;)+) => {
        pub const LABELS: &[&str] = &[$($label,)+];
        pub fn defaults() -> Vec<String> {
            let limits = SafetyLimits::default();
            vec![$(limits.$get().to_string(),)+]
        }
        pub fn parse(values: &[String]) -> Result<SafetyLimits, &'static str> {
            let mut fields = values.iter();
            Ok(SafetyLimits::default()$(.$set(fields.next().and_then(|v| v.parse().ok()).filter(|v| *v > 0).ok_or($label)?))+)
        }
    };
}
limits! {
    "Input file (bytes)" => max_input_size, with_max_input_size;
    "Decoded stream (bytes)" => max_decoded_stream_size, with_max_decoded_stream_size;
    "Total content and fonts (bytes)" => max_total_decoded_content_size, with_max_total_decoded_content_size;
    "Form invocations" => max_form_invocations, with_max_form_invocations;
    "Indirect objects" => max_object_count, with_max_object_count;
    "Reference depth (levels)" => max_reference_depth, with_max_reference_depth;
    "Cross-reference revisions" => max_xref_revisions, with_max_xref_revisions;
    "Table span (rows or columns)" => max_table_span, with_max_table_span;
    "Table rows" => max_table_grid_rows, with_max_table_grid_rows;
    "Table columns" => max_table_grid_columns, with_max_table_grid_columns;
    "Table cells" => max_table_grid_cells, with_max_table_grid_cells;
    "Unicode mappings per CMap" => max_unicode_cmap_mappings, with_max_unicode_cmap_mappings;
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Preferences {
    pub language: crate::i18n::Language,
    pub appearance: Appearance,
    pub contrast: bool,
    pub font: u16,
    pub profile: Option<ValidationProfile>,
    pub automatic: bool,
    pub watch: bool,
    pub remember: bool,
    pub recent: Vec<PathBuf>,
    pub concurrency: usize,
    pub limits: Vec<String>,
    pub private: bool,
    pub format: Format,
    pub directory: Option<PathBuf>,
}

impl Default for Preferences {
    fn default() -> Self {
        Self {
            language: Default::default(),
            appearance: Appearance::System,
            contrast: false,
            font: 16,
            profile: None,
            automatic: true,
            watch: false,
            remember: false,
            recent: Vec::new(),
            concurrency: 2,
            limits: defaults(),
            private: true,
            format: Format::Text,
            directory: None,
        }
    }
}

pub fn directory() -> io::Result<PathBuf> {
    #[cfg(feature = "driver")]
    if let Some(path) = std::env::var_os("PAGE_DRIVER_CONFIG") {
        std::fs::create_dir_all(&path)?;
        return Ok(path.into());
    }
    let path = ProjectDirs::from("io", "page", "page-desktop")
        .ok_or_else(|| io::Error::other("No preferences directory"))?
        .config_dir()
        .to_owned();
    std::fs::create_dir_all(&path)?;
    Ok(path)
}

impl Preferences {
    pub fn load() -> Self {
        let mut prefs: Self = directory()
            .ok()
            .and_then(|dir| std::fs::read(dir.join("preferences.json")).ok())
            .and_then(|bytes| serde_json::from_slice(&bytes).ok())
            .unwrap_or_default();
        if parse(&prefs.limits).is_err() {
            prefs.limits = defaults();
        }
        prefs.concurrency = prefs.concurrency.clamp(1, 8);
        prefs.font = prefs.font.clamp(14, 24);
        if !prefs.remember {
            prefs.recent.clear();
        }
        prefs
    }

    pub fn save(&self) -> io::Result<()> {
        let dir = directory()?;
        let file = NamedTempFile::new_in(&dir)?;
        serde_json::to_writer_pretty(&file, self)?;
        file.persist(dir.join("preferences.json"))?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn rejects_invalid_bounds_individually() {
        let mut fields = defaults();
        assert_eq!(
            parse(&fields).unwrap().max_input_size(),
            SafetyLimits::DEFAULT_MAX_INPUT_SIZE
        );
        for (ix, label) in LABELS.iter().enumerate() {
            for invalid in ["", "0", "-1", "3.5", "18446744073709551616"] {
                fields[ix] = invalid.into();
                assert_eq!(parse(&fields).unwrap_err(), *label);
            }
            fields[ix] = "10".into();
        }
        assert_eq!(parse(&fields).unwrap().max_unicode_cmap_mappings(), 10);
    }
}
