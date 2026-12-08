use crate::script::ScriptEntry;

#[derive(Debug, Clone)]
pub struct ParsedInput<'a> {
    pub matches: Vec<&'a ScriptEntry>,
    pub args: Vec<String>,
    pub is_slot_mode: bool,
}

/// Parses the single command bar input into matching scripts and trailing arguments.
///
/// - If the first token is a positive integer `N` (e.g. `1` or `1 staging --dry-run`),
///   it selects the script at slot `N` directly and parses the rest as arguments.
/// - Otherwise, it fuzzy/substring-matches the first token against script names/descriptions
///   and treats any remaining tokens as arguments.
pub fn parse_input<'a>(input: &str, scripts: &'a [ScriptEntry]) -> ParsedInput<'a> {
    let trimmed = input.trim_start();
    if trimmed.is_empty() {
        return ParsedInput {
            matches: scripts.iter().collect(),
            args: Vec::new(),
            is_slot_mode: false,
        };
    }

    let (first_tok, rest) = split_first_token(trimmed);
    let args = parse_args(rest);

    if let Ok(slot_num) = first_tok.parse::<usize>() {
        if slot_num > 0 {
            let matches = scripts
                .iter()
                .filter(|s| s.slot == Some(slot_num))
                .collect();
            return ParsedInput {
                matches,
                args,
                is_slot_mode: true,
            };
        }
    }

    let query = first_tok.to_ascii_lowercase();
    let mut scored: Vec<(i32, &'a ScriptEntry)> = scripts
        .iter()
        .filter_map(|s| score_script(s, &query).map(|score| (score, s)))
        .collect();

    scored.sort_by(|a, b| {
        b.0.cmp(&a.0)
            .then_with(|| a.1.slot.unwrap_or(usize::MAX).cmp(&b.1.slot.unwrap_or(usize::MAX)))
    });

    ParsedInput {
        matches: scored.into_iter().map(|(_, s)| s).collect(),
        args,
        is_slot_mode: false,
    }
}

fn split_first_token(s: &str) -> (&str, &str) {
    match s.find(char::is_whitespace) {
        Some(idx) => (&s[..idx], s[idx..].trim_start()),
        None => (s, ""),
    }
}

fn parse_args(rest: &str) -> Vec<String> {
    if rest.trim().is_empty() {
        return Vec::new();
    }
    shell_words::split(rest)
        .unwrap_or_else(|_| rest.split_whitespace().map(str::to_string).collect())
}

fn score_script(script: &ScriptEntry, query: &str) -> Option<i32> {
    let name = script.name.to_ascii_lowercase();
    if name == query {
        return Some(1000);
    }
    if name.starts_with(query) {
        return Some(500);
    }
    if name.contains(query) {
        return Some(300);
    }
    if fuzzy_subsequence(&name, query) {
        return Some(150);
    }
    let desc = script.description.to_ascii_lowercase();
    if desc.contains(query) {
        return Some(50);
    }
    let cat = script.category.to_ascii_lowercase();
    if cat.contains(query) {
        return Some(25);
    }
    None
}

fn fuzzy_subsequence(haystack: &str, needle: &str) -> bool {
    let mut needle_chars = needle.chars();
    let mut current = match needle_chars.next() {
        Some(c) => c,
        None => return true,
    };
    for h in haystack.chars() {
        if h == current {
            match needle_chars.next() {
                Some(c) => current = c,
                None => return true,
            }
        }
    }
    false
}

/// If `input` is a positive slot number followed by a single space (e.g. `"1 "`)
/// and a script is assigned to that slot, returns `Some("<script_name> ")`.
pub fn expand_slot_prefix(input: &str, scripts: &[ScriptEntry]) -> Option<String> {
    let trimmed_start = input.trim_start();
    let num_str = trimmed_start.strip_suffix(' ')?;
    if num_str.is_empty() || !num_str.chars().all(|c| c.is_ascii_digit()) {
        return None;
    }
    let slot_num = num_str.parse::<usize>().ok()?;
    if slot_num == 0 {
        return None;
    }
    scripts
        .iter()
        .find(|s| s.slot == Some(slot_num))
        .map(|s| format!("{} ", s.name))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    fn sample_scripts() -> Vec<ScriptEntry> {
        vec![
            ScriptEntry {
                name: "deploy".to_string(),
                usage: "$$deploy [env]".to_string(),
                args_spec: "env".to_string(),
                description: "Deploy app".to_string(),
                category: "ops".to_string(),
                language: "bash".to_string(),
                body: "echo $1".to_string(),
                source_path: PathBuf::from("deploy.md"),
                slot: Some(1),
            },
            ScriptEntry {
                name: "hello".to_string(),
                usage: "$$hello [name]".to_string(),
                args_spec: "name".to_string(),
                description: "Say hello".to_string(),
                category: "examples".to_string(),
                language: "bash".to_string(),
                body: "echo $1".to_string(),
                source_path: PathBuf::from("hello.md"),
                slot: Some(2),
            },
        ]
    }

    #[test]
    fn test_numeric_slot_with_args() {
        let scripts = sample_scripts();
        let parsed = parse_input("1 staging \"dry run\"", &scripts);
        assert!(parsed.is_slot_mode);
        assert_eq!(parsed.matches.len(), 1);
        assert_eq!(parsed.matches[0].name, "deploy");
        assert_eq!(parsed.args, vec!["staging", "dry run"]);
    }

    #[test]
    fn test_name_lookup_with_args() {
        let scripts = sample_scripts();
        let parsed = parse_input("hel world", &scripts);
        assert!(!parsed.is_slot_mode);
        assert_eq!(parsed.matches.len(), 1);
        assert_eq!(parsed.matches[0].name, "hello");
        assert_eq!(parsed.args, vec!["world"]);
    }

    #[test]
    fn test_expand_slot_prefix() {
        let scripts = sample_scripts();
        assert_eq!(
            expand_slot_prefix("1 ", &scripts),
            Some("deploy ".to_string())
        );
        assert_eq!(
            expand_slot_prefix("2 ", &scripts),
            Some("hello ".to_string())
        );
        assert_eq!(expand_slot_prefix("99 ", &scripts), None);
        assert_eq!(expand_slot_prefix("0 ", &scripts), None);
        assert_eq!(expand_slot_prefix("1", &scripts), None);
        assert_eq!(expand_slot_prefix("1 foo", &scripts), None);
    }
}
