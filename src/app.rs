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

pub struct OctoxApp {
    config: Config,
    scripts: Vec<ScriptEntry>,
    input: String,
    selected_idx: usize,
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
        Self {
            config,
            scripts,
            input: String::new(),
            selected_idx: 0,
            visible: false,
            focus_input: false,
            has_gained_focus: false,
            menu_ids,
            autostart_item,
            hotkey_id,
            hotkey_rx,
            menu_rx,
            focus_restorer: crate::focus::FocusRestorer::default(),
        }
    }

    fn show_palette(&mut self, ctx: &egui::Context) {
        self.focus_restorer.capture();
        self.visible = true;
        self.focus_input = true;
        self.has_gained_focus = false;
        self.input.clear();
        self.selected_idx = 0;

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
                self.selected_idx = 0;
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

        let parsed = parse_input(&self.input, &self.scripts);
        let match_count = parsed.matches.len();
        if match_count == 0 {
            self.selected_idx = 0;
        } else if self.selected_idx >= match_count {
            self.selected_idx = match_count - 1;
        }

        // Handle Up / Down / Tab / Enter.
        if ctx.input(|i| i.key_pressed(egui::Key::ArrowDown)) && match_count > 0 {
            self.selected_idx = (self.selected_idx + 1) % match_count;
        }
        if ctx.input(|i| i.key_pressed(egui::Key::ArrowUp)) && match_count > 0 {
            self.selected_idx = if self.selected_idx == 0 {
                match_count - 1
            } else {
                self.selected_idx - 1
            };
        }
        if ctx.input(|i| i.key_pressed(egui::Key::Tab)) {
            if let Some(sel) = parsed.matches.get(self.selected_idx) {
                self.input = format!("{} ", sel.name);
                self.focus_input = true;
            }
        }
        if ctx.input(|i| i.key_pressed(egui::Key::Enter)) {
            if let Some(&sel) = parsed.matches.get(self.selected_idx) {
                let script = sel.clone();
                let args = parsed.args.clone();
                let shell = self.config.default_shell.clone();
                self.hide_palette(ctx, true);
                run_script_background(script, args, shell);
                return;
            }
        }

        let theme = ThemeColors::from_config(&self.config.theme);
        let mut visuals = egui::Visuals::dark();
        visuals.override_text_color = Some(theme.text);
        visuals.widgets.noninteractive.fg_stroke.color = theme.text;
        visuals.widgets.noninteractive.bg_stroke.color = theme.border;
        visuals.selection.bg_fill = theme.selection_bg;
        ctx.set_visuals(visuals);

        let panel_frame = egui::Frame::none()
            .fill(theme.background)
            .stroke(egui::Stroke::new(1.0_f32, theme.border))
            .rounding(egui::Rounding::same(10.0))
            .inner_margin(egui::Margin::same(12.0));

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
            }
            if self.focus_input {
                resp.request_focus();
                self.focus_input = false;
            }

            ui.add_space(6.0);
            ui.separator();
            ui.add_space(6.0);

            if parsed.matches.is_empty() {
                ui.colored_label(theme.text_dim, "No matching scripts in ~/.octox/");
                return;
            }

            egui::ScrollArea::vertical()
                .max_height(280.0)
                .show(ui, |ui| {
                    for (idx, script) in parsed.matches.iter().enumerate() {
                        let is_selected = idx == self.selected_idx;
                        let bg = if is_selected {
                            theme.selection_bg
                        } else {
                            egui::Color32::TRANSPARENT
                        };

                        let row_resp = egui::Frame::none()
                            .fill(bg)
                            .rounding(egui::Rounding::same(6.0))
                            .inner_margin(egui::Margin::symmetric(8.0, 6.0))
                            .show(ui, |ui| {
                                ui.horizontal(|ui| {
                                    if let Some(slot) = script.slot {
                                        ui.colored_label(theme.slot, format!("[{slot}]"));
                                    }
                                    ui.label(
                                        egui::RichText::new(&script.name)
                                            .strong()
                                            .color(theme.text),
                                    );
                                    if script.args_spec != "-" && !script.args_spec.is_empty() {
                                        ui.colored_label(
                                            theme.args,
                                            format!("({})", script.args_spec),
                                        );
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

                        if row_resp.response.interact(egui::Sense::click()).clicked() {
                            clicked_script = Some((*script).clone());
                        }
                    }
                });
        });

        if let Some(chosen) = clicked_script {
            let args = parsed.args;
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
