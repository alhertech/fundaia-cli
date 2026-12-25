use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use serde::de::DeserializeOwned;
use serde::Serialize;

use crate::config::config_path;

pub fn path_of(name: &str) -> Option<PathBuf> {
    Some(beside(&config_path().ok()?, name))
}

pub fn beside(config: &Path, name: &str) -> PathBuf {
    config.with_file_name(name)
}

pub fn read<T: DeserializeOwned + Default>(path: &Path) -> T {
    std::fs::read_to_string(path)
        .ok()
        .and_then(|text| basic_toml::from_str(&text).ok())
        .unwrap_or_default()
}

pub fn write<T: Serialize>(path: &Path, value: &T) -> Option<()> {
    let directory = path.parent()?;
    std::fs::create_dir_all(directory).ok()?;
    std::fs::write(path, basic_toml::to_string(value).ok()?).ok()
}

pub fn now_seconds() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|since| since.as_secs())
        .unwrap_or(0)
}
