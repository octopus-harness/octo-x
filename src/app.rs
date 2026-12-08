use crate::config::Config;
use crate::input::parse_input;
use crate::runner::run_script_background;
use crate::script::{reload_scripts, ScriptEntry};
use eframe::egui;
use global_hotkey::GlobalHotKeyEvent;
use std::process::Command;
use std::time::Duration;
use tray_icon::menu::{MenuEvent, MenuId};

pub struct TrayMenuIds {
    pub open: MenuId,
    pub reload: MenuId,
    pub open_scripts_dir: MenuId,
    pub open_config_dir: MenuId,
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
    hotkey_id: u32,
}

impl OctoxApp {
    pub fn new(
        config: Config,
        scripts: Vec<ScriptEntry>,
        menu_ids: TrayMenuIds,
        hotkey_id: u32,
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
            hotkey_id,
        }
    }

    fn show_palette(&mut self, ctx: &egui::Context) {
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
    }

    fn hide_palette(&mut self, ctx: &egui::Context) {
        self.visible = false;
        ctx.send_viewport_cmd(egui::ViewportCommand::Visible(false));
    }

    fn toggle_palette(&mut self, ctx: &egui::Context) {
        if self.visible {
            self.hide_palette(ctx);
        } else {
            self.show_palette(ctx);
        }
    }

    fn handle_events(&mut self, ctx: &egui::Context) {
        while let Ok(event) = GlobalHotKeyEvent::receiver().try_recv() {
            if event.id == self.hotkey_id && event.state == global_hotkey::HotKeyState::Pressed {
                self.toggle_palette(ctx);
            }
        }

        while let Ok(event) = MenuEvent::receiver().try_recv() {
            if event.id == self.menu_ids.open {
                self.show_palette(ctx);
            } else if event.id == self.menu_ids.reload {
                self.scripts = reload_scripts(&self.config);
                self.selected_idx = 0;
            } else if event.id == self.menu_ids.open_scripts_dir {
                open_in_file_manager(&self.config.scripts_dir_path());
            } else if event.id == self.menu_ids.open_config_dir {
                open_in_file_manager(&Config::config_dir());
            } else if event.id == self.menu_ids.quit {
                std::process::exit(0);
            }
        }
    }
}

impl eframe::App for OctoxApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.handle_events(ctx);

        // Keep polling tray & hotkey events lightly even when hidden.
        ctx.request_repaint_after(Duration::from_millis(50));

        if !self.visible {
            return;
        }

        let focused = ctx.input(|i| i.viewport().focused);
        if focused == Some(true) {
            self.has_gained_focus = true;
        } else if self.has_gained_focus && focused == Some(false) {
            self.hide_palette(ctx);
            return;
        }

        // Hide on Escape.
        if ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
            self.hide_palette(ctx);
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
                self.hide_palette(ctx);
                run_script_background(script, args, shell);
                return;
            }
        }

        let panel_frame = egui::Frame::none()
            .fill(egui::Color32::from_rgb(24, 24, 28))
            .stroke(egui::Stroke::new(1.0_f32, egui::Color32::from_rgb(58, 58, 68)))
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
                ui.colored_label(
                    egui::Color32::from_rgb(140, 140, 155),
                    "No matching scripts in ~/.octox/",
                );
                return;
            }

            egui::ScrollArea::vertical()
                .max_height(280.0)
                .show(ui, |ui| {
                    for (idx, script) in parsed.matches.iter().enumerate() {
                        let is_selected = idx == self.selected_idx;
                        let bg = if is_selected {
                            egui::Color32::from_rgb(46, 52, 72)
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
                                        ui.colored_label(
                                            egui::Color32::from_rgb(130, 180, 255),
                                            format!("[{slot}]"),
                                        );
                                    }
                                    ui.strong(&script.name);
                                    if script.args_spec != "-" && !script.args_spec.is_empty() {
                                        ui.colored_label(
                                            egui::Color32::from_rgb(150, 150, 165),
                                            format!("({})", script.args_spec),
                                        );
                                    }
                                    ui.with_layout(
                                        egui::Layout::right_to_left(egui::Align::Center),
                                        |ui| {
                                            ui.colored_label(
                                                egui::Color32::from_rgb(115, 115, 130),
                                                &script.category,
                                            );
                                        },
                                    );
                                });
                                if !script.description.is_empty() {
                                    ui.colored_label(
                                        egui::Color32::from_rgb(165, 165, 180),
                                        &script.description,
                                    );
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
            self.hide_palette(ctx);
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
