use std::path::PathBuf;
use serde::{Deserialize, Serialize};
use mdx_dsp::{DspConfig, soundboard::SoundClipEntry};

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct AppSettings {
    pub selected_input: Option<String>,
    pub selected_output: Option<String>,
    pub dsp: DspConfig,
    pub destruction_preset: String,
    pub vocal_preset: String,
    pub nuclear_preset: String,
    pub soundboard_master_vol: f32,
    pub sound_clips: Vec<SoundClipEntry>,
}

impl Default for AppSettings {
    fn default() -> Self {
        Self {
            selected_input: None,
            selected_output: None,
            dsp: DspConfig::default(),
            destruction_preset: "MAX CLEAR DESTRUCTION".to_string(),
            vocal_preset: "COD LOBBY SCREAMER".to_string(),
            nuclear_preset: "LOUD".to_string(),
            soundboard_master_vol: 1.0,
            sound_clips: Vec::new(),
        }
    }
}

pub fn settings_file_path(android_data_dir: Option<&PathBuf>) -> Option<PathBuf> {
    if let Some(dir) = android_data_dir {
        return Some(dir.join("mdx_settings.json"));
    }
    #[cfg(not(target_os = "android"))]
    {
        if let Some(proj) = directories::ProjectDirs::from("com", "MCBoys", "MicDestructionX") {
            let dir = proj.config_dir();
            let _ = std::fs::create_dir_all(dir);
            return Some(dir.join("settings.json"));
        }
    }
    None
}

pub fn load_settings(android_data_dir: Option<&PathBuf>) -> AppSettings {
    if let Some(path) = settings_file_path(android_data_dir) {
        if let Ok(raw) = std::fs::read_to_string(path) {
            if let Ok(parsed) = serde_json::from_str::<AppSettings>(&raw) {
                return parsed;
            }
        }
    }
    AppSettings::default()
}

pub fn save_settings(android_data_dir: Option<&PathBuf>, settings: &AppSettings) {
    if let Some(path) = settings_file_path(android_data_dir) {
        if let Some(parent) = path.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        if let Ok(json) = serde_json::to_string_pretty(settings) {
            let _ = std::fs::write(path, json);
        }
    }
}
