use crate::script::ScriptEntry;
#[cfg(not(target_os = "macos"))]
use notify_rust::Notification;
use std::process::Command;
use std::sync::OnceLock;

/// Runs a script silently in a background thread and sends a desktop notification on completion.
pub fn run_script_background(script: ScriptEntry, args: Vec<String>, default_shell: String) {
    std::thread::spawn(move || {
        let rendered_body = apply_template_args(&script.body, &args);

        let (program, cmd_args) = build_command(&script.language, &default_shell, &rendered_body, &args);

        let output = Command::new(&program)
            .args(&cmd_args)
            .env("PATH", resolved_path())
            .output();

        match output {
            Ok(out) => {
                let stdout = String::from_utf8_lossy(&out.stdout).trim().to_string();
                let stderr = String::from_utf8_lossy(&out.stderr).trim().to_string();

                if out.status.success() {
                    let summary = format!("octox: {} succeeded", script.name);
                    let body = if stdout.is_empty() {
                        "Completed with exit code 0.".to_string()
                    } else {
                        truncate_preview(&stdout, 200)
                    };
                    send_notification(&summary, &body);
                } else {
                    let code = out
                        .status
                        .code()
                        .map(|c| c.to_string())
                        .unwrap_or_else(|| "signal".to_string());
                    let summary = format!("octox: {} failed (exit {})", script.name, code);
                    let detail = if !stderr.is_empty() {
                        stderr
                    } else if !stdout.is_empty() {
                        stdout
                    } else {
                        "No output captured.".to_string()
                    };
                    send_notification(&summary, &truncate_preview(&detail, 200));
                }
            }
            Err(e) => {
                let summary = format!("octox: {} failed to start", script.name);
                send_notification(&summary, &format!("{program}: {e}"));
            }
        }
    });
}

fn build_command(
    language: &str,
    default_shell: &str,
    body: &str,
    args: &[String],
) -> (String, Vec<String>) {
    match language {
        "python" | "python3" => {
            let mut cmd_args = vec!["-c".to_string(), body.to_string()];
            cmd_args.extend(args.iter().cloned());
            ("python3".to_string(), cmd_args)
        }
        "bash" | "sh" | "zsh" => {
            let mut cmd_args = vec!["-c".to_string(), body.to_string(), "--".to_string()];
            cmd_args.extend(args.iter().cloned());
            (language.to_string(), cmd_args)
        }
        _ => {
            let shell = if default_shell.trim().is_empty() {
                "zsh"
            } else {
                default_shell.trim()
            };
            let mut cmd_args = vec!["-c".to_string(), body.to_string(), "--".to_string()];
            cmd_args.extend(args.iter().cloned());
            (shell.to_string(), cmd_args)
        }
    }
}

fn apply_template_args(body: &str, args: &[String]) -> String {
    let mut out = body.replace("{{args}}", &args.join(" "));
    for (idx, val) in args.iter().enumerate() {
        let placeholder = format!("{{{{{}}}}}", idx + 1);
        out = out.replace(&placeholder, val);
    }
    out
}

fn truncate_preview(s: &str, max_chars: usize) -> String {
    let mut chars = s.chars();
    let preview: String = chars.by_ref().take(max_chars).collect();
    if chars.next().is_some() {
        format!("{preview}…")
    } else {
        preview
    }
}

fn send_notification(summary: &str, body: &str) {
    #[cfg(target_os = "macos")]
    {
        eprintln!("{summary}: {body}");
    }
    #[cfg(not(target_os = "macos"))]
    {
        if let Err(e) = Notification::new().summary(summary).body(body).show() {
            eprintln!("Notification error ({summary}): {e}");
        }
    }
}

/// Returns the user's login shell PATH augmented with common user/Homebrew directories.
fn resolved_path() -> &'static str {
    static PATH_CACHE: OnceLock<String> = OnceLock::new();
    PATH_CACHE.get_or_init(|| {
        let shell = std::env::var("SHELL")
            .ok()
            .filter(|s| !s.trim().is_empty())
            .unwrap_or_else(|| "/bin/zsh".to_string());

        let login_path = Command::new(&shell)
            .args(["-lc", "printf '%s' \"$PATH\""])
            .output()
            .ok()
            .filter(|o| o.status.success())
            .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string())
            .filter(|s| !s.is_empty());

        let base_path = login_path
            .or_else(|| std::env::var("PATH").ok())
            .unwrap_or_default();

        let mut extra = vec![
            "/opt/homebrew/bin".to_string(),
            "/opt/homebrew/sbin".to_string(),
            "/usr/local/bin".to_string(),
        ];
        if let Some(home) = dirs::home_dir() {
            extra.push(home.join(".local/bin").to_string_lossy().into_owned());
            extra.push(home.join(".cargo/bin").to_string_lossy().into_owned());
        }

        merge_paths(&base_path, &extra)
    })
}

fn merge_paths(base: &str, extra: &[String]) -> String {
    let mut seen = Vec::new();
    for entry in base.split(':').chain(extra.iter().map(String::as_str)) {
        if !entry.is_empty() && !seen.iter().any(|existing| existing == entry) {
            seen.push(entry.to_string());
        }
    }
    seen.join(":")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_merge_paths_preserves_order_and_deduplicates() {
        let base = "/usr/bin:/bin:/opt/homebrew/bin";
        let extra = vec![
            "/opt/homebrew/bin".to_string(),
            "/usr/local/bin".to_string(),
            "".to_string(),
        ];
        assert_eq!(
            merge_paths(base, &extra),
            "/usr/bin:/bin:/opt/homebrew/bin:/usr/local/bin"
        );
    }
}
