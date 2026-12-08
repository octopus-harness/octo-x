use crate::config::Config;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ScriptEntry {
    pub name: String,
    pub usage: String,
    pub args_spec: String,
    pub description: String,
    pub category: String,
    pub language: String,
    pub body: String,
    pub source_path: PathBuf,
    pub slot: Option<usize>,
}

/// Parses an octo-run style markdown file into a `ScriptEntry`.
pub fn parse_script_markdown(path: &Path, content: &str) -> Option<ScriptEntry> {
    let fallback_name = path
        .file_stem()
        .map(|s| s.to_string_lossy().to_string())
        .unwrap_or_else(|| "unnamed".to_string());

    let mut usage = String::new();
    let mut args_spec = "-".to_string();
    let mut description = String::new();
    let mut category = "Uncategorized".to_string();

    let mut lines = content.lines().peekable();

    // Parse 4-line (or partial) octo-run header at top of file.
    while let Some(&line) = lines.peek() {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            lines.next();
            if !usage.is_empty() || !description.is_empty() {
                break;
            }
            continue;
        }
        if let Some((key, val)) = trimmed.split_once(':') {
            let key_lower = key.trim().to_ascii_lowercase();
            let val_trimmed = val.trim();
            match key_lower.as_str() {
                "usage" => {
                    usage = val_trimmed.to_string();
                    lines.next();
                }
                "args" => {
                    args_spec = val_trimmed.to_string();
                    lines.next();
                }
                "description" => {
                    description = val_trimmed.to_string();
                    lines.next();
                }
                "category" => {
                    if !val_trimmed.is_empty() && val_trimmed != "-" {
                        category = val_trimmed.to_string();
                    }
                    lines.next();
                }
                _ => break,
            }
        } else {
            break;
        }
    }

    let name = extract_name_from_usage(&usage).unwrap_or(fallback_name);
    if usage.is_empty() {
        usage = format!("$${name}");
    }

    // Extract the first fenced code block.
    let (language, body) = extract_first_code_block(content)?;

    Some(ScriptEntry {
        name,
        usage,
        args_spec,
        description,
        category,
        language,
        body,
        source_path: path.to_path_buf(),
        slot: None,
    })
}

fn extract_name_from_usage(usage: &str) -> Option<String> {
    let first_tok = usage.split_whitespace().next()?;
    let cleaned = first_tok.trim_start_matches('$');
    if cleaned.is_empty() {
        None
    } else {
        Some(cleaned.to_string())
    }
}

fn extract_first_code_block(content: &str) -> Option<(String, String)> {
    let mut in_block = false;
    let mut lang = String::new();
    let mut body_lines = Vec::new();

    for line in content.lines() {
        let trimmed = line.trim_start();
        if !in_block {
            if let Some(rest) = trimmed.strip_prefix("```") {
                in_block = true;
                lang = rest.trim().to_ascii_lowercase();
            }
        } else if trimmed.starts_with("```") {
            return Some((lang, body_lines.join("\n")));
        } else {
            body_lines.push(line);
        }
    }

    None
}

/// Loads scripts from `~/.config/octox/cache.json` if present, otherwise scans `~/.octox/*.md`.
pub fn load_or_init_scripts(config: &Config) -> Vec<ScriptEntry> {
    let cache_path = config.cache_file_path();
    if cache_path.exists() {
        if let Ok(raw) = fs::read_to_string(&cache_path) {
            if let Ok(mut cached) = serde_json::from_str::<Vec<ScriptEntry>>(&raw) {
                assign_slots(&mut cached, &config.pinned);
                return cached;
            }
        }
    }

    reload_scripts(config)
}

/// Scans `~/.octox/*.md`, parses all valid scripts, assigns slots, and writes `cache.json`.
pub fn reload_scripts(config: &Config) -> Vec<ScriptEntry> {
    let scripts_dir = config.scripts_dir_path();
    let mut entries = Vec::new();

    if let Ok(read_dir) = fs::read_dir(&scripts_dir) {
        for entry in read_dir.flatten() {
            let path = entry.path();
            if path.is_file() && path.extension().and_then(|e| e.to_str()) == Some("md") {
                if let Ok(content) = fs::read_to_string(&path) {
                    if let Some(script) = parse_script_markdown(&path, &content) {
                        entries.push(script);
                    }
                }
            }
        }
    }

    assign_slots(&mut entries, &config.pinned);
    save_cache(&config.cache_file_path(), &entries);
    entries
}

pub fn save_cache(cache_path: &Path, entries: &[ScriptEntry]) {
    if let Some(parent) = cache_path.parent() {
        let _ = fs::create_dir_all(parent);
    }
    if let Ok(json) = serde_json::to_string_pretty(entries) {
        let _ = fs::write(cache_path, json);
    }
}

fn assign_slots(entries: &mut Vec<ScriptEntry>, pinned: &[String]) {
    let mut pin_rank: HashMap<&str, usize> = HashMap::new();
    for (idx, name) in pinned.iter().enumerate() {
        pin_rank.entry(name.as_str()).or_insert(idx);
    }

    entries.sort_by(|a, b| {
        let ra = pin_rank.get(a.name.as_str()).copied();
        let rb = pin_rank.get(b.name.as_str()).copied();
        match (ra, rb) {
            (Some(ia), Some(ib)) => ia.cmp(&ib),
            (Some(_), None) => std::cmp::Ordering::Less,
            (None, Some(_)) => std::cmp::Ordering::Greater,
            (None, None) => a.name.to_lowercase().cmp(&b.name.to_lowercase()),
        }
    });

    for (idx, entry) in entries.iter_mut().enumerate() {
        if pin_rank.contains_key(entry.name.as_str()) {
            entry.slot = Some(idx + 1);
        } else {
            entry.slot = None;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_parse_octo_run_markdown() {
        let md = r#"Usage: $$deploy [env]
Args: env (staging|production)
Description: Deploy service to target environment
Category: ops

Some notes here.

```bash
echo "Deploying $1"
```
"#;
        let entry = parse_script_markdown(Path::new("/tmp/deploy.md"), md).unwrap();
        assert_eq!(entry.name, "deploy");
        assert_eq!(entry.usage, "$$deploy [env]");
        assert_eq!(entry.args_spec, "env (staging|production)");
        assert_eq!(entry.description, "Deploy service to target environment");
        assert_eq!(entry.category, "ops");
        assert_eq!(entry.language, "bash");
        assert_eq!(entry.body, "echo \"Deploying $1\"");
    }

    #[test]
    fn test_assign_slots_pinned_first() {
        let make = |name: &str| ScriptEntry {
            name: name.to_string(),
            usage: String::new(),
            args_spec: "-".to_string(),
            description: String::new(),
            category: "Uncategorized".to_string(),
            language: "bash".to_string(),
            body: "echo hi".to_string(),
            source_path: PathBuf::from(format!("{name}.md")),
            slot: None,
        };

        let mut list = vec![make("zeta"), make("alpha"), make("deploy")];
        assign_slots(&mut list, &["zeta".to_string(), "deploy".to_string()]);
        assert_eq!(list[0].name, "zeta");
        assert_eq!(list[0].slot, Some(1));
        assert_eq!(list[1].name, "deploy");
        assert_eq!(list[1].slot, Some(2));
        assert_eq!(list[2].name, "alpha");
        assert_eq!(list[2].slot, None);
    }
}
