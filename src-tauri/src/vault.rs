use crate::model::Note;
use std::{
    fs,
    io::Write,
    path::{Path, PathBuf},
};
use walkdir::WalkDir;
pub(crate) fn checked_note(root: &Path, relative: &str) -> Result<PathBuf, String> {
    if relative.is_empty() || !relative.ends_with(".md") {
        return Err("A Markdown note is required".into());
    }
    let rel = Path::new(relative);
    if rel
        .components()
        .any(|part| part.as_os_str().eq_ignore_ascii_case(".ritual"))
        || rel.is_absolute()
        || rel
            .components()
            .any(|c| !matches!(c, std::path::Component::Normal(_)))
    {
        return Err("Invalid note path".into());
    }
    let path = root.join(rel);
    let parent = path.parent().ok_or("Invalid note path")?;
    let ancestor = parent
        .ancestors()
        .find(|p| p.exists())
        .ok_or("Missing vault folder")?;
    if !ancestor
        .canonicalize()
        .map_err(|e| e.to_string())?
        .starts_with(root)
    {
        return Err("Note escapes vault".into());
    }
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
pub(crate) fn atomic_note_write(path: &Path, content: &str) -> Result<(), String> {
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
pub fn list_notes(root: &Path) -> Result<Vec<Note>, String> {
    let mut notes = Vec::new();
    for entry in WalkDir::new(root)
        .follow_links(false)
        .into_iter()
        .filter_entry(|e| e.depth() == 0 || !e.file_name().eq_ignore_ascii_case(".ritual"))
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
            .strip_prefix(root)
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
pub fn read_note(root: &Path, path: &str) -> Result<Note, String> {
    let checked = checked_note(root, path)?;
    let canonical = checked.canonicalize().map_err(|e| e.to_string())?;
    if !canonical.starts_with(root) {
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
pub fn save_note(root: &Path, path: &str, content: &str) -> Result<Note, String> {
    let checked = checked_note(root, path)?;
    if checked.exists()
        && !checked
            .canonicalize()
            .map_err(|e| e.to_string())?
            .starts_with(root)
    {
        return Err("Note escapes vault".into());
    }
    atomic_note_write(&checked, content)?;
    read_note(root, path)
}
pub fn save_note_checked(
    root: &Path,
    path: &str,
    content: &str,
    expected_content: &str,
) -> Result<Note, String> {
    if read_note(root, path)?.content != expected_content {
        return Err("Note changed outside Ritual. Reopen it before saving.".into());
    }
    save_note(root, path, content)
}
pub fn create_note(root: &Path, path: &str, content: &str) -> Result<Note, String> {
    let checked = checked_note(root, path)?;
    create_bytes(&checked, content.as_bytes())?;
    read_note(root, path)
}

pub(crate) fn create_bytes(checked: &Path, bytes: &[u8]) -> Result<(), String> {
    let temp = checked.with_extension(format!("md.tmp.{}", uuid::Uuid::now_v7()));
    let result = (|| {
        let mut file = fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&temp)
            .map_err(|e| e.to_string())?;
        file.write_all(bytes).map_err(|e| e.to_string())?;
        file.sync_all().map_err(|e| e.to_string())?;
        fs::hard_link(&temp, checked).map_err(|e| {
            if e.kind() == std::io::ErrorKind::AlreadyExists {
                "A note with that title already exists".to_string()
            } else {
                e.to_string()
            }
        })
    })();
    let _ = fs::remove_file(&temp);
    result
}

pub(crate) fn note_names(content: &str) -> Result<impl Iterator<Item = String>, String> {
    let line = content
        .lines()
        .map(str::trim)
        .find(|line| !line.is_empty())
        .ok_or("Write a thought before saving.")?;
    let stem: String = line
        .trim_start_matches('#')
        .trim()
        .chars()
        .take(60)
        .map(|c| {
            if c.is_control() || matches!(c, '/' | ':' | '\\') {
                '-'
            } else {
                c
            }
        })
        .collect();
    let stem = stem.trim_matches(|c: char| c == '.' || c.is_whitespace());
    let stem = if stem.is_empty() { "Untitled" } else { stem };
    let stem = stem.to_owned();
    Ok((1u64..).map(move |n| {
        if n == 1 {
            format!("{stem}.md")
        } else {
            format!("{stem} {n}.md")
        }
    }))
}

pub fn create_from_text(root: &Path, content: &str) -> Result<Note, String> {
    for path in note_names(content)? {
        match create_note(root, &path, content) {
            Err(e) if e == "A note with that title already exists" => continue,
            result => return result,
        }
    }
    unreachable!()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn edits_preserve_source_and_check_disk() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().canonicalize().unwrap();
        let original = "---\r\ntags: [ideas]\r\n---\r\n- [ ] Task 📅 2026-12-05\r\n```rs\r\ncode();\r\n```\r\n";
        let note = create_note(&root, "Nested/A.md", original).unwrap();
        let edited = format!("{original}End");
        save_note_checked(&root, &note.path, &edited, original).unwrap();
        assert_eq!(fs::read(root.join(&note.path)).unwrap(), edited.as_bytes());
        assert!(save_note_checked(&root, &note.path, "stale", original).is_err());
        assert!(create_note(&root, "../escape.md", "hello").is_err());
    }
    #[test]
    fn repeated_titles_are_exclusive_and_empty_drafts_stay_in_memory() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().canonicalize().unwrap();
        assert!(create_from_text(&root, " \n ").is_err());
        assert_eq!(fs::read_dir(&root).unwrap().count(), 0);
        std::thread::scope(|s| {
            for _ in 0..3 {
                s.spawn(|| create_from_text(&root, "\n# Same:title\nbody").unwrap());
            }
        });
        for name in ["Same-title.md", "Same-title 2.md", "Same-title 3.md"] {
            assert!(root.join(name).exists());
        }
    }
}
