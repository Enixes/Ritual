//! The vault is authoritative. The catalog remembers identities and local dates,
//! while the task and day indexes can be reconstructed without a database.
use super::*;
use crate::tasks::{self, Task, TaskChanges};
use chrono::{DateTime, FixedOffset, Local, NaiveDate};
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::os::unix::fs::MetadataExt;
use uuid::Uuid;

pub(super) mod insights;
pub(super) mod voice_tasks;

const START: &str = "<!-- ritual:day:start -->";
const END: &str = "<!-- ritual:day:end -->";
type Stamp = DateTime<FixedOffset>;
fn now() -> Stamp {
    Local::now().fixed_offset()
}
fn daily(day: NaiveDate) -> String {
    format!("Daily/{day}.md")
}
fn date_of(path: &str) -> Option<NaiveDate> {
    let value = path.strip_prefix("Daily/")?.strip_suffix(".md")?;
    let day = value.parse().ok()?;
    (daily(day) == path).then_some(day)
}
fn digest(s: &str) -> String {
    format!("{:x}", Sha256::digest(s.as_bytes()))
}
fn inode(root: &Path, path: &str) -> (u64, u64) {
    fs::metadata(root.join(path))
        .map(|m| (m.dev(), m.ino()))
        .unwrap_or_default()
}
fn estimated(root: &Path, n: &Note) -> NaiveDate {
    let mut lines = n.content.lines();
    if lines.next() == Some("---") {
        for line in lines.take_while(|l| !matches!(*l, "---" | "...")).take(100) {
            if let Some((key, value)) = line.split_once(':') {
                if matches!(key.trim(), "created" | "date" | "created_at" | "createdAt") {
                    if let Some(day) = value
                        .trim()
                        .trim_matches(['\'', '"'])
                        .get(..10)
                        .and_then(|v| v.parse().ok())
                    {
                        return day;
                    }
                }
            }
        }
    }
    fs::metadata(root.join(&n.path))
        .and_then(|m| m.created())
        .map(DateTime::<Local>::from)
        .map(|d| d.date_naive())
        .unwrap_or_else(|_| modified(n).date_naive())
}
fn modified(n: &Note) -> Stamp {
    DateTime::parse_from_rfc3339(&n.modified_at)
        .map(|d| d.with_timezone(&Local).fixed_offset())
        .unwrap_or_else(|_| now())
}
fn managed_dir(root: &Path) -> Result<PathBuf, String> {
    let mut dir = root.to_owned();
    for part in [".ritual", "history"] {
        dir.push(part);
        if !dir.try_exists().map_err(err)? {
            fs::create_dir(&dir).map_err(err)?;
        }
        if dir.canonicalize().map_err(err)? != dir {
            return Err("History cannot use a linked folder.".into());
        }
    }
    Ok(dir)
}
fn snapshot_path(root: &Path, id: Uuid, day: NaiveDate) -> Result<PathBuf, String> {
    let dir = managed_dir(root)?.join(id.to_string());
    if !dir.try_exists().map_err(err)? {
        fs::create_dir(&dir).map_err(err)?;
    }
    if dir.canonicalize().map_err(err)? != dir {
        return Err("Unsafe history folder.".into());
    }
    let path = dir.join(format!("{day}.md"));
    if path.is_symlink() {
        return Err("Unsafe version path.".into());
    }
    Ok(path)
}

#[derive(Serialize, Deserialize, Clone)]
struct Visit {
    at: Stamp,
    kind: String,
}
#[derive(Serialize, Deserialize)]
struct Record {
    path: String,
    file: (u64, u64),
    hash: String,
    created: NaiveDate,
    estimated: bool,
    removed: bool,
    visits: BTreeMap<NaiveDate, Visit>,
}
#[derive(Serialize, Deserialize, Default)]
struct Catalog {
    records: BTreeMap<Uuid, Record>,
    pending: BTreeSet<NaiveDate>,
}
#[derive(Default)]
pub(super) struct Index {
    root: PathBuf,
    catalog: Catalog,
    paths: HashMap<String, Uuid>,
    tasks: HashMap<String, Vec<Task>>,
    versions: BTreeMap<(Uuid, NaiveDate), String>,
    dirty: bool,
    initialized: bool,
    warning: Option<String>,
    fingerprint: BTreeMap<String, FileStamp>,
    cache: HashMap<String, Note>,
}

#[derive(Serialize, Clone)]
pub(super) struct Activity {
    id: Uuid,
    path: String,
    at: Option<Stamp>,
    kind: String,
    removed: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    voice_task: Option<voice_tasks::Draft>,
}
#[derive(Serialize)]
pub(super) struct Day {
    day: NaiveDate,
    entries: Vec<Activity>,
    thoughts: Vec<Thought>,
    reflection: String,
    journal: Option<String>,
    revision: String,
    scheduled: usize,
    completed: usize,
}
#[derive(Serialize)]
pub(super) struct Thought {
    line: usize,
    time: String,
    text: String,
}

type FileStamp = (u64, i64, i64, u64);
fn file_stamp(m: &fs::Metadata) -> FileStamp {
    (m.ino(), m.mtime(), m.mtime_nsec(), m.len())
}
fn fingerprint(root: &Path) -> Result<BTreeMap<String, FileStamp>, String> {
    let mut files = BTreeMap::new();
    for entry in walkdir::WalkDir::new(root)
        .into_iter()
        .filter_entry(|e| e.depth() == 0 || !e.file_name().eq_ignore_ascii_case(".ritual"))
    {
        // A temporarily inaccessible directory is not evidence of deletion.
        let entry = entry.map_err(err)?;
        if entry.file_type().is_file() && entry.path().extension().is_some_and(|s| s == "md") {
            let key = entry
                .path()
                .strip_prefix(root)
                .map_err(err)?
                .to_str()
                .ok_or("Notes require UTF-8 file names.")?;
            files.insert(key.to_owned(), file_stamp(&entry.metadata().map_err(err)?));
        }
    }
    Ok(files)
}

impl Index {
    fn open(&mut self, root: &Path) -> Result<(), String> {
        if self.root == root {
            return Ok(());
        }
        let path = root.join(".ritual/history/catalog.json");
        if path.exists() {
            managed_dir(root)?;
        }
        if path.is_symlink() {
            return Err("Unsafe history catalog.".into());
        }
        let mut fresh = Self {
            root: root.into(),
            ..Self::default()
        };
        if path.try_exists().map_err(err)? {
            fresh.catalog = serde_json::from_slice(&fs::read(&path).map_err(err)?).map_err(err)?;
            fresh.initialized = true;
            for (id, r) in &fresh.catalog.records {
                if !r.removed {
                    fresh.paths.insert(r.path.clone(), *id);
                }
            }
        }
        *self = fresh;
        Ok(())
    }
    fn persist(&mut self) -> Result<(), String> {
        while let Some((&(id, day), body)) = self.versions.first_key_value() {
            vault::atomic_note_write(&snapshot_path(&self.root, id, day)?, body)?;
            self.versions.remove(&(id, day));
        }
        if self.dirty {
            let path = managed_dir(&self.root)?.join("catalog.json");
            vault::atomic_note_write(&path, &serde_json::to_string(&self.catalog).map_err(err)?)?;
            self.dirty = false;
        }
        Ok(())
    }
    fn observe(&mut self, n: &Note, at: Stamp, kind: &str) {
        let hash = digest(&n.content);
        let day = at.date_naive();
        let file = inode(&self.root, &n.path);
        let id = self.paths.get(&n.path).copied();
        if let Some(record) = id.and_then(|id| self.catalog.records.get_mut(&id)) {
            if record.hash == hash {
                if record.file != file {
                    record.file = file;
                    self.dirty = true;
                }
                if !self.tasks.contains_key(&n.path) {
                    self.tasks.insert(n.path.clone(), tasks::parse_note(n));
                }
                return;
            }
        }
        let parsed = tasks::parse_note(n);
        if kind != "import" && kind != "projection" {
            for task in parsed
                .iter()
                .chain(self.tasks.get(&n.path).into_iter().flatten())
            {
                if let Some(date) = completed_day(task) {
                    if date == day || self.paths.contains_key(&daily(date)) {
                        self.catalog.pending.insert(date);
                    }
                }
            }
        }
        self.tasks.insert(n.path.clone(), parsed);
        self.dirty = true;
        let imported = kind == "import";
        let created = if imported {
            date_of(&n.path).unwrap_or_else(|| estimated(&self.root, n))
        } else {
            day
        };
        let key = *self
            .paths
            .entry(n.path.clone())
            .or_insert_with(Uuid::now_v7);
        let item = self.catalog.records.entry(key).or_insert_with(|| Record {
            path: n.path.clone(),
            file,
            hash: String::new(),
            created,
            estimated: imported,
            removed: false,
            visits: BTreeMap::new(),
        });
        item.hash = hash;
        item.file = file;
        if imported {
            return;
        }
        // Automatic projection and model edits update a version in place.
        // Neither becomes a second entry in the day that triggered it.
        let system = matches!(kind, "context" | "projection");
        let version_day = if kind == "context" {
            item.visits.keys().next_back().copied().unwrap_or(day)
        } else {
            day
        };
        if !system {
            let visit = item.visits.entry(day).or_insert_with(|| Visit {
                at,
                kind: if id.is_some() {
                    "edited".into()
                } else {
                    kind.into()
                },
            });
            visit.at = at;
            if date_of(&n.path).is_none() {
                self.catalog.pending.insert(day);
            }
        } else if kind == "projection" && !item.visits.contains_key(&version_day) {
            item.visits.insert(
                version_day,
                Visit {
                    at,
                    kind: "projection".into(),
                },
            );
        }
        self.versions.insert((key, version_day), n.content.clone());
    }

    fn reconcile(&mut self, notes: &[Note]) {
        let present: HashSet<_> = notes.iter().map(|n| n.path.as_str()).collect();
        let mut missing: Vec<_> = self
            .paths
            .iter()
            .filter(|(path, _)| !present.contains(path.as_str()))
            .map(|(_, id)| *id)
            .collect();
        let mut new_hashes = HashMap::new();
        for n in notes.iter().filter(|n| !self.paths.contains_key(&n.path)) {
            *new_hashes.entry(digest(&n.content)).or_insert(0usize) += 1;
        }
        for n in notes {
            if self.cache.get(&n.path).is_some_and(|cached| {
                cached.content == n.content && cached.modified_at == n.modified_at
            }) && self.paths.contains_key(&n.path)
            {
                continue;
            }
            if !missing.is_empty() && !self.paths.contains_key(&n.path) {
                let file = inode(&self.root, &n.path);
                let hash = digest(&n.content);
                let matches: Vec<_> = missing
                    .iter()
                    .copied()
                    .filter(|id| {
                        let old = &self.catalog.records[id];
                        old.hash == hash
                            && ((old.file == file && file != (0, 0))
                                || new_hashes.get(&hash) == Some(&1))
                    })
                    .collect();
                if let [id] = matches.as_slice() {
                    let old = self.catalog.records.get_mut(id).unwrap();
                    self.paths.remove(&old.path);
                    self.tasks.remove(&old.path);
                    self.catalog.pending.extend(
                        old.visits
                            .keys()
                            .copied()
                            .filter(|_| date_of(&old.path).is_none()),
                    );
                    old.path = n.path.clone();
                    old.file = file;
                    self.paths.insert(n.path.clone(), *id);
                    missing.retain(|other| other != id);
                    self.dirty = true;
                }
            }
            self.observe(
                n,
                modified(n),
                if self.initialized {
                    "created"
                } else {
                    "import"
                },
            );
        }
        for id in missing {
            let old = self.catalog.records.get_mut(&id).unwrap();
            self.paths.remove(&old.path);
            self.tasks.remove(&old.path);
            old.removed = true;
            if date_of(&old.path).is_none() {
                self.catalog.pending.extend(old.visits.keys().copied());
            }
            self.dirty = true;
        }
        if !self.initialized {
            self.initialized = true;
            self.dirty = true;
        }
    }

    fn activities(&self, day: NaiveDate) -> Vec<Activity> {
        let mut out = Vec::new();
        for (id, r) in &self.catalog.records {
            if date_of(&r.path).is_some() {
                continue;
            }
            let visit = r.visits.get(&day);
            if visit.is_none() && !(r.estimated && r.created == day) {
                continue;
            }
            out.push(Activity {
                id: *id,
                path: r.path.clone(),
                removed: r.removed,
                voice_task: None,
                at: visit.map(|v| v.at),
                kind: visit
                    .map(|v| v.kind.clone())
                    .unwrap_or_else(|| "estimated".into()),
            });
        }
        out.sort_by_key(|e| e.at);
        out
    }

    fn project(&mut self, day: NaiveDate) -> Result<Option<Note>, String> {
        let path = daily(day);
        let before = read_optional(&self.root, &path)?;
        let text = before.as_ref().map(|n| n.content.as_str()).unwrap_or("");
        let newline = eol(text);
        let mut lines = vec![START.to_string()];
        for item in self.activities(day) {
            let Some(at) = item.at else { continue };
            if lines.len() == 1 {
                lines.push("## Notes".into());
            }
            let verb = match item.kind.as_str() {
                "edited" => "Revisited",
                "voice" => "Spoke",
                "quick" => "Quick Note",
                "task" => "Updated task",
                _ => "Created",
            };
            lines.push(format!(
                "- {} — {verb} {}",
                at.format("%H:%M"),
                if item.removed {
                    format!("{} (removed)", item.path.replace(['\n', '\r'], " "))
                } else {
                    link(&item.path)
                }
            ));
        }
        let mut done = self
            .tasks
            .values()
            .flatten()
            .filter(|t| t.completed && completed_day(t) == Some(day))
            .collect::<Vec<_>>();
        done.sort_by_key(|t| &t.completed_at);
        if !done.is_empty() {
            lines.push(String::new());
            lines.push("## Completed".into());
            for t in done {
                let clock = t
                    .completed_at
                    .as_deref()
                    .and_then(|v| v.get(11..16))
                    .unwrap_or("");
                lines.push(format!("- {clock} — {} · {}", t.text, link(&t.path)));
            }
        }
        if lines.len() == 1 && !text.contains(START) {
            return Ok(None);
        }
        lines.push(END.into());
        let body = managed(text, day, &lines.join(newline))?;
        if body == text {
            return Ok(None);
        }
        let n = write(&self.root, &path, before.as_ref(), &body)?;
        self.observe(&n, now(), "projection");
        Ok(Some(n))
    }
    fn sync(
        &mut self,
        root: &Path,
        notes: &mut Vec<Note>,
        editing: Option<&str>,
    ) -> Result<(), String> {
        self.open(root)?;
        self.reconcile(notes);
        self.persist()?;
        let mut failed = None;
        for day in self.catalog.pending.clone() {
            if editing == Some(&daily(day)) {
                continue;
            }
            match self.project(day) {
                Ok(new) => {
                    if let Some(n) = new {
                        if let Some(item) = notes.iter_mut().find(|v| v.path == n.path) {
                            *item = n;
                        } else {
                            notes.push(n);
                        }
                    }
                    self.catalog.pending.remove(&day);
                    self.dirty = true;
                }
                Err(e) => failed = Some(e),
            }
        }
        self.persist()?;
        if let Some(e) = failed {
            return Err(e);
        }
        Ok(())
    }
    fn day(&self, day: NaiveDate) -> Result<Day, String> {
        let path = daily(day);
        let journal = read_optional(&self.root, &path)?;
        let text = journal.as_ref().map(|n| n.content.as_str()).unwrap_or("");
        let mut entries = self.activities(day);
        for entry in &mut entries {
            if entry.kind == "voice" && !entry.removed {
                if let Some(note) = self.cache.get(&entry.path) {
                    entry.voice_task = voice_tasks::draft(note, day);
                }
            }
        }
        let thoughts = thoughts(text)
            .into_iter()
            .filter(|t| !entries.iter().any(|e| t.text == link(&e.path)))
            .collect();
        let reflection = section(text, "Reflection")
            .map(|(a, b)| text[a..b].trim().to_string())
            .unwrap_or_default();
        let date = day.to_string();
        let mut scheduled = 0;
        let mut completed = 0;
        for t in self.tasks.values().flatten() {
            if t.completed && completed_day(t) == Some(day) {
                completed += 1
            }
            if t.scheduled.as_ref() == Some(&date) || t.due.as_ref() == Some(&date) {
                scheduled += 1
            }
        }
        Ok(Day {
            day,
            entries,
            thoughts,
            reflection,
            journal: journal.as_ref().map(|n| n.path.clone()),
            revision: digest(text),
            scheduled,
            completed,
        })
    }
}

fn completed_day(t: &Task) -> Option<NaiveDate> {
    DateTime::parse_from_rfc3339(t.completed_at.as_ref()?)
        .ok()
        .map(|d| d.date_naive())
}
fn link(path: &str) -> String {
    let name = path
        .rsplit('/')
        .next()
        .unwrap_or(path)
        .trim_end_matches(".md")
        .replace(['\n', '\r'], " ")
        .replace('\\', "\\\\")
        .replace('[', "\\[")
        .replace(']', "\\]");
    let encoded = path
        .bytes()
        .map(|b| {
            if b.is_ascii_alphanumeric() || b"-_./~".contains(&b) {
                (b as char).to_string()
            } else {
                format!("%{b:02X}")
            }
        })
        .collect::<String>();
    format!("[{name}](../{encoded})")
}
fn read_optional(root: &Path, path: &str) -> Result<Option<Note>, String> {
    if root.join(path).try_exists().map_err(err)? {
        vault::read_note(root, path).map(Some)
    } else {
        Ok(None)
    }
}
fn write(root: &Path, path: &str, old: Option<&Note>, body: &str) -> Result<Note, String> {
    if let Some(n) = old {
        vault::save_note_checked(root, path, body, &n.content)
    } else {
        vault::create_note(root, path, body)
    }
}
fn eol(text: &str) -> &'static str {
    if text.contains("\r\n") {
        "\r\n"
    } else {
        "\n"
    }
}

// Only interpret headings and markers in prose, never inside fenced examples.
fn prose(text: &str) -> Vec<(usize, usize, &str)> {
    let mut offset = 0;
    let mut fence = None;
    let mut lines = Vec::new();
    let mut yaml = text.lines().next() == Some("---")
        && text
            .lines()
            .skip(1)
            .any(|line| matches!(line, "---" | "..."));
    for line in text.split_inclusive('\n') {
        let start = offset;
        offset += line.len();
        let trimmed = line.trim();
        if yaml {
            if start > 0 && matches!(trimmed, "---" | "...") {
                yaml = false;
            }
            continue;
        }
        let c = trimmed.chars().next().unwrap_or(' ');
        let width = trimmed.chars().take_while(|v| *v == c).count();
        if matches!(c, '`' | '~') && width >= 3 {
            if let Some((ch, len)) = fence {
                if c == ch && width >= len {
                    fence = None
                }
            } else {
                fence = Some((c, width))
            }
        } else if fence.is_none() {
            lines.push((start, offset, trimmed));
        }
    }
    lines
}
fn section(text: &str, name: &str) -> Option<(usize, usize)> {
    let mut start = None;
    let heading = format!("## {name}");
    for (a, b, line) in prose(text) {
        if let Some(from) = start {
            if line.starts_with("## ") || line.starts_with("# ") || line.starts_with("<!-- ritual:")
            {
                return Some((from, a));
            }
        } else if line == heading {
            start = Some(b);
        }
    }
    start.map(|a| (a, text.len()))
}
fn managed(text: &str, day: NaiveDate, block: &str) -> Result<String, String> {
    let marks = prose(text)
        .into_iter()
        .filter(|(_, _, s)| matches!(*s, START | END))
        .collect::<Vec<_>>();
    let nl = eol(text);
    match marks.as_slice() {
        [] => Ok(format!(
            "{}{nl}{nl}{block}{nl}",
            if text.is_empty() {
                format!("# {day}")
            } else {
                text.to_owned()
            }
        )),
        [(a, _, START), (_, b, END)] => Ok(format!(
            "{}{block}{}{}",
            &text[..*a],
            if text[..*b].ends_with('\n') { nl } else { "" },
            &text[*b..]
        )),
        _ => Err(format!(
            "Check the Ritual day markers in {}. Your writing is safe.",
            daily(day)
        )),
    }
}
fn add_section(text: &str, day: NaiveDate, name: &str, value: &str, replace: bool) -> String {
    let nl = eol(text);
    let value = value.replace("\r\n", "\n").replace('\n', nl);
    if let Some((a, b)) = section(text, name) {
        let prefix = if replace { &text[..a] } else { &text[..b] };
        return format!(
            "{}{sep}{value}{nl}{nl}{}",
            prefix,
            &text[b..],
            sep = if prefix.ends_with('\n') { "" } else { nl }
        );
    }
    let pos = prose(text)
        .into_iter()
        .find(|(_, _, s)| s.starts_with("<!-- ritual:"))
        .map(|(a, _, _)| a)
        .unwrap_or(text.len());
    let header = if text.is_empty() {
        format!("# {day}")
    } else {
        text[..pos].to_string()
    };
    format!(
        "{header}{nl}{nl}## {name}{nl}{value}{nl}{nl}{}",
        &text[pos..]
    )
}
fn thoughts(text: &str) -> Vec<Thought> {
    let Some((a, b)) = section(text, "Thoughts") else {
        return vec![];
    };
    let mut result = Vec::new();
    for (line, (start, _, s)) in prose(text).into_iter().enumerate() {
        if start < a || start >= b {
            continue;
        }
        if let Some((time, body)) = s.split_once(" — ") {
            if chrono::NaiveTime::parse_from_str(time, "%H:%M").is_ok() {
                result.push(Thought {
                    line,
                    time: time.into(),
                    text: body.into(),
                });
            }
        }
    }
    result
}

impl Writing {
    // All calls are inside with_vault. This is the same write barrier used by
    // the main editor, Quick Note, voice capture and conflict resolution.
    pub(super) fn record(&self, root: &Path, n: &Note, kind: &str) {
        let mut book = self.ledger.lock().unwrap();
        let result = book.open(root).and_then(|_| {
            book.observe(n, now(), kind);
            book.persist()
        });
        if let Err(e) = result {
            book.warning = Some(e);
        }
    }
    fn query<T>(
        &self,
        folder: &Path,
        action: impl FnOnce(&mut Index) -> Result<T, String>,
    ) -> Result<T, String> {
        self.with_vault(folder, |root| {
            let mut book = self.ledger.lock().map_err(err)?;
            book.open(root)?;
            action(&mut book)
        })
    }
    pub(super) fn scan(&self, root: &Path, editing: Option<&str>) -> Result<Vec<Note>, String> {
        let mut book = self.ledger.lock().map_err(err)?;
        if let Err(e) = book.open(root) {
            book.warning = Some(e);
            return vault::list_notes(root);
        }
        let files = fingerprint(root)?;
        let mut notes = Vec::with_capacity(files.len());
        for (path, stamp) in &files {
            if book.fingerprint.get(path) == Some(stamp) {
                if let Some(cached) = book.cache.get(path) {
                    notes.push(cached.clone());
                    continue;
                }
            }
            notes.push(vault::read_note(root, path)?);
        }
        let result = book.sync(root, &mut notes, editing);
        book.warning = result.err();
        book.fingerprint = files;
        book.cache = notes.iter().map(|n| (n.path.clone(), n.clone())).collect();
        Ok(notes)
    }
}

#[tauri::command]
pub(super) async fn ledger_poll(app: AppHandle, folder: PathBuf) -> Result<bool, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let state = app.state::<Writing>();
        state.with_vault(&folder, |root| {
            let index = state.ledger.lock().map_err(err)?;
            Ok(index.warning.is_some() || index.fingerprint != fingerprint(root)?)
        })
    })
    .await
    .map_err(err)?
}
#[tauri::command]
pub(super) fn ledger_status(state: State<Writing>) -> Option<String> {
    state.ledger.lock().unwrap().warning.clone()
}
#[tauri::command]
pub(super) fn ledger_day(
    state: State<Writing>,
    folder: PathBuf,
    day: NaiveDate,
) -> Result<Day, String> {
    state.query(&folder, |book| book.day(day))
}
#[tauri::command]
pub(super) fn ledger_range(
    state: State<Writing>,
    folder: PathBuf,
    start: NaiveDate,
    end: NaiveDate,
) -> Result<Vec<serde_json::Value>, String> {
    let span = (end - start).num_days();
    if !(0..=62).contains(&span) {
        return Err("Choose a range of up to 63 days.".into());
    }
    state.query(&folder,|book|{
        (0..=span).map(|i|{
            let d=book.day(start+chrono::Duration::days(i))?;
            Ok(serde_json::json!({"day":d.day,"count":d.entries.len()+d.thoughts.len(),"scheduled":d.scheduled,"completed":d.completed,"journal":d.journal.is_some()}))
        }).collect()
    })
}
#[tauri::command]
pub(super) fn task_list(state: State<Writing>, folder: PathBuf) -> Result<Vec<Task>, String> {
    state.query(&folder, |book| {
        Ok(book.tasks.values().flatten().cloned().collect())
    })
}
#[tauri::command]
pub(super) fn note_history(
    state: State<Writing>,
    folder: PathBuf,
    path: String,
) -> Result<serde_json::Value, String> {
    state.query(&folder,|book|{
        let id=book.paths.get(&path).ok_or("History unavailable for this note.")?;
        let item=&book.catalog.records[id];
        Ok(serde_json::json!({"id":id,"created":item.created,"estimated":item.estimated,"days":item.visits.keys().rev().collect::<Vec<_>>() }))
    })
}
#[tauri::command]
pub(super) fn note_snapshot(
    state: State<Writing>,
    folder: PathBuf,
    id: Uuid,
    day: NaiveDate,
) -> Result<String, String> {
    state.query(&folder, |book| {
        if !book
            .catalog
            .records
            .get(&id)
            .is_some_and(|r| r.visits.contains_key(&day))
        {
            return Err("No saved version for that day.".into());
        }
        if let Some(text) = book.versions.get(&(id, day)) {
            return Ok(text.clone());
        }
        fs::read_to_string(snapshot_path(&folder, id, day)?).map_err(err)
    })
}
fn changed(app: &AppHandle) {
    let _ = app.emit_to("main", "library-changed", ());
}
#[tauri::command]
pub(super) fn ledger_add_thought(
    app: AppHandle,
    state: State<Writing>,
    folder: PathBuf,
    text: String,
) -> Result<(), String> {
    let text = text.trim();
    if text.is_empty() || text.contains(['\n', '\r']) {
        return Err("Enter a single thought.".into());
    }
    let at = now();
    let day = at.date_naive();
    state.with_vault(&folder, |root| {
        let path = daily(day);
        let old = read_optional(root, &path)?;
        let body = add_section(
            old.as_ref().map_or("", |n| &n.content),
            day,
            "Thoughts",
            &format!("{} — {text}", at.format("%H:%M")),
            false,
        );
        let saved = write(root, &path, old.as_ref(), &body)?;
        state.record(root, &saved, "journal");
        Ok(())
    })?;
    changed(&app);
    Ok(())
}
#[tauri::command]
pub(super) fn ledger_reflect(
    app: AppHandle,
    state: State<Writing>,
    folder: PathBuf,
    day: NaiveDate,
    text: String,
    expected: String,
) -> Result<(), String> {
    state.with_vault(&folder, |root| {
        let path = daily(day);
        let old = read_optional(root, &path)?;
        let original = old.as_ref().map_or("", |n| n.content.as_str());
        let current=section(original,"Reflection").map(|(a,b)|original[a..b].trim()).unwrap_or("");
        if current != expected {
            return Err("The reflection changed elsewhere. Copy your draft before reloading the daily note.".into());
        }
        if text
            .lines()
            .any(|s| s.starts_with("## ") || s.starts_with("# ") || s.starts_with("<!-- ritual:"))
        {
            return Err("Edit section headings in the daily note.".into());
        }
        let body = add_section(original, day, "Reflection", text.trim(), true);
        let saved = write(root, &path, old.as_ref(), &body)?;
        state.record(root, &saved, "journal");
        Ok(())
    })?;
    changed(&app);
    Ok(())
}
#[tauri::command]
pub(super) fn ledger_promote(
    app: AppHandle,
    state: State<Writing>,
    folder: PathBuf,
    day: NaiveDate,
    line: usize,
    revision: String,
) -> Result<String, String> {
    let path = state.with_vault(&folder, |root| {
        let old = vault::read_note(root, &daily(day))?;
        if digest(&old.content) != revision {
            return Err("The daily note changed. Try again.".into());
        }
        let thought = thoughts(&old.content)
            .into_iter()
            .find(|e| e.line == line)
            .ok_or("Thought moved.")?;
        let note = vault::create_from_text(root, &thought.text)?;
        state.record(root, &note, "created");
        let (a, b, _) = prose(&old.content)[line];
        let line_end = if old.content[..b].ends_with('\n') {
            eol(&old.content)
        } else {
            ""
        };
        let updated = format!(
            "{}{} — {}{}{}",
            &old.content[..a],
            thought.time,
            link(&note.path),
            line_end,
            &old.content[b..]
        );
        let saved =
            vault::save_note_checked(root, &old.path, &updated, &old.content).map_err(|_| {
                format!(
                    "Saved {}. Your journal changed, so the original thought remains there.",
                    note.path
                )
            })?;
        state.record(root, &saved, "journal");
        Ok(note.path)
    });
    changed(&app);
    path
}
#[tauri::command]
pub(super) fn task_create(
    app: AppHandle,
    state: State<Writing>,
    folder: PathBuf,
    changes: TaskChanges,
    review: Option<insights::Review>,
    voice: Option<voice_tasks::Origin>,
) -> Result<(), String> {
    let (date, task) = tasks::new_task(changes)?;
    state.with_vault(&folder, |root| {
        let id = if let Some(review) = review {
            let book = state.ledger.lock().map_err(err)?;
            Some(review.verify(&book, root, &task)?)
        } else if let Some(voice) = voice {
            Some(voice.verify(&state, root, &task)?)
        } else {
            None
        };
        state.insert_task(root, &date, task, id)
    })?;
    changed(&app);
    Ok(())
}

impl Writing {
    // All writers hold the same vault lock. A replay can arrive before a scan.
    fn insert_task(
        &self,
        root: &Path,
        date: &str,
        mut task: Task,
        id: Option<String>,
    ) -> Result<(), String> {
        let old = read_optional(root, &task.path)?;
        if let Some(id) = id {
            task.id = id;
            let book = self.ledger.lock().map_err(err)?;
            if book.tasks.values().flatten().any(|t| t.id == task.id)
                || old
                    .as_ref()
                    .is_some_and(|n| tasks::parse_note(n).iter().any(|t| t.id == task.id))
            {
                return Ok(());
            }
        }
        let content = tasks::insert_task(old.as_ref().map_or("", |n| &n.content), date, &task);
        // An unfinished code fence can hide a checkbox. Only acknowledge a
        // task that the same parser used by Today can read back.
        let preview = Note {
            path: task.path.clone(),
            title: String::new(),
            modified_at: String::new(),
            content,
        };
        if !tasks::parse_note(&preview).iter().any(|t| t.id == task.id) {
            return Err("Check the daily note for an unclosed code block, then retry.".into());
        }
        let saved = write(root, &task.path, old.as_ref(), &preview.content)?;
        self.record(root, &saved, "task");
        Ok(())
    }
}
#[tauri::command]
pub(super) fn task_update(
    app: AppHandle,
    state: State<Writing>,
    folder: PathBuf,
    original: Task,
    changes: TaskChanges,
) -> Result<(), String> {
    state.with_vault(&folder, |root| {
        let before = vault::read_note(root, &original.path)?;
        let (task, body) = tasks::edit_task(&before, &original, changes)?;
        let saved = vault::save_note_checked(root, &original.path, &body, &before.content)?;
        {
            let mut book = state.ledger.lock().map_err(err)?;
            for date in [completed_day(&original), completed_day(&task)]
                .into_iter()
                .flatten()
            {
                book.catalog.pending.insert(date);
            }
        }
        state.record(root, &saved, "task");
        Ok(())
    })?;
    changed(&app);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    fn setup() -> (tempfile::TempDir, PathBuf, Index) {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path().canonicalize().unwrap();
        let mut book = Index::default();
        book.sync(&root, &mut vec![], None).unwrap();
        (tmp, root, book)
    }
    fn stamp(date: &str) -> Stamp {
        DateTime::parse_from_rfc3339(date).unwrap()
    }
    fn sync(index: &mut Index, root: &Path) {
        let mut notes = vault::list_notes(root).unwrap();
        index.sync(root, &mut notes, None).unwrap()
    }
    #[test]
    fn local_midnight_splits_versions_without_duplicate_daily_links() {
        let (_tmp, root, mut index) = setup();
        let a = stamp("2026-12-31T23:40:00-08:00");
        let b = stamp("2027-01-01T00:05:00-08:00");
        let path = "A/B [C] #1.md";
        let note = vault::create_note(&root, path, "first").unwrap();
        index.observe(&note, a, "quick");
        let note = vault::save_note(&root, path, "last words of the year").unwrap();
        index.observe(&note, a + chrono::Duration::minutes(10), "created");
        sync(&mut index, &root);
        let id = index.paths[path];
        let note = vault::save_note(&root, path, "January").unwrap();
        index.observe(&note, b, "created");
        sync(&mut index, &root);
        let mut reopened = Index::default();
        sync(&mut reopened, &root);
        for (at, expected, kind) in [
            (a, "last words of the year", "quick"),
            (b, "January", "edited"),
        ] {
            let day = at.date_naive();
            let daily = vault::read_note(&root, &daily(day)).unwrap();
            assert_eq!(
                daily.content.matches("../A/B%20%5BC%5D%20%231.md").count(),
                1
            );
            assert_eq!(
                fs::read_to_string(snapshot_path(&root, id, day).unwrap()).unwrap(),
                expected
            );
            let entries = reopened.activities(day);
            assert_eq!(entries.len(), 1);
            assert_eq!(entries[0].kind, kind);
        }
        assert_eq!(vault::list_notes(&root).unwrap().len(), 3);
        assert_eq!(reopened.catalog.records[&id].visits.len(), 2);
    }
    #[test]
    fn imports_are_estimates_and_never_rewrite_the_vault() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path().canonicalize().unwrap();
        let raw = "---\r\ncreated: 2024-02-29\r\n---\r\n\r\n* [ ] Buy milk\r\n";
        vault::create_note(&root, "Imported.md", raw).unwrap();
        let mut index = Index::default();
        sync(&mut index, &root);
        let day = "2024-02-29".parse().unwrap();
        assert_eq!(index.activities(day)[0].kind, "estimated");
        assert!(!root.join("Daily").exists());
        assert_eq!(fs::read_to_string(root.join("Imported.md")).unwrap(), raw);
        assert_eq!(index.tasks["Imported.md"].len(), 1);
        let mut index = Index::default();
        sync(&mut index, &root);
        assert!(!root.join("Daily").exists());
    }
    #[test]
    fn managed_sections_are_fence_aware_and_hold_new_writes_while_editing() {
        let (_tmp, root, mut index) = setup();
        let day = now().date_naive();
        let path = daily(day);
        let custom=format!("---\r\ntags: [idea]\r\n---\r\n```md\r\n{START}\r\n## Thoughts\r\n{END}\r\n```\r\n## Unrelated\r\nKeep me.\r\n");
        vault::create_note(&root, &path, &custom).unwrap();
        vault::create_note(&root, "One.md", "Hi").unwrap();
        index
            .sync(&root, &mut vault::list_notes(&root).unwrap(), Some(&path))
            .unwrap();
        assert_eq!(fs::read_to_string(root.join(&path)).unwrap(), custom);
        sync(&mut index, &root);
        let body = fs::read_to_string(root.join(&path)).unwrap();
        assert!(body.starts_with(&custom));
        assert_eq!(body.matches("One.md").count(), 1);
        assert!(!body.replace("\r\n", "").contains('\n'));
        let updated = add_section(&body, day, "Thoughts", "09:15 — Text", false);
        assert_eq!(thoughts(&updated)[0].text, "Text");
        let with_reflection = add_section(&updated, day, "Reflection", "Quiet morning", true);
        assert!(with_reflection.contains("Keep me."));
        assert!(managed(&format!("{START}\nUnfinished"), day, "replacement").is_err());
    }
    #[test]
    fn renames_relink_and_deleted_versions_stay_available() {
        let (_tmp, root, mut index) = setup();
        let note = vault::create_note(&root, "Old.md", "- [ ] One").unwrap();
        let at = now();
        index.observe(&note, at, "voice");
        sync(&mut index, &root);
        let id = index.paths["Old.md"];
        fs::rename(root.join("Old.md"), root.join("New.md")).unwrap();
        sync(&mut index, &root);
        assert_eq!(index.paths["New.md"], id);
        assert!(vault::read_note(&root, &daily(at.date_naive()))
            .unwrap()
            .content
            .contains("../New.md"));
        assert_eq!(index.tasks.values().flatten().count(), 1);
        fs::remove_file(root.join("New.md")).unwrap();
        sync(&mut index, &root);
        assert!(index.catalog.records[&id].removed);
        assert_eq!(index.tasks.values().flatten().count(), 0);
        let new = vault::create_note(&root, "New.md", "different").unwrap();
        index.observe(&new, at, "created");
        assert_ne!(id, index.paths["New.md"]);
        assert_eq!(
            fs::read_to_string(snapshot_path(&root, id, at.date_naive()).unwrap()).unwrap(),
            "- [ ] One"
        );
    }
    #[test]
    fn context_does_not_create_activity_and_pending_daily_updates_retry_after_restart() {
        let (_tmp, root, mut index) = setup();
        let at = stamp("2026-10-10T23:59:00+05:30");
        let note = vault::create_note(&root, "Voice.md", "A thought").unwrap();
        index.observe(&note, at, "voice");
        let note =
            vault::save_note(&root, "Voice.md", "A thought\n\n## Context\n\nA chart.").unwrap();
        index.observe(&note, at + chrono::Duration::minutes(3), "context");
        let path = daily(at.date_naive());
        vault::create_note(&root, &path, START).unwrap();
        assert!(index
            .sync(&root, &mut vault::list_notes(&root).unwrap(), None)
            .is_err());
        assert_eq!(vault::read_note(&root, &path).unwrap().content, START);
        vault::save_note(&root, &path, "Fixed").unwrap();
        let mut index = Index::default();
        sync(&mut index, &root);
        assert!(vault::read_note(&root, &path)
            .unwrap()
            .content
            .contains("Spoke"));
        assert!(index
            .activities(at.date_naive().succ_opt().unwrap())
            .is_empty());
        assert_eq!(index.activities(at.date_naive()).len(), 1);
        assert!(index.catalog.pending.is_empty());
    }
    #[test]
    fn task_updates_protect_source_and_completed_occurrences() {
        let (_tmp, root, mut index) = setup();
        let raw="---\n- [ ] metadata\n---\n```\n- [x] code\n```\n  * [ ] Read [scheduled:: 2025-01-31] [repeat:: monthly]\nUnrelated\n";
        let note = vault::create_note(&root, "Projects/Book.md", raw).unwrap();
        let list = tasks::parse_note(&note);
        assert_eq!(list.len(), 1);
        let task = &list[0];
        let changes = || TaskChanges {
            text: task.text.clone(),
            scheduled: task.scheduled.clone(),
            due: None,
            priority: "high".into(),
            repeat: task.repeat.clone(),
            completed: true,
        };
        let (_, body) = tasks::edit_task(&note, task, changes()).unwrap();
        assert!(body.starts_with(&raw[..raw.find("  *").unwrap()]));
        assert!(body.ends_with("Unrelated\n"));
        assert!(body.contains("  * [x] Read"));
        let saved = vault::save_note_checked(&root, &note.path, &body, raw).unwrap();
        assert!(tasks::edit_task(&saved, task, changes()).is_err());
        index.observe(&saved, now(), "task");
        sync(&mut index, &root);
        let day = now().date_naive();
        assert_eq!(index.day(day).unwrap().completed, 1);
        assert!(vault::read_note(&root, &daily(day))
            .unwrap()
            .content
            .contains("## Completed"));
        assert_eq!(index.tasks.values().flatten().count(), 2);
    }
    #[test]
    fn history_paths_are_private_and_cannot_escape() {
        let (_tmp, root, mut index) = setup();
        let outside = tempfile::tempdir().unwrap();
        let n = vault::create_note(&root, "Note.md", "hello").unwrap();
        index.observe(&n, now(), "created");
        let id = index.paths["Note.md"];
        std::os::unix::fs::symlink(
            outside.path(),
            managed_dir(&root).unwrap().join(id.to_string()),
        )
        .unwrap();
        assert!(index.persist().is_err());
        assert!(vault::checked_note(&root, ".ritual/history/injected.md").is_err());
        assert_eq!(fs::read_dir(outside.path()).unwrap().count(), 0);
        assert!(!index.versions.is_empty());
    }
}
