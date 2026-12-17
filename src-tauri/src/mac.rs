mod ledger;
mod voice;
use crate::{model::Note, vault};
use objc2::{rc::Retained, AnyThread};
use objc2_app_kit::{NSApplicationActivationOptions, NSRunningApplication, NSSound, NSWorkspace};
use objc2_foundation::NSData;
use serde::{Deserialize, Serialize};
use std::{
    fs,
    path::{Path, PathBuf},
    process::Command,
    sync::{
        atomic::{AtomicBool, AtomicI32, Ordering},
        Mutex,
    },
};
use tauri::{
    menu::{Menu, MenuItem, MenuItemKind},
    tray::TrayIconBuilder,
    AppHandle, Emitter, Manager, RunEvent, State, WebviewWindow, WindowEvent,
};
use tauri_plugin_global_shortcut::{GlobalShortcutExt, Shortcut, ShortcutState};

#[derive(Clone, Copy, Default, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
enum WritingTheme {
    #[default]
    WarmPaper,
    FrostedGlass,
    WhitePaper,
}

#[derive(Clone, Copy, Default, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
struct Appearance {
    theme: WritingTheme,
    animate_margins: bool,
}

#[derive(Clone, Copy, Serialize)]
#[serde(rename_all = "camelCase")]
struct DisplayAppearance {
    #[serde(flatten)]
    appearance: Appearance,
    reduce_transparency: bool,
    reduce_motion: bool,
}
impl DisplayAppearance {
    fn for_system(appearance: Appearance) -> Self {
        let workspace = NSWorkspace::sharedWorkspace();
        Self {
            appearance,
            reduce_motion: workspace.accessibilityDisplayShouldReduceMotion(),
            reduce_transparency: workspace.accessibilityDisplayShouldReduceTransparency(),
        }
    }
    fn glass(self) -> bool {
        self.appearance.theme == WritingTheme::FrostedGlass && !self.reduce_transparency
    }
}

#[derive(Clone, Serialize, Deserialize)]
struct Preferences {
    #[serde(default)]
    setup_version: u32,
    #[serde(flatten)]
    appearance: Appearance,
    vault: PathBuf,
    shortcut: String,
    #[serde(default)]
    voice: voice::Options,
    #[serde(default)]
    insights: bool,
}

struct Writing {
    prefs_path: PathBuf,
    prefs: Mutex<Preferences>,
    warning: Mutex<Option<String>>,
    previous_app: AtomicI32,
    quitting: AtomicBool,
    quick_ready: AtomicBool,
    quick_requested: AtomicBool,
    ledger: Mutex<ledger::Index>,
    voice: voice::Runtime,
    _lock: fs::File,
}

#[derive(Serialize)]
struct Workspace {
    setup_version: u32,
    vault: PathBuf,
    shortcut: String,
    warning: Option<String>,
    available: bool,
}

impl Writing {
    fn open(dir: PathBuf) -> Result<Self, String> {
        fs::create_dir_all(&dir).map_err(err)?;
        let lock = fs::OpenOptions::new()
            .create(true)
            .truncate(false)
            .write(true)
            .open(dir.join("writing.lock"))
            .map_err(err)?;
        lock.try_lock()
            .map_err(|_| "Ritual is already open.".to_string())?;
        let prefs_path = dir.join("writing.json");
        let prefs = match fs::read(&prefs_path) {
            Ok(bytes) => serde_json::from_slice(&bytes).map_err(err)?,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
                let vault = dir.join("Notes");
                fs::create_dir_all(&vault).map_err(err)?;
                let prefs = Preferences {
                    setup_version: 0,
                    voice: Default::default(),
                    insights: false,
                    appearance: Appearance::default(),
                    vault: vault.canonicalize().map_err(err)?,
                    shortcut: "Ctrl+Alt+N".into(),
                };
                write_prefs(&prefs_path, &prefs)?;
                prefs
            }
            Err(e) => return Err(err(e)),
        };
        Ok(Self {
            prefs_path,
            prefs: Mutex::new(prefs),
            warning: Mutex::new(None),
            previous_app: AtomicI32::new(0),
            quitting: AtomicBool::new(false),
            quick_ready: AtomicBool::new(false),
            quick_requested: AtomicBool::new(false),
            ledger: Default::default(),
            voice: Default::default(),
            _lock: lock,
        })
    }
    fn with_vault<T>(
        &self,
        expected: &Path,
        action: impl FnOnce(&Path) -> Result<T, String>,
    ) -> Result<T, String> {
        let prefs = self.prefs.lock().map_err(err)?;
        if prefs.vault != expected {
            return Err(
                "The notes folder changed. Reopen your draft in its original folder.".into(),
            );
        }
        if !expected.is_dir() {
            return Err("The notes folder is unavailable. Locate it to continue.".into());
        }
        action(expected)
    }
}
fn err(e: impl std::fmt::Display) -> String {
    e.to_string()
}
fn write_prefs(path: &Path, prefs: &Preferences) -> Result<(), String> {
    vault::atomic_note_write(path, &serde_json::to_string(prefs).map_err(err)?)
}
#[tauri::command]
fn writing_appearance(state: State<Writing>) -> Result<DisplayAppearance, String> {
    Ok(DisplayAppearance::for_system(
        state.prefs.lock().map_err(err)?.appearance,
    ))
}

fn apply_glass(app: &AppHandle, display: DisplayAppearance) -> Result<(), String> {
    use tauri::window::{Color, Effect, EffectState, EffectsBuilder};
    for window in app.webview_windows().into_values() {
        if display.glass() {
            // Clear both the NSWindow backing and WebKit's opaque page background.
            window
                .set_background_color(Some(Color(0, 0, 0, 0)))
                .map_err(err)?;
        }
        window
            .set_effects(display.glass().then(|| {
                EffectsBuilder::new()
                    .effect(Effect::Sidebar)
                    .state(EffectState::Active)
                    .build()
            }))
            .map_err(err)?;
    }
    Ok(())
}

#[tauri::command]
fn change_appearance(
    app: AppHandle,
    state: State<Writing>,
    appearance: Appearance,
) -> Result<DisplayAppearance, String> {
    let (previous, display) = {
        let mut prefs = state.prefs.lock().map_err(err)?;
        let previous = prefs.appearance;
        let next = Preferences {
            appearance,
            ..prefs.clone()
        };
        write_prefs(&state.prefs_path, &next)?;
        *prefs = next;
        (previous, DisplayAppearance::for_system(appearance))
    };
    if previous.theme != appearance.theme {
        apply_glass(&app, display)?;
    }
    app.emit("appearance-changed", display).map_err(err)?;
    Ok(display)
}

fn observe_display_options(app: AppHandle) {
    use objc2_app_kit::NSWorkspaceAccessibilityDisplayOptionsDidChangeNotification;
    use objc2_foundation::{NSNotification, NSOperationQueue};
    let changed = block2::RcBlock::new(move |_: std::ptr::NonNull<NSNotification>| {
        if let Ok(display) = writing_appearance(app.state()) {
            let _ = apply_glass(&app, display);
            let _ = app.emit("appearance-changed", display);
        }
    });
    // The workspace notification center retains this process-lifetime registration.
    unsafe {
        NSWorkspace::sharedWorkspace()
            .notificationCenter()
            .addObserverForName_object_queue_usingBlock(
                Some(NSWorkspaceAccessibilityDisplayOptionsDidChangeNotification),
                None,
                Some(&NSOperationQueue::mainQueue()),
                &changed,
            );
    }
}

// AppKit creates and plays this cue on the main thread. Keeping it alive lets
// the short tail finish after the renderer has painted the completed mark.
thread_local! {
    static MARKER_SWIPE: Option<Retained<NSSound>> = {
        let data = NSData::with_bytes(include_bytes!("../assets/marker-swipe.wav"));
        let sound = NSSound::initWithData(NSSound::alloc(), &data);
        if let Some(sound) = &sound {
            sound.setVolume(0.40);
        }
        sound
    };
}

#[tauri::command]
fn play_marker_swipe(window: WebviewWindow) {
    if window.label() == "main"
        && !NSWorkspace::sharedWorkspace().accessibilityDisplayShouldReduceMotion()
    {
        MARKER_SWIPE.with(|sound| {
            if let Some(sound) = sound {
                sound.play();
            }
        });
    }
}

#[tauri::command]
fn writing_window_ready(window: WebviewWindow, state: State<Writing>) -> Result<bool, String> {
    if window.label() == "main" && unsafe { voice::ritual_login_launch() } {
        return Ok(true);
    }
    if window.label() == "quick" {
        state.quick_ready.store(true, Ordering::Release);
        if !state.quick_requested.swap(false, Ordering::AcqRel) {
            return Ok(false);
        }
    }
    window.show().map_err(err)?;
    window.set_focus().map_err(err)?;
    if window.label() == "quick" {
        let _ = window.emit("quick-focus", ());
    }
    Ok(false)
}

#[tauri::command]
fn writing_workspace(state: State<Writing>) -> Result<Workspace, String> {
    let p = state.prefs.lock().map_err(err)?;
    Ok(Workspace {
        setup_version: p.setup_version,
        available: p.vault.is_dir(),
        vault: p.vault.clone(),
        shortcut: p.shortcut.clone(),
        warning: state.warning.lock().map_err(err)?.clone(),
    })
}
#[tauri::command]
fn finish_writing_setup(state: State<Writing>) -> Result<(), String> {
    state.finish_setup()
}

impl Writing {
    fn finish_setup(&self) -> Result<(), String> {
        let mut prefs = self.prefs.lock().map_err(err)?;
        if prefs.setup_version >= 1 {
            return Ok(());
        }
        let next = Preferences {
            setup_version: 1,
            ..prefs.clone()
        };
        write_prefs(&self.prefs_path, &next)?;
        *prefs = next;
        Ok(())
    }
}
#[tauri::command]
async fn writing_list(
    app: AppHandle,
    folder: PathBuf,
    editing: Option<String>,
) -> Result<Vec<Note>, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let state = app.state::<Writing>();
        state.with_vault(&folder, |root| state.scan(root, editing.as_deref()))
    })
    .await
    .map_err(err)?
}
#[tauri::command]
fn writing_read(state: State<Writing>, folder: PathBuf, path: String) -> Result<Note, String> {
    state.with_vault(&folder, |root| {
        state.voice.opened(&root.join(&path));
        vault::read_note(root, &path)
    })
}
#[tauri::command]
fn writing_save(
    window: WebviewWindow,
    state: State<Writing>,
    folder: PathBuf,
    path: Option<String>,
    content: String,
    expected: String,
) -> Result<Note, String> {
    let note = state.with_vault(&folder, |root| {
        let note = match path {
            Some(path) => vault::save_note_checked(root, &path, &content, &expected),
            None => vault::create_from_text(root, &content),
        }?;
        state.record(
            root,
            &note,
            if window.label() == "quick" {
                "quick"
            } else {
                "created"
            },
        );
        Ok(note)
    })?;
    let _ = window.emit_to("main", "library-changed", ());
    Ok(note)
}
#[tauri::command]
fn writing_folder(app: AppHandle, state: State<Writing>, path: PathBuf) -> Result<(), String> {
    let path = path.canonicalize().map_err(err)?;
    if !path.is_dir() {
        return Err("Choose a folder.".into());
    }
    let mut p = state.prefs.lock().map_err(err)?;
    let next = Preferences {
        vault: path,
        ..p.clone()
    };
    write_prefs(&state.prefs_path, &next)?;
    *p = next;
    let _ = app.emit_to("quick", "folder-changed", ());
    Ok(())
}
#[tauri::command]
fn writing_reveal(state: State<Writing>) -> Result<(), String> {
    let folder = state.prefs.lock().map_err(err)?.vault.clone();
    if !folder.is_dir() {
        return Err("The notes folder is unavailable.".into());
    }
    let status = Command::new("/usr/bin/open")
        .arg(folder)
        .status()
        .map_err(err)?;
    if status.success() {
        Ok(())
    } else {
        Err("Finder could not open the folder.".into())
    }
}
#[tauri::command]
fn writing_shortcut(app: AppHandle, state: State<Writing>, value: String) -> Result<(), String> {
    let key: Shortcut = value.parse().map_err(err)?;
    if key.mods.is_empty() {
        return Err("Include a modifier such as Control or Option.".into());
    }
    let mut p = state.prefs.lock().map_err(err)?;
    if p.voice.shortcut.parse::<Shortcut>().map_err(err)? == key {
        return Err("Voice capture already uses this shortcut.".into());
    }
    let old: Shortcut = p.shortcut.parse().map_err(err)?;
    if key == old && app.global_shortcut().is_registered(key) {
        return Ok(());
    }
    app.global_shortcut()
        .register(key)
        .map_err(|e| format!("Shortcut unavailable: {e}"))?;
    let next = Preferences {
        shortcut: value,
        ..p.clone()
    };
    if let Err(e) = write_prefs(&state.prefs_path, &next) {
        let _ = app.global_shortcut().unregister(key);
        return Err(e);
    }
    if old != key {
        let _ = app.global_shortcut().unregister(old);
    }
    *p = next;
    *state.warning.lock().map_err(err)? = None;
    Ok(())
}
fn show_main(app: &AppHandle) {
    if unsafe { voice::ritual_login_launch() } {
        let _ = app.set_activation_policy(tauri::ActivationPolicy::Regular);
    }
    if let Some(w) = app.get_webview_window("main") {
        let _ = w.unminimize();
        let _ = w.show();
        let _ = w.set_focus();
    }
}
fn show_quick(app: &AppHandle) {
    if let Some(w) = app.get_webview_window("quick") {
        if !w.is_focused().unwrap_or(false) {
            let pid = NSWorkspace::sharedWorkspace()
                .frontmostApplication()
                .map(|a| a.processIdentifier())
                .unwrap_or(0);
            app.state::<Writing>()
                .previous_app
                .store(pid, Ordering::Release);
        }
        let state = app.state::<Writing>();
        state.quick_requested.store(true, Ordering::Release);
        if state.quick_ready.load(Ordering::Acquire)
            && state.quick_requested.swap(false, Ordering::AcqRel)
        {
            let _ = w.show();
            let _ = w.set_focus();
            let _ = w.emit("quick-focus", ());
        }
    }
}
fn hide_quick(app: &AppHandle) -> Result<(), String> {
    if let Some(w) = app.get_webview_window("quick") {
        w.hide().map_err(err)?;
    }
    let pid = app
        .state::<Writing>()
        .previous_app
        .swap(0, Ordering::AcqRel);
    if pid > 0 && pid != std::process::id() as i32 {
        if let Some(previous) = NSRunningApplication::runningApplicationWithProcessIdentifier(pid) {
            #[allow(deprecated)]
            previous.activateWithOptions(NSApplicationActivationOptions::ActivateIgnoringOtherApps);
        }
    }
    Ok(())
}
#[tauri::command]
fn writing_dismiss(app: AppHandle, window: WebviewWindow, quit: bool) -> Result<(), String> {
    if window.label() == "quick" {
        return hide_quick(&app);
    }
    app.state::<Writing>().voice.cancel_test();
    if quit {
        app.state::<Writing>()
            .quitting
            .store(true, Ordering::Release);
        app.exit(0);
    } else {
        window.hide().map_err(err)?;
    }
    Ok(())
}
pub fn run() {
    unsafe { voice::ritual_observe_launch() };
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .plugin(
            tauri_plugin_global_shortcut::Builder::new()
                .with_handler(|app, key, event| voice::route(app, key, event.state))
                .build(),
        )
        .menu(|app| {
            let menu = Menu::default(app)?;
            for item in menu.items()? {
                if let MenuItemKind::Submenu(file) = item {
                    if file.text()? == "File" {
                        for (position, (id, label, shortcut)) in [
                            ("new-page", "New Note", Some("Cmd+N")),
                            ("open-quick", "Quick Note", None),
                            ("choose-folder", "Open Existing Folder…", Some("Cmd+O")),
                            ("save-page", "Save Note", Some("Cmd+S")),
                        ]
                        .into_iter()
                        .enumerate()
                        {
                            file.insert(
                                &MenuItem::with_id(app, id, label, true, shortcut)?,
                                position,
                            )?;
                        }
                    }
                }
            }
            Ok(menu)
        })
        .on_menu_event(|app, event| match event.id().as_ref() {
            "open-quick" => show_quick(app),
            action @ ("new-page" | "choose-folder") => {
                show_main(app);
                let _ = app.emit_to("main", "writing-action", action);
            }
            "save-page" => {
                let quick = app
                    .get_webview_window("quick")
                    .is_some_and(|w| w.is_focused().unwrap_or(false));
                let _ = app.emit_to(
                    if quick { "quick" } else { "main" },
                    "writing-action",
                    "save-page",
                );
            }
            _ => (),
        })
        .setup(|app| {
            let state = Writing::open(app.path().app_data_dir()?)?;
            let key = state.prefs.lock().map_err(err)?.shortcut.clone();
            if let Err(e) = app.global_shortcut().register(key.as_str()) {
                *state.warning.lock().map_err(err)? =
                    Some(format!("Quick Note shortcut unavailable: {e}"));
            }
            app.manage(state);
            voice::register(app.handle(), &app.state::<Writing>());
            MARKER_SWIPE.with(|_| ());
            tauri::WebviewWindowBuilder::new(
                app,
                "quick",
                tauri::WebviewUrl::App("index.html?quick".into()),
            )
            .title("Quick Note")
            .transparent(true)
            .inner_size(500., 300.)
            .min_inner_size(360., 210.)
            .always_on_top(true)
            .visible_on_all_workspaces(true)
            .title_bar_style(tauri::TitleBarStyle::Overlay)
            .hidden_title(true)
            .visible(false)
            .focused(false)
            .center()
            .build()?;
            apply_glass(app.handle(), writing_appearance(app.state())?)?;
            observe_display_options(app.handle().clone());
            let quick = MenuItem::with_id(app, "quick-note", "Quick Note", true, None::<&str>)?;
            let main = MenuItem::with_id(app, "library", "Open Ritual", true, None::<&str>)?;
            let quit = MenuItem::with_id(app, "quit-writing", "Quit Ritual", true, None::<&str>)?;
            let menu = Menu::with_items(app, &[&quick, &main, &quit])?;
            TrayIconBuilder::new()
                .icon(tauri::include_image!("icons/menu-template.png"))
                .icon_as_template(true)
                .tooltip("Ritual")
                .menu(&menu)
                .on_menu_event(|app, e| match e.id().as_ref() {
                    "quick-note" => show_quick(app),
                    "library" => show_main(app),
                    "quit-writing" => app.exit(0),
                    _ => (),
                })
                .build(app)?;
            Ok(())
        })
        .on_window_event(|w, e| {
            if let WindowEvent::CloseRequested { api, .. } = e {
                api.prevent_close();
                if w.label() == "quick" {
                    let _ = hide_quick(w.app_handle());
                } else {
                    let _ = w.emit("writing-close", false);
                }
            }
        })
        .invoke_handler(tauri::generate_handler![
            ledger::insights::insights_status,
            ledger::insights::insights_configure,
            ledger::insights::insights_sources,
            ledger::insights::insights_generate,
            ledger::ledger_poll,
            ledger::ledger_status,
            ledger::ledger_day,
            ledger::ledger_range,
            ledger::ledger_add_thought,
            ledger::ledger_reflect,
            ledger::ledger_promote,
            ledger::note_history,
            ledger::note_snapshot,
            ledger::task_list,
            ledger::task_create,
            ledger::task_update,
            voice::voice_status,
            voice::voice_configure,
            voice::voice_drafts,
            voice::voice_recover,
            voice::voice_attachment,
            writing_workspace,
            finish_writing_setup,
            writing_appearance,
            change_appearance,
            writing_window_ready,
            play_marker_swipe,
            writing_list,
            writing_read,
            writing_save,
            writing_folder,
            writing_reveal,
            writing_shortcut,
            writing_dismiss
        ])
        .build(tauri::generate_context!())
        .expect("Ritual could not start")
        .run(|app, event| match event {
            RunEvent::ExitRequested { api, .. }
                if !app.state::<Writing>().quitting.load(Ordering::Acquire) =>
            {
                api.prevent_exit();
                let _ = app.emit_to("main", "writing-close", true);
            }
            RunEvent::Reopen {
                has_visible_windows: false,
                ..
            } => show_main(app),
            _ => (),
        });
}

#[cfg(test)]
mod appearance_tests {
    use super::*;
    #[test]
    fn existing_preferences_keep_their_folder_and_get_quiet_warm_paper() {
        let prefs: Preferences =
            serde_json::from_str(r#"{"vault":"/Notes","shortcut":"Ctrl+Alt+N"}"#).unwrap();
        assert_eq!(prefs.setup_version, 0);
        assert!(!prefs.insights);
        assert_eq!(prefs.appearance, Appearance::default());
        assert_eq!(prefs.vault, PathBuf::from("/Notes"));
    }
    #[test]
    fn setup_completion_survives_reopening_with_the_same_preferences() {
        let directory = tempfile::tempdir().unwrap();
        let open = || Writing::open(directory.path().to_path_buf()).unwrap();
        let writing = open();
        let before = writing.prefs.lock().unwrap().clone();
        assert_eq!(before.setup_version, 0);
        drop(writing); // Closing without finishing keeps setup available.
        let writing = open();
        assert_eq!(writing.prefs.lock().unwrap().setup_version, 0);
        writing.finish_setup().unwrap();
        drop(writing);
        let writing = open();
        let after = writing.prefs.lock().unwrap();
        assert_eq!(after.setup_version, 1);
        assert_eq!(after.vault, before.vault);
        assert_eq!(after.shortcut, before.shortcut);
        assert_eq!(after.appearance, before.appearance);
    }
    #[test]
    fn reduced_transparency_only_changes_the_effective_material() {
        let appearance = Appearance {
            theme: WritingTheme::FrostedGlass,
            animate_margins: true,
        };
        let mut display = DisplayAppearance {
            appearance,
            reduce_motion: false,
            reduce_transparency: false,
        };
        assert!(display.glass());
        display.reduce_transparency = true;
        assert!(!display.glass());
        assert_eq!(display.appearance, appearance);
        let encoded = serde_json::to_value(appearance).unwrap();
        assert_eq!(encoded["animateMargins"], true);
        assert_eq!(encoded["theme"], "frosted-glass");
    }
}
