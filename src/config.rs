use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct ThemeConfig {
    pub background: String,
    pub border: String,
    pub selection_bg: String,
    pub text: String,
    pub text_muted: String,
    pub text_dim: String,
    pub slot: String,
    pub args: String,
    pub category: String,
}

impl Default for ThemeConfig {
    fn default() -> Self {
        Self {
            background: "#1a1b26".to_string(),
            border: "#414868".to_string(),
            selection_bg: "#283457".to_string(),
            text: "#c0caf5".to_string(),
            text_muted: "#a9b1d6".to_string(),
            text_dim: "#565f89".to_string(),
            slot: "#7aa2f7".to_string(),
            args: "#7dcfff".to_string(),
            category: "#bb9af7".to_string(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Config {
    pub hotkey: String,
    pub scripts_dir: String,
    pub default_shell: String,
    pub cache_path: String,
    pub pinned: Vec<String>,
    pub theme: ThemeConfig,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            hotkey: "Ctrl+'".to_string(),
            scripts_dir: "~/.octox".to_string(),
            default_shell: "zsh".to_string(),
            cache_path: "~/.config/octox/cache.json".to_string(),
            pinned: Vec::new(),
            theme: ThemeConfig::default(),
        }
    }
}

impl Config {
    pub fn config_dir() -> PathBuf {
        let home = dirs::home_dir().unwrap_or_else(|| PathBuf::from("."));
        home.join(".config").join("octox")
    }

    pub fn config_file_path() -> PathBuf {
        Self::config_dir().join("config.toml")
    }

    pub fn scripts_dir_path(&self) -> PathBuf {
        expand_tilde(&self.scripts_dir)
    }

    pub fn cache_file_path(&self) -> PathBuf {
        expand_tilde(&self.cache_path)
    }

    /// Loads config from `~/.config/octox/config.toml`, creating defaults if missing.
    pub fn load_or_create() -> Self {
        let cfg_dir = Self::config_dir();
        let cfg_path = Self::config_file_path();

        if let Err(e) = fs::create_dir_all(&cfg_dir) {
            eprintln!("Failed to create config dir {}: {e}", cfg_dir.display());
        }

        let cfg = if cfg_path.exists() {
            match fs::read_to_string(&cfg_path) {
                Ok(raw) => toml::from_str::<Config>(&raw).unwrap_or_else(|e| {
                    eprintln!("Invalid config.toml, using defaults: {e}");
                    Config::default()
                }),
                Err(e) => {
                    eprintln!("Failed to read config.toml: {e}");
                    Config::default()
                }
            }
        } else {
            let default_cfg = Config::default();
            if let Ok(toml_str) = toml::to_string_pretty(&default_cfg) {
                let _ = fs::write(&cfg_path, toml_str);
            }
            default_cfg
        };

        // Ensure scripts directory exists and seed a sample script if empty.
        let scripts_dir = cfg.scripts_dir_path();
        if let Err(e) = fs::create_dir_all(&scripts_dir) {
            eprintln!("Failed to create scripts dir {}: {e}", scripts_dir.display());
        } else {
            seed_sample_if_empty(&scripts_dir);
        }

        cfg
    }
}

pub fn expand_tilde(path: &str) -> PathBuf {
    if let Some(rest) = path.strip_prefix("~/") {
        if let Some(home) = dirs::home_dir() {
            return home.join(rest);
        }
    } else if path == "~" {
        if let Some(home) = dirs::home_dir() {
            return home;
        }
    }
    PathBuf::from(path)
}

fn seed_sample_if_empty(scripts_dir: &Path) {
    let is_empty = fs::read_dir(scripts_dir)
        .map(|mut it| it.next().is_none())
        .unwrap_or(false);

    if is_empty {
        let sample = r#"Usage: $$hello [name]
Args: name (optional, defaults to world)
Description: Sample greeting script to verify octox
Category: examples

```bash
NAME="${1:-world}"
echo "Hello, $NAME!"
```
"#;
        let _ = fs::write(scripts_dir.join("hello.md"), sample);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_expand_tilde() {
        let expanded = expand_tilde("~/.octox");
        assert!(expanded.to_string_lossy().ends_with(".octox"));
        assert!(!expanded.to_string_lossy().starts_with('~'));

        let abs = expand_tilde("/tmp/octox");
        assert_eq!(abs, PathBuf::from("/tmp/octox"));
    }

    #[test]
    fn test_config_default_roundtrip() {
        let cfg = Config::default();
        let s = toml::to_string_pretty(&cfg).unwrap();
        let parsed: Config = toml::from_str(&s).unwrap();
        assert_eq!(parsed.hotkey, "Ctrl+'");
        assert_eq!(parsed.default_shell, "zsh");
    }
}
