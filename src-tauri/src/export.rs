use crate::{knowledge, store::Store};
use chrono::Utc;
use std::{
    fs,
    path::{Path, PathBuf},
};

pub fn export_archive(store: &Store, destination: &Path) -> Result<PathBuf, String> {
    if destination.exists() {
        return Err("Choose a new, empty export folder".into());
    }
    let parent = destination
        .parent()
        .ok_or("Invalid export folder")?
        .canonicalize()
        .map_err(|e| e.to_string())?;
    let target = parent.join(destination.file_name().ok_or("Invalid export folder")?);
    let archive_root = store.root.canonicalize().map_err(|e| e.to_string())?;
    if target.starts_with(&archive_root) {
        return Err("Export must be outside the encrypted archive".into());
    }
    let vault = store.read_settings()?.vault;
    if let Some(vault) = &vault {
        let vault_root = PathBuf::from(vault)
            .canonicalize()
            .map_err(|e| e.to_string())?;
        if target.starts_with(vault_root) {
            return Err("Export must be outside the Markdown vault".into());
        }
    }
    let notes = if vault.is_some() {
        knowledge::list_notes(store)?
    } else {
        Vec::new()
    };
    let records = store.list_records()?;
    fs::create_dir(&target).map_err(|e| e.to_string())?;
    let result = (|| {
        for folder in ["records", "media", "derivatives", "notes"] {
            fs::create_dir(target.join(folder)).map_err(|e| e.to_string())?;
        }
        for record in &records {
            fs::write(
                target.join("records").join(format!("{}.json", record.id)),
                serde_json::to_vec_pretty(record).map_err(|e| e.to_string())?,
            )
            .map_err(|e| e.to_string())?;
            fs::write(
                target.join("media").join(format!("{}.png", record.id)),
                store.read_media(&record.id)?,
            )
            .map_err(|e| e.to_string())?;
            for derivative in store.derivatives(&record.id)? {
                fs::write(
                    target
                        .join("derivatives")
                        .join(format!("{}-{}.json", record.id, derivative.kind)),
                    serde_json::to_vec_pretty(&derivative).map_err(|e| e.to_string())?,
                )
                .map_err(|e| e.to_string())?;
            }
        }
        for note in notes {
            let path = target.join("notes").join(&note.path);
            if let Some(parent) = path.parent() {
                fs::create_dir_all(parent).map_err(|e| e.to_string())?;
            }
            fs::write(path, note.content).map_err(|e| e.to_string())?;
        }
        let manifest = serde_json::json!({"format":"ritual-export","schema_version":1,"created_at":Utc::now().to_rfc3339(),"capture_count":records.len(),"encryption":"none; user-requested plaintext export"});
        fs::write(
            target.join("manifest.json"),
            serde_json::to_vec_pretty(&manifest).map_err(|e| e.to_string())?,
        )
        .map_err(|e| e.to_string())?;
        Ok::<(), String>(())
    })();
    if let Err(error) = result {
        let _ = fs::remove_dir_all(&target);
        return Err(error);
    }
    Ok(target)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{Bounds, CaptureRecord, DerivedArtifact};
    use sha2::{Digest, Sha256};
    #[test]
    fn export_is_portable_and_rejects_sensitive_destinations() {
        let dir = tempfile::tempdir().unwrap();
        let store = Store::test(dir.path().join("archive"));
        let vault = dir.path().join("vault");
        fs::create_dir(&vault).unwrap();
        let mut settings = store.read_settings().unwrap();
        settings.vault = Some(vault.to_string_lossy().into_owned());
        store.write_settings(&settings).unwrap();
        fs::write(vault.join("Idea.md"), "# An idea\n").unwrap();
        let png = b"portable-png";
        let record = CaptureRecord {
            schema_version: 1,
            id: "c1".into(),
            captured_at: "2026-10-02T10:00:00+05:30".into(),
            timezone: "+05:30".into(),
            application: "Editor".into(),
            executable: "editor.exe".into(),
            window_title: "Docs".into(),
            capture_type: "window".into(),
            bounds: Bounds {
                x: 0,
                y: 0,
                width: 1,
                height: 1,
            },
            mime: "image/png".into(),
            plaintext_sha256: format!("{:x}", Sha256::digest(png)),
            annotation: "Remember this".into(),
            linked_note: None,
            created_with: "0.1.0".into(),
        };
        store.commit_capture(&record, png, None).unwrap();
        store
            .write_derivative(&DerivedArtifact {
                schema_version: 1,
                capture_id: "c1".into(),
                kind: "ocr_text".into(),
                extractor: "test".into(),
                extractor_version: "1".into(),
                created_at: "2026-10-02T10:01:00Z".into(),
                text: "OCR result".into(),
            })
            .unwrap();
        assert!(export_archive(&store, &vault.join("export")).is_err());
        assert!(export_archive(&store, &store.root.join("export")).is_err());
        let exported = export_archive(&store, &dir.path().join("export")).unwrap();
        let manifest: serde_json::Value =
            serde_json::from_slice(&fs::read(exported.join("manifest.json")).unwrap()).unwrap();
        assert_eq!(manifest["capture_count"], 1);
        let exported_record: CaptureRecord =
            serde_json::from_slice(&fs::read(exported.join("records/c1.json")).unwrap()).unwrap();
        let media = fs::read(exported.join("media/c1.png")).unwrap();
        assert_eq!(
            exported_record.plaintext_sha256,
            format!("{:x}", Sha256::digest(&media))
        );
        assert_eq!(media, png);
        assert!(
            fs::read_to_string(exported.join("derivatives/c1-ocr_text.json"))
                .unwrap()
                .contains("OCR result")
        );
        assert_eq!(
            fs::read_to_string(exported.join("notes/Idea.md")).unwrap(),
            "# An idea\n"
        );
    }
}
