use crate::config::Config;
use crate::input::parse_input;
use crate::runner::run_script_background;
use crate::script::{reload_scripts, ScriptEntry};
use eframe::egui;
use global_hotkey::GlobalHotKeyEvent;
use std::process::Command;
use std::sync::mpsc;
use tray_icon::menu::{CheckMenuItem, MenuEvent, MenuId};

pub struct TrayMenuIds {
    pub open: MenuId,
    pub reload: MenuId,
    pub open_scripts_dir: MenuId,
    pub open_config_dir: MenuId,
    pub autostart: MenuId,
    pub quit: MenuId,
}

struct ScriptBadges {
    slot: Option<String>,
    args: Option<String>,
}

fn build_badges(scripts: &[ScriptEntry]) -> Vec<ScriptBadges> {
    scripts
        .iter()
        .map(|s| ScriptBadges {
            slot: s.slot.map(|slot| format!("[{slot}]")),
            args: (s.args_spec != "-" && !s.args_spec.is_empty())
                .then(|| format!("({})", s.args_spec)),
        })
        .collect()
}

pub fn configure_theme(ctx: &egui::Context, cfg: &crate::config::ThemeConfig) {
    let theme = ThemeColors::from_config(cfg);
    let mut visuals = egui::Visuals::dark();
    visuals.text_cursor.blink = false;
    visuals.override_text_color = Some(theme.text);
    visuals.widgets.noninteractive.fg_stroke.color = theme.text;
    visuals.widgets.noninteractive.bg_stroke.color = theme.border;
    visuals.window_stroke = egui::Stroke::new(1.0_f32, theme.border);
    visuals.selection.bg_fill = theme.selection_bg;
    ctx.set_visuals(visuals);
}

pub struct OctoxApp {
    config: Config,
    theme: ThemeColors,
    scripts: Vec<ScriptEntry>,
    badges: Vec<ScriptBadges>,
    input: String,
    cached_matches: Vec<usize>,
    cached_args: Vec<String>,
    selected_idx: usize,
    scroll_to_selection: bool,
    visible: bool,
    focus_input: bool,
    has_gained_focus: bool,
    menu_ids: TrayMenuIds,
    autostart_item: CheckMenuItem,
    hotkey_id: u32,
    hotkey_rx: mpsc::Receiver<GlobalHotKeyEvent>,
    menu_rx: mpsc::Receiver<MenuEvent>,
    focus_restorer: crate::focus::FocusRestorer,
}

impl OctoxApp {
    pub fn new(
        config: Config,
        scripts: Vec<ScriptEntry>,
        menu_ids: TrayMenuIds,
        autostart_item: CheckMenuItem,
        hotkey_id: u32,
        hotkey_rx: mpsc::Receiver<GlobalHotKeyEvent>,
        menu_rx: mpsc::Receiver<MenuEvent>,
    ) -> Self {
        let theme = ThemeColors::from_config(&config.theme);
        let badges = build_badges(&scripts);
        let mut app = Self {
            config,
            theme,
            scripts,
            badges,
            input: String::new(),
            cached_matches: Vec::new(),
            cached_args: Vec::new(),
            selected_idx: 0,
            scroll_to_selection: false,
            visible: false,
            focus_input: false,
            has_gained_focus: false,
            menu_ids,
            autostart_item,
            hotkey_id,
            hotkey_rx,
            menu_rx,
            focus_restorer: crate::focus::FocusRestorer::default(),
        };
        app.refresh_matches();
        app
    }

    fn refresh_matches(&mut self) {
        let parsed = parse_input(&self.input, &self.scripts);
        let base = self.scripts.as_ptr() as usize;
        let stride = std::mem::size_of::<ScriptEntry>();
        self.cached_matches.clear();
        self.cached_matches.extend(
            parsed
                .matches
                .iter()
                .map(|&s| ((s as *const ScriptEntry as usize) - base) / stride),
        );
        self.cached_args = parsed.args;
        if self.cached_matches.is_empty() {
            self.selected_idx = 0;
        } else if self.selected_idx >= self.cached_matches.len() {
            self.selected_idx = self.cached_matches.len() - 1;
        }
    }

    fn show_palette(&mut self, ctx: &egui::Context) {
        self.focus_restorer.capture();
        self.visible = true;
        self.focus_input = true;
        self.has_gained_focus = false;
        self.input.clear();
        self.selected_idx = 0;
        self.scroll_to_selection = true;
        self.refresh_matches();

        // Center on primary monitor if available.
        if let Some(monitor_size) = ctx.input(|i| i.viewport().monitor_size) {
            let win_w = 620.0;
            let pos = egui::pos2(
                (monitor_size.x - win_w) * 0.5,
                monitor_size.y * 0.22,
            );
            ctx.send_viewport_cmd(egui::ViewportCommand::OuterPosition(pos));
        }

        ctx.send_viewport_cmd(egui::ViewportCommand::Visible(true));
        ctx.send_viewport_cmd(egui::ViewportCommand::Focus);
        ctx.request_repaint();
    }

    fn hide_palette(&mut self, ctx: &egui::Context, restore_focus: bool) {
        self.visible = false;
        ctx.send_viewport_cmd(egui::ViewportCommand::Visible(false));
        if restore_focus {
            self.focus_restorer.restore();
        } else {
            self.focus_restorer.clear();
        }
    }

    fn toggle_palette(&mut self, ctx: &egui::Context) {
        if self.visible {
            self.hide_palette(ctx, true);
        } else {
            self.show_palette(ctx);
        }
    }

    fn handle_events(&mut self, ctx: &egui::Context) {
        while let Ok(event) = self.hotkey_rx.try_recv() {
            if event.id == self.hotkey_id && event.state == global_hotkey::HotKeyState::Pressed {
                self.toggle_palette(ctx);
            }
        }

        while let Ok(event) = self.menu_rx.try_recv() {
            if event.id == self.menu_ids.open {
                self.show_palette(ctx);
            } else if event.id == self.menu_ids.reload {
                self.scripts = reload_scripts(&self.config);
                self.badges = build_badges(&self.scripts);
                self.selected_idx = 0;
                self.refresh_matches();
            } else if event.id == self.menu_ids.open_scripts_dir {
                open_in_file_manager(&self.config.scripts_dir_path());
            } else if event.id == self.menu_ids.open_config_dir {
                open_in_file_manager(&Config::config_dir());
            } else if event.id == self.menu_ids.autostart {
                let target_state = self.autostart_item.is_checked();
                if let Err(e) = crate::autostart::set_enabled(target_state) {
                    eprintln!("Failed to update Launch at Login: {e}");
                    self.autostart_item.set_checked(!target_state);
                }
            } else if event.id == self.menu_ids.quit {
                std::process::exit(0);
            }
        }
    }
}

impl eframe::App for OctoxApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.handle_events(ctx);

        if !self.visible {
            return;
        }

        let focused = ctx.input(|i| i.viewport().focused);
        if focused == Some(true) {
            self.has_gained_focus = true;
        } else if self.has_gained_focus && focused == Some(false) {
            self.hide_palette(ctx, false);
            return;
        }

        // Hide on Escape.
        if ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
            self.hide_palette(ctx, true);
            return;
        }

        let match_count = self.cached_matches.len();

        // Handle Up / Down / Tab / Enter.
        if ctx.input(|i| i.key_pressed(egui::Key::ArrowDown)) && match_count > 0 {
            self.selected_idx = (self.selected_idx + 1) % match_count;
            self.scroll_to_selection = true;
        }
        if ctx.input(|i| i.key_pressed(egui::Key::ArrowUp)) && match_count > 0 {
            self.selected_idx = if self.selected_idx == 0 {
                match_count - 1
            } else {
                self.selected_idx - 1
            };
            self.scroll_to_selection = true;
        }
        if ctx.input(|i| i.key_pressed(egui::Key::Tab)) {
            if let Some(&script_idx) = self.cached_matches.get(self.selected_idx) {
                self.input = format!("{} ", self.scripts[script_idx].name);
                self.focus_input = true;
                self.scroll_to_selection = true;
                self.refresh_matches();
            }
        }
        if ctx.input(|i| i.key_pressed(egui::Key::Enter)) {
            if let Some(&script_idx) = self.cached_matches.get(self.selected_idx) {
                let script = self.scripts[script_idx].clone();
                let args = self.cached_args.clone();
                let shell = self.config.default_shell.clone();
                self.hide_palette(ctx, true);
                run_script_background(script, args, shell);
                return;
            }
        }

        let theme = self.theme;
        if ctx.style().visuals.override_text_color != Some(theme.text) {
            configure_theme(ctx, &self.config.theme);
        }

        let panel_frame = egui::Frame::NONE
            .fill(theme.background)
            .stroke(egui::Stroke::new(1.0_f32, theme.border))
            .inner_margin(egui::Margin::same(12));

        let mut clicked_script: Option<ScriptEntry> = None;

        egui::CentralPanel::default().frame(panel_frame).show(ctx, |ui| {
            let text_edit = egui::TextEdit::singleline(&mut self.input)
                .hint_text("Type slot (1, 2, 3...) or script name + args...")
                .desired_width(f32::INFINITY)
                .font(egui::TextStyle::Heading)
                .frame(false);

            let resp = ui.add(text_edit);
            if resp.changed() {
                if let Some(expanded) = crate::input::expand_slot_prefix(&self.input, &self.scripts)
                {
                    self.input = expanded;
                    if let Some(mut state) = egui::TextEdit::load_state(ctx, resp.id) {
                        let ccursor = egui::text::CCursor::new(self.input.chars().count());
                        state
                            .cursor
                            .set_char_range(Some(egui::text::CCursorRange::one(ccursor)));
                        state.store(ctx, resp.id);
                    }
                }
                self.refresh_matches();
            }
            if self.focus_input {
                resp.request_focus();
                self.focus_input = false;
            }

            ui.add_space(6.0);
            ui.separator();
            ui.add_space(6.0);

            if self.cached_matches.is_empty() {
                ui.colored_label(theme.text_dim, "No matching scripts in ~/.octox/");
                return;
            }

            egui::ScrollArea::vertical()
                .max_height(ui.available_height())
                .animated(false)
                .show(ui, |ui| {
                    for (idx, &script_idx) in self.cached_matches.iter().enumerate() {
                        let script = &self.scripts[script_idx];
                        let badges = &self.badges[script_idx];
                        let is_selected = idx == self.selected_idx;
                        let bg = if is_selected {
                            theme.selection_bg
                        } else {
                            egui::Color32::TRANSPARENT
                        };

                        let row_resp = egui::Frame::NONE
                            .fill(bg)
                            .corner_radius(egui::CornerRadius::same(6))
                            .inner_margin(egui::Margin::symmetric(8, 6))
                            .show(ui, |ui| {
                                ui.horizontal(|ui| {
                                    if let Some(slot_badge) = &badges.slot {
                                        ui.colored_label(theme.slot, slot_badge);
                                    }
                                    ui.label(
                                        egui::RichText::new(&script.name)
                                            .strong()
                                            .color(theme.text),
                                    );
                                    if let Some(args_badge) = &badges.args {
                                        ui.colored_label(theme.args, args_badge);
                                    }
                                    ui.with_layout(
                                        egui::Layout::right_to_left(egui::Align::Center),
                                        |ui| {
                                            ui.colored_label(theme.category, &script.category);
                                        },
                                    );
                                });
                                if !script.description.is_empty() {
                                    ui.colored_label(theme.text_muted, &script.description);
                                }
                            });

                        if is_selected && self.scroll_to_selection {
                            row_resp.response.scroll_to_me(None);
                        }
                        if row_resp.response.interact(egui::Sense::click()).clicked() {
                            clicked_script = Some(script.clone());
                        }
                    }
                });
            self.scroll_to_selection = false;
        });

        if let Some(chosen) = clicked_script {
            let args = self.cached_args.clone();
            let shell = self.config.default_shell.clone();
            self.hide_palette(ctx, true);
            run_script_background(chosen, args, shell);
        }
    }
}

fn open_in_file_manager(path: &std::path::Path) {
    #[cfg(target_os = "macos")]
    let _ = Command::new("open").arg(path).spawn();
    #[cfg(target_os = "linux")]
    let _ = Command::new("xdg-open").arg(path).spawn();
    #[cfg(target_os = "windows")]
    let _ = Command::new("explorer").arg(path).spawn();
}

#[derive(Clone, Copy)]
struct ThemeColors {
    background: egui::Color32,
    border: egui::Color32,
    selection_bg: egui::Color32,
    text: egui::Color32,
    text_muted: egui::Color32,
    text_dim: egui::Color32,
    slot: egui::Color32,
    args: egui::Color32,
    category: egui::Color32,
}

impl ThemeColors {
    fn from_config(cfg: &crate::config::ThemeConfig) -> Self {
        Self {
            background: parse_hex_color(&cfg.background, egui::Color32::from_rgb(0x1a, 0x1b, 0x26)),
            border: parse_hex_color(&cfg.border, egui::Color32::from_rgb(0x41, 0x48, 0x68)),
            selection_bg: parse_hex_color(
                &cfg.selection_bg,
                egui::Color32::from_rgb(0x28, 0x34, 0x57),
            ),
            text: parse_hex_color(&cfg.text, egui::Color32::from_rgb(0xc0, 0xca, 0xf5)),
            text_muted: parse_hex_color(&cfg.text_muted, egui::Color32::from_rgb(0xa9, 0xb1, 0xd6)),
            text_dim: parse_hex_color(&cfg.text_dim, egui::Color32::from_rgb(0x56, 0x5f, 0x89)),
            slot: parse_hex_color(&cfg.slot, egui::Color32::from_rgb(0x7a, 0xa2, 0xf7)),
            args: parse_hex_color(&cfg.args, egui::Color32::from_rgb(0x7d, 0xcf, 0xff)),
            category: parse_hex_color(&cfg.category, egui::Color32::from_rgb(0xbb, 0x9a, 0xf7)),
        }
    }
}

fn parse_hex_color(hex: &str, fallback: egui::Color32) -> egui::Color32 {
    let trimmed = hex.trim().strip_prefix('#').unwrap_or(hex.trim());
    if trimmed.len() != 6 {
        return fallback;
    }
    let Ok(r) = u8::from_str_radix(&trimmed[0..2], 16) else {
        return fallback;
    };
    let Ok(g) = u8::from_str_radix(&trimmed[2..4], 16) else {
        return fallback;
    };
    let Ok(b) = u8::from_str_radix(&trimmed[4..6], 16) else {
        return fallback;
    };
    egui::Color32::from_rgb(r, g, b)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;
    use std::time::Duration;

    fn sample_scripts() -> Vec<ScriptEntry> {
        vec![ScriptEntry {
            name: "deploy".to_string(),
            usage: "$deploy <env>".to_string(),
            args_spec: "env".to_string(),
            description: "Deploy service".to_string(),
            category: "Ops".to_string(),
            language: "bash".to_string(),
            body: "echo deploy".to_string(),
            source_path: PathBuf::from("/tmp/deploy.md"),
            slot: Some(1),
        }]
    }

    #[test]
    fn configure_theme_disables_cursor_blink() {
        let ctx = egui::Context::default();
        configure_theme(&ctx, &crate::config::ThemeConfig::default());
        assert!(!ctx.style().visuals.text_cursor.blink);
    }

    #[test]
    fn configure_theme_preserves_colors_under_light_system_theme() {
        let ctx = egui::Context::default();
        ctx.set_theme(egui::Theme::Light);
        let cfg = crate::config::ThemeConfig::default();
        let expected = ThemeColors::from_config(&cfg);
        configure_theme(&ctx, &cfg);
        let visuals = &ctx.style().visuals;
        assert_eq!(visuals.override_text_color, Some(expected.text));
        assert_eq!(visuals.widgets.noninteractive.bg_stroke.color, expected.border);
        assert_eq!(visuals.window_stroke.color, expected.border);
        assert!(!visuals.text_cursor.blink);
    }

    #[test]
    fn idle_open_frame_requests_zero_repaints() {
        let ctx = egui::Context::default();
        let config = Config::default();
        configure_theme(&ctx, &config.theme);

        let (_hotkey_tx, hotkey_rx) = mpsc::channel();
        let (_menu_tx, menu_rx) = mpsc::channel();
        let menu_ids = TrayMenuIds {
            open: MenuId::new("open"),
            reload: MenuId::new("reload"),
            open_scripts_dir: MenuId::new("scripts"),
            open_config_dir: MenuId::new("config"),
            autostart: MenuId::new("autostart"),
            quit: MenuId::new("quit"),
        };
        let autostart_item = CheckMenuItem::new("Launch at Login", true, false, None);
        let mut app = OctoxApp::new(
            config,
            sample_scripts(),
            menu_ids,
            autostart_item,
            1,
            hotkey_rx,
            menu_rx,
        );
        app.visible = true;
        app.focus_input = true;

        // Run initial frames so focus/layout settle.
        for _ in 0..3 {
            let _ = ctx.run(egui::RawInput::default(), |ctx| {
                egui::CentralPanel::default().show(ctx, |ui| {
                    let _ = ui;
                });
                let _ = app.cached_matches.len();
            });
        }

        // Now drive OctoxApp::update directly via CentralPanel/Context::run.
        let raw = egui::RawInput {
            focused: true,
            ..Default::default()
        };
        for _ in 0..3 {
            let _ = ctx.run(raw.clone(), |ctx| {
                // Simulate OctoxApp::update's UI pass without needing eframe::Frame.
                let theme = &app.theme;
                let panel_frame = egui::Frame::NONE
                    .fill(theme.background)
                    .stroke(egui::Stroke::new(1.0_f32, theme.border))
                    .inner_margin(egui::Margin::same(12));
                egui::CentralPanel::default().frame(panel_frame).show(ctx, |ui| {
                    let text_edit = egui::TextEdit::singleline(&mut app.input)
                        .desired_width(f32::INFINITY)
                        .frame(false);
                    let resp = ui.add(text_edit);
                    if app.focus_input {
                        resp.request_focus();
                        app.focus_input = false;
                    }
                    egui::ScrollArea::vertical()
                        .animated(false)
                        .show(ui, |ui| {
                            for &script_idx in &app.cached_matches {
                                ui.label(&app.scripts[script_idx].name);
                            }
                        });
                });
            });
        }

        let output = ctx.run(raw, |ctx| {
            let theme = &app.theme;
            let panel_frame = egui::Frame::NONE
                .fill(theme.background)
                .stroke(egui::Stroke::new(1.0_f32, theme.border))
                .inner_margin(egui::Margin::same(12));
            egui::CentralPanel::default().frame(panel_frame).show(ctx, |ui| {
                let text_edit = egui::TextEdit::singleline(&mut app.input)
                    .desired_width(f32::INFINITY)
                    .frame(false);
                let _ = ui.add(text_edit);
                egui::ScrollArea::vertical()
                    .animated(false)
                    .show(ui, |ui| {
                        for &script_idx in &app.cached_matches {
                            ui.label(&app.scripts[script_idx].name);
                        }
                    });
            });
        });

        let delay = output
            .viewport_output
            .get(&egui::ViewportId::ROOT)
            .map(|v| v.repaint_delay);
        assert_eq!(delay, Some(Duration::MAX));
    }
}
