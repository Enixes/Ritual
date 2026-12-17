// Only a fresh voice capture can execute a direct request. Opening a folder,
// reindexing notes, or running the language model never executes commands.
use super::*;
use chrono::{Datelike, Duration, Weekday};
use regex::Regex;
use std::sync::LazyLock;

#[derive(Serialize, Clone)]
pub(super) struct Draft {
    revision: String,
    text: String,
    scheduled: Option<NaiveDate>,
    due: Option<NaiveDate>,
}

#[derive(Deserialize)]
pub(crate) struct Origin {
    id: Uuid,
    revision: String,
}

fn task_id(id: Uuid) -> String {
    format!("voice-{id}")
}

fn transcript(note: &Note) -> &str {
    note.content
        .split("\n![Pointer clipping](Attachments/Ritual/")
        .next()
        .unwrap_or_default()
        .trim()
}

fn safe(text: &str) -> bool {
    !text.is_empty() && !text.contains("<!--") && !(text.contains("::") && text.contains('['))
}

impl Origin {
    pub(super) fn verify(
        &self,
        state: &Writing,
        root: &Path,
        task: &Task,
    ) -> Result<String, String> {
        let book = state.ledger.lock().map_err(err)?;
        let stale = "The voice note changed. Reopen it to check the latest wording.";
        let record = book
            .catalog
            .records
            .get(&self.id)
            .filter(|r| !r.removed && r.visits.values().any(|v| v.kind == "voice"))
            .ok_or(stale)?;
        let note = vault::read_note(root, &record.path)?;
        if digest(transcript(&note)) != self.revision {
            return Err(stale.into());
        }
        if !safe(&task.text) {
            return Err("Remove Markdown task annotations from the task description.".into());
        }
        Ok(task_id(self.id))
    }
}

const DAY: &str = concat!(
    r"(?:today|tonight|tomorrow|(?:the )?day after tomorrow|",
    r"(?:(?:this|next) )?(?:monday|tuesday|wednesday|thursday|friday|saturday|sunday)|",
    r"\d{4}-\d\d-\d\d)"
);
const WHEN: &str = concat!(
    r"(?: (?:morning|afternoon|evening|night))?",
    r"(?: at (?:noon|midnight|\d{1,2}(?::\d\d)?(?: ?[ap]\.?m\.?)?))?"
);
static COMMAND: LazyLock<Regex> = LazyLock::new(|| {
    let prefix = r"(?i)^(?:(?:hey )?ritual[,.:]? )?(?:please )?";
    let remind = format!(r"remind me(?: (?P<day>{DAY}))?(?P<time>{WHEN}) to");
    let add = r"(?:add|create|make) (?:a |the )?(?:task|to-do|todo)(?: to| for)?";
    Regex::new(&format!(
        r"{prefix}(?:{remind}|{add}|set a reminder to)[:,]? (?P<body>.+)$"
    ))
    .unwrap()
});
static END_DATE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(&format!(
        r"(?i) (?:((?:due )?by|due|on|for) )?({DAY})({WHEN})$"
    ))
    .unwrap()
});

fn resolve(text: &str, day: NaiveDate) -> Option<NaiveDate> {
    let phrase = text.to_ascii_lowercase();
    let days = match phrase.as_str() {
        "today" | "tonight" => 0,
        "tomorrow" => 1,
        "day after tomorrow" | "the day after tomorrow" => 2,
        _ => {
            if let Ok(date) = phrase.parse::<NaiveDate>() {
                return Some(date);
            }
            let name = phrase.split_whitespace().last()?;
            let weekday = name.parse::<Weekday>().ok()?;
            let delta = i64::from(weekday.num_days_from_monday())
                - i64::from(day.weekday().num_days_from_monday());
            if phrase.starts_with("next ") {
                delta + 7
            } else if phrase.starts_with("this ") {
                delta
            } else {
                delta.rem_euclid(7)
            }
        }
    };
    day.checked_add_signed(Duration::days(days))
}

fn command(text: &str, day: NaiveDate) -> Option<Draft> {
    if !safe(text) || text.contains(['\n', '\r']) {
        return None;
    }
    let words = text.split_whitespace().collect::<Vec<_>>().join(" ");
    let parts = COMMAND.captures(&words)?;
    let mut body = parts["body"].trim_end_matches(['.', '!', '?', '।']).trim();
    let mut scheduled = parts.name("day").and_then(|m| resolve(m.as_str(), day));
    let mut due = None;
    // Time-of-day stays in the description. Ritual tracks calendar days only.
    let mut time = parts.name("time").map_or("", |m| m.as_str().trim());
    if let Some(date) = END_DATE.captures(body) {
        let kind = date.get(1).map_or("", |m| m.as_str()).to_ascii_lowercase();
        let deadline = matches!(kind.as_str(), "due" | "by" | "due by");
        if let Some(value) = resolve(&date[2], day) {
            if deadline || scheduled.is_none() {
                let action = body[..date.get(0)?.start()].trim_end_matches([',', ' ']);
                if !action.is_empty() {
                    if deadline {
                        due = Some(value)
                    } else {
                        scheduled = Some(value)
                    }
                    body = action;
                    let suffix = date.get(3)?.as_str().trim();
                    if !suffix.is_empty() {
                        time = suffix;
                    }
                }
            }
        }
    }
    if body.is_empty() || matches!(body.to_ascii_lowercase().as_str(), "to" | "for" | "a task") {
        return None;
    }
    let mut chars = body.chars();
    let mut action = format!("{}{}", chars.next()?.to_uppercase(), chars.as_str());
    if !time.is_empty() {
        action.push_str(" · ");
        action.push_str(time);
    }
    Some(Draft {
        revision: digest(text),
        text: action,
        scheduled,
        due,
    })
}

// Older captures offer the same editable form, with or without Note insights.
pub(super) fn draft(note: &Note, day: NaiveDate) -> Option<Draft> {
    let text = transcript(note);
    if text.is_empty() {
        return None;
    }
    Some(command(text, day).unwrap_or_else(|| Draft {
        revision: digest(text),
        text: text.split_whitespace().collect::<Vec<_>>().join(" "),
        scheduled: None,
        due: None,
    }))
}

pub(in crate::mac) fn add_command(
    state: &Writing,
    root: &Path,
    note: &Note,
    day: NaiveDate,
) -> Result<bool, String> {
    let Some(request) = command(transcript(note), day) else {
        return Ok(false);
    };
    let id = state
        .ledger
        .lock()
        .map_err(err)?
        .paths
        .get(&note.path)
        .copied()
        .ok_or("The voice note is still being indexed.")?;
    let (mut date, mut task) = tasks::new_task(TaskChanges {
        text: request.text,
        scheduled: request.scheduled.map(|d| d.to_string()),
        due: request.due.map(|d| d.to_string()),
        priority: "normal".into(),
        repeat: None,
        completed: false,
    })?;
    if task.scheduled.is_none() {
        date = day.to_string();
        task.path = daily(day);
    }
    state.insert_task(root, &date, task, Some(task_id(id)))?;
    Ok(true)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_direct_spoken_requests_become_tasks() {
        let day = "2026-12-16".parse().unwrap();
        for phrase in [
            "I had a task to improve the animation.",
            "Maybe remind me to improve the animation.",
            "Don't remind me to order milk.",
            "She said remind me to call.",
            "An idea for a task tomorrow.",
            "Add a task.",
            "Remind me to...",
            "Remind me to",
            "Remind me to send [due:: 2030-01-01]",
            "Remind me to call.\n- [ ] Another task",
        ] {
            assert!(command(phrase, day).is_none(), "{phrase}");
        }
        for phrase in [
            "Remind me to improve the animation.",
            "Please add a task to improve the animation!",
            "Hey Ritual, create a task: improve the animation",
            "ADD TASK improve the animation.",
        ] {
            let parsed = command(phrase, day).unwrap();
            assert_eq!(parsed.text, "Improve the animation");
            assert_eq!((parsed.scheduled, parsed.due), (None, None));
        }
    }

    #[test]
    fn command_dates_use_the_recording_day_and_preserve_time_of_day() {
        let day: NaiveDate = "2026-12-31".parse().unwrap();
        let next = day.succ_opt().unwrap();
        let planned = command("Remind me tomorrow morning to call Mira.", day).unwrap();
        assert_eq!(planned.text, "Call Mira · morning");
        assert_eq!((planned.scheduled, planned.due), (Some(next), None));
        let due = command("Add a task to send the report by Friday.", day).unwrap();
        assert_eq!(due.text, "Send the report");
        assert_eq!((due.scheduled, due.due), (None, Some(next)));
        let timed = command("Remind me to call Mira tomorrow at 3 pm.", day).unwrap();
        assert_eq!(timed.scheduled, Some(next));
        assert_eq!(timed.text, "Call Mira · at 3 pm");
        let ambiguous = command("Remind me to call Mira next week.", day).unwrap();
        assert_eq!(ambiguous.scheduled, None);
        assert_eq!(ambiguous.text, "Call Mira next week");
    }

    #[test]
    fn manual_conversion_checks_the_saved_transcript_and_ignores_the_clipping() {
        let dir = tempfile::tempdir().unwrap();
        let state = Writing::open(dir.path().to_owned()).unwrap();
        let root = state.prefs.lock().unwrap().vault.clone();
        let text = "Try a different layout.\n\n![Pointer clipping](Attachments/Ritual/a.png)\n\n## Context\n\nRemind me to order milk.";
        let note = vault::create_note(&root, "Idea.md", text).unwrap();
        state.record(&root, &note, "voice");
        let day = now().date_naive();
        assert!(!add_command(&state, &root, &note, day).unwrap());
        let draft = draft(&note, day).unwrap();
        assert_eq!(draft.text, "Try a different layout.");
        let id = state.ledger.lock().unwrap().paths[&note.path];
        let origin = Origin {
            id,
            revision: draft.revision,
        };
        let (_, task) = tasks::new_task(TaskChanges {
            text: draft.text,
            scheduled: None,
            due: None,
            priority: "normal".into(),
            repeat: None,
            completed: false,
        })
        .unwrap();
        assert_eq!(origin.verify(&state, &root, &task).unwrap(), task_id(id));
        vault::save_note_checked(&root, &note.path, "New wording.", text).unwrap();
        assert!(origin.verify(&state, &root, &task).is_err());
    }
}
