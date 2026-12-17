// Insights are derived from saved writing. Only reviewed tasks become Markdown.
use super::*;
use serde_json::{json, Value};

#[cfg(test)]
mod tests;

#[tauri::command]
pub(crate) async fn insights_status(app: AppHandle) -> Result<Value, String> {
    let mut status = voice::call(json!({"op":"insightsStatus"})).await?;
    status["enabled"] = json!(app.state::<Writing>().prefs.lock().map_err(err)?.insights);
    Ok(status)
}

#[tauri::command]
pub(crate) async fn insights_configure(app: AppHandle, enabled: bool) -> Result<(), String> {
    if enabled {
        let status = voice::call(json!({"op":"insightsStatus"})).await?;
        if status["available"] != true {
            return Err(status["reason"]
                .as_str()
                .unwrap_or("Apple Intelligence is unavailable.")
                .into());
        }
    }
    let state = app.state::<Writing>();
    let mut prefs = state.prefs.lock().map_err(err)?;
    let updated = Preferences {
        insights: enabled,
        ..prefs.clone()
    };
    write_prefs(&state.prefs_path, &updated)?;
    *prefs = updated;
    drop(prefs);
    let _ = app.emit_to("main", "insights-changed", enabled);
    Ok(())
}

#[derive(Serialize)]
pub(crate) struct Source {
    key: String,
    id: Uuid,
    path: String,
    day: NaiveDate,
    line: usize,
    voice: bool,
    text: String,
}

fn sources(note: &Note, id: Uuid, day: NaiveDate, voice: bool) -> Vec<Source> {
    let daily = date_of(&note.path).is_some();
    let mut result = Vec::new();
    let mut add = |line: usize, time: &str, text: &str| {
        // Keep each model request bounded, including for multibyte scripts.
        let mut rest = text.trim();
        while !rest.is_empty() {
            let end = if rest.len() > 3200 {
                let prefix = &rest[..rest.floor_char_boundary(3200)];
                prefix
                    .rfind(char::is_whitespace)
                    .filter(|i| *i > 1600)
                    .unwrap_or(prefix.len())
            } else {
                rest.len()
            };
            let chunk = &rest[..end];
            result.push(Source {
                key: digest(&format!("{id}:{day}:{voice}:{time}:{chunk}")),
                id,
                path: note.path.clone(),
                day,
                line,
                voice,
                text: chunk.into(),
            });
            rest = rest[end..].trim_start();
        }
    };
    let mut text = String::new();
    let mut projection = false;
    let mut clipping = false;
    let mut caption = false;
    let mut line = 0;
    let mut offset = 0;
    let mut start_line = 0;
    for (start, _, s) in prose(&note.content) {
        line += note.content[offset..start].matches('\n').count();
        offset = start;
        if s == START || s == END {
            projection = s == START;
            continue;
        }
        if projection || s.is_empty() {
            continue;
        }
        if s.starts_with("![Pointer clipping](Attachments/Ritual/") {
            clipping = true;
            continue;
        }
        if clipping && s == "## Context" {
            caption = true;
            clipping = false;
            continue;
        }
        // Ritual writes a single-line caption. More writing can follow it.
        if caption {
            caption = false;
            continue;
        }
        if s.starts_with("<!--")
            || s.starts_with("![")
            || [
                "- [ ]", "- [x]", "- [X]", "* [ ]", "* [x]", "* [X]", "+ [ ]", "+ [x]", "+ [X]",
            ]
            .iter()
            .any(|marker| s.starts_with(marker))
        {
            continue;
        }
        if daily {
            if s == format!("# {day}") || matches!(s, "## Tasks" | "## Thoughts" | "## Reflection")
            {
                continue;
            }
            if let Some((time, thought)) = s.split_once(" — ") {
                if chrono::NaiveTime::parse_from_str(time, "%H:%M").is_ok() {
                    if !(thought.starts_with('[')
                        && thought.contains("](../")
                        && thought.ends_with(')'))
                    {
                        add(line, time, thought);
                    }
                    continue;
                }
            }
        }
        if text.is_empty() {
            start_line = line;
        } else {
            text.push('\n');
        }
        text.push_str(s);
    }
    add(start_line, "", &text);
    result
}

impl Index {
    fn was_spoken(&self, id: Uuid) -> bool {
        self.catalog.records[&id]
            .visits
            .values()
            .any(|v| v.kind == "voice")
    }

    fn insight_sources(&self, today: NaiveDate) -> Vec<Source> {
        let mut seen = HashSet::new();
        let mut inputs = Vec::new();
        for day in [today, today.pred_opt().unwrap_or(today)] {
            let path = daily(day);
            if let (Some(note), Some(id)) = (self.cache.get(&path), self.paths.get(&path)) {
                inputs.extend(sources(note, *id, day, false).into_iter().rev());
            }
            for entry in self.activities(day).into_iter().rev() {
                if entry.removed || entry.at.is_none() || !seen.insert(entry.id) {
                    continue;
                }
                if let Some(note) = self.cache.get(&entry.path) {
                    inputs.extend(sources(note, entry.id, day, self.was_spoken(entry.id)));
                }
            }
        }
        let mut unique = HashSet::new();
        inputs.retain(|s| unique.insert(s.key.clone()));
        inputs
    }
}

#[tauri::command]
pub(crate) async fn insights_sources(
    app: AppHandle,
    folder: PathBuf,
    day: NaiveDate,
) -> Result<Option<Vec<Source>>, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let state = app.state::<Writing>();
        if !state.prefs.lock().map_err(err)?.insights {
            return Ok(None);
        }
        state.query(&folder, |book| Ok(Some(book.insight_sources(day))))
    })
    .await
    .map_err(err)?
}

fn suggestion_id(id: Uuid, evidence: &str, text: &str) -> String {
    digest(&format!(
        "{id}\n{}\n{}",
        evidence.trim(),
        text.trim().to_lowercase()
    ))
}

#[tauri::command]
pub(crate) async fn insights_generate(
    app: AppHandle,
    folder: PathBuf,
    text: String,
    source: Option<Uuid>,
    voice: bool,
) -> Result<Value, String> {
    let allowed = || {
        let state = app.state::<Writing>();
        let prefs = state.prefs.lock().map_err(err)?;
        if prefs.insights && prefs.vault == folder {
            Ok(())
        } else {
            Err("Note insights are off for this folder.".to_string())
        }
    };
    allowed()?;
    let op = if source.is_some() {
        "analyzeNote"
    } else {
        "summarizeDay"
    };
    let mut output = voice::call(json!({"op":op,"text":text,"voice":voice})).await?;
    allowed()?;
    if let (Some(id), Some(tasks)) = (source, output["tasks"].as_array_mut()) {
        for task in tasks {
            let evidence = task["evidence"].as_str().unwrap_or_default();
            let text = task["text"].as_str().unwrap_or_default();
            task["id"] = json!(suggestion_id(id, evidence, text));
        }
    }
    Ok(output)
}

#[derive(Deserialize)]
pub(crate) struct Review {
    path: String,
    day: NaiveDate,
    key: String,
    evidence: String,
    text: String,
}

impl Review {
    pub(super) fn verify(&self, book: &Index, root: &Path, task: &Task) -> Result<String, String> {
        let stale = "The source changed. Reopen Today to review the latest suggestion.";
        let id = *book.paths.get(&self.path).ok_or(stale)?;
        let note = vault::read_note(root, &self.path)?;
        let voice = book.was_spoken(id);
        if self.evidence.is_empty()
            || !sources(&note, id, self.day, voice)
                .iter()
                .any(|s| s.key == self.key && s.text.contains(&self.evidence))
        {
            return Err(stale.into());
        }
        if task.text.contains("<!--") || task.text.contains(":: ") && task.text.contains('[') {
            return Err("Remove Markdown task annotations from the task description.".into());
        }
        Ok(suggestion_id(id, &self.evidence, &self.text))
    }
}
