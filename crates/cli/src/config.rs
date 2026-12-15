//! Optional `.babbel.toml` workspace/user configuration loader.

use std::fs;
use std::path::PathBuf;

use crate::io::registry;

#[derive(Debug, Default)]
pub struct BabbelConfig {
    pub indent: Option<usize>,
    pub sort_keys: Option<bool>,
    pub schemas: Vec<(String, String)>,
}

impl BabbelConfig {
    /// Loads `.babbel.toml` from CWD (or parent directories), falling back to default if absent.
    pub fn load() -> Self {
        let Some(path) = find_config_file() else {
            return Self::default();
        };
        let Ok(content) = fs::read_to_string(&path) else {
            return Self::default();
        };
        let Some(toml_engine) = registry().get("toml") else {
            return Self::default();
        };
        let Ok(val) = toml_engine.parse_str(&content) else {
            return Self::default();
        };

        let mut cfg = Self::default();
        if let Some(i) = val.get("indent").and_then(|v| v.as_u64()) {
            cfg.indent = Some(i as usize);
        }
        if let Some(s) = val.get("sort_keys").and_then(|v| v.as_bool()) {
            cfg.sort_keys = Some(s);
        }
        if let Some(arr) = val.get("schemas").and_then(|v| v.as_array()) {
            for entry in arr {
                if let (Some(pat), Some(schema)) = (
                    entry.get("pattern").and_then(|v| v.as_str()),
                    entry.get("schema").and_then(|v| v.as_str()),
                ) {
                    cfg.schemas.push((pat.to_string(), schema.to_string()));
                }
            }
        }
        cfg
    }

    /// Finds a matching schema path for `filename` using simple suffix/substring glob matching.
    pub fn schema_for(&self, filename: &str) -> Option<&str> {
        for (pat, schema) in &self.schemas {
            let clean = pat.trim_start_matches('*');
            if filename.ends_with(clean) || filename == pat {
                return Some(schema.as_str());
            }
        }
        None
    }
}

fn find_config_file() -> Option<PathBuf> {
    let mut dir = std::env::current_dir().ok()?;
    loop {
        let candidate = dir.join(".babbel.toml");
        if candidate.is_file() {
            return Some(candidate);
        }
        if !dir.pop() {
            break;
        }
    }
    None
}
