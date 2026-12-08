use crate::script::ScriptEntry;
#[cfg(not(target_os = "macos"))]
use notify_rust::Notification;
use std::process::Command;

/// Runs a script silently in a background thread and sends a desktop notification on completion.
pub fn run_script_background(script: ScriptEntry, args: Vec<String>, default_shell: String) {
    std::thread::spawn(move || {
        let rendered_body = apply_template_args(&script.body, &args);

        let (program, cmd_args) = build_command(&script.language, &default_shell, &rendered_body, &args);

        let output = Command::new(&program).args(&cmd_args).output();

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
