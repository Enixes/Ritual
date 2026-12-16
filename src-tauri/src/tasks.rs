use crate::model::Note;
#[cfg(any(test, windows))]
use crate::{knowledge, store::Store};
use chrono::{Duration, Local, Months, NaiveDate};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
#[cfg(any(test, windows))]
use std::collections::BTreeSet;

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Task {
    pub id: String,
    pub path: String,
    pub line: usize,
    pub source_line: String,
    pub source_revision: String,
    pub text: String,
    pub completed: bool,
    pub scheduled: Option<String>,
    pub due: Option<String>,
    pub priority: String,
    pub repeat: Option<String>,
    pub anchor: Option<String>,
    pub completed_at: Option<String>,
    pub links: Vec<String>,
}

#[derive(Clone, Debug, Deserialize)]
pub struct TaskChanges {
    pub text: String,
    pub scheduled: Option<String>,
    pub due: Option<String>,
    pub priority: String,
    pub repeat: Option<String>,
    pub completed: bool,
}

#[cfg(any(test, windows))]
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Reflection {
    pub highlights: String,
    pub improve_tomorrow: String,
    pub source_revision: Option<String>,
}

#[cfg(any(test, windows))]
#[derive(Clone, Debug, Serialize)]
pub struct DaySummary {
    pub today: Vec<Task>,
    pub completed_today: Vec<Task>,
    pub completed_yesterday: Vec<Task>,
    pub overdue: usize,
    pub yesterday_reflection: Reflection,
    pub today_reflection: Reflection,
}
#[cfg(any(test, windows))]
#[derive(Clone, Debug, Serialize)]
pub struct CalendarDay {
    pub date: String,
    pub tasks: Vec<Task>,
    pub notes: Vec<String>,
}

#[cfg(any(test, windows))]
pub fn calendar_range(
    store: &Store,
    start: NaiveDate,
    end: NaiveDate,
) -> Result<Vec<CalendarDay>, String> {
    if end < start || (end - start).num_days() > 62 {
        return Err("Calendar range must be within 63 days".into());
    }
    let all_tasks = list(store)?;
    let notes = knowledge::list_notes(store)?;
    let mut output = Vec::new();
    let mut date = start;
    while date <= end {
        let day = date.to_string();
        let tasks = all_tasks
            .iter()
            .filter(|task| {
                task.scheduled.as_deref() == Some(day.as_str())
                    || task.due.as_deref() == Some(day.as_str())
            })
            .cloned()
            .collect::<Vec<_>>();
        let mut relevant = BTreeSet::new();
        let daily = format!("Daily/{day}.md");
        if notes.iter().any(|note| note.path == daily) {
            relevant.insert(daily);
        }
        for task in &tasks {
            relevant.insert(task.path.clone());
            for link in &task.links {
                if let Some(note) = notes.iter().find(|note| {
                    note.path == *link || note.path == format!("{link}.md") || note.title == *link
                }) {
                    relevant.insert(note.path.clone());
                }
            }
        }
        output.push(CalendarDay {
            date: day,
            tasks,
            notes: relevant.into_iter().collect(),
        });
        date = date.succ_opt().ok_or("Calendar date out of range")?;
    }
    Ok(output)
}

fn field(line: &mut String, name: &str) -> Option<String> {
    let prefix = format!("[{name}:: ");
    let start = line.find(&prefix)?;
    let end = line[start..].find(']')? + start + 1;
    let value = line[start + prefix.len()..end - 1].trim().to_string();
    line.replace_range(start..end, "");
    Some(value)
}

fn links(text: &str) -> Vec<String> {
    let mut rest = text;
    let mut found = Vec::new();
    while let Some(start) = rest.find("[[") {
        rest = &rest[start + 2..];
        let Some(end) = rest.find("]]") else { break };
        found.push(rest[..end].split('|').next().unwrap_or("").to_string());
        rest = &rest[end + 2..];
    }
    found
}

fn revision(content: &str) -> String {
    format!("{:x}", Sha256::digest(content.as_bytes()))
}

fn parse_line(path: &str, index: usize, source: &str, source_revision: &str) -> Option<Task> {
    let trimmed = source.trim_start();
    let marker = [
        "- [ ] ", "* [ ] ", "+ [ ] ", "- [x] ", "* [x] ", "+ [x] ", "- [X] ", "* [X] ", "+ [X] ",
    ]
    .iter()
    .find(|marker| trimmed.starts_with(**marker))?;
    let completed = marker.contains('x') || marker.contains('X');
    let mut text = trimmed[marker.len()..].to_string();
    let id = if let Some(start) = text.find("<!-- ritual:task id=") {
        if let Some(close) = text[start..].find(" -->") {
            let end = start + close + 4;
            let value = text[start + 20..end - 4].to_string();
            text.replace_range(start..end, "");
            value
        } else {
            String::new()
        }
    } else {
        String::new()
    };
    let scheduled = field(&mut text, "scheduled");
    let due = field(&mut text, "due");
    let priority = field(&mut text, "priority").unwrap_or_else(|| "normal".into());
    let repeat = field(&mut text, "repeat");
    let anchor = field(&mut text, "anchor");
    let completed_at = field(&mut text, "completed");
    let text = text.split_whitespace().collect::<Vec<_>>().join(" ");
    let id = if id.is_empty() {
        format!(
            "legacy:{}:{}:{:x}",
            path,
            index,
            Sha256::digest(source.as_bytes())
        )
    } else {
        id
    };
    Some(Task {
        id,
        path: path.into(),
        line: index,
        source_line: source.into(),
        source_revision: source_revision.into(),
        text: text.clone(),
        completed,
        scheduled,
        due,
        priority,
        repeat,
        anchor,
        completed_at,
        links: links(&text),
    })
}

pub fn parse_note(note: &Note) -> Vec<Task> {
    let mut fence: Option<(char, usize)> = None;
    let mut result = Vec::new();
    let source_revision = revision(&note.content);
    let mut frontmatter = note.content.lines().next() == Some("---")
        && note
            .content
            .lines()
            .skip(1)
            .any(|l| matches!(l, "---" | "..."));
    let mut day_projection = false;
    for (index, line) in note.content.lines().enumerate() {
        if frontmatter {
            if index > 0 && matches!(line, "---" | "...") {
                frontmatter = false;
            }
            continue;
        }
        let trimmed = line.trim_start();
        if fence.is_none() && trimmed.trim_end() == "<!-- ritual:day:start -->" {
            day_projection = true;
        }
        if day_projection {
            if trimmed.trim_end() == "<!-- ritual:day:end -->" {
                day_projection = false;
            }
            continue;
        }
        let fence_char = trimmed.chars().next().unwrap_or(' ');
        let fence_len = trimmed.chars().take_while(|c| *c == fence_char).count();
        if fence_char == '`' || fence_char == '~' {
            if let Some((active, minimum)) = fence {
                if active == fence_char && fence_len >= minimum {
                    fence = None;
                }
            } else if fence_len >= 3 {
                fence = Some((fence_char, fence_len));
            }
        }
        if fence.is_none() && !(fence_len >= 3 && (fence_char == '`' || fence_char == '~')) {
            if let Some(task) = parse_line(&note.path, index, line, &source_revision) {
                result.push(task);
            }
        }
    }
    result
}

#[cfg(any(test, windows))]
pub fn list(store: &Store) -> Result<Vec<Task>, String> {
    Ok(knowledge::list_notes(store)?
        .iter()
        .flat_map(parse_note)
        .collect())
}

fn valid_date(value: &Option<String>) -> Result<(), String> {
    if let Some(value) = value {
        NaiveDate::parse_from_str(value, "%Y-%m-%d")
            .map_err(|_| "Use YYYY-MM-DD for task dates".to_string())?;
    }
    Ok(())
}
fn valid_changes(changes: &TaskChanges) -> Result<(), String> {
    if changes.text.trim().is_empty() || changes.text.contains('\n') || changes.text.contains('\r')
    {
        return Err("Enter a single-line task".into());
    }
    valid_date(&changes.scheduled)?;
    valid_date(&changes.due)?;
    if !["high", "normal", "low"].contains(&changes.priority.as_str()) {
        return Err("Invalid priority".into());
    }
    if changes
        .repeat
        .as_ref()
        .is_some_and(|r| !["daily", "weekly", "monthly"].contains(&r.as_str()))
    {
        return Err("Invalid repeat interval".into());
    }
    Ok(())
}
fn render(task: &Task) -> String {
    let indent = task
        .source_line
        .chars()
        .take_while(|c| c.is_whitespace())
        .collect::<String>();
    let mut output = format!(
        "{}{} [{}] {}",
        indent,
        task.source_line
            .trim_start()
            .chars()
            .next()
            .filter(|c| matches!(c, '*' | '+'))
            .unwrap_or('-'),
        if task.completed { "x" } else { " " },
        task.text.trim()
    );
    for (name, value) in [
        ("scheduled", task.scheduled.as_deref()),
        ("due", task.due.as_deref()),
        (
            "priority",
            (task.priority != "normal").then_some(task.priority.as_str()),
        ),
        ("repeat", task.repeat.as_deref()),
        ("anchor", task.anchor.as_deref()),
        ("completed", task.completed_at.as_deref()),
    ] {
        if let Some(value) = value {
            output.push_str(&format!(" [{name}:: {value}]"));
        }
    }
    output.push_str(&format!(" <!-- ritual:task id={} -->", task.id));
    output
}
fn replace_line(
    content: &str,
    index: usize,
    expected: &str,
    replacement: &str,
) -> Result<String, String> {
    let mut output = String::with_capacity(content.len() + replacement.len());
    let mut found = false;
    for (current, line) in content.split_inclusive('\n').enumerate() {
        if current == index {
            let source = line.trim_end_matches('\n').trim_end_matches('\r');
            if source != expected {
                return Err("Task changed outside Ritual. Reload the vault before editing.".into());
            }
            output.push_str(replacement);
            if line.ends_with("\r\n") {
                output.push_str("\r\n");
            } else if line.ends_with('\n') {
                output.push('\n');
            }
            found = true;
        } else {
            output.push_str(line);
        }
    }
    if !found {
        return Err("Task moved outside Ritual. Reload the vault before editing.".into());
    }
    Ok(output)
}
fn next_occurrence(task: &Task, today: NaiveDate) -> Result<Task, String> {
    let anchor = task
        .anchor
        .as_deref()
        .or(task.scheduled.as_deref())
        .or(task.due.as_deref())
        .ok_or("A repeating task needs a scheduled or due date")?;
    let anchor = NaiveDate::parse_from_str(anchor, "%Y-%m-%d").map_err(|e| e.to_string())?;
    let scheduled_offset = task
        .scheduled
        .as_deref()
        .and_then(|d| NaiveDate::parse_from_str(d, "%Y-%m-%d").ok())
        .map(|d| (d - anchor).num_days());
    let due_offset = task
        .due
        .as_deref()
        .and_then(|d| NaiveDate::parse_from_str(d, "%Y-%m-%d").ok())
        .map(|d| (d - anchor).num_days());
    let mut n = 1u32;
    let next = loop {
        let candidate = match task.repeat.as_deref() {
            Some("daily") => anchor.checked_add_signed(Duration::days(n as i64)),
            Some("weekly") => anchor.checked_add_signed(Duration::weeks(n as i64)),
            Some("monthly") => anchor.checked_add_months(Months::new(n)),
            _ => return Err("Invalid repeat interval".into()),
        }
        .ok_or("Repeating task date is out of range")?;
        if candidate > today {
            break candidate;
        }
        n += 1;
        if n > 120_000 {
            return Err("Repeating task date is out of range".into());
        }
    };
    let mut result = task.clone();
    result.id = uuid::Uuid::now_v7().to_string();
    result.completed = false;
    result.completed_at = None;
    result.scheduled = scheduled_offset.map(|days| (next + Duration::days(days)).to_string());
    result.due = due_offset.map(|days| (next + Duration::days(days)).to_string());
    result.anchor = Some(anchor.to_string());
    Ok(result)
}

fn insert_daily_task(content: &str, day: &str, task_line: &str) -> String {
    let newline = if content.contains("\r\n") {
        "\r\n"
    } else {
        "\n"
    };
    if content.is_empty() {
        return format!("# {day}{newline}{newline}## Tasks{newline}{task_line}{newline}");
    }
    let mut offset = 0;
    let mut managed_start = content.len();
    let mut yaml = content.lines().next() == Some("---")
        && content
            .lines()
            .skip(1)
            .any(|line| matches!(line, "---" | "..."));
    let mut fence: Option<(char, usize)> = None;
    for line in content.split_inclusive('\n') {
        let trimmed = line.trim_end_matches(['\r', '\n']).trim();
        if yaml {
            if offset > 0 && matches!(trimmed, "---" | "...") {
                yaml = false;
            }
            offset += line.len();
            continue;
        }
        let first = trimmed.chars().next().unwrap_or(' ');
        let count = trimmed.chars().take_while(|ch| *ch == first).count();
        if first == '`' || first == '~' {
            if let Some((active, minimum)) = fence {
                if active == first && count >= minimum {
                    fence = None;
                }
            } else if count >= 3 {
                fence = Some((first, count));
            }
        }
        if fence.is_none() && trimmed == "## Tasks" {
            let end = offset + line.len();
            let separator = if line.ends_with('\n') { "" } else { newline };
            return format!(
                "{}{}{}{}{}",
                &content[..end],
                separator,
                task_line,
                newline,
                &content[end..]
            );
        }
        if fence.is_none()
            && (trimmed.starts_with("<!-- ritual:ledger:start")
                || trimmed == "<!-- ritual:reflection:start -->"
                || trimmed == "<!-- ritual:day:start -->")
        {
            managed_start = managed_start.min(offset);
        }
        offset += line.len();
    }
    let (before, after) = content.split_at(managed_start);
    let mut output = before.to_string();
    if !output.ends_with('\n') {
        output.push_str(newline);
    }
    output.push_str(newline);
    output.push_str("## Tasks");
    output.push_str(newline);
    output.push_str(task_line);
    output.push_str(newline);
    if !after.is_empty() && !after.starts_with('\n') {
        output.push_str(newline);
    }
    output.push_str(after);
    output
}

pub(crate) fn new_task(changes: TaskChanges) -> Result<(String, Task), String> {
    valid_changes(&changes)?;
    if changes.completed {
        return Err("New tasks must be open".into());
    }
    let today = Local::now().date_naive().to_string();
    let day = changes.scheduled.clone().unwrap_or_else(|| today.clone());
    let path = format!("Daily/{day}.md");
    let task = Task {
        id: uuid::Uuid::now_v7().to_string(),
        path: path.clone(),
        line: 0,
        source_line: String::new(),
        source_revision: String::new(),
        text: changes.text.trim().into(),
        completed: false,
        scheduled: changes.scheduled,
        due: changes.due,
        priority: changes.priority,
        repeat: changes.repeat,
        anchor: None,
        completed_at: None,
        links: Vec::new(),
    };
    let mut task = task;
    if task.repeat.is_some() {
        task.anchor = Some(
            task.scheduled
                .clone()
                .or(task.due.clone())
                .unwrap_or(today.clone()),
        );
        if task.scheduled.is_none() && task.due.is_none() {
            task.scheduled = task.anchor.clone();
        }
    }
    Ok((day, task))
}

pub(crate) fn insert_task(content: &str, day: &str, task: &Task) -> String {
    insert_daily_task(content, day, &render(task))
}

#[cfg(any(test, windows))]
pub fn create(store: &Store, changes: TaskChanges) -> Result<Task, String> {
    let (day, task) = new_task(changes)?;
    let path = task.path.clone();
    let existing = knowledge::read_note(store, &path).ok();
    let content = existing.as_ref().map(|n| n.content.as_str()).unwrap_or("");
    let updated = insert_daily_task(content, &day, &render(&task));
    if let Some(note) = existing {
        knowledge::save_note_checked(store, &path, &updated, &note.content)?;
    } else {
        knowledge::create_note(store, &path, &updated)?;
    }
    list(store)?
        .into_iter()
        .find(|t| t.id == task.id)
        .ok_or("Task was not saved".into())
}

#[cfg(any(test, windows))]
pub fn update(store: &Store, original: Task, changes: TaskChanges) -> Result<Task, String> {
    let note = knowledge::read_note(store, &original.path)?;
    let (updated, content) = edit_task(&note, &original, changes)?;
    knowledge::save_note_checked(store, &original.path, &content, &note.content)?;
    Ok(updated)
}
pub(crate) fn edit_task(
    note: &Note,
    original: &Task,
    changes: TaskChanges,
) -> Result<(Task, String), String> {
    valid_changes(&changes)?;
    if revision(&note.content) != original.source_revision {
        return Err("Note changed outside Ritual. Reload the vault before editing.".into());
    }
    let current = parse_note(&note)
        .into_iter()
        .find(|t| {
            t.line == original.line && t.source_line == original.source_line && t.id == original.id
        })
        .ok_or("Task changed outside Ritual. Reload the vault before editing.")?;
    let mut updated = current.clone();
    if updated.id.starts_with("legacy:") {
        updated.id = uuid::Uuid::now_v7().to_string();
    }
    updated.text = changes.text.trim().into();
    updated.links = links(&updated.text);
    updated.scheduled = changes.scheduled;
    updated.due = changes.due;
    updated.priority = changes.priority;
    updated.repeat = changes.repeat;
    if updated.repeat != current.repeat
        || updated.scheduled != current.scheduled
        || updated.due != current.due
    {
        updated.anchor = None;
    }
    if updated.repeat.is_some() && updated.anchor.is_none() {
        let today = Local::now().date_naive().to_string();
        updated.anchor = Some(
            updated
                .scheduled
                .clone()
                .or(updated.due.clone())
                .unwrap_or(today),
        );
        if updated.scheduled.is_none() && updated.due.is_none() {
            updated.scheduled = updated.anchor.clone();
        }
    }
    if updated.repeat.is_none() {
        updated.anchor = None;
    }
    if changes.completed && !current.completed {
        updated.completed_at = Some(Local::now().to_rfc3339());
    }
    if !changes.completed && current.completed && current.repeat.is_some() {
        return Err("Completed repeating occurrences cannot be reopened".into());
    }
    if !changes.completed {
        updated.completed_at = None;
    }
    updated.completed = changes.completed;
    let mut replacement = render(&updated);
    if updated.completed && !current.completed && updated.repeat.is_some() {
        let next = next_occurrence(&updated, Local::now().date_naive())?;
        replacement.push_str(if note.content.contains("\r\n") {
            "\r\n"
        } else {
            "\n"
        });
        replacement.push_str(&render(&next));
    }
    let content = replace_line(
        &note.content,
        original.line,
        &original.source_line,
        &replacement,
    )?;
    Ok((updated, content))
}

#[cfg(any(test, windows))]
pub fn summary(store: &Store, date: NaiveDate) -> Result<DaySummary, String> {
    let yesterday = date - Duration::days(1);
    let tasks = list(store)?;
    let today = tasks
        .iter()
        .filter(|t| {
            !t.completed
                && (t
                    .scheduled
                    .as_deref()
                    .is_some_and(|d| d <= date.to_string().as_str())
                    || t.due
                        .as_deref()
                        .is_some_and(|d| d <= date.to_string().as_str()))
        })
        .cloned()
        .collect::<Vec<_>>();
    let completed_today = tasks
        .iter()
        .filter(|t| {
            t.completed_at
                .as_deref()
                .and_then(|s| chrono::DateTime::parse_from_rfc3339(s).ok())
                .is_some_and(|d| d.date_naive() == date)
        })
        .cloned()
        .collect();
    let completed_yesterday = tasks
        .iter()
        .filter(|t| {
            t.completed_at
                .as_deref()
                .and_then(|s| chrono::DateTime::parse_from_rfc3339(s).ok())
                .is_some_and(|d| d.date_naive() == yesterday)
        })
        .cloned()
        .collect();
    let overdue = today
        .iter()
        .filter(|t| {
            t.scheduled
                .as_deref()
                .is_some_and(|d| d < date.to_string().as_str())
                || t.due
                    .as_deref()
                    .is_some_and(|d| d < date.to_string().as_str())
        })
        .count();
    Ok(DaySummary {
        today,
        completed_today,
        completed_yesterday,
        overdue,
        yesterday_reflection: reflection(store, yesterday)?,
        today_reflection: reflection(store, date)?,
    })
}

#[cfg(any(test, windows))]
const REF_START: &str = "<!-- ritual:reflection:start -->";
#[cfg(any(test, windows))]
const REF_END: &str = "<!-- ritual:reflection:end -->";
#[cfg(any(test, windows))]
fn reflection_body(r: &Reflection) -> String {
    format!(
        "{REF_START}\n## Highlights\n{}\n\n## Improve tomorrow\n{}\n{REF_END}",
        r.highlights.trim(),
        r.improve_tomorrow.trim()
    )
}
#[cfg(any(test, windows))]
pub fn reflection(store: &Store, date: NaiveDate) -> Result<Reflection, String> {
    let path = format!("Daily/{date}.md");
    let Ok(note) = knowledge::read_note(store, &path) else {
        return Ok(Reflection {
            highlights: String::new(),
            improve_tomorrow: String::new(),
            source_revision: None,
        });
    };
    let source_revision = Some(revision(&note.content));
    let Some(start) = note.content.find(REF_START) else {
        return Ok(Reflection {
            highlights: String::new(),
            improve_tomorrow: String::new(),
            source_revision,
        });
    };
    let Some(end) = note.content[start..].find(REF_END) else {
        return Err("Daily reflection is incomplete".into());
    };
    let block = &note.content[start..start + end];
    let highlights = block
        .split("## Highlights\n")
        .nth(1)
        .unwrap_or("")
        .split("\n## Improve tomorrow\n")
        .next()
        .unwrap_or("")
        .trim()
        .to_string();
    let improve_tomorrow = block
        .split("## Improve tomorrow\n")
        .nth(1)
        .unwrap_or("")
        .trim()
        .to_string();
    Ok(Reflection {
        highlights,
        improve_tomorrow,
        source_revision,
    })
}
#[cfg(any(test, windows))]
pub fn save_reflection(
    store: &Store,
    date: NaiveDate,
    value: Reflection,
    expected: Reflection,
) -> Result<Reflection, String> {
    if value.highlights.contains(REF_START)
        || value.highlights.contains(REF_END)
        || value.highlights.contains("\n## Improve tomorrow\n")
        || value.improve_tomorrow.contains(REF_START)
        || value.improve_tomorrow.contains(REF_END)
    {
        return Err("Reflection contains a reserved Markdown marker".into());
    }
    let current = reflection(store, date)?;
    if current.source_revision != expected.source_revision
        || current.highlights != expected.highlights
        || current.improve_tomorrow != expected.improve_tomorrow
    {
        return Err("Daily reflection changed outside Ritual. Reload before saving.".into());
    }
    let path = format!("Daily/{date}.md");
    let existing = knowledge::read_note(store, &path).ok();
    let content = existing.as_ref().map(|n| n.content.as_str()).unwrap_or("");
    let body = reflection_body(&value);
    let updated = if let Some(start) = content.find(REF_START) {
        let end = content[start..]
            .find(REF_END)
            .ok_or("Daily reflection is incomplete")?
            + start
            + REF_END.len();
        format!("{}{}{}", &content[..start], body, &content[end..])
    } else {
        format!(
            "{}\n{}\n",
            if content.is_empty() {
                format!("# {date}\n")
            } else {
                content.into()
            },
            body
        )
    };
    if let Some(note) = existing {
        knowledge::save_note_checked(store, &path, &updated, &note.content)?;
    } else {
        knowledge::create_note(store, &path, &updated)?;
    }
    Ok(value)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    #[test]
    fn scanner_keeps_nested_tasks_and_ignores_code() {
        let note = Note { path: "Plan.md".into(), title: "Plan".into(), content: "- [ ] One\n  - [x] Two [completed:: 2026-10-04T12:00:00+05:30]\n```md\n- [ ] Not a task\n```\n".into(), modified_at: String::new() };
        let tasks = parse_note(&note);
        assert_eq!(tasks.len(), 2);
        assert!(tasks[1].completed);
    }
    #[test]
    fn editing_requires_same_source_line() {
        assert!(replace_line("- [ ] one\n", 0, "- [ ] two", "- [x] one").is_err());
    }
    #[test]
    fn new_task_ignores_tasks_heading_inside_code_fence() {
        let content = "# Day\n\n```md\n## Tasks\n```\n\n<!-- ritual:reflection:start -->\n";
        let result = insert_daily_task(content, "2026-10-05", "- [ ] Work");
        assert_eq!(result.matches("## Tasks").count(), 2);
        assert!(result.find("- [ ] Work").unwrap() > result.rfind("```").unwrap());
        assert!(
            result.find("- [ ] Work").unwrap()
                < result.find("<!-- ritual:reflection:start").unwrap()
        );
    }
    #[test]
    fn unrelated_note_changes_reject_stale_task_and_reflection_edits() {
        let dir = tempfile::tempdir().unwrap();
        let store = Store::test(dir.path().join("archive"));
        let vault = dir.path().join("vault");
        fs::create_dir(&vault).unwrap();
        let mut settings = store.read_settings().unwrap();
        settings.vault = Some(vault.to_string_lossy().into_owned());
        store.write_settings(&settings).unwrap();
        let path = "Daily/2026-10-05.md";
        knowledge::create_note(&store, path, "# Day\n\n- [ ] Draft\n").unwrap();
        let original = list(&store).unwrap().pop().unwrap();
        let expected_reflection =
            reflection(&store, NaiveDate::from_ymd_opt(2026, 10, 5).unwrap()).unwrap();
        knowledge::save_note(&store, path, "# Day\n\n- [ ] Draft\n\nExternal note.\n").unwrap();
        assert!(update(
            &store,
            original,
            TaskChanges {
                text: "Draft".into(),
                scheduled: None,
                due: None,
                priority: "normal".into(),
                repeat: None,
                completed: true,
            }
        )
        .unwrap_err()
        .contains("changed outside"));
        assert!(save_reflection(
            &store,
            NaiveDate::from_ymd_opt(2026, 10, 5).unwrap(),
            Reflection {
                highlights: "Done".into(),
                improve_tomorrow: String::new(),
                source_revision: None
            },
            expected_reflection,
        )
        .unwrap_err()
        .contains("changed outside"));
    }
    #[test]
    fn summary_uses_local_day_and_ignores_undated_completions() {
        let dir = tempfile::tempdir().unwrap();
        let store = Store::test(dir.path().join("archive"));
        let vault = dir.path().join("vault");
        fs::create_dir(&vault).unwrap();
        let mut settings = store.read_settings().unwrap();
        settings.vault = Some(vault.to_string_lossy().into_owned());
        store.write_settings(&settings).unwrap();
        knowledge::create_note(&store, "Work.md", "- [ ] Carry [scheduled:: 2026-10-04]\n- [ ] Due [due:: 2026-10-05]\n- [x] Old completion\n- [x] Dated [completed:: 2026-10-04T23:50:00+05:30]\n").unwrap();
        let today = summary(&store, NaiveDate::from_ymd_opt(2026, 10, 5).unwrap()).unwrap();
        assert_eq!(today.today.len(), 2);
        assert_eq!(today.overdue, 1);
        assert_eq!(today.completed_today.len(), 0);
        assert_eq!(today.completed_yesterday.len(), 1);
    }
    #[test]
    fn repeats_keep_month_end_anchor() {
        let task = Task {
            id: "a".into(),
            path: "a.md".into(),
            line: 0,
            source_line: "".into(),
            source_revision: String::new(),
            text: "Pay".into(),
            completed: true,
            scheduled: Some("2026-01-31".into()),
            due: None,
            priority: "normal".into(),
            repeat: Some("monthly".into()),
            anchor: Some("2026-01-31".into()),
            completed_at: None,
            links: vec![],
        };
        assert_eq!(
            next_occurrence(&task, NaiveDate::from_ymd_opt(2026, 2, 27).unwrap())
                .unwrap()
                .scheduled
                .as_deref(),
            Some("2026-02-28")
        );
        assert_eq!(
            next_occurrence(&task, NaiveDate::from_ymd_opt(2026, 3, 1).unwrap())
                .unwrap()
                .scheduled
                .as_deref(),
            Some("2026-03-31")
        );
    }
    #[test]
    fn vault_task_edits_reflections_and_ledger_preserve_markdown() {
        let dir = tempfile::tempdir().unwrap();
        let store = Store::test(dir.path().join("archive"));
        let vault = dir.path().join("vault");
        fs::create_dir(&vault).unwrap();
        let mut settings = store.read_settings().unwrap();
        settings.vault = Some(vault.to_string_lossy().into_owned());
        store.write_settings(&settings).unwrap();
        knowledge::create_note(
            &store,
            "Project.md",
            "# Project\n\n- [ ] Draft [[Brief]]\n\nKeep this paragraph.\n",
        )
        .unwrap();
        let original = list(&store).unwrap().pop().unwrap();
        let changes = TaskChanges {
            text: original.text.clone(),
            scheduled: Some("2026-10-05".into()),
            due: None,
            priority: "high".into(),
            repeat: None,
            completed: false,
        };
        update(&store, original.clone(), changes.clone()).unwrap();
        knowledge::create_note(&store, "Brief.md", "# Brief\n").unwrap();
        let days = calendar_range(
            &store,
            NaiveDate::from_ymd_opt(2026, 10, 5).unwrap(),
            NaiveDate::from_ymd_opt(2026, 10, 5).unwrap(),
        )
        .unwrap();
        assert_eq!(days[0].tasks.len(), 1);
        assert!(days[0].notes.contains(&"Project.md".to_string()));
        assert!(days[0].notes.contains(&"Brief.md".to_string()));
        assert!(knowledge::read_note(&store, "Project.md")
            .unwrap()
            .content
            .contains("Keep this paragraph."));
        assert!(update(&store, original, changes)
            .unwrap_err()
            .contains("changed outside"));
        let date = NaiveDate::from_ymd_opt(2026, 10, 5).unwrap();
        let review = Reflection {
            highlights: "Finished the outline [[Brief]]".into(),
            improve_tomorrow: "Start sooner".into(),
            source_revision: None,
        };
        save_reflection(
            &store,
            date,
            review.clone(),
            Reflection {
                highlights: String::new(),
                improve_tomorrow: String::new(),
                source_revision: None,
            },
        )
        .unwrap();
        knowledge::write_daily_note(&store, "2026-10-05").unwrap();
        create(
            &store,
            TaskChanges {
                text: "Review highlights".into(),
                scheduled: Some("2026-10-05".into()),
                due: None,
                priority: "normal".into(),
                repeat: None,
                completed: false,
            },
        )
        .unwrap();
        assert_eq!(
            reflection(&store, date).unwrap().highlights,
            review.highlights
        );
        let daily = knowledge::read_note(&store, "Daily/2026-10-05.md")
            .unwrap()
            .content;
        assert!(daily.contains("Start sooner"));
        assert!(daily.find("## Tasks").unwrap() < daily.find("Review highlights").unwrap());
        assert!(daily.find("Review highlights").unwrap() < daily.find("## Highlights").unwrap());
        assert_eq!(daily.matches("## Tasks").count(), 1);
    }
    #[test]
    fn completing_a_repeat_creates_future_work_and_counts_today() {
        let dir = tempfile::tempdir().unwrap();
        let store = Store::test(dir.path().join("archive"));
        let vault = dir.path().join("vault");
        fs::create_dir(&vault).unwrap();
        let mut settings = store.read_settings().unwrap();
        settings.vault = Some(vault.to_string_lossy().into_owned());
        store.write_settings(&settings).unwrap();
        let date = Local::now().date_naive();
        let changes = TaskChanges {
            text: "Review plan".into(),
            scheduled: Some(date.to_string()),
            due: None,
            priority: "normal".into(),
            repeat: Some("daily".into()),
            completed: false,
        };
        let task = create(&store, changes.clone()).unwrap();
        update(
            &store,
            task,
            TaskChanges {
                completed: true,
                ..changes
            },
        )
        .unwrap();
        let tasks = list(&store).unwrap();
        let next_date = (date + Duration::days(1)).to_string();
        assert_eq!(tasks.len(), 2);
        assert_eq!(tasks.iter().filter(|task| task.completed).count(), 1);
        assert!(tasks
            .iter()
            .any(|task| !task.completed && task.scheduled.as_deref() == Some(next_date.as_str())));
        assert_eq!(summary(&store, date).unwrap().completed_today.len(), 1);
    }
}
