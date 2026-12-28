mod db;
mod dxgi;
mod engine;
mod gpu;
mod model;
mod monitor;
mod reports;
mod windows;

use model::{Settings, Snapshot};
use std::sync::{atomic::Ordering, Arc};
use tauri::{AppHandle, Manager, State, WebviewUrl, WebviewWindowBuilder};
use tauri_plugin_dialog::DialogExt;
use tauri_plugin_notification::NotificationExt;

#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
struct View {
    snapshot: Option<Snapshot>,
    settings: Settings,
    paused: bool,
    active: bool,
    database_bytes: u64,
}
type Activity = (
    Vec<db::Session>,
    Vec<db::Alert>,
    Vec<db::Gap>,
    Vec<db::SleepEvent>,
);
#[tauri::command]
fn get_state(state: State<'_, Arc<monitor::Shared>>) -> Result<View, String> {
    let snapshot = state.snapshot.read().unwrap().clone();
    let settings = state.settings.read().unwrap().clone();
    let database_bytes = state.db.lock().unwrap().size_bytes()?;
    Ok(View {
        snapshot,
        settings,
        paused: state.paused.load(Ordering::Relaxed),
        active: state.active.load(Ordering::Relaxed),
        database_bytes,
    })
}
#[tauri::command]
fn set_paused(state: State<'_, Arc<monitor::Shared>>, paused: bool) {
    state.paused.store(paused, Ordering::Relaxed);
    state.notify();
}
#[tauri::command]
fn default_settings() -> Settings {
    Settings::default()
}
#[tauri::command]
fn test_notification(app: AppHandle) -> Result<bool, String> {
    app.notification()
        .builder()
        .title("PowerWatch")
        .body("Your test notification is ready.")
        .show()
        .map_err(|e| e.to_string())?;
    Ok(true)
}
#[tauri::command]
fn save_settings(
    app: AppHandle,
    state: State<'_, Arc<monitor::Shared>>,
    settings: Settings,
) -> Result<(), String> {
    settings.validate()?;
    let old = state.settings.read().unwrap().clone();
    if old.start_with_windows != settings.start_with_windows {
        windows::set_startup(settings.start_with_windows)?;
    }
    if let Err(e) = state.db.lock().unwrap().save_settings(&settings) {
        if old.start_with_windows != settings.start_with_windows {
            let _ = windows::set_startup(old.start_with_windows);
        }
        return Err(e);
    }
    *state.settings.write().unwrap() = settings.clone();
    if !settings.overlay_enabled {
        if let Some(w) = app.get_webview_window("overlay") {
            let _ = w.close();
        }
    }
    state.notify();
    Ok(())
}
#[tauri::command]
fn history(
    state: State<'_, Arc<monitor::Shared>>,
    start: i64,
    end: i64,
) -> Result<Vec<db::Point>, String> {
    state.db.lock().unwrap().history(start, end)
}
#[tauri::command]
fn activity(state: State<'_, Arc<monitor::Shared>>) -> Result<Activity, String> {
    let db = state.db.lock().unwrap();
    Ok((db.sessions()?, db.alerts()?, db.gaps()?, db.sleep_events()?))
}
#[tauri::command]
fn save_profile(
    state: State<'_, Arc<monitor::Shared>>,
    name: String,
    settings: Settings,
) -> Result<(), String> {
    state.db.lock().unwrap().save_profile(&name, &settings)
}
#[tauri::command]
fn profiles(state: State<'_, Arc<monitor::Shared>>) -> Result<Vec<(String, Settings)>, String> {
    state.db.lock().unwrap().profiles()
}
#[tauri::command]
fn delete_profile(state: State<'_, Arc<monitor::Shared>>, name: String) -> Result<(), String> {
    state
        .db
        .lock()
        .unwrap()
        .conn
        .execute("DELETE FROM profiles WHERE name=?1", [name])
        .map_err(|e| e.to_string())?;
    Ok(())
}
#[tauri::command]
fn clear_history(state: State<'_, Arc<monitor::Shared>>, confirmed: bool) -> Result<(), String> {
    if !confirmed {
        return Err("Confirmation is required".into());
    }
    state.db.lock().unwrap().clear()
}
#[tauri::command]
async fn export_report(
    app: AppHandle,
    state: State<'_, Arc<monitor::Shared>>,
    format: String,
) -> Result<bool, String> {
    if !["csv", "json", "html"].contains(&format.as_str()) {
        return Err("Unsupported format".into());
    }
    let shared = Arc::clone(state.inner());
    tokio::task::spawn_blocking(move || {
        let file = app
            .dialog()
            .file()
            .set_file_name(format!("PowerWatch-report.{format}"))
            .add_filter("Report", &[&format])
            .blocking_save_file();
        let Some(file) = file else {
            return Ok(false);
        };
        let path = file.into_path().map_err(|e| e.to_string())?;
        let s = shared
            .snapshot
            .read()
            .unwrap()
            .clone()
            .ok_or("No measurements are available yet")?;
        let cfg = shared.settings.read().unwrap().clone();
        let output = reports::render(&format, &s, &cfg, &shared.db.lock().unwrap())?;
        std::fs::write(path, output).map_err(|e| e.to_string())?;
        Ok(true)
    })
    .await
    .map_err(|e| e.to_string())?
}
#[tauri::command]
async fn backup_database(
    app: AppHandle,
    state: State<'_, Arc<monitor::Shared>>,
) -> Result<bool, String> {
    let shared = Arc::clone(state.inner());
    tokio::task::spawn_blocking(move || {
        let Some(file) = app
            .dialog()
            .file()
            .set_file_name("PowerWatch-backup.db")
            .add_filter("SQLite backup", &["db"])
            .blocking_save_file()
        else {
            return Ok(false);
        };
        let path = file.into_path().map_err(|e| e.to_string())?;
        shared.db.lock().unwrap().backup(&path)?;
        Ok(true)
    })
    .await
    .map_err(|e| e.to_string())?
}
#[tauri::command]
async fn restore_database(
    app: AppHandle,
    state: State<'_, Arc<monitor::Shared>>,
    confirmed: bool,
) -> Result<bool, String> {
    if !confirmed {
        return Err("Confirmation is required".into());
    }
    let shared = Arc::clone(state.inner());
    tokio::task::spawn_blocking(move || {
        let Some(file) = app
            .dialog()
            .file()
            .add_filter("SQLite backup", &["db"])
            .blocking_pick_file()
        else {
            return Ok(false);
        };
        let path = file.into_path().map_err(|e| e.to_string())?;
        let was_paused = shared.paused.swap(true, Ordering::SeqCst);
        shared.notify();
        let startup = shared.settings.read().unwrap().start_with_windows;
        let result = (|| {
            let mut store = shared.db.lock().unwrap();
            store.restore(&path)?;
            let mut cfg = store.setting()?;
            cfg.start_with_windows = startup;
            cfg.validate()?;
            store.save_settings(&cfg)?;
            drop(store);
            *shared.settings.write().unwrap() = cfg;
            Ok(true)
        })();
        shared.paused.store(was_paused, Ordering::SeqCst);
        shared.notify();
        result
    })
    .await
    .map_err(|e| e.to_string())?
}
#[tauri::command]
async fn toggle_overlay(
    app: AppHandle,
    state: State<'_, Arc<monitor::Shared>>,
) -> Result<bool, String> {
    let cfg = state.settings.read().unwrap().clone();
    if !cfg.overlay_enabled {
        return Err("Enable the overlay in Settings first".into());
    }
    if let Some(w) = app.get_webview_window("overlay") {
        let visible = w.is_visible().map_err(|e| e.to_string())?;
        if visible { w.hide() } else { w.show() }.map_err(|e| e.to_string())?;
        if visible {
            state.db.lock().unwrap().save_settings(&cfg)?;
        }
        state.notify();
        return Ok(!visible);
    }
    let mut builder =
        WebviewWindowBuilder::new(&app, "overlay", WebviewUrl::App("index.html".into()))
            .title("PowerWatch Overlay")
            .inner_size(310.0, 180.0)
            .decorations(false)
            .always_on_top(true)
            .resizable(false)
            .skip_taskbar(true);
    if let (Some(x), Some(y)) = (cfg.overlay_x, cfg.overlay_y) {
        builder = builder.position(x as f64, y as f64);
    } else {
        builder = builder.position(30.0, 80.0);
    }
    builder.build().map_err(|e| e.to_string())?;
    state.notify();
    Ok(true)
}
#[tauri::command]
fn hide_overlay(app: AppHandle, state: State<'_, Arc<monitor::Shared>>) -> Result<(), String> {
    if let Some(w) = app.get_webview_window("overlay") {
        w.hide().map_err(|e| e.to_string())?;
    }
    state
        .db
        .lock()
        .unwrap()
        .save_settings(&state.settings.read().unwrap())?;
    state.notify();
    Ok(())
}
fn show_main(app: &AppHandle) {
    if let Some(w) = app.get_webview_window("main") {
        let _ = w.show();
        let _ = w.unminimize();
        let _ = w.set_focus();
    }
}
fn shutdown(app: &AppHandle) {
    if let Some(state) = app.try_state::<Arc<monitor::Shared>>() {
        let _ = state
            .db
            .lock()
            .unwrap()
            .save_settings(&state.settings.read().unwrap());
        let _ = state.db.lock().unwrap().close_sessions();
    }
    app.exit(0);
}
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, _, _| {
            show_main(app)
        }))
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_notification::init())
        .setup(|app| {
            let args: Vec<std::ffi::OsString> = std::env::args_os().collect();
            let dir = if let Some(index) = args.iter().position(|a| a == "--data-dir") {
                let path =
                    std::path::PathBuf::from(args.get(index + 1).ok_or("Missing data directory")?);
                if !path.is_absolute() {
                    return Err("Data directory must be absolute".into());
                }
                path
            } else {
                app.path().app_data_dir()?
            };
            let store =
                db::Store::open(&dir.join("powerwatch.db")).map_err(std::io::Error::other)?;
            let shared = monitor::Shared::new(store).map_err(std::io::Error::other)?;
            if args.iter().any(|a| a == "--start-paused") {
                shared.paused.store(true, Ordering::Relaxed);
            }
            app.manage(Arc::clone(&shared));
            let show =
                tauri::menu::MenuItem::with_id(app, "show", "Open PowerWatch", true, None::<&str>)?;
            let pause = tauri::menu::MenuItem::with_id(
                app,
                "pause",
                "Pause / resume monitoring",
                true,
                None::<&str>,
            )?;
            let quit =
                tauri::menu::MenuItem::with_id(app, "quit", "Exit PowerWatch", true, None::<&str>)?;
            let menu = tauri::menu::Menu::with_items(app, &[&show, &pause, &quit])?;
            let mut tray = tauri::tray::TrayIconBuilder::new()
                .menu(&menu)
                .tooltip("PowerWatch")
                .on_menu_event(|app, event| match event.id().as_ref() {
                    "show" => show_main(app),
                    "pause" => {
                        if let Some(s) = app.try_state::<Arc<monitor::Shared>>() {
                            s.paused.fetch_xor(true, Ordering::Relaxed);
                            s.notify();
                        }
                    }
                    "quit" => shutdown(app),
                    _ => {}
                });
            if let Some(icon) = app.default_window_icon() {
                tray = tray.icon(icon.clone());
            }
            tray.build(app)?;
            if std::env::args().any(|a| a == "--startup")
                && shared.settings.read().unwrap().background
            {
                if let Some(w) = app.get_webview_window("main") {
                    let _ = w.hide();
                }
            }
            monitor::start(app.handle().clone(), shared);
            Ok(())
        })
        .on_window_event(|window, event| {
            let Some(state) = window.try_state::<Arc<monitor::Shared>>() else {
                return;
            };
            match event {
                tauri::WindowEvent::CloseRequested { api, .. } if window.label() == "main" => {
                    api.prevent_close();
                    if state.settings.read().unwrap().background {
                        let _ = window.hide();
                        state.notify();
                    } else {
                        shutdown(window.app_handle());
                    }
                }
                tauri::WindowEvent::CloseRequested { api, .. } if window.label() == "overlay" => {
                    api.prevent_close();
                    let _ = window.hide();
                    state.notify();
                }
                tauri::WindowEvent::Resized(_) if window.label() == "main" => {
                    let cfg = state.settings.read().unwrap().clone();
                    if cfg.background
                        && cfg.minimize_to_tray
                        && window.is_minimized().unwrap_or(false)
                    {
                        let _ = window.hide();
                    }
                    state.notify();
                }
                tauri::WindowEvent::Moved(p) if window.label() == "overlay" => {
                    let mut cfg = state.settings.write().unwrap();
                    cfg.overlay_x = Some(p.x);
                    cfg.overlay_y = Some(p.y);
                }
                _ => {}
            }
        })
        .invoke_handler(tauri::generate_handler![
            get_state,
            test_notification,
            set_paused,
            default_settings,
            save_settings,
            history,
            activity,
            save_profile,
            profiles,
            delete_profile,
            clear_history,
            export_report,
            backup_database,
            restore_database,
            toggle_overlay,
            hide_overlay
        ])
        .run(tauri::generate_context!())
        .expect("PowerWatch failed to start");
}
