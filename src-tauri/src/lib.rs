mod crypto;
mod export;
mod knowledge;
mod model;
mod platform;
mod store;
mod tasks;

use base64::Engine;
use chrono::{Local, Utc};
use model::{CaptureDetail, CaptureRecord, DerivedArtifact, SearchHit, Settings};
use sha2::{Digest, Sha256};
#[cfg(windows)]
use std::os::windows::process::CommandExt;
use std::str::FromStr;
use std::{
    io::{Read, Write},
    path::PathBuf,
    process::{Command, Stdio},
    sync::{
        atomic::{AtomicBool, AtomicU64, Ordering},
        Mutex,
    },
    time::{Duration, Instant},
};
use tasks::{CalendarDay, DaySummary, Reflection, Task, TaskChanges};
use tauri::{
    menu::{Menu, MenuItem},
    tray::TrayIconBuilder,
    Emitter, Manager, PhysicalPosition, State, WindowEvent,
};
use tauri_plugin_global_shortcut::{GlobalShortcutExt, ShortcutState};
use tauri_plugin_notification::NotificationExt;

struct AppState {
    store: Mutex<store::Store>,
    pending: Mutex<Option<PendingCapture>>,
    capture_in_progress: AtomicBool,
    shortcut_warning: Mutex<Option<String>>,
    shortcut_status: Mutex<Vec<ShortcutStatus>>,
    latest_toast: Mutex<Option<CaptureOutcome>>,
    shortcut_generation: AtomicU64,
    #[cfg(target_os = "linux")]
    shortcut_worker: Mutex<Option<tauri::async_runtime::JoinHandle<()>>>,
}

#[derive(Clone, serde::Serialize)]
struct ShortcutStatus {
    id: String,
    state: String,
    trigger: String,
    detail: Option<String>,
}

fn shortcut_statuses(settings: &Settings, state: &str) -> Vec<ShortcutStatus> {
    [
        ("capture", &settings.capture_shortcut),
        ("region", &settings.region_shortcut),
        ("search", &settings.search_shortcut),
    ]
    .into_iter()
    .map(|(id, trigger)| ShortcutStatus {
        id: id.into(),
        state: state.into(),
        trigger: trigger.clone(),
        detail: None,
    })
    .collect()
}

fn publish_shortcuts(app: &tauri::AppHandle, statuses: Vec<ShortcutStatus>) {
    if let Ok(mut current) = app.state::<AppState>().shortcut_status.lock() {
        *current = statuses.clone();
    }
    let _ = app.emit("shortcut-status", statuses);
}

struct PendingCapture {
    raw: platform::RawCapture,
    region_required: bool,
}
#[derive(serde::Serialize)]
struct ArchiveStatus {
    locked: bool,
    needs_setup: bool,
}
struct CaptureGuard<'a>(&'a AtomicBool);
impl Drop for CaptureGuard<'_> {
    fn drop(&mut self) {
        self.0.store(false, Ordering::Release);
    }
}

#[derive(Clone, serde::Serialize)]
struct CaptureOutcome {
    status: String,
    id: Option<String>,
    preview: Option<String>,
    application: Option<String>,
    window_title: Option<String>,
}

#[derive(Debug, PartialEq, Eq)]
enum CaptureDecision {
    Paused,
    Denied,
    Ask,
    Allow,
}
fn capture_decision(settings: &Settings, executable: &str) -> CaptureDecision {
    if settings.paused {
        return CaptureDecision::Paused;
    }
    match settings.app_policies.get(&executable.to_lowercase()) {
        None => CaptureDecision::Ask,
        Some(value) if value == "allow" => CaptureDecision::Allow,
        Some(value) if value == "ask" => CaptureDecision::Ask,
        Some(_) => CaptureDecision::Denied,
    }
}

fn failure(message: &str) -> CaptureOutcome {
    CaptureOutcome {
        status: message.into(),
        id: None,
        preview: None,
        application: None,
        window_title: None,
    }
}
#[tauri::command]
fn archive_status(state: State<AppState>) -> Result<ArchiveStatus, String> {
    let store = state.store.lock().map_err(|e| e.to_string())?;
    Ok(ArchiveStatus {
        locked: store.is_locked(),
        needs_setup: {
            #[cfg(target_os = "linux")]
            {
                store.needs_setup()
            }
            #[cfg(not(target_os = "linux"))]
            {
                false
            }
        },
    })
}
#[tauri::command]
fn unlock_archive(
    app: tauri::AppHandle,
    passphrase: String,
    confirmation: Option<String>,
) -> Result<(), String> {
    #[cfg(target_os = "linux")]
    {
        let state = app.state::<AppState>();
        let mut store = state.store.lock().map_err(|e| e.to_string())?;
        if !store.is_locked() {
            return Ok(());
        }
        store.unlock(&passphrase, confirmation.as_deref())?;
        let settings = store.read_settings()?;
        drop(store);
        let warnings = register_shortcuts(&app, &settings);
        *state.shortcut_warning.lock().map_err(|e| e.to_string())? =
            (!warnings.is_empty()).then(|| warnings.join(" · "));
        let _ = app.emit("archive-unlocked", ());
        Ok(())
    }
    #[cfg(not(target_os = "linux"))]
    {
        let _ = (app, passphrase, confirmation);
        Err("Passphrase unlock is available on Linux only".into())
    }
}
fn preview(raw: &platform::RawCapture, status: &str) -> CaptureOutcome {
    CaptureOutcome {
        status: status.into(),
        id: None,
        preview: Some(format!(
            "data:image/png;base64,{}",
            base64::engine::general_purpose::STANDARD.encode(&raw.png)
        )),
        application: Some(raw.application.clone()),
        window_title: Some(raw.window_title.clone()),
    }
}
fn start_capture(app: &tauri::AppHandle, region: bool) -> Result<CaptureOutcome, String> {
    let state = app.state::<AppState>();
    if state
        .capture_in_progress
        .compare_exchange(false, true, Ordering::AcqRel, Ordering::Acquire)
        .is_err()
    {
        return Ok(failure("in-progress"));
    }
    let _guard = CaptureGuard(&state.capture_in_progress);
    if state.pending.lock().map_err(|e| e.to_string())?.is_some() {
        return Ok(failure("pending"));
    }
    let settings = state
        .store
        .lock()
        .map_err(|e| e.to_string())?
        .read_settings()?;
    if settings.paused {
        return Ok(failure("paused"));
    }
    let executable = platform::foreground_executable()?;
    if capture_decision(&settings, &executable) == CaptureDecision::Denied {
        return Ok(failure("denied"));
    }
    let raw = platform::active_window()?;
    let decision = capture_decision(&settings, &raw.executable);
    if decision == CaptureDecision::Denied {
        return Ok(failure("denied"));
    }
    if region || decision == CaptureDecision::Ask {
        let outcome = preview(&raw, if region { "select-region" } else { "ask" });
        *state.pending.lock().map_err(|e| e.to_string())? = Some(PendingCapture {
            raw,
            region_required: region,
        });
        if let Err(error) = app.emit("capture-pending", &outcome) {
            *state.pending.lock().map_err(|e| e.to_string())? = None;
            return Err(error.to_string());
        }
        if let Some(window) = app.get_webview_window("main") {
            let _ = window.show();
            let _ = window.set_focus();
        }
        return Ok(outcome);
    }
    commit_raw(app, raw)
}
fn capture_from_shortcut(app: &tauri::AppHandle, region: bool) {
    let failure = match start_capture(app, region) {
        Ok(outcome) if ["committed", "ask", "select-region"].contains(&outcome.status.as_str()) => {
            None
        }
        Ok(outcome) => Some(format!("Capture {}", outcome.status)),
        Err(error) => Some(error),
    };
    if let Some(error) = failure {
        let _ = app.emit("capture-failed", &error);
        if let Some(window) = app.get_webview_window("main") {
            let _ = window.show();
            let _ = window.set_focus();
        }
        let _ = app
            .notification()
            .builder()
            .title("Ritual could not capture")
            .body("Open Ritual for details")
            .show();
    }
}
fn commit_raw(app: &tauri::AppHandle, raw: platform::RawCapture) -> Result<CaptureOutcome, String> {
    let state = app.state::<AppState>();
    let settings = state
        .store
        .lock()
        .map_err(|e| e.to_string())?
        .read_settings()?;
    match capture_decision(&settings, &raw.executable) {
        CaptureDecision::Paused => return Ok(failure("paused")),
        CaptureDecision::Denied => return Ok(failure("denied")),
        CaptureDecision::Ask | CaptureDecision::Allow => {}
    }
    let now = Local::now();
    let id = uuid::Uuid::now_v7().to_string();
    let hash = format!("{:x}", Sha256::digest(&raw.png));
    let record = CaptureRecord {
        schema_version: 1,
        id: id.clone(),
        captured_at: now.to_rfc3339(),
        timezone: now.format("%:z").to_string(),
        application: raw.application.clone(),
        executable: raw.executable.clone(),
        window_title: raw.window_title.clone(),
        capture_type: raw.capture_type,
        bounds: raw.bounds,
        mime: "image/png".into(),
        plaintext_sha256: hash,
        annotation: String::new(),
        linked_note: None,
        created_with: env!("CARGO_PKG_VERSION").into(),
    };
    let ledger_error = {
        let store = state.store.lock().map_err(|e| e.to_string())?;
        let latest = store.read_settings()?;
        match capture_decision(&latest, &record.executable) {
            CaptureDecision::Paused => return Ok(failure("paused")),
            CaptureDecision::Denied => return Ok(failure("denied")),
            CaptureDecision::Ask | CaptureDecision::Allow => {}
        }
        store.commit_capture(&record, &raw.png, raw.uia_text.as_deref())?;
        knowledge::write_daily_note(&store, &record.captured_at[..10]).err()
    };
    spawn_ocr(app.clone(), id.clone(), raw.png);
    let outcome = CaptureOutcome {
        status: "committed".into(),
        id: Some(id),
        preview: None,
        application: Some(raw.application),
        window_title: Some(raw.window_title),
    };
    *state.latest_toast.lock().map_err(|e| e.to_string())? = Some(outcome.clone());
    let _ = app.emit("capture-committed", &outcome);
    if let Some(error) = ledger_error {
        let _ = app.emit("ledger-error", error);
    }
    if !show_capture_toast(app, &record.bounds) {
        let _ = app
            .notification()
            .builder()
            .title("Ritual captured")
            .body("Capture saved locally")
            .show();
    }
    Ok(outcome)
}
fn show_capture_toast(app: &tauri::AppHandle, bounds: &model::Bounds) -> bool {
    let Some(window) = app.get_webview_window("capture-toast") else {
        return false;
    };
    let center_x = bounds.x as i64 + bounds.width as i64 / 2;
    let center_y = bounds.y as i64 + bounds.height as i64 / 2;
    let monitor = app
        .available_monitors()
        .ok()
        .and_then(|monitors| {
            monitors.into_iter().find(|monitor| {
                let position = monitor.position();
                let size = monitor.size();
                center_x >= position.x as i64
                    && center_x < position.x as i64 + size.width as i64
                    && center_y >= position.y as i64
                    && center_y < position.y as i64 + size.height as i64
            })
        })
        .or_else(|| app.primary_monitor().ok().flatten());
    if let (Some(monitor), Ok(size)) = (monitor, window.outer_size()) {
        let area = monitor.work_area();
        let left = area.position.x as i64;
        let top = area.position.y as i64;
        let x = (left + area.size.width as i64 - size.width as i64 - 24).max(left);
        let y = (top + area.size.height as i64 - size.height as i64 - 24).max(top);
        let position = PhysicalPosition::new(
            x.clamp(i32::MIN as i64, i32::MAX as i64) as i32,
            y.clamp(i32::MIN as i64, i32::MAX as i64) as i32,
        );
        let _ = window.set_position(position);
    }
    window.show().is_ok()
}
fn spawn_ocr(app: tauri::AppHandle, id: String, png: Vec<u8>) {
    std::thread::spawn(move || {
        if let Ok(text) = tesseract_memory(&png) {
            if text.trim().is_empty() {
                return;
            }
            let derivative = DerivedArtifact {
                schema_version: 1,
                capture_id: id.clone(),
                kind: "ocr_text".into(),
                extractor: "Tesseract OCR".into(),
                extractor_version: "5".into(),
                created_at: Utc::now().to_rfc3339(),
                text,
            };
            let saved = app
                .state::<AppState>()
                .store
                .lock()
                .ok()
                .is_some_and(|store| store.write_derivative(&derivative).is_ok());
            if saved {
                let _ = app.emit("capture-enriched", id);
            }
        }
    });
}
fn tesseract_memory(png: &[u8]) -> Result<String, String> {
    let mut child = tesseract_candidates()
        .into_iter()
        .find_map(|candidate| {
            let mut command = Command::new(candidate);
            command
                .args(["stdin", "stdout", "-l", "eng"])
                .stdin(Stdio::piped())
                .stdout(Stdio::piped())
                .stderr(Stdio::null());
            #[cfg(windows)]
            command.creation_flags(0x08000000);
            command.spawn().ok()
        })
        .ok_or("Local OCR unavailable: install Tesseract 5")?;
    let mut stdin = child.stdin.take().ok_or("OCR input unavailable")?;
    let input = png.to_vec();
    let writer = std::thread::spawn(move || stdin.write_all(&input));
    let mut stdout = child.stdout.take().ok_or("OCR output unavailable")?;
    let reader = std::thread::spawn(move || {
        let mut bytes = Vec::new();
        let mut chunk = [0u8; 8192];
        while let Ok(n) = stdout.read(&mut chunk) {
            if n == 0 {
                break;
            }
            if bytes.len() < 1_000_000 {
                bytes.extend_from_slice(&chunk[..n.min(1_000_000 - bytes.len())]);
            }
        }
        bytes
    });
    let deadline = Instant::now() + Duration::from_secs(15);
    loop {
        if child.try_wait().map_err(|e| e.to_string())?.is_some() {
            let status = child.wait().map_err(|e| e.to_string())?;
            writer
                .join()
                .map_err(|_| "OCR input failed")?
                .map_err(|e| e.to_string())?;
            if !status.success() {
                return Err("OCR failed".into());
            }
            let output = reader.join().map_err(|_| "OCR output failed")?;
            return Ok(String::from_utf8_lossy(&output).into_owned());
        }
        if Instant::now() >= deadline {
            let _ = child.kill();
            let _ = child.wait();
            let _ = writer.join();
            let _ = reader.join();
            return Err("OCR timed out".into());
        }
        std::thread::sleep(Duration::from_millis(50));
    }
}
fn tesseract_candidates() -> Vec<PathBuf> {
    #[cfg(windows)]
    let mut candidates = vec![PathBuf::from("tesseract")];
    #[cfg(not(windows))]
    let candidates = vec![PathBuf::from("tesseract")];
    #[cfg(windows)]
    for variable in ["ProgramFiles", "ProgramFiles(x86)"] {
        if let Some(root) = std::env::var_os(variable) {
            candidates.push(PathBuf::from(root).join("Tesseract-OCR/tesseract.exe"));
        }
    }
    candidates
}
#[tauri::command]
fn ocr_status() -> String {
    for candidate in tesseract_candidates() {
        let mut command = Command::new(candidate);
        command.arg("--version");
        #[cfg(windows)]
        command.creation_flags(0x08000000);
        if let Ok(output) = command.output() {
            if output.status.success() {
                let bytes = if output.stdout.is_empty() {
                    &output.stderr
                } else {
                    &output.stdout
                };
                let version = String::from_utf8_lossy(bytes);
                return format!(
                    "Available: {}",
                    version.lines().next().unwrap_or("Tesseract")
                );
            }
        }
    }
    "Unavailable: install Tesseract 5 for screenshot text extraction".into()
}

#[tauri::command]
fn capture_window(app: tauri::AppHandle) -> Result<CaptureOutcome, String> {
    capture_from_ui(&app, false)
}
#[tauri::command]
fn capture_region(app: tauri::AppHandle) -> Result<CaptureOutcome, String> {
    capture_from_ui(&app, true)
}
fn capture_from_ui(app: &tauri::AppHandle, region: bool) -> Result<CaptureOutcome, String> {
    let window = app.get_webview_window("main");
    if let Some(window) = &window {
        window.hide().map_err(|e| e.to_string())?;
    }
    std::thread::sleep(Duration::from_millis(250));
    let outcome = start_capture(app, region);
    if let Some(window) = window {
        let _ = window.show();
        let _ = window.set_focus();
    }
    outcome
}
#[tauri::command]
fn finish_capture(
    app: tauri::AppHandle,
    allow: bool,
    region: Option<model::Bounds>,
) -> Result<CaptureOutcome, String> {
    let state = app.state::<AppState>();
    let pending = state
        .pending
        .lock()
        .map_err(|e| e.to_string())?
        .take()
        .ok_or("No pending capture")?;
    if !allow {
        return Ok(failure("cancelled"));
    }
    if pending.region_required && region.is_none() {
        return Err("Select a region before saving".into());
    }
    let mut raw = pending.raw;
    let settings = state
        .store
        .lock()
        .map_err(|e| e.to_string())?
        .read_settings()?;
    match capture_decision(&settings, &raw.executable) {
        CaptureDecision::Paused => return Ok(failure("paused")),
        CaptureDecision::Denied => return Ok(failure("denied")),
        CaptureDecision::Ask | CaptureDecision::Allow => {}
    }
    if let Some(bounds) = region {
        let image = image::load_from_memory(&raw.png).map_err(|e| e.to_string())?;
        if bounds.width == 0
            || bounds.height == 0
            || bounds.x < 0
            || bounds.y < 0
            || bounds.x as u64 + bounds.width as u64 > image.width() as u64
            || bounds.y as u64 + bounds.height as u64 > image.height() as u64
        {
            return Err("Invalid region".into());
        }
        let cropped = image.crop_imm(
            bounds.x as u32,
            bounds.y as u32,
            bounds.width,
            bounds.height,
        );
        let mut png = Vec::new();
        cropped
            .write_to(&mut std::io::Cursor::new(&mut png), image::ImageFormat::Png)
            .map_err(|e| e.to_string())?;
        raw.png = png;
        raw.bounds.x += bounds.x;
        raw.bounds.y += bounds.y;
        raw.bounds.width = bounds.width;
        raw.bounds.height = bounds.height;
        raw.capture_type = "region".into();
        raw.uia_text = None;
    }
    commit_raw(&app, raw)
}
#[tauri::command]
fn list_captures(state: State<AppState>) -> Result<Vec<CaptureRecord>, String> {
    state
        .store
        .lock()
        .map_err(|e| e.to_string())?
        .list_records()
}
#[tauri::command]
fn get_capture(id: String, state: State<AppState>) -> Result<CaptureDetail, String> {
    let store = state.store.lock().map_err(|e| e.to_string())?;
    Ok(CaptureDetail {
        record: store.read_record(&id)?,
        screenshot_data_url: format!(
            "data:image/png;base64,{}",
            base64::engine::general_purpose::STANDARD.encode(store.read_media(&id)?)
        ),
        derivatives: store.derivatives(&id)?,
    })
}
#[tauri::command]
fn annotate_capture(id: String, annotation: String, app: tauri::AppHandle) -> Result<(), String> {
    let state = app.state::<AppState>();
    let store = state.store.lock().map_err(|e| e.to_string())?;
    let mut record = store.read_record(&id)?;
    record.annotation = annotation;
    store.update_record(&record)?;
    let ledger_error = knowledge::write_daily_note(&store, &record.captured_at[..10]).err();
    drop(store);
    if let Some(error) = ledger_error {
        let _ = app.emit("ledger-error", error);
    }
    Ok(())
}
#[tauri::command]
fn delete_capture(id: String, app: tauri::AppHandle) -> Result<(), String> {
    let state = app.state::<AppState>();
    let store = state.store.lock().map_err(|e| e.to_string())?;
    let record = store.read_record(&id)?;
    store.delete_capture(&id)?;
    let ledger_error = knowledge::write_daily_note(&store, &record.captured_at[..10]).err();
    drop(store);
    let _ = app.emit("capture-deleted", id);
    if let Some(error) = ledger_error {
        let _ = app.emit("ledger-error", error);
    }
    Ok(())
}
#[tauri::command]
fn search(query: String, scope: String, state: State<AppState>) -> Result<Vec<SearchHit>, String> {
    let store = state.store.lock().map_err(|e| e.to_string())?;
    search_store(&store, &query, &scope)
}
#[tauri::command]
fn list_tasks(state: State<AppState>) -> Result<Vec<Task>, String> {
    let store = state.store.lock().map_err(|e| e.to_string())?;
    tasks::list(&store)
}
#[tauri::command]
fn create_task(changes: TaskChanges, state: State<AppState>) -> Result<Task, String> {
    let store = state.store.lock().map_err(|e| e.to_string())?;
    tasks::create(&store, changes)
}
#[tauri::command]
fn update_task(
    original: Task,
    changes: TaskChanges,
    state: State<AppState>,
) -> Result<Task, String> {
    let store = state.store.lock().map_err(|e| e.to_string())?;
    tasks::update(&store, original, changes)
}
#[tauri::command]
fn day_summary(date: String, state: State<AppState>) -> Result<DaySummary, String> {
    let date = chrono::NaiveDate::parse_from_str(&date, "%Y-%m-%d").map_err(|_| "Invalid date")?;
    let store = state.store.lock().map_err(|e| e.to_string())?;
    tasks::summary(&store, date)
}
#[tauri::command]
fn calendar_range(
    start: String,
    end: String,
    state: State<AppState>,
) -> Result<Vec<CalendarDay>, String> {
    let start =
        chrono::NaiveDate::parse_from_str(&start, "%Y-%m-%d").map_err(|_| "Invalid start date")?;
    let end =
        chrono::NaiveDate::parse_from_str(&end, "%Y-%m-%d").map_err(|_| "Invalid end date")?;
    let store = state.store.lock().map_err(|e| e.to_string())?;
    tasks::calendar_range(&store, start, end)
}
#[tauri::command]
fn save_daily_reflection(
    date: String,
    value: Reflection,
    expected: Reflection,
    state: State<AppState>,
) -> Result<Reflection, String> {
    let date = chrono::NaiveDate::parse_from_str(&date, "%Y-%m-%d").map_err(|_| "Invalid date")?;
    let store = state.store.lock().map_err(|e| e.to_string())?;
    tasks::save_reflection(&store, date, value, expected)
}
fn search_store(store: &store::Store, query: &str, scope: &str) -> Result<Vec<SearchHit>, String> {
    if !["All", "Recall", "Knowledge"].contains(&scope) {
        return Err("Invalid search scope".into());
    }
    let mut words = Vec::new();
    let mut app_filter = None;
    let mut before = None;
    let mut after = None;
    for word in query.split_whitespace() {
        if let Some(value) = word.strip_prefix("app:") {
            app_filter = Some(value.to_lowercase());
        } else if let Some(value) = word.strip_prefix("before:") {
            before = Some(value.to_string());
        } else if let Some(value) = word.strip_prefix("after:") {
            after = Some(value.to_string());
        } else {
            words.push(word);
        }
    }
    let text_query = words.join(" ");
    let mut hits = Vec::new();
    if scope != "Knowledge" {
        for id in store.search_ids(&text_query)? {
            let r = store.read_record(&id)?;
            if app_filter.as_ref().is_some_and(|v| {
                !r.application.to_lowercase().contains(v)
                    && !r.executable.to_lowercase().contains(v)
            }) {
                continue;
            }
            if before
                .as_ref()
                .is_some_and(|v| &r.captured_at[..10] >= v.as_str())
            {
                continue;
            }
            if after
                .as_ref()
                .is_some_and(|v| &r.captured_at[..10] <= v.as_str())
            {
                continue;
            }
            let extracted = store
                .derivatives(&id)?
                .into_iter()
                .map(|d| d.text)
                .collect::<Vec<_>>()
                .join(" ");
            hits.push(SearchHit {
                kind: "capture".into(),
                id,
                title: format!("{} — {}", r.application, r.window_title),
                subtitle: format!("Recall · {}", r.captured_at),
                snippet: if r.annotation.is_empty() {
                    extracted.chars().take(180).collect()
                } else {
                    r.annotation
                },
                timestamp: r.captured_at,
            });
        }
    }
    if scope != "Recall" && app_filter.is_none() && store.read_settings()?.vault.is_some() {
        let mut notes = knowledge::search_notes(store, &text_query)?;
        notes.retain(|n| {
            let day = n.timestamp.get(..10).unwrap_or("");
            !before.as_ref().is_some_and(|v| day >= v.as_str())
                && !after.as_ref().is_some_and(|v| day <= v.as_str())
        });
        hits.extend(notes);
        let terms: Vec<String> = text_query
            .split_whitespace()
            .map(str::to_lowercase)
            .collect();
        for task in tasks::list(store)? {
            if !terms
                .iter()
                .all(|term| task.text.to_lowercase().contains(term))
            {
                continue;
            }
            let day = task
                .scheduled
                .clone()
                .or(task.due.clone())
                .unwrap_or_default();
            if before.as_ref().is_some_and(|v| day.as_str() >= v.as_str())
                || after.as_ref().is_some_and(|v| day.as_str() <= v.as_str())
            {
                continue;
            }
            hits.push(SearchHit {
                kind: "task".into(),
                id: format!("{}#task={}", task.path, task.id),
                title: task.text,
                subtitle: format!("Task · {}", task.path),
                snippet: format!(
                    "{} · {}",
                    if task.completed { "Completed" } else { "Open" },
                    if day.is_empty() { "Undated" } else { &day }
                ),
                timestamp: task.completed_at.unwrap_or(day),
            });
        }
    }
    hits.sort_by(|a, b| b.timestamp.cmp(&a.timestamp));
    Ok(hits)
}
#[tauri::command]
fn get_settings(state: State<AppState>) -> Result<Settings, String> {
    state
        .store
        .lock()
        .map_err(|e| e.to_string())?
        .read_settings()
}
#[tauri::command]
fn shortcut_warning(state: State<AppState>) -> Result<Option<String>, String> {
    Ok(state
        .shortcut_warning
        .lock()
        .map_err(|e| e.to_string())?
        .clone())
}
#[tauri::command]
fn shortcut_status(state: State<AppState>) -> Result<Vec<ShortcutStatus>, String> {
    Ok(state
        .shortcut_status
        .lock()
        .map_err(|e| e.to_string())?
        .clone())
}
#[tauri::command]
fn rebind_shortcuts(app: tauri::AppHandle) -> Result<(), String> {
    let settings = app
        .state::<AppState>()
        .store
        .lock()
        .map_err(|e| e.to_string())?
        .read_settings()?;
    if !uses_wayland_portal() {
        app.global_shortcut()
            .unregister_all()
            .map_err(|e| e.to_string())?;
    }
    let warnings = register_shortcuts(&app, &settings);
    if warnings.is_empty() {
        Ok(())
    } else {
        Err(warnings.join(" · "))
    }
}
#[tauri::command]
fn save_settings(app: tauri::AppHandle, settings: Settings) -> Result<(), String> {
    for policy in settings.app_policies.values() {
        if !["allow", "ask", "deny"].contains(&policy.as_str()) {
            return Err("Invalid app policy".into());
        }
    }
    if let Some(vault) = &settings.vault {
        if !PathBuf::from(vault).is_dir() {
            return Err("Vault folder is unavailable".into());
        }
    }
    let capture = tauri_plugin_global_shortcut::Shortcut::from_str(&settings.capture_shortcut)
        .map_err(|e| e.to_string())?;
    let region = tauri_plugin_global_shortcut::Shortcut::from_str(&settings.region_shortcut)
        .map_err(|e| e.to_string())?;
    let search = tauri_plugin_global_shortcut::Shortcut::from_str(&settings.search_shortcut)
        .map_err(|e| e.to_string())?;
    if capture == region || capture == search || region == search {
        return Err("Capture, region, and search shortcuts must differ".into());
    }
    #[cfg(target_os = "linux")]
    if uses_wayland_portal() {
        wayland_shortcuts::validate(&settings)?;
    }
    let state = app.state::<AppState>();
    let store = state.store.lock().map_err(|e| e.to_string())?;
    let previous = store.read_settings()?;
    drop(store);
    if !uses_wayland_portal() {
        app.global_shortcut()
            .unregister_all()
            .map_err(|e| e.to_string())?;
        let result = app
            .global_shortcut()
            .register(capture)
            .and_then(|_| app.global_shortcut().register(region))
            .and_then(|_| app.global_shortcut().register(search));
        if let Err(error) = result {
            let _ = app.global_shortcut().unregister_all();
            let _ = app
                .global_shortcut()
                .register(previous.capture_shortcut.as_str());
            let _ = app
                .global_shortcut()
                .register(previous.region_shortcut.as_str());
            let _ = app
                .global_shortcut()
                .register(previous.search_shortcut.as_str());
            return Err(error.to_string());
        }
    }
    let store = state.store.lock().map_err(|e| e.to_string())?;
    if let Err(error) = store.write_settings(&settings) {
        if !uses_wayland_portal() {
            let _ = app.global_shortcut().unregister_all();
            let _ = app
                .global_shortcut()
                .register(previous.capture_shortcut.as_str());
            let _ = app
                .global_shortcut()
                .register(previous.region_shortcut.as_str());
            let _ = app
                .global_shortcut()
                .register(previous.search_shortcut.as_str());
        }
        return Err(error);
    }
    let mut ledger_errors = Vec::new();
    if settings.vault.is_some() {
        match store.list_records() {
            Ok(records) => {
                let dates: std::collections::BTreeSet<String> = records
                    .into_iter()
                    .map(|r| r.captured_at[..10].to_string())
                    .collect();
                for date in dates {
                    if let Err(error) = knowledge::write_daily_note(&store, &date) {
                        ledger_errors.push(format!("{date}: {error}"));
                    }
                }
            }
            Err(error) => ledger_errors.push(error),
        }
    }
    drop(store);
    *state.shortcut_warning.lock().map_err(|e| e.to_string())? = None;
    if uses_wayland_portal() {
        let warnings = register_shortcuts(&app, &settings);
        if !warnings.is_empty() {
            *state.shortcut_warning.lock().map_err(|e| e.to_string())? = Some(warnings.join(" · "));
        }
    } else {
        publish_shortcuts(&app, shortcut_statuses(&settings, "bound"));
    }
    if !ledger_errors.is_empty() {
        let _ = app.emit("ledger-error", ledger_errors.join("; "));
    }
    Ok(())
}
fn uses_wayland_portal() -> bool {
    #[cfg(target_os = "linux")]
    {
        std::env::var_os("WAYLAND_DISPLAY").is_some()
    }
    #[cfg(not(target_os = "linux"))]
    {
        false
    }
}
fn register_shortcuts(app: &tauri::AppHandle, settings: &Settings) -> Vec<String> {
    #[cfg(target_os = "linux")]
    if uses_wayland_portal() {
        if let Ok(mut warning) = app.state::<AppState>().shortcut_warning.lock() {
            *warning = None;
        }
        let _ = app.emit("shortcut-warning", Option::<String>::None);
        publish_shortcuts(app, shortcut_statuses(settings, "pending"));
        wayland_shortcuts::start(app.clone(), settings.clone());
        return Vec::new();
    }
    let mut warnings = Vec::new();
    if let Err(error) = app
        .global_shortcut()
        .register(settings.capture_shortcut.as_str())
    {
        warnings.push(format!("Capture shortcut unavailable: {error}"));
    }
    if let Err(error) = app
        .global_shortcut()
        .register(settings.region_shortcut.as_str())
    {
        warnings.push(format!("Region shortcut unavailable: {error}"));
    }
    if let Err(error) = app
        .global_shortcut()
        .register(settings.search_shortcut.as_str())
    {
        warnings.push(format!("Search shortcut unavailable: {error}"));
    }
    let mut statuses = shortcut_statuses(settings, "bound");
    for status in &mut statuses {
        if let Some(warning) = warnings
            .iter()
            .find(|warning| warning.to_lowercase().starts_with(&status.id))
        {
            status.state = "unavailable".into();
            status.detail = Some(warning.clone());
        }
    }
    publish_shortcuts(app, statuses);
    warnings
}

#[cfg(target_os = "linux")]
mod wayland_shortcuts {
    use super::*;
    use ashpd::desktop::global_shortcuts::{BindShortcutsOptions, GlobalShortcuts, NewShortcut};
    use futures_util::StreamExt;

    fn portal_trigger(shortcut: &str) -> Result<String, String> {
        let parts: Vec<&str> = shortcut.split('+').collect();
        let (key, modifiers) = parts.split_last().ok_or("Invalid shortcut")?;
        if key.is_empty()
            || !key
                .bytes()
                .all(|byte| byte.is_ascii_alphanumeric() || byte == b'_')
        {
            return Err("Wayland shortcut key must be a letter, number, or named key".into());
        }
        let mut normalized = Vec::new();
        for modifier in modifiers {
            normalized.push(match modifier.to_ascii_lowercase().as_str() {
                "ctrl" | "control" => "CTRL",
                "alt" => "ALT",
                "shift" => "SHIFT",
                "super" | "meta" | "logo" => "LOGO",
                _ => return Err("Unsupported Wayland shortcut modifier".into()),
            });
        }
        let key = match key.to_ascii_lowercase().as_str() {
            "space" => "space".to_string(),
            "enter" => "Return".to_string(),
            "esc" => "Escape".to_string(),
            _ if key.len() == 1 => key.to_ascii_lowercase(),
            _ => key.to_string(),
        };
        normalized.push(&key);
        Ok(normalized.join("+"))
    }

    pub fn validate(settings: &Settings) -> Result<(), String> {
        portal_trigger(&settings.capture_shortcut)?;
        portal_trigger(&settings.region_shortcut)?;
        portal_trigger(&settings.search_shortcut)?;
        Ok(())
    }

    pub fn start(app: tauri::AppHandle, settings: Settings) {
        let generation = app
            .state::<AppState>()
            .shortcut_generation
            .fetch_add(1, Ordering::AcqRel)
            + 1;
        let state = app.state::<AppState>();
        if let Ok(mut worker) = state.shortcut_worker.lock() {
            if let Some(previous) = worker.take() {
                previous.abort();
            }
        }
        let worker_app = app.clone();
        let handle = tauri::async_runtime::spawn(async move {
            let result = run(&worker_app, &settings, generation).await;
            if let Err(error) = result {
                let state = worker_app.state::<AppState>();
                if state.shortcut_generation.load(Ordering::Acquire) == generation {
                    let state_name = if error.to_lowercase().contains("cancel")
                        || error.to_lowercase().contains("denied")
                    {
                        "denied"
                    } else {
                        "unavailable"
                    };
                    let mut statuses = shortcut_statuses(&settings, state_name);
                    for status in &mut statuses {
                        status.detail = Some(error.clone());
                    }
                    publish_shortcuts(&worker_app, statuses);
                    let warning = format!("Wayland shortcuts unavailable: {error}");
                    if let Ok(mut slot) = state.shortcut_warning.lock() {
                        *slot = Some(warning.clone());
                    }
                    let _ = worker_app.emit("shortcut-warning", Some(warning));
                }
            }
        });
        if let Ok(mut worker) = state.shortcut_worker.lock() {
            *worker = Some(handle);
        };
    }

    async fn run(
        app: &tauri::AppHandle,
        settings: &Settings,
        generation: u64,
    ) -> Result<(), String> {
        let capture_trigger = portal_trigger(&settings.capture_shortcut)?;
        let region_trigger = portal_trigger(&settings.region_shortcut)?;
        let search_trigger = portal_trigger(&settings.search_shortcut)?;
        let connection = ashpd::zbus::Connection::session()
            .await
            .map_err(|e| format!("Could not connect to the desktop portal bus: {e}"))?;
        let app_id = ashpd::AppID::try_from(app.config().identifier.as_str())
            .map_err(|e| format!("Invalid desktop application ID: {e}"))?;
        ashpd::register_host_app_with_connection(connection.clone(), app_id)
            .await
            .map_err(|e| format!("Could not register Ritual's desktop application ID: {e}"))?;
        let portal = GlobalShortcuts::with_connection(connection)
            .await
            .map_err(|e| format!("Could not open the global shortcut portal: {e}"))?;
        let session = portal
            .create_session(Default::default())
            .await
            .map_err(|e| format!("Could not create a global shortcut session: {e}"))?;
        let shortcuts = [
            NewShortcut::new("capture", "Capture active window")
                .preferred_trigger(Some(capture_trigger.as_str())),
            NewShortcut::new("region", "Select a region to capture")
                .preferred_trigger(Some(region_trigger.as_str())),
            NewShortcut::new("search", "Search Ritual")
                .preferred_trigger(Some(search_trigger.as_str())),
        ];
        let request = portal
            .bind_shortcuts(&session, &shortcuts, None, BindShortcutsOptions::default())
            .await
            .map_err(|e| format!("Could not send the global shortcut request: {e}"))?;
        let bound = request
            .response()
            .map_err(|e| format!("Desktop rejected the shortcut request: {e}"))?;
        let mut statuses = shortcut_statuses(settings, "unavailable");
        for status in &mut statuses {
            if let Some(shortcut) = bound
                .shortcuts()
                .iter()
                .find(|item| item.id() == status.id.as_str())
            {
                if shortcut.trigger_description().trim().is_empty() {
                    status.detail = Some("The desktop did not assign a key combination".into());
                } else {
                    status.state = "bound".into();
                    status.trigger = shortcut.trigger_description().into();
                }
            } else {
                status.detail = Some("The desktop did not bind this shortcut".into());
            }
        }
        if app
            .state::<AppState>()
            .shortcut_generation
            .load(Ordering::Acquire)
            == generation
        {
            publish_shortcuts(app, statuses.clone());
            let warning = statuses
                .iter()
                .find(|status| status.state != "bound")
                .map(|status| {
                    format!(
                        "{} shortcut unavailable: {}",
                        status.id,
                        status.detail.as_deref().unwrap_or("not assigned")
                    )
                });
            if let Ok(mut slot) = app.state::<AppState>().shortcut_warning.lock() {
                *slot = warning.clone();
            }
            let _ = app.emit("shortcut-warning", warning);
        }
        let mut activated = portal
            .receive_activated()
            .await
            .map_err(|e| e.to_string())?;
        loop {
            if app
                .state::<AppState>()
                .shortcut_generation
                .load(Ordering::Acquire)
                != generation
            {
                let _ = session.close().await;
                return Ok(());
            }
            match tokio::time::timeout(Duration::from_millis(300), activated.next()).await {
                Ok(Some(event)) if event.shortcut_id() == "capture" => {
                    eprintln!("Ritual shortcut activated: capture");
                    let handle = app.clone();
                    std::thread::spawn(move || capture_from_shortcut(&handle, false));
                }
                Ok(Some(event)) if event.shortcut_id() == "region" => {
                    eprintln!("Ritual shortcut activated: region");
                    let handle = app.clone();
                    std::thread::spawn(move || capture_from_shortcut(&handle, true));
                }
                Ok(Some(event)) if event.shortcut_id() == "search" => {
                    if let Some(window) = app.get_webview_window("search") {
                        let _ = window.show();
                        let _ = window.set_focus();
                    }
                }
                Ok(Some(_)) | Err(_) => {}
                Ok(None) => {
                    let _ = session.close().await;
                    return Err("shortcut session closed".into());
                }
            }
        }
    }

    #[cfg(test)]
    mod tests {
        use super::*;
        #[test]
        fn portal_triggers_follow_xdg_shortcuts_syntax() {
            assert_eq!(
                portal_trigger("Ctrl+Shift+Space").unwrap(),
                "CTRL+SHIFT+space"
            );
            assert_eq!(portal_trigger("Ctrl+Alt+Space").unwrap(), "CTRL+ALT+space");
            assert!(portal_trigger("Ctrl+Unknown+Space").is_err());
        }
    }
}
#[tauri::command]
fn list_notes(state: State<AppState>) -> Result<Vec<model::Note>, String> {
    let store = state.store.lock().map_err(|e| e.to_string())?;
    knowledge::list_notes(&store)
}
#[tauri::command]
fn read_note(path: String, state: State<AppState>) -> Result<model::Note, String> {
    let store = state.store.lock().map_err(|e| e.to_string())?;
    knowledge::read_note(&store, &path)
}
#[tauri::command]
fn save_note(
    path: String,
    content: String,
    expected_content: String,
    state: State<AppState>,
) -> Result<model::Note, String> {
    let store = state.store.lock().map_err(|e| e.to_string())?;
    knowledge::save_note_checked(&store, &path, &content, &expected_content)
}
#[tauri::command]
fn create_note(
    path: String,
    content: String,
    state: State<AppState>,
) -> Result<model::Note, String> {
    let store = state.store.lock().map_err(|e| e.to_string())?;
    knowledge::create_note(&store, &path, &content)
}
#[tauri::command]
fn promote_capture(
    id: String,
    title: String,
    state: State<AppState>,
) -> Result<model::Note, String> {
    let store = state.store.lock().map_err(|e| e.to_string())?;
    let mut record = store.read_record(&id)?;
    let note = knowledge::promote(&store, &record, &title)?;
    record.linked_note = Some(note.path.clone());
    store.update_record(&record)?;
    Ok(note)
}
#[tauri::command]
fn link_capture(id: String, path: String, state: State<AppState>) -> Result<(), String> {
    let store = state.store.lock().map_err(|e| e.to_string())?;
    link_capture_in_store(&store, &id, &path)
}
fn link_capture_in_store(store: &store::Store, id: &str, path: &str) -> Result<(), String> {
    let note = knowledge::read_note(store, path)?;
    let mut record = store.read_record(id)?;
    let link = format!("[[ritual:capture:{}]]", id);
    if !note.content.contains(&link) {
        knowledge::save_note(store, path, &(note.content + "\n\n" + &link + "\n"))?;
    }
    record.linked_note = Some(path.into());
    store.update_record(&record)
}
#[tauri::command]
fn day_ledger(date: String, state: State<AppState>) -> Result<String, String> {
    let store = state.store.lock().map_err(|e| e.to_string())?;
    knowledge::project_day(&store, &date)
}
#[tauri::command]
fn hide_search_overlay(app: tauri::AppHandle) -> Result<(), String> {
    if let Some(window) = app.get_webview_window("search") {
        window.hide().map_err(|e| e.to_string())?;
    }
    Ok(())
}
#[tauri::command]
fn latest_capture_toast(state: State<AppState>) -> Result<Option<CaptureOutcome>, String> {
    Ok(state
        .latest_toast
        .lock()
        .map_err(|e| e.to_string())?
        .clone())
}
#[tauri::command]
fn hide_capture_toast(app: tauri::AppHandle, id: Option<String>) -> Result<(), String> {
    let state = app.state::<AppState>();
    let mut latest = state.latest_toast.lock().map_err(|e| e.to_string())?;
    if id
        .as_ref()
        .is_some_and(|id| latest.as_ref().and_then(|outcome| outcome.id.as_ref()) != Some(id))
    {
        return Ok(());
    }
    *latest = None;
    drop(latest);
    if let Some(window) = app.get_webview_window("capture-toast") {
        window.hide().map_err(|e| e.to_string())?;
    }
    Ok(())
}
#[tauri::command]
fn open_capture_from_toast(
    app: tauri::AppHandle,
    id: String,
    annotate: bool,
) -> Result<(), String> {
    app.state::<AppState>()
        .store
        .lock()
        .map_err(|e| e.to_string())?
        .read_record(&id)?;
    hide_capture_toast(app.clone(), Some(id.clone()))?;
    if let Some(window) = app.get_webview_window("main") {
        window.show().map_err(|e| e.to_string())?;
        window.set_focus().map_err(|e| e.to_string())?;
    }
    app.emit(
        if annotate {
            "annotate-capture"
        } else {
            "open-capture"
        },
        id,
    )
    .map_err(|e| e.to_string())
}
#[tauri::command]
fn open_overlay_result(app: tauri::AppHandle, kind: String, id: String) -> Result<(), String> {
    if let Some(window) = app.get_webview_window("search") {
        window.hide().map_err(|e| e.to_string())?;
    }
    if let Some(window) = app.get_webview_window("main") {
        window.show().map_err(|e| e.to_string())?;
        window.set_focus().map_err(|e| e.to_string())?;
    }
    app.emit(
        match kind.as_str() {
            "capture" => "open-capture",
            "task" => "open-task",
            _ => "open-note",
        },
        id,
    )
    .map_err(|e| e.to_string())
}
#[tauri::command]
fn export_archive(destination: String, state: State<AppState>) -> Result<String, String> {
    let store = state.store.lock().map_err(|e| e.to_string())?;
    Ok(export::export_archive(&store, &PathBuf::from(destination))?
        .to_string_lossy()
        .into_owned())
}

pub fn run() {
    #[cfg(target_os = "linux")]
    if std::env::var_os("WAYLAND_DISPLAY").is_some() {
        // Prefer a native surface even when the desktop exports GDK_BACKEND=x11.
        std::env::set_var("GDK_BACKEND", "wayland");
    }
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_notification::init())
        .plugin(
            tauri_plugin_global_shortcut::Builder::new()
                .with_handler(|app, shortcut, event| {
                    if event.state != ShortcutState::Pressed {
                        return;
                    }
                    let settings = app
                        .state::<AppState>()
                        .store
                        .lock()
                        .ok()
                        .and_then(|s| s.read_settings().ok());
                    if let Some(settings) = settings {
                        if tauri_plugin_global_shortcut::Shortcut::from_str(
                            &settings.capture_shortcut,
                        )
                        .ok()
                        .as_ref()
                            == Some(shortcut)
                        {
                            let handle = app.clone();
                            std::thread::spawn(move || capture_from_shortcut(&handle, false));
                        }
                        if tauri_plugin_global_shortcut::Shortcut::from_str(
                            &settings.region_shortcut,
                        )
                        .ok()
                        .as_ref()
                            == Some(shortcut)
                        {
                            let handle = app.clone();
                            std::thread::spawn(move || capture_from_shortcut(&handle, true));
                        }
                        if tauri_plugin_global_shortcut::Shortcut::from_str(
                            &settings.search_shortcut,
                        )
                        .ok()
                        .as_ref()
                            == Some(shortcut)
                        {
                            if let Some(window) = app.get_webview_window("search") {
                                let _ = window.show();
                                let _ = window.set_focus();
                            }
                        }
                    }
                })
                .build(),
        )
        .setup(|app| {
            let root = app.path().app_data_dir().map_err(|e| e.to_string())?;
            let store = store::Store::open(root).map_err(|e| e.to_string())?;
            let settings = if store.is_locked() {
                None
            } else {
                Some(store.read_settings().map_err(|e| e.to_string())?)
            };
            app.manage(AppState {
                store: Mutex::new(store),
                pending: Mutex::new(None),
                capture_in_progress: AtomicBool::new(false),
                shortcut_warning: Mutex::new(None),
                shortcut_status: Mutex::new(Vec::new()),
                latest_toast: Mutex::new(None),
                shortcut_generation: AtomicU64::new(0),
                #[cfg(target_os = "linux")]
                shortcut_worker: Mutex::new(None),
            });
            let show = MenuItem::with_id(app, "show", "Open Ritual", true, None::<&str>)?;
            let pause =
                MenuItem::with_id(app, "pause", "Pause or resume capture", true, None::<&str>)?;
            let quit = MenuItem::with_id(app, "quit", "Quit Ritual", true, None::<&str>)?;
            let menu = Menu::with_items(app, &[&show, &pause, &quit])?;
            let icon = app
                .default_window_icon()
                .ok_or("App icon unavailable")?
                .clone();
            TrayIconBuilder::new()
                .icon(icon)
                .menu(&menu)
                .tooltip("Ritual")
                .on_menu_event(|app, event| match event.id().0.as_str() {
                    "show" => {
                        if let Some(window) = app.get_webview_window("main") {
                            let _ = window.show();
                            let _ = window.set_focus();
                        }
                    }
                    "pause" => {
                        if let Ok(store) = app.state::<AppState>().store.lock() {
                            if let Ok(mut settings) = store.read_settings() {
                                settings.paused = !settings.paused;
                                if store.write_settings(&settings).is_ok() {
                                    let _ = app.emit("settings-changed", settings);
                                }
                            }
                        }
                    }
                    "quit" => app.exit(0),
                    _ => {}
                })
                .build(app)?;
            tauri::WebviewWindowBuilder::new(
                app,
                "search",
                tauri::WebviewUrl::App("index.html?overlay=1".into()),
            )
            .title("Search Ritual")
            .inner_size(640.0, 480.0)
            .decorations(false)
            .always_on_top(true)
            .skip_taskbar(true)
            .center()
            .visible(false)
            .build()?;
            tauri::WebviewWindowBuilder::new(
                app,
                "capture-toast",
                tauri::WebviewUrl::App("index.html?toast=1".into()),
            )
            .title("Ritual capture")
            .inner_size(400.0, 110.0)
            .decorations(false)
            .resizable(false)
            .always_on_top(true)
            .skip_taskbar(true)
            .center()
            .visible(false)
            .build()?;
            if let Some(window) = app.get_webview_window("main") {
                let _ = window.show();
                let _ = window.set_focus();
            }
            if let Some(settings) = settings {
                let warnings = register_shortcuts(app.handle(), &settings);
                if !warnings.is_empty() {
                    *app.state::<AppState>()
                        .shortcut_warning
                        .lock()
                        .map_err(|e| e.to_string())? = Some(warnings.join(" · "));
                }
            }
            Ok(())
        })
        .on_window_event(|window, event| {
            if ["main", "search", "capture-toast"].contains(&window.label()) {
                if let WindowEvent::CloseRequested { api, .. } = event {
                    api.prevent_close();
                    let _ = window.hide();
                }
            }
        })
        .invoke_handler(tauri::generate_handler![
            archive_status,
            unlock_archive,
            capture_window,
            capture_region,
            ocr_status,
            finish_capture,
            list_captures,
            get_capture,
            annotate_capture,
            delete_capture,
            search,
            list_tasks,
            create_task,
            update_task,
            day_summary,
            calendar_range,
            save_daily_reflection,
            get_settings,
            shortcut_warning,
            shortcut_status,
            rebind_shortcuts,
            save_settings,
            list_notes,
            read_note,
            save_note,
            create_note,
            promote_capture,
            link_capture,
            day_ledger,
            hide_search_overlay,
            latest_capture_toast,
            hide_capture_toast,
            open_capture_from_toast,
            open_overlay_result,
            export_archive
        ])
        .run(tauri::generate_context!())
        .expect("Ritual failed to start");
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn capture_policies_default_to_ask_and_pause_takes_precedence() {
        let mut settings = Settings::default();
        let executable = "C:\\Program Files\\Editor\\editor.exe";
        assert_eq!(
            capture_decision(&settings, executable),
            CaptureDecision::Ask
        );
        settings
            .app_policies
            .insert(executable.to_lowercase(), "allow".into());
        assert_eq!(
            capture_decision(&settings, executable),
            CaptureDecision::Allow
        );
        settings
            .app_policies
            .insert(executable.to_lowercase(), "deny".into());
        assert_eq!(
            capture_decision(&settings, executable),
            CaptureDecision::Denied
        );
        settings
            .app_policies
            .insert(executable.to_lowercase(), "unexpected".into());
        assert_eq!(
            capture_decision(&settings, executable),
            CaptureDecision::Denied
        );
        settings.paused = true;
        assert_eq!(
            capture_decision(&settings, executable),
            CaptureDecision::Paused
        );
    }

    #[test]
    fn recall_knowledge_filters_and_existing_note_link() {
        let dir = tempfile::tempdir().unwrap();
        let store = store::Store::test(dir.path().join("archive"));
        let vault = dir.path().join("vault");
        std::fs::create_dir(&vault).unwrap();
        let mut settings = store.read_settings().unwrap();
        settings.vault = Some(vault.to_string_lossy().into_owned());
        store.write_settings(&settings).unwrap();
        let record = CaptureRecord {
            schema_version: 1,
            id: "capture1".into(),
            captured_at: "2026-10-02T10:00:00+05:30".into(),
            timezone: "+05:30".into(),
            application: "Editor".into(),
            executable: "C:\\Editor\\editor.exe".into(),
            window_title: "Chronicle error".into(),
            capture_type: "window".into(),
            bounds: model::Bounds {
                x: 0,
                y: 0,
                width: 1,
                height: 1,
            },
            mime: "image/png".into(),
            plaintext_sha256: "hash".into(),
            annotation: String::new(),
            linked_note: None,
            created_with: "0.1.0".into(),
        };
        store
            .commit_capture(&record, b"png", Some("maxBloatFactor"))
            .unwrap();
        knowledge::save_note(&store, "Ideas.md", "# Chronicle notes\n").unwrap();
        let all = search_store(&store, "Chronicle", "All").unwrap();
        assert_eq!(all.len(), 2);
        assert!(all.iter().any(|hit| hit.kind == "capture"));
        assert!(all.iter().any(|hit| hit.kind == "note"));
        assert_eq!(
            search_store(&store, "Chronicle", "Recall").unwrap().len(),
            1
        );
        assert_eq!(
            search_store(&store, "Chronicle", "Knowledge")
                .unwrap()
                .len(),
            1
        );
        assert_eq!(search_store(&store, "maxBloat", "Recall").unwrap().len(), 1);
        assert_eq!(search_store(&store, "app:editor", "All").unwrap().len(), 1);
        assert_eq!(
            search_store(&store, "before:2026-10-03", "Recall")
                .unwrap()
                .len(),
            1
        );
        assert!(search_store(&store, "after:2026-10-02", "Recall")
            .unwrap()
            .is_empty());
        assert!(search_store(&store, "Chronicle", "Invalid").is_err());
        knowledge::save_note(
            &store,
            "Tasks.md",
            "- [ ] Review quarterly plan [due:: 2026-10-05]\n",
        )
        .unwrap();
        assert!(search_store(&store, "quarterly", "Knowledge")
            .unwrap()
            .iter()
            .any(|hit| hit.kind == "task"));
        assert!(search_store(&store, "quarterly", "Recall")
            .unwrap()
            .is_empty());

        link_capture_in_store(&store, "capture1", "Ideas.md").unwrap();
        link_capture_in_store(&store, "capture1", "Ideas.md").unwrap();
        assert_eq!(
            store
                .read_record("capture1")
                .unwrap()
                .linked_note
                .as_deref(),
            Some("Ideas.md")
        );
        assert_eq!(
            knowledge::read_note(&store, "Ideas.md")
                .unwrap()
                .content
                .matches("[[ritual:capture:capture1]]")
                .count(),
            1
        );
    }
}
