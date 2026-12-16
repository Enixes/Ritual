//! The Swift side owns only live Mac devices and UI. Rust owns each durable job,
//! including the vault selected at key-down, until the note has been committed.
use super::*;
use base64::{engine::general_purpose::STANDARD, Engine};
use serde_json::{json, Value};
use std::{
    collections::HashSet,
    ffi::{c_char, c_void, CStr, CString},
    sync::mpsc,
    thread,
};
use uuid::Uuid;

extern "C" {
    pub(super) fn ritual_observe_launch();
    pub(super) fn ritual_login_launch() -> bool;
    fn ritual_voice(
        json: *const c_char,
        context: *mut c_void,
        reply: extern "C" fn(*mut c_void, *const c_char),
    );
}

type Response = Result<Value, String>;
type Ticket = mpsc::Receiver<Response>;
extern "C" fn reply(token: *mut c_void, data: *const c_char) {
    // Swift calls exactly once with a borrowed C string, including on error.
    let tx = unsafe { Box::from_raw(token.cast::<mpsc::Sender<Response>>()) };
    let bytes = unsafe { CStr::from_ptr(data) }.to_bytes();
    let result = serde_json::from_slice::<Value>(bytes)
        .map_err(err)
        .and_then(|v| match v["error"].as_str() {
            Some(e) => Err(e.into()),
            None => Ok(v),
        });
    let _ = tx.send(result);
}
fn dispatch(args: Value) -> Ticket {
    let request = CString::new(args.to_string()).expect("JSON escapes nulls");
    let (tx, rx) = mpsc::channel::<Response>();
    unsafe { ritual_voice(request.as_ptr(), Box::into_raw(Box::new(tx)).cast(), reply) };
    rx
}
fn wait(ticket: Ticket) -> Response {
    ticket.recv().map_err(err)?
}
async fn call(args: Value) -> Response {
    let ticket = dispatch(args);
    tauri::async_runtime::spawn_blocking(move || wait(ticket))
        .await
        .map_err(err)?
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(default)]
pub(super) struct Options {
    pub(super) shortcut: String,
    enabled: bool,
    pointer: bool,
    language: String,
}
impl Default for Options {
    fn default() -> Self {
        Self {
            shortcut: "Ctrl+Alt+Space".into(),
            enabled: false,
            pointer: false,
            language: String::new(),
        }
    }
}

#[derive(Default)]
pub(super) struct Runtime {
    recording: Mutex<Option<Held>>,
    busy: Mutex<HashSet<Uuid>>,
    test: AtomicBool,
    // A note opened while its model request is running must never be silently
    // replaced under a live CodeMirror buffer, even before the first autosave.
    enriching: Mutex<std::collections::HashMap<PathBuf, bool>>,
}
impl Runtime {
    pub(super) fn cancel_test(&self) {
        self.test.store(false, Ordering::Release);
    }
    pub(super) fn opened(&self, path: &Path) {
        if let Some(open) = self.enriching.lock().unwrap().get_mut(path) {
            *open = true;
        }
    }
}

#[derive(Serialize, Deserialize, Default)]
struct Draft {
    vault: PathBuf,
    language: String,
    test: bool,
    transcript: Option<String>,
    path: Option<String>,
    error: Option<String>,
    suggestion: Option<String>,
    #[serde(default)]
    saved: bool,
}
struct Job {
    id: Uuid,
    dir: PathBuf,
    draft: Draft,
}
struct Held {
    job: Job,
    started: Ticket,
}

fn root(state: &Writing) -> PathBuf {
    state.prefs_path.with_file_name("Voice")
}
impl Job {
    fn load(state: &Writing, id: Uuid) -> Result<Self, String> {
        let dir = root(state).join(id.to_string());
        let draft =
            serde_json::from_slice(&fs::read(dir.join("draft.json")).map_err(err)?).map_err(err)?;
        Ok(Self { id, dir, draft })
    }
    fn update(&self) -> Result<(), String> {
        vault::atomic_note_write(
            &self.dir.join("draft.json"),
            &serde_json::to_string(&self.draft).map_err(err)?,
        )
    }
    fn remove(&self) {
        let _ = fs::remove_dir_all(&self.dir);
    }
    fn message(&self, text: &str) {
        dispatch(json!({"op":"message","id":self.id,"text":text}));
    }
    fn commit(&mut self, root: &Path) -> Result<(String, String), String> {
        let mut body = self.draft.transcript.clone().ok_or("Missing transcript")?;
        if body.trim().is_empty() {
            return Err("No words recognized.".into());
        }
        if self.draft.path.is_none() {
            // Match the typed editor's naming rule. Journal the chosen path
            // before publishing either file so replay reuses the same name.
            for candidate in vault::note_names(&body)? {
                if !root.join(&candidate).try_exists().map_err(err)? {
                    self.draft.path = Some(candidate);
                    break;
                }
            }
            self.update()?;
        }
        let path = self.draft.path.clone().unwrap();
        let clip = self.dir.join("clip.png");
        if clip.try_exists().map_err(err)? {
            let target = attachment(root, self.id, true)?;
            let bytes = fs::read(clip).map_err(err)?;
            if !target.try_exists().map_err(err)? {
                vault::create_bytes(&target, &bytes)?;
            } else if fs::read(&target).map_err(err)? != bytes {
                return Err("The existing clipping changed. Your draft is safe.".into());
            }
            body.push_str(&format!(
                "\n\n![Pointer clipping](Attachments/Ritual/{}.png)",
                self.id
            ));
        }
        body.push('\n');
        // A crash after the exclusive link but before journal cleanup is a
        // completed save only when both bytes and the stable path still match.
        if root.join(&path).try_exists().map_err(err)? {
            if vault::read_note(root, &path)?.content != body {
                return Err(
                    "The saved thought was edited. Check it before discarding this draft.".into(),
                );
            }
        } else {
            vault::create_note(root, &path, &body)?;
        }
        Ok((path, body))
    }
}

fn attachment(root: &Path, id: Uuid, create: bool) -> Result<PathBuf, String> {
    let mut path = root.to_owned();
    for part in ["Attachments", "Ritual"] {
        path.push(part);
        if create && !path.try_exists().map_err(err)? {
            fs::create_dir(&path).map_err(err)?;
        }
        if path.canonicalize().map_err(err)? != path {
            return Err("Unsafe attachment folder.".into());
        }
    }
    path.push(format!("{id}.png"));
    if path.is_symlink() {
        return Err("Unsafe attachment path.".into());
    }
    Ok(path)
}

#[tauri::command]
pub(super) fn voice_attachment(
    state: State<Writing>,
    folder: PathBuf,
    id: Uuid,
    open: bool,
) -> Result<String, String> {
    state.with_vault(&folder, |root| {
        let path = attachment(root, id, false)?;
        if !path.is_file() {
            return Err("Clipping unavailable.".into());
        }
        if open {
            Command::new("/usr/bin/open")
                .arg(path)
                .spawn()
                .map_err(err)?;
            return Ok(String::new());
        }
        let mut reader = image::ImageReader::with_format(
            std::io::BufReader::new(fs::File::open(path).map_err(err)?),
            image::ImageFormat::Png,
        );
        let mut limits = image::Limits::default();
        limits.max_image_width = Some(4096);
        limits.max_image_height = Some(4096);
        reader.limits(limits);
        let mut output = std::io::Cursor::new(Vec::new());
        reader
            .decode()
            .map_err(err)?
            .thumbnail(480, 320)
            .write_to(&mut output, image::ImageFormat::Png)
            .map_err(err)?;
        Ok(format!(
            "data:image/png;base64,{}",
            STANDARD.encode(output.into_inner())
        ))
    })
}

pub(super) fn register(app: &AppHandle, state: &Writing) {
    let p = state.prefs.lock().unwrap();
    if p.voice.enabled {
        if let Err(e) = app.global_shortcut().register(p.voice.shortcut.as_str()) {
            *state.warning.lock().unwrap() = Some(format!(
                "Voice shortcut unavailable: {e}. Choose another in Writing settings."
            ));
        }
    }
}
#[tauri::command]
pub(super) async fn voice_status(app: AppHandle) -> Response {
    let mut data = call(json!({"op":"status"})).await?;
    let state = app.state::<Writing>();
    let p = state.prefs.lock().map_err(err)?.clone();
    data["testArmed"] = json!(state.voice.test.load(Ordering::Acquire));
    data["options"] = json!(p.voice);
    data["registered"] = json!(
        p.voice.enabled
            && app
                .global_shortcut()
                .is_registered(p.voice.shortcut.as_str())
    );
    Ok(data)
}

#[tauri::command]
pub(super) async fn voice_configure(
    app: AppHandle,
    action: String,
    enabled: bool,
    value: String,
) -> Result<(), String> {
    let state = app.state::<Writing>();
    let mut next = state.prefs.lock().map_err(err)?.voice.clone();
    match action.as_str() {
        "login" => {
            return call(json!({"op":"login","enabled":enabled}))
                .await
                .map(|_| ())
        }
        "test" => {
            state
                .voice
                .test
                .store(enabled && next.enabled, Ordering::Release);
            return Ok(());
        }
        "pointer" => {
            if enabled {
                call(json!({"op":"screen"})).await?;
            }
            next.pointer = enabled;
        }
        "enable" => {
            if enabled {
                let result = call(json!({"op":"prepare"})).await?;
                next.language = result["language"]
                    .as_str()
                    .ok_or("Speech language unavailable.")?
                    .into();
            }
            next.enabled = enabled;
        }
        "shortcut" => next.shortcut = value,
        _ => return Err("Unknown voice setting.".into()),
    }
    let key: Shortcut = next.shortcut.parse().map_err(err)?;
    if key.mods.is_empty() {
        return Err("Include a modifier such as Control or Option.".into());
    }
    // Register synchronously on the event loop. Never wait for the event loop
    // with a preferences lock held from an async command.
    let (tx, rx) = mpsc::channel();
    let handle = app.clone();
    app.run_on_main_thread(move || {
        let result = (|| {
            let state = handle.state::<Writing>();
            let _held = state.voice.recording.lock().map_err(err)?;
            if _held.is_some() {
                return Err("Release the voice shortcut first.".into());
            }
            let mut p = state.prefs.lock().map_err(err)?;
            if p.shortcut.parse::<Shortcut>().map_err(err)? == key {
                return Err("Quick Note already uses this shortcut.".into());
            }
            let old: Shortcut = p.voice.shortcut.parse().map_err(err)?;
            let shortcuts = handle.global_shortcut();
            let add =
                next.enabled && (!p.voice.enabled || key != old || !shortcuts.is_registered(key));
            if add {
                shortcuts
                    .register(key)
                    .map_err(|e| format!("Shortcut unavailable: {e}"))?;
            }
            let updated = Preferences {
                voice: next,
                ..p.clone()
            };
            if let Err(e) = write_prefs(&state.prefs_path, &updated) {
                if add {
                    let _ = shortcuts.unregister(key);
                }
                return Err(e);
            }
            if p.voice.enabled && (key != old || !updated.voice.enabled) {
                let _ = shortcuts.unregister(old);
            }
            if !updated.voice.enabled {
                state.voice.test.store(false, Ordering::Release);
            }
            *p = updated;
            let mut warning = state.warning.lock().unwrap();
            if warning
                .as_deref()
                .is_some_and(|s| s.starts_with("Voice shortcut"))
            {
                *warning = None;
            }
            Ok(())
        })();
        let _ = tx.send(result);
    })
    .map_err(err)?;
    tauri::async_runtime::spawn_blocking(move || rx.recv().map_err(err)?)
        .await
        .map_err(err)?
}

pub(super) fn route(app: &AppHandle, key: &Shortcut, event: ShortcutState) {
    let Some(state) = app.try_state::<Writing>() else {
        return;
    };
    let p = state.prefs.lock().unwrap().clone();
    if p.shortcut.parse::<Shortcut>().ok().as_ref() == Some(key) {
        if event == ShortcutState::Pressed {
            show_quick(app);
        }
        return;
    }
    if !p.voice.enabled || p.voice.shortcut.parse::<Shortcut>().ok().as_ref() != Some(key) {
        return;
    }
    let mut held = state.voice.recording.lock().unwrap();
    if event == ShortcutState::Pressed {
        if held.is_some() {
            return;
        }
        let id = Uuid::now_v7();
        let dir = root(&state).join(id.to_string());
        let test = state.voice.test.swap(false, Ordering::AcqRel);
        let job = Job {
            id,
            dir,
            draft: Draft {
                vault: p.vault,
                language: p.voice.language,
                test,
                ..Draft::default()
            },
        };
        use std::os::unix::fs::DirBuilderExt;
        if let Err(e) = fs::DirBuilder::new()
            .recursive(true)
            .mode(0o700)
            .create(&job.dir)
            .map_err(err)
            .and_then(|_| job.update())
        {
            let _ = app.emit_to(
                "main",
                "voice-feedback",
                format!("Cannot start recording: {e}"),
            );
            return;
        }
        state.voice.busy.lock().unwrap().insert(id);
        let started = dispatch(json!({
            "op":"begin", "id":id, "folder":job.dir,
            "theme":p.appearance.theme, "pointer":p.voice.pointer
        }));
        *held = Some(Held { job, started });
    } else if let Some(Held { job, started }) = held.take() {
        let end = dispatch(json!({"op":"end","id":job.id}));
        let handle = app.clone();
        thread::spawn(move || {
            let start = wait(started);
            let _ = wait(end);
            if let Err(e) = start {
                job.message("Mic unavailable");
                let _ = handle.emit_to("main", "voice-feedback", e);
                job.remove();
                finish(&handle, job.id);
            } else {
                process(&handle, job);
            }
        });
    }
}

fn finish(app: &AppHandle, id: Uuid) {
    app.state::<Writing>()
        .voice
        .busy
        .lock()
        .unwrap()
        .remove(&id);
    let _ = app.emit_to("main", "voice-drafts-changed", ());
}
fn process(app: &AppHandle, mut job: Job) {
    let result = save(app, &mut job);
    if let Err(e) = result {
        if job.draft.test {
            job.remove();
            job.message("Try again");
            let _ = app.emit_to("main", "voice-feedback", e);
        } else {
            job.draft.error = Some(e);
            let _ = job.update();
            job.message("Draft in Ritual");
        }
    }
    finish(app, job.id);
}

fn save(app: &AppHandle, job: &mut Job) -> Result<(), String> {
    if job.draft.transcript.is_none() {
        let data = wait(dispatch(
            json!({"op":"transcribe","folder":job.dir,"language":job.draft.language}),
        ))?;
        if data["silent"] == true {
            job.message("");
            if job.draft.test {
                let _ = app.emit_to(
                    "main",
                    "voice-feedback",
                    "No speech detected. Try another test.",
                );
            }
            job.remove();
            return Ok(());
        }
        let text = data["text"]
            .as_str()
            .ok_or("No transcript returned.")?
            .to_owned();
        if job.draft.test {
            let clip = if job.dir.join("clip.png").is_file() {
                " · Clipping captured"
            } else {
                ""
            };
            job.message("Test complete");
            job.remove();
            let _ = app.emit_to(
                "main",
                "voice-feedback",
                format!("“{text}”{clip} · Test deleted"),
            );
            return Ok(());
        }
        job.draft.transcript = Some(text);
        job.update()?;
    }
    let state = app.state::<Writing>();
    let vault = job.draft.vault.clone();
    let (path, body) = state.with_vault(&vault, |root| {
        let result = job.commit(root)?;
        if let Ok(note) = vault::read_note(root, &result.0) {
            state.record(root, &note, "voice");
        }
        state
            .voice
            .enriching
            .lock()
            .unwrap()
            .insert(root.join(&result.0), false);
        Ok(result)
    })?;
    let _ = fs::remove_file(job.dir.join("audio.caf"));
    // The saved note is now authoritative. A quit during optional generation
    // must not resurrect a completed capture as a pending audio draft.
    job.draft.saved = true;
    let _ = job.update();
    job.message("Saved");
    let _ = app.emit_to("main", "library-changed", ());
    let context = if job.dir.join("clip.png").is_file() {
        wait(dispatch(
            json!({"op":"context","folder":job.dir,"text":job.draft.transcript}),
        ))
        .ok()
        .and_then(|v| clean_context(v["text"].as_str()?))
    } else {
        None
    };
    let file = vault.join(&path);
    if let Some(text) = context {
        let updated = format!("{body}\n## Context\n\n{text}\n");
        let result = state.with_vault(&vault, |root| {
            if state.voice.enriching.lock().unwrap().get(&file) != Some(&false) {
                return Err("Note opened during transcription.".into());
            }
            let note = vault::save_note_checked(root, &path, &updated, &body)?;
            state.record(root, &note, "context");
            Ok(note)
        });
        if result.is_err() {
            job.draft.suggestion = Some(text);
            job.draft.error = None;
            job.update()?;
        } else {
            let _ = app.emit_to("main", "library-changed", ());
        }
    }
    state.voice.enriching.lock().unwrap().remove(&file);
    if job.draft.suggestion.is_none() {
        job.remove();
    }
    Ok(())
}
fn clean_context(raw: &str) -> Option<String> {
    let text = raw.split_whitespace().collect::<Vec<_>>().join(" ");
    if text.is_empty()
        || text.len() > 600
        || text
            .trim_matches(|c: char| !c.is_alphanumeric())
            .eq_ignore_ascii_case("none")
        || text.contains("](")
        || text.contains('<')
    {
        return None;
    }
    Some(text)
}

#[tauri::command]
pub(super) fn voice_drafts(state: State<Writing>) -> Result<Vec<Value>, String> {
    let mut drafts = Vec::new();
    if !root(&state).exists() {
        return Ok(drafts);
    }
    let busy = state.voice.busy.lock().map_err(err)?;
    for entry in fs::read_dir(root(&state)).map_err(err)?.flatten() {
        let Ok(id) = entry.file_name().to_string_lossy().parse::<Uuid>() else {
            continue;
        };
        if busy.contains(&id) {
            continue;
        }
        let Ok(job) = Job::load(&state, id) else {
            continue;
        };
        if job.draft.test || (job.draft.saved && job.draft.suggestion.is_none()) {
            job.remove();
            continue;
        }
        drafts.push(
            json!({"id":id,"vault":job.draft.vault,"path":job.draft.path,"error":job.draft.error,
            "transcript":job.draft.transcript,"suggestion":job.draft.suggestion}),
        );
    }
    Ok(drafts)
}

#[tauri::command]
pub(super) fn voice_recover(
    app: AppHandle,
    state: State<Writing>,
    id: Uuid,
    discard: bool,
) -> Result<(), String> {
    let mut busy = state.voice.busy.lock().map_err(err)?;
    if busy.contains(&id) {
        return Err("Already processing this thought.".into());
    }
    let job = Job::load(&state, id)?;
    if discard {
        fs::remove_dir_all(job.dir).map_err(err)?;
        return Ok(());
    }
    if job.draft.saved || job.draft.suggestion.is_some() {
        return Err("The note is already saved.".into());
    }
    busy.insert(id);
    thread::spawn(move || process(&app, job));
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    fn fixture() -> (tempfile::TempDir, Writing, Job) {
        let temp = tempfile::tempdir().unwrap();
        let writing = Writing::open(temp.path().to_owned()).unwrap();
        let id = Uuid::now_v7();
        let dir = root(&writing).join(id.to_string());
        fs::create_dir_all(&dir).unwrap();
        let job = Job {
            id,
            dir,
            draft: Draft {
                vault: writing.prefs.lock().unwrap().vault.clone(),
                language: "en_US".into(),
                transcript: Some("I want to try this layout for the weekly report.".into()),
                ..Draft::default()
            },
        };
        job.update().unwrap();
        (temp, writing, job)
    }

    #[test]
    fn voice_is_optional_and_the_defaults_are_distinct() {
        let (_dir, state, _job) = fixture();
        let p = state.prefs.lock().unwrap();
        assert!(!p.voice.enabled && !p.voice.pointer);
        assert_ne!(
            p.shortcut.parse::<Shortcut>().unwrap(),
            p.voice.shortcut.parse::<Shortcut>().unwrap()
        );
    }

    #[test]
    fn clipping_is_relative_and_replay_after_commit_is_idempotent() {
        let (_dir, state, mut job) = fixture();
        let vault = job.draft.vault.clone();
        fs::write(job.dir.join("clip.png"), b"example").unwrap();
        let (path, body) = job.commit(&vault).unwrap();
        assert_eq!(body,format!("I want to try this layout for the weekly report.\n\n![Pointer clipping](Attachments/Ritual/{}.png)\n",job.id));
        assert_eq!(
            fs::read(attachment(&vault, job.id, false).unwrap()).unwrap(),
            b"example"
        );
        let mut retry = Job::load(&state, job.id).unwrap();
        assert_eq!(retry.commit(&vault).unwrap(), (path.clone(), body));
        assert_eq!(vault::list_notes(&vault).unwrap().len(), 1);
        fs::write(vault.join(&path), "edited outside Ritual").unwrap();
        assert!(retry.commit(&vault).is_err());
        assert_eq!(
            vault::read_note(&vault, &path).unwrap().content,
            "edited outside Ritual"
        );
    }

    #[test]
    fn unavailable_vault_retains_recording_and_recovers_without_screen_access() {
        let (_dir, state, job) = fixture();
        let vault = job.draft.vault.clone();
        fs::write(job.dir.join("audio.caf"), b"sample").unwrap();
        fs::rename(&vault, vault.with_extension("away")).unwrap();
        assert!(state.with_vault(&vault, |_| Ok(())).is_err());
        assert!(job.dir.join("audio.caf").is_file());
        fs::rename(vault.with_extension("away"), &vault).unwrap();
        let mut retry = Job::load(&state, job.id).unwrap();
        let (_, body) = state.with_vault(&vault, |v| retry.commit(v)).unwrap();
        assert_eq!(body, "I want to try this layout for the weekly report.\n");
        assert!(!vault.join("Attachments").exists());
    }

    #[test]
    fn repeated_words_get_two_names_but_retries_reuse_the_first() {
        let (_dir, state, mut first) = fixture();
        let vault = first.draft.vault.clone();
        let (path, _) = first.commit(&vault).unwrap();
        let mut second = Job::load(&state, first.id).unwrap();
        second.id = Uuid::now_v7();
        second.dir = root(&state).join(second.id.to_string());
        fs::create_dir(&second.dir).unwrap();
        second.draft.path = None;
        let (other, _) = second.commit(&vault).unwrap();
        assert_eq!(other, path.replace(".md", " 2.md"));
        assert_eq!(first.commit(&vault).unwrap().0, path);
        assert_eq!(vault::list_notes(&vault).unwrap().len(), 2);
    }

    #[test]
    fn escaped_attachments_are_rejected_before_note_creation() {
        use std::os::unix::fs::symlink;
        let (dir, _state, mut job) = fixture();
        let vault = job.draft.vault.clone();
        symlink(dir.path(), vault.join("Attachments")).unwrap();
        fs::write(job.dir.join("clip.png"), b"example").unwrap();
        assert!(job.commit(&vault).is_err());
        assert!(!dir.path().join("Ritual").exists());
        assert!(vault::list_notes(&vault).unwrap().is_empty());
    }

    #[test]
    fn no_evidence_or_embedded_commands_do_not_create_markdown() {
        for raw in ["", " NONE.", "[click](file:///private/foo)", "<script>"] {
            assert_eq!(clean_context(raw), None);
        }
        assert_eq!(
            clean_context(" Weekly\nreport. ").as_deref(),
            Some("Weekly report.")
        );
    }
}
