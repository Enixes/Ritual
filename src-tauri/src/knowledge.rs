use crate::{
    model::{CaptureRecord, Note, SearchHit},
    store::Store,
};
use std::{
    fs,
    io::Write,
    path::{Path, PathBuf},
};
use walkdir::WalkDir;

fn vault_path(store: &Store) -> Result<PathBuf, String> {
    let configured = store
        .read_settings()?
        .vault
        .ok_or("Choose a Markdown vault first")?;
    let path = PathBuf::from(configured);
    if !path.is_dir() {
        return Err("Vault folder is unavailable".into());
    }
    path.canonicalize().map_err(|e| e.to_string())
}
fn checked_note(root: &Path, relative: &str) -> Result<PathBuf, String> {
    if relative.is_empty() || !relative.ends_with(".md") {
        return Err("A Markdown note is required".into());
    }
    let rel = Path::new(relative);
    if rel.is_absolute()
        || rel
            .components()
            .any(|c| !matches!(c, std::path::Component::Normal(_)))
    {
        return Err("Invalid note path".into());
    }
    let path = root.join(rel);
    let parent = path.parent().ok_or("Invalid note path")?;
    fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    if !parent
        .canonicalize()
        .map_err(|e| e.to_string())?
        .starts_with(root)
    {
        return Err("Note escapes vault".into());
    }
    Ok(path)
}
fn atomic_note_write(path: &Path, content: &str) -> Result<(), String> {
    let temp = path.with_extension(format!("md.tmp.{}", uuid::Uuid::now_v7()));
    let result = (|| {
        let mut file = fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&temp)
            .map_err(|e| e.to_string())?;
        file.write_all(content.as_bytes())
            .map_err(|e| e.to_string())?;
        file.sync_all().map_err(|e| e.to_string())?;
        fs::rename(&temp, path).map_err(|e| e.to_string())
    })();
    if result.is_err() {
        let _ = fs::remove_file(temp);
    }
    result
}
pub fn list_notes(store: &Store) -> Result<Vec<Note>, String> {
    let root = vault_path(store)?;
    let mut notes = Vec::new();
    for entry in WalkDir::new(&root)
        .follow_links(false)
        .into_iter()
        .filter_map(Result::ok)
    {
        if !entry.file_type().is_file()
            || entry.path().extension().and_then(|s| s.to_str()) != Some("md")
        {
            continue;
        }
        let path = entry.path();
        let content = fs::read_to_string(path).map_err(|e| e.to_string())?;
        let relative = path
            .strip_prefix(&root)
            .map_err(|e| e.to_string())?
            .to_string_lossy()
            .replace('\\', "/");
        let title = path
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or("Untitled")
            .to_string();
        let modified_at = fs::metadata(path)
            .and_then(|m| m.modified())
            .ok()
            .map(|t| chrono::DateTime::<chrono::Utc>::from(t).to_rfc3339())
            .unwrap_or_default();
        notes.push(Note {
            path: relative,
            title,
            content,
            modified_at,
        });
    }
    notes.sort_by(|a, b| a.path.cmp(&b.path));
    Ok(notes)
}
pub fn read_note(store: &Store, path: &str) -> Result<Note, String> {
    let root = vault_path(store)?;
    let checked = checked_note(&root, path)?;
    let canonical = checked.canonicalize().map_err(|e| e.to_string())?;
    if !canonical.starts_with(&root) {
        return Err("Note escapes vault".into());
    }
    let content = fs::read_to_string(&canonical).map_err(|e| e.to_string())?;
    Ok(Note {
        path: path.into(),
        title: checked
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or("Untitled")
            .into(),
        content,
        modified_at: fs::metadata(&canonical)
            .and_then(|m| m.modified())
            .ok()
            .map(|t| chrono::DateTime::<chrono::Utc>::from(t).to_rfc3339())
            .unwrap_or_default(),
    })
}
pub fn save_note(store: &Store, path: &str, content: &str) -> Result<Note, String> {
    let root = vault_path(store)?;
    let checked = checked_note(&root, path)?;
    if checked.exists()
        && !checked
            .canonicalize()
            .map_err(|e| e.to_string())?
            .starts_with(&root)
    {
        return Err("Note escapes vault".into());
    }
    atomic_note_write(&checked, content)?;
    read_note(store, path)
}
pub fn save_note_checked(
    store: &Store,
    path: &str,
    content: &str,
    expected_content: &str,
) -> Result<Note, String> {
    if read_note(store, path)?.content != expected_content {
        return Err("Note changed outside Ritual. Reopen it before saving.".into());
    }
    save_note(store, path, content)
}
pub fn create_note(store: &Store, path: &str, content: &str) -> Result<Note, String> {
    let root = vault_path(store)?;
    let checked = checked_note(&root, path)?;
    let temp = checked.with_extension(format!("md.tmp.{}", uuid::Uuid::now_v7()));
    let result = (|| {
        let mut file = fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&temp)
            .map_err(|e| e.to_string())?;
        file.write_all(content.as_bytes())
            .map_err(|e| e.to_string())?;
        file.sync_all().map_err(|e| e.to_string())?;
        fs::hard_link(&temp, &checked).map_err(|e| {
            if e.kind() == std::io::ErrorKind::AlreadyExists {
                "A note with that title already exists".to_string()
            } else {
                e.to_string()
            }
        })
    })();
    let _ = fs::remove_file(&temp);
    result?;
    read_note(store, path)
}
pub fn promote(store: &Store, record: &CaptureRecord, title: &str) -> Result<Note, String> {
    let stem: String = title
        .chars()
        .map(|c| {
            if c.is_alphanumeric() || c == ' ' || c == '-' || c == '_' {
                c
            } else {
                '-'
            }
        })
        .collect();
    let stem = stem.trim();
    if stem.is_empty() {
        return Err("Note title is required".into());
    }
    let path = format!("{}.md", stem);
    let body = format!(
        "# {}\n\nRelated capture: [[ritual:capture:{}]]\n\n",
        stem, record.id
    );
    let root = vault_path(store)?;
    let note_path = checked_note(&root, &path)?;
    if note_path.exists() {
        let existing = fs::read_to_string(&note_path).map_err(|e| e.to_string())?;
        if !existing.contains(&format!("[[ritual:capture:{}", record.id)) {
            return save_note(store, &path, &(existing + "\n" + &body));
        }
        read_note(store, &path)
    } else {
        save_note(store, &path, &body)
    }
}
pub fn search_notes(store: &Store, query: &str) -> Result<Vec<SearchHit>, String> {
    let terms: Vec<String> = query.split_whitespace().map(str::to_lowercase).collect();
    Ok(list_notes(store)?
        .into_iter()
        .filter(|note| {
            let text = format!("{} {}", note.title, note.content).to_lowercase();
            terms.iter().all(|term| text.contains(term))
        })
        .map(|note| SearchHit {
            kind: "note".into(),
            id: note.path,
            title: note.title,
            subtitle: "Knowledge · Markdown".into(),
            snippet: note.content.chars().take(180).collect(),
            timestamp: note.modified_at,
        })
        .collect())
}
pub fn project_day(store: &Store, date: &str) -> Result<String, String> {
    if date.len() != 10 || chrono::NaiveDate::parse_from_str(date, "%Y-%m-%d").is_err() {
        return Err("Invalid date".into());
    }
    let mut records: Vec<_> = store
        .list_records()?
        .into_iter()
        .filter(|r| r.captured_at.starts_with(date))
        .collect();
    records.sort_by(|a, b| a.captured_at.cmp(&b.captured_at).then(a.id.cmp(&b.id)));
    let mut lines = vec!["<!-- ritual:ledger:start schema=1 -->".to_string()];
    for r in records {
        let time = r.captured_at.get(11..16).unwrap_or("00:00");
        let label = format!("{} — {}", r.application, r.window_title)
            .replace(['[', ']', '|', '\n', '\r'], " ");
        lines.push(format!("- {} [[ritual:capture:{}|{}]]", time, r.id, label));
        if !r.annotation.is_empty() {
            lines.push(format!("  - {}", r.annotation.replace(['\n', '\r'], " ")));
        }
    }
    lines.push("<!-- ritual:ledger:end -->".into());
    Ok(lines.join("\n") + "\n")
}
pub fn write_daily_note(store: &Store, date: &str) -> Result<(), String> {
    if store.read_settings()?.vault.is_none() {
        return Ok(());
    }
    let root = vault_path(store)?;
    let relative = format!("Daily/{}.md", date);
    let path = checked_note(&root, &relative)?;
    let existing = if path.exists() {
        fs::read_to_string(&path).map_err(|e| e.to_string())?
    } else {
        format!("# {}\n\n", date)
    };
    let start = "<!-- ritual:ledger:start schema=1 -->";
    let end = "<!-- ritual:ledger:end -->";
    let projection = project_day(store, date)?;
    let updated = match (existing.find(start), existing.find(end)) {
        (Some(a), Some(b)) if b >= a => format!(
            "{}{}{}",
            &existing[..a],
            projection.trim_end(),
            &existing[b + end.len()..]
        ),
        _ => format!("{}{}{}", existing.trim_end(), "\n\n", projection),
    };
    atomic_note_write(&path, &updated)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::Bounds;
    #[test]
    fn projection_is_stable_and_deletion_changes_it() {
        let dir = tempfile::tempdir().unwrap();
        let store = Store::test(dir.path().join("archive"));
        let record = CaptureRecord {
            schema_version: 1,
            id: "a".into(),
            captured_at: "2026-10-02T10:00:00+05:30".into(),
            timezone: "+05:30".into(),
            application: "Edge".into(),
            executable: "edge.exe".into(),
            window_title: "Docs".into(),
            capture_type: "window".into(),
            bounds: Bounds {
                x: 0,
                y: 0,
                width: 1,
                height: 1,
            },
            mime: "image/png".into(),
            plaintext_sha256: "x".into(),
            annotation: String::new(),
            linked_note: None,
            created_with: "0.1.0".into(),
        };
        store.commit_capture(&record, b"png", None).unwrap();
        let vault = dir.path().join("vault");
        fs::create_dir(&vault).unwrap();
        let mut settings = store.read_settings().unwrap();
        settings.vault = Some(vault.to_string_lossy().into_owned());
        store.write_settings(&settings).unwrap();
        create_note(&store, "New thought.md", "# New thought\n").unwrap();
        assert_eq!(
            create_note(&store, "New thought.md", "overwrite").unwrap_err(),
            "A note with that title already exists"
        );
        assert_eq!(
            read_note(&store, "New thought.md").unwrap().content,
            "# New thought\n"
        );
        save_note_checked(&store, "New thought.md", "# Edited\n", "# New thought\n").unwrap();
        assert_eq!(
            save_note_checked(&store, "New thought.md", "overwrite", "# New thought\n")
                .unwrap_err(),
            "Note changed outside Ritual. Reopen it before saving."
        );
        assert_eq!(
            read_note(&store, "New thought.md").unwrap().content,
            "# Edited\n"
        );
        let note = promote(&store, &record, "Reference").unwrap();
        assert!(note.content.contains("[[ritual:capture:a]]"));
        assert_eq!(search_notes(&store, "Reference").unwrap().len(), 1);
        let one = project_day(&store, "2026-10-02").unwrap();
        assert_eq!(one, project_day(&store, "2026-10-02").unwrap());
        assert!(one.contains("ritual:capture:a"));
        write_daily_note(&store, "2026-10-02").unwrap();
        let daily = fs::read(vault.join("Daily/2026-10-02.md")).unwrap();
        write_daily_note(&store, "2026-10-02").unwrap();
        assert_eq!(daily, fs::read(vault.join("Daily/2026-10-02.md")).unwrap());
        let daily_path = vault.join("Daily/2026-10-02.md");
        fs::write(
            &daily_path,
            format!(
                "{}\nMy own reflection.\n",
                String::from_utf8(daily).unwrap()
            ),
        )
        .unwrap();
        store.delete_capture("a").unwrap();
        write_daily_note(&store, "2026-10-02").unwrap();
        assert!(!fs::read_to_string(vault.join("Daily/2026-10-02.md"))
            .unwrap()
            .contains("ritual:capture:a"));
        assert!(fs::read_to_string(daily_path)
            .unwrap()
            .contains("My own reflection."));
        assert!(!project_day(&store, "2026-10-02")
            .unwrap()
            .contains("ritual:capture:a"));
    }

    #[test]
    fn selected_vault_failure_is_reported() {
        let dir = tempfile::tempdir().unwrap();
        let store = Store::test(dir.path().join("archive"));
        assert!(write_daily_note(&store, "2026-10-02").is_ok());
        let mut settings = store.read_settings().unwrap();
        settings.vault = Some(
            dir.path()
                .join("missing-vault")
                .to_string_lossy()
                .into_owned(),
        );
        store.write_settings(&settings).unwrap();
        assert_eq!(
            write_daily_note(&store, "2026-10-02").unwrap_err(),
            "Vault folder is unavailable"
        );
    }
}
