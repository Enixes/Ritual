use super::*;

fn note(path: &str, content: &str) -> Note {
    Note {
        path: path.into(),
        content: content.into(),
        title: String::new(),
        modified_at: String::new(),
    }
}

#[test]
fn inputs_keep_prose_and_original_line_numbers_only() {
    let day = "2026-12-16".parse().unwrap();
    let body = format!(
        "---\nreminder: ignore\n---\n```md\nCall Jane\n```\n\
         Buy stamps.\n~~~\nBook tickets\n~~~\n<!-- private -->\n\
         - [ ] Send mail\n  * [x] Pay bills\n+ [X] Read\n![diagram](x.png)\n\
         {START}\n## Completed\nCall Jack\n{END}\nWrite a letter."
    );
    let n = note("Plans.md", &body.replace('\n', "\r\n"));
    let inputs = sources(&n, Uuid::now_v7(), day, false);
    assert_eq!(inputs.len(), 1);
    assert_eq!(inputs[0].line, 6);
    assert_eq!(inputs[0].text, "Buy stamps.\nWrite a letter.");
}

#[test]
fn repeated_thoughts_and_writing_after_a_clipping_stay_visible() {
    let day = "2026-12-16".parse().unwrap();
    let thoughts = note(&daily(day), "10:30 — Check in\n16:30 — Check in");
    let entries = sources(&thoughts, Uuid::now_v7(), day, false);
    assert_eq!(entries.len(), 2);
    assert_ne!(entries[0].key, entries[1].key);
    let spoken = note("Diagram.md", "Look at this.\n\n![Pointer clipping](Attachments/Ritual/clip.png)\n\n## Context\n\nGenerated caption.\n\nI should send this to Ana.");
    let inputs = sources(&spoken, Uuid::now_v7(), day, true);
    assert_eq!(inputs[0].text, "Look at this.\nI should send this to Ana.");
}

#[test]
fn long_multilingual_input_splits_at_character_boundaries() {
    let day = "2026-12-16".parse().unwrap();
    let n = note("Notes.md", &"कल".repeat(1100));
    let chunks = sources(&n, Uuid::now_v7(), day, false);
    assert!(chunks.len() > 1);
    assert!(chunks
        .iter()
        .all(|s| !s.text.is_empty() && s.text.len() <= 3200));
    assert_eq!(
        chunks.iter().map(|s| s.text.as_str()).collect::<String>(),
        n.content
    );
}

#[test]
fn adding_a_reviewed_task_preserves_individual_thoughts_and_their_keys() {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path().canonicalize().unwrap();
    let at = DateTime::parse_from_rfc3339("2026-12-16T10:30:00+05:30").unwrap();
    let day = at.date_naive();
    let path = daily(day);
    let body = format!(
        "# {day}\n## Tasks\n- [ ] Existing\n## Thoughts\n\
         09:00 — Call Priya today\n09:15 — [Promoted](../Idea.md)\n\
         09:30 — Send the report tomorrow\n{START}\n## Notes\nLinked\n{END}\n"
    );
    let n = vault::create_note(&root, &path, &body).unwrap();
    let mut book = Index::default();
    book.open(&root).unwrap();
    book.observe(&n, at, "journal");
    let id = book.paths[&path];
    let before = sources(&n, id, day, false);
    assert_eq!(before.len(), 2);
    assert_eq!(before[0].text, "Call Priya today");
    assert_eq!(before[1].text, "Send the report tomorrow");
    assert_ne!(before[0].key, before[1].key);
    let mut review = Review {
        path: path.clone(),
        day,
        key: before[0].key.clone(),
        evidence: "Call Priya".into(),
        text: "Call Priya".into(),
    };
    let (date, mut task) = tasks::new_task(TaskChanges {
        text: "Phone Priya".into(),
        scheduled: Some(day.to_string()),
        due: None,
        priority: "normal".into(),
        repeat: None,
        completed: false,
    })
    .unwrap();
    task.id = review.verify(&book, &root, &task).unwrap();
    let updated = tasks::insert_task(&body, &date, &task);
    let saved = vault::save_note_checked(&root, &path, &updated, &body).unwrap();
    let after = sources(&saved, id, day, false);
    assert_eq!(after.len(), before.len());
    for (old, new) in before.iter().zip(after) {
        assert_eq!(old.key, new.key);
        assert_eq!(old.line + 1, new.line);
    }
    let retry_id = review.verify(&book, &root, &task).unwrap();
    assert_eq!(retry_id, task.id);
    assert_eq!(
        tasks::parse_note(&saved)
            .iter()
            .filter(|t| t.id == retry_id)
            .count(),
        1
    );
    let mut annotated = task.clone();
    annotated.text.push_str(" [due:: 2027-01-01]");
    assert!(review.verify(&book, &root, &annotated).is_err());

    // Evidence in a different thought does not qualify. Re-read the file even
    // when the ledger has not yet noticed an external edit to the same quote.
    review.evidence = before[1].text.clone();
    assert!(review.verify(&book, &root, &task).is_err());
    review.evidence = "Call Priya".into();
    let changed = updated.replace("Call Priya today", "Call Priya next week");
    vault::save_note(&root, &path, &changed).unwrap();
    assert!(review.verify(&book, &root, &task).is_err());
}

#[test]
fn recent_sources_keep_local_capture_days_and_skip_generated_voice_context() {
    let temp = tempfile::tempdir().unwrap();
    let writing = Writing::open(temp.path().to_owned()).unwrap();
    let root = writing.prefs.lock().unwrap().vault.clone();
    let yesterday = DateTime::parse_from_rfc3339("2026-12-31T23:58:00-08:00").unwrap();
    let today = yesterday + chrono::Duration::minutes(5);
    let import = "---\ncreated: 2027-01-01\n---\nUnvisited";
    vault::create_note(&root, "Import.md", import).unwrap();
    writing.scan(&root, None).unwrap();
    {
        let mut book = writing.ledger.lock().unwrap();
        let old = vault::create_note(&root, "Old.md", "Earlier").unwrap();
        book.observe(&old, yesterday - chrono::Duration::days(1), "created");
        let typed = vault::create_note(&root, "Plan.md", "Old plan").unwrap();
        book.observe(&typed, yesterday, "quick");
        let typed = vault::save_note(&root, "Plan.md", "New plan").unwrap();
        book.observe(&typed, today, "edited");
        let voice = vault::create_note(&root, "Spoken.md", "Tomorrow morning").unwrap();
        book.observe(&voice, yesterday, "voice");
        let caption = "Tomorrow morning\n\n![Pointer clipping](Attachments/Ritual/clip.png)\n\n\
                       ## Context\n\nCall someone.";
        let enriched = vault::save_note(&root, "Spoken.md", caption).unwrap();
        book.observe(&enriched, today, "context");
    }
    writing.scan(&root, None).unwrap();
    let inputs = writing
        .ledger
        .lock()
        .unwrap()
        .insight_sources(today.date_naive());
    assert_eq!(inputs.len(), 2);
    assert_eq!(inputs[0].day, today.date_naive());
    assert_eq!(inputs[0].text, "New plan");
    assert!(!inputs[0].voice);
    assert_eq!(inputs[1].day, yesterday.date_naive());
    assert_eq!(inputs[1].text, "Tomorrow morning");
    assert!(inputs[1].voice);
}
