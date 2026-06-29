use std::collections::BTreeSet;
use std::fs;
use std::path::{Component, Path, PathBuf};

use anyhow::{bail, Context, Result};
use serde::{Deserialize, Serialize};

use crate::runtime::RuntimeConfig;

pub const DEFAULT_CONFIG_PATH: &str = ".photon/config.json";

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct RuntimePolicyConfig {
    #[serde(default = "default_dry_run")]
    pub dry_run: bool,
    #[serde(default)]
    pub allowed_commands: Vec<String>,
    #[serde(default)]
    pub writable_paths: Vec<String>,
}

impl RuntimePolicyConfig {
    pub fn load_or_default(path: impl AsRef<Path>) -> Result<Self> {
        let path = path.as_ref();
        if !path.exists() {
            return Ok(Self::default());
        }

        let input = fs::read_to_string(path)
            .with_context(|| format!("read runtime config {}", path.display()))?;
        serde_json::from_str(&input)
            .with_context(|| format!("parse runtime config JSON {}", path.display()))
    }

    pub fn write_default(path: impl AsRef<Path>) -> Result<Self> {
        let path = path.as_ref();
        let config = Self::default();
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)
                .with_context(|| format!("create config directory {}", parent.display()))?;
        }
        fs::write(path, serde_json::to_string_pretty(&config)?)
            .with_context(|| format!("write runtime config {}", path.display()))?;
        Ok(config)
    }

    pub fn to_runtime_config(&self, root: impl Into<PathBuf>) -> Result<RuntimeConfig> {
        let root = root.into();
        let mut config = RuntimeConfig::safe(root);
        config.dry_run = self.dry_run;
        config.command_allowlist = self
            .allowed_commands
            .iter()
            .cloned()
            .collect::<BTreeSet<_>>();
        config.writable_paths = self
            .writable_paths
            .iter()
            .map(|path| validate_relative_path(path))
            .collect::<Result<Vec<_>>>()?;
        Ok(config)
    }
}

impl Default for RuntimePolicyConfig {
    fn default() -> Self {
        Self {
            dry_run: true,
            allowed_commands: Vec::new(),
            writable_paths: Vec::new(),
        }
    }
}

fn default_dry_run() -> bool {
    true
}

fn validate_relative_path(path: &str) -> Result<PathBuf> {
    if path.trim().is_empty() {
        bail!("writable path cannot be empty");
    }

    let path_buf = PathBuf::from(path);
    if path_buf.components().any(|component| {
        matches!(
            component,
            Component::ParentDir | Component::Prefix(_) | Component::RootDir
        )
    }) {
        bail!("unsafe writable path in runtime config: {path}");
    }

    Ok(path_buf)
}
