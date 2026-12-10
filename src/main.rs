mod app;
mod autostart;
mod config;
mod focus;
mod input;
mod runner;
mod script;

use app::{OctoxApp, TrayMenuIds};
use config::Config;
use eframe::egui;
use global_hotkey::hotkey::{Code, HotKey, Modifiers};
use global_hotkey::{GlobalHotKeyEvent, GlobalHotKeyManager};
use script::load_or_init_scripts;
use std::sync::mpsc;
use tray_icon::menu::{CheckMenuItem, Menu, MenuEvent, MenuItem, PredefinedMenuItem};
use tray_icon::{Icon, TrayIconBuilder};

fn main() -> eframe::Result<()> {
    let config = Config::load_or_create();
    let scripts = load_or_init_scripts(&config);

    // Register global hotkey: Ctrl + '
    let hotkey_manager = GlobalHotKeyManager::new().expect("Failed to initialize hotkey manager");
    let hotkey = HotKey::new(Some(Modifiers::CONTROL), Code::Quote);
    if let Err(e) = hotkey_manager.register(hotkey) {
        eprintln!("Failed to register global hotkey Ctrl+': {e}");
    }

    // Build tray menu.
    let tray_menu = Menu::new();
    let item_open = MenuItem::new("Open Launcher (Ctrl+')", true, None);
    let item_reload = MenuItem::new("Reload Scripts", true, None);
    let item_scripts_dir = MenuItem::new("Open Scripts Folder (~/.octox)", true, None);
    let item_config_dir = MenuItem::new("Open Config (~/.config/octox)", true, None);
    let item_autostart =
        CheckMenuItem::new("Launch at Login", true, autostart::is_enabled(), None);
    let item_quit = MenuItem::new("Quit", true, None);

    let _ = tray_menu.append_items(&[
        &item_open,
        &item_reload,
        &PredefinedMenuItem::separator(),
        &item_scripts_dir,
        &item_config_dir,
        &PredefinedMenuItem::separator(),
        &item_autostart,
        &PredefinedMenuItem::separator(),
        &item_quit,
    ]);

    let menu_ids = TrayMenuIds {
        open: item_open.id().clone(),
        reload: item_reload.id().clone(),
        open_scripts_dir: item_scripts_dir.id().clone(),
        open_config_dir: item_config_dir.id().clone(),
        autostart: item_autostart.id().clone(),
        quit: item_quit.id().clone(),
    };

    let icon = build_tray_icon();
    let _tray_icon = TrayIconBuilder::new()
        .with_menu(Box::new(tray_menu))
        .with_tooltip("octox")
        .with_icon(icon)
        .with_icon_as_template(true)
        .build()
        .expect("Failed to create tray icon");

    #[cfg(target_os = "macos")]
    let event_loop_builder: Option<eframe::EventLoopBuilderHook> = Some(Box::new(|builder| {
        use winit::platform::macos::{ActivationPolicy, EventLoopBuilderExtMacOS};
        builder.with_activation_policy(ActivationPolicy::Accessory);
    }));
    #[cfg(not(target_os = "macos"))]
    let event_loop_builder: Option<eframe::EventLoopBuilderHook> = None;

    let native_options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([620.0, 380.0])
            .with_decorations(false)
            .with_always_on_top()
            .with_visible(false)
            .with_resizable(false),
        event_loop_builder,
        vsync: false,
        multisampling: 0,
        depth_buffer: 0,
        stencil_buffer: 0,
        persist_window: false,
        ..Default::default()
    };

    eframe::run_native(
        "octox",
        native_options,
        Box::new(move |cc| {
            cc.egui_ctx.set_theme(egui::Theme::Dark);
            app::configure_theme(&cc.egui_ctx, &config.theme);
            cc.egui_ctx
                .send_viewport_cmd(egui::ViewportCommand::Visible(false));

            let (hotkey_tx, hotkey_rx) = mpsc::channel();
            let hotkey_ctx = cc.egui_ctx.clone();
            GlobalHotKeyEvent::set_event_handler(Some(move |event: GlobalHotKeyEvent| {
                if event.state == global_hotkey::HotKeyState::Pressed {
                    let _ = hotkey_tx.send(event);
                    hotkey_ctx.request_repaint();
                }
            }));

            let (menu_tx, menu_rx) = mpsc::channel();
            let menu_ctx = cc.egui_ctx.clone();
            MenuEvent::set_event_handler(Some(move |event| {
                let _ = menu_tx.send(event);
                menu_ctx.request_repaint();
            }));

            Ok(Box::new(OctoxApp::new(
                config,
                scripts,
                menu_ids,
                item_autostart,
                hotkey.id(),
                hotkey_rx,
                menu_rx,
            )))
        }),
    )
}

/// Generates a crisp 16x16 monochrome RGBA tray icon at compile time.
fn build_tray_icon() -> Icon {
    let size = 16usize;
    let mut rgba = vec![0u8; size * size * 4];
    for y in 0..size {
        for x in 0..size {
            let border = x == 2 || x == 13 || y == 2 || y == 13;
            let inner = (x == 5 || x == 10) && (5..=10).contains(&y)
                || (y == 5 || y == 10) && (5..=10).contains(&x);
            if border || inner {
                let idx = (y * size + x) * 4;
                rgba[idx] = 240;
                rgba[idx + 1] = 240;
                rgba[idx + 2] = 240;
                rgba[idx + 3] = 255;
            }
        }
    }
    Icon::from_rgba(rgba, size as u32, size as u32).expect("Valid tray icon")
}
