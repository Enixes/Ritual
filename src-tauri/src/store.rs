use crate::{
    crypto::Crypto,
    model::{CaptureRecord, DerivedArtifact, Settings},
};
use serde::{de::DeserializeOwned, Deserialize, Serialize};
use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    path::{Path, PathBuf},
};

#[derive(Serialize, Deserialize)]
struct SearchIndex {
    schema_version: u32,
    all_ids: Vec<String>,
    postings: BTreeMap<String, Vec<String>>,
}

fn search_terms(text: &str) -> Vec<String> {
    text.split(|c: char| !c.is_alphanumeric() && c != '_')
        .filter(|s| !s.is_empty())
        .map(str::to_lowercase)
        .collect()
}

pub struct Store {
    pub root: PathBuf,
    crypto: Option<Crypto>,
    _lock: fs::File,
}

impl Drop for Store {
    fn drop(&mut self) {
        let _ = self._lock.unlock();
    }
}

impl Store {
    pub fn open(root: PathBuf) -> Result<Self, String> {
        fs::create_dir_all(&root).map_err(|e| e.to_string())?;
        #[cfg(target_os = "linux")]
        {
            use std::os::unix::fs::PermissionsExt;
            fs::set_permissions(&root, fs::Permissions::from_mode(0o700))
                .map_err(|e| e.to_string())?;
        }
        let lock = acquire_lock(&root)?;
        for folder in ["records", "media", "derivatives"] {
            fs::create_dir_all(root.join(folder)).map_err(|e| e.to_string())?;
        }
        #[cfg(windows)]
        let crypto = Some(Crypto::load_or_create(&root)?);
        #[cfg(target_os = "linux")]
        let crypto = None;
        #[cfg(not(any(windows, target_os = "linux")))]
        return Err("Ritual archive is not available on this platform yet".into());
        let store = Self {
            crypto,
            root,
            _lock: lock,
        };
        if store.crypto.is_some() {
            store.recover()?;
        }
        Ok(store)
    }

    pub fn is_locked(&self) -> bool {
        self.crypto.is_none()
    }

    #[cfg(target_os = "linux")]
    pub fn needs_setup(&self) -> bool {
        !self.root.join("archive.key.argon2").exists()
    }

    #[cfg(target_os = "linux")]
    pub fn unlock(&mut self, passphrase: &str, confirmation: Option<&str>) -> Result<(), String> {
        if !self.is_locked() {
            return Ok(());
        }
        if self.needs_setup() {
            let mut has_data = ["settings.enc", "search.enc", "archive.key.dpapi"]
                .iter()
                .any(|name| self.root.join(name).exists());
            for folder in ["records", "media", "derivatives"] {
                for entry in fs::read_dir(self.root.join(folder)).map_err(|e| e.to_string())? {
                    let path = entry.map_err(|e| e.to_string())?.path();
                    has_data |= path.extension().and_then(|x| x.to_str()) == Some("enc");
                }
            }
            if has_data {
                return Err(
                    "Existing archive data has no Linux key; refusing to replace it".into(),
                );
            }
        }
        self.crypto = Some(Crypto::unlock_linux(&self.root, passphrase, confirmation)?);
        if let Err(error) = self.recover() {
            self.crypto = None;
            return Err(error);
        }
        Ok(())
    }
    #[cfg(test)]
    pub fn test(root: PathBuf) -> Self {
        fs::create_dir_all(&root).unwrap();
        let lock = acquire_lock(&root).unwrap();
        for folder in ["records", "media", "derivatives"] {
            fs::create_dir_all(root.join(folder)).unwrap();
        }
        Self {
            root,
            crypto: Some(Crypto::from_key([7; 32])),
            _lock: lock,
        }
    }
    fn encrypted_write(&self, path: &Path, bytes: &[u8]) -> Result<(), String> {
        let aad = path
            .strip_prefix(&self.root)
            .map_err(|e| e.to_string())?
            .to_string_lossy();
        let ciphertext = self
            .crypto
            .as_ref()
            .ok_or("Archive locked")?
            .seal(bytes, aad.as_bytes())?;
        let temp = path.with_extension("tmp");
        fs::write(&temp, ciphertext).map_err(|e| e.to_string())?;
        fs::rename(temp, path).map_err(|e| e.to_string())
    }
    fn encrypted_read(&self, path: &Path) -> Result<Vec<u8>, String> {
        let aad = path
            .strip_prefix(&self.root)
            .map_err(|e| e.to_string())?
            .to_string_lossy();
        self.crypto
            .as_ref()
            .ok_or("Archive locked")?
            .open(&fs::read(path).map_err(|e| e.to_string())?, aad.as_bytes())
    }
    fn write_json<T: Serialize>(&self, path: &Path, value: &T) -> Result<(), String> {
        self.encrypted_write(path, &serde_json::to_vec(value).map_err(|e| e.to_string())?)
    }
    fn read_json<T: DeserializeOwned>(&self, path: &Path) -> Result<T, String> {
        serde_json::from_slice(&self.encrypted_read(path)?).map_err(|e| e.to_string())
    }
    fn write_indexed_json<T: Serialize>(&self, path: &Path, value: &T) -> Result<(), String> {
        let previous = if path.exists() {
            Some(fs::read(path).map_err(|e| e.to_string())?)
        } else {
            None
        };
        let result = self
            .write_json(path, value)
            .and_then(|_| self.rebuild_index());
        if let Err(error) = result {
            let temp = path.with_extension("tmp");
            let restore = match previous {
                Some(ciphertext) => {
                    fs::write(&temp, ciphertext).and_then(|_| fs::rename(&temp, path))
                }
                None => match fs::remove_file(path) {
                    Ok(()) => Ok(()),
                    Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
                    Err(e) => Err(e),
                },
            };
            if temp.exists() {
                let _ = fs::remove_file(temp);
            }
            return match restore {
                Ok(()) => Err(error),
                Err(restore_error) => Err(format!(
                    "{error}; could not restore indexed file: {restore_error}"
                )),
            };
        }
        Ok(())
    }
    fn record_path(&self, id: &str) -> Result<PathBuf, String> {
        Ok(self
            .root
            .join("records")
            .join(format!("{}.enc", safe_id(id)?)))
    }
    fn media_path(&self, id: &str) -> Result<PathBuf, String> {
        Ok(self
            .root
            .join("media")
            .join(format!("{}.enc", safe_id(id)?)))
    }
    fn derivative_path(&self, id: &str, kind: &str) -> Result<PathBuf, String> {
        Ok(self
            .root
            .join("derivatives")
            .join(format!("{}-{}.enc", safe_id(id)?, safe_id(kind)?)))
    }
    pub fn commit_capture(
        &self,
        record: &CaptureRecord,
        image: &[u8],
        uia: Option<&str>,
    ) -> Result<(), String> {
        let media = self.media_path(&record.id)?;
        let metadata = self.record_path(&record.id)?;
        let uia_path = self.derivative_path(&record.id, "uia_text")?;
        if [media.as_path(), metadata.as_path(), uia_path.as_path()]
            .iter()
            .any(|path| path.exists())
        {
            return Err("Capture identifier already exists".into());
        }
        let result = (|| {
            self.encrypted_write(&media, image)?;
            self.write_json(&metadata, record)?;
            if let Some(text) = uia.filter(|s| !s.is_empty()) {
                self.write_json(
                    &uia_path,
                    &DerivedArtifact {
                        schema_version: 1,
                        capture_id: record.id.clone(),
                        kind: "uia_text".into(),
                        extractor: if cfg!(target_os = "linux") {
                            "Linux AT-SPI"
                        } else {
                            "Windows UI Automation"
                        }
                        .into(),
                        extractor_version: "1".into(),
                        created_at: chrono::Utc::now().to_rfc3339(),
                        text: text.into(),
                    },
                )?;
            }
            self.rebuild_index()
        })();
        if let Err(error) = result {
            let mut cleanup_errors = Vec::new();
            let index_temp = self.root.join("search.tmp");
            if index_temp.is_file() {
                if let Err(cleanup_error) = fs::remove_file(index_temp) {
                    cleanup_errors.push(cleanup_error.to_string());
                }
            }
            for path in [&uia_path, &metadata, &media] {
                for candidate in [path.clone(), path.with_extension("tmp")] {
                    if candidate.exists() {
                        if let Err(cleanup_error) = fs::remove_file(&candidate) {
                            cleanup_errors.push(cleanup_error.to_string());
                        }
                    }
                }
            }
            return if cleanup_errors.is_empty() {
                Err(error)
            } else {
                Err(format!(
                    "{error}; could not roll back capture: {}",
                    cleanup_errors.join("; ")
                ))
            };
        }
        Ok(())
    }
    pub fn write_derivative(&self, derivative: &DerivedArtifact) -> Result<(), String> {
        if !self.record_path(&derivative.capture_id)?.exists() {
            return Err("Capture not found".into());
        }
        self.write_indexed_json(
            &self.derivative_path(&derivative.capture_id, &derivative.kind)?,
            derivative,
        )
    }
    pub fn read_record(&self, id: &str) -> Result<CaptureRecord, String> {
        self.read_json(&self.record_path(id)?)
    }
    pub fn read_media(&self, id: &str) -> Result<Vec<u8>, String> {
        self.encrypted_read(&self.media_path(id)?)
    }
    pub fn list_records(&self) -> Result<Vec<CaptureRecord>, String> {
        if self.is_locked() {
            return Err("Archive locked".into());
        }
        let mut result: Vec<CaptureRecord> = Vec::new();
        for entry in fs::read_dir(self.root.join("records")).map_err(|e| e.to_string())? {
            let path = entry.map_err(|e| e.to_string())?.path();
            if path.extension().and_then(|x| x.to_str()) == Some("enc") {
                result.push(self.read_json(&path)?);
            }
        }
        result.sort_by(|a, b| b.captured_at.cmp(&a.captured_at).then(a.id.cmp(&b.id)));
        Ok(result)
    }
    pub fn derivatives(&self, id: &str) -> Result<Vec<DerivedArtifact>, String> {
        let mut result = Vec::new();
        for kind in ["uia_text", "ocr_text"] {
            let path = self.derivative_path(id, kind)?;
            if path.exists() {
                result.push(self.read_json(&path)?);
            }
        }
        Ok(result)
    }
    pub fn update_record(&self, record: &CaptureRecord) -> Result<(), String> {
        if !self.record_path(&record.id)?.exists() {
            return Err("Capture not found".into());
        }
        self.write_indexed_json(&self.record_path(&record.id)?, record)
    }
    pub fn delete_capture(&self, id: &str) -> Result<(), String> {
        let paths = [
            self.record_path(id)?,
            self.media_path(id)?,
            self.derivative_path(id, "uia_text")?,
            self.derivative_path(id, "ocr_text")?,
        ];
        // Remove the old index first so an interrupted deletion cannot retain searchable text.
        let index = self.root.join("search.enc");
        if index.exists() {
            fs::remove_file(index).map_err(|e| e.to_string())?;
        }
        let index_temp = self.root.join("search.tmp");
        if index_temp.is_file() {
            fs::remove_file(index_temp).map_err(|e| e.to_string())?;
        }
        for path in paths {
            if path.exists() {
                fs::remove_file(path).map_err(|e| e.to_string())?;
            }
        }
        self.rebuild_index()
    }
    fn recover(&self) -> Result<(), String> {
        // Interrupted atomic writes contain ciphertext only. Remove them and orphaned blobs.
        let index_temp = self.root.join("search.tmp");
        if index_temp.is_file() {
            fs::remove_file(index_temp).map_err(|e| e.to_string())?;
        }
        for folder in ["records", "media", "derivatives"] {
            for entry in fs::read_dir(self.root.join(folder)).map_err(|e| e.to_string())? {
                let path = entry.map_err(|e| e.to_string())?.path();
                if path.extension().and_then(|x| x.to_str()) == Some("tmp") {
                    fs::remove_file(path).map_err(|e| e.to_string())?;
                }
            }
        }
        for entry in fs::read_dir(self.root.join("media")).map_err(|e| e.to_string())? {
            let path = entry.map_err(|e| e.to_string())?.path();
            if path.extension().and_then(|x| x.to_str()) != Some("enc") {
                continue;
            }
            let id = path
                .file_stem()
                .and_then(|x| x.to_str())
                .ok_or("Invalid media path")?;
            if !self.record_path(id)?.exists() {
                fs::remove_file(path).map_err(|e| e.to_string())?;
            }
        }
        for entry in fs::read_dir(self.root.join("derivatives")).map_err(|e| e.to_string())? {
            let path = entry.map_err(|e| e.to_string())?.path();
            if path.extension().and_then(|x| x.to_str()) != Some("enc") {
                continue;
            }
            let stem = path
                .file_stem()
                .and_then(|x| x.to_str())
                .ok_or("Invalid derivative path")?;
            let id = stem
                .strip_suffix("-uia_text")
                .or_else(|| stem.strip_suffix("-ocr_text"))
                .ok_or("Unknown derivative kind")?;
            if !self.record_path(id)?.exists() {
                fs::remove_file(path).map_err(|e| e.to_string())?;
            }
        }
        self.rebuild_index()
    }
    pub fn rebuild_index(&self) -> Result<(), String> {
        let mut all_ids = Vec::new();
        let mut postings: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
        for record in self.list_records()? {
            let mut text = format!(
                "{} {} {} {}",
                record.application, record.window_title, record.executable, record.annotation
            );
            for d in self.derivatives(&record.id)? {
                text.push(' ');
                text.push_str(&d.text);
            }
            for term in search_terms(&text) {
                postings.entry(term).or_default().insert(record.id.clone());
            }
            all_ids.push(record.id);
        }
        let index = SearchIndex {
            schema_version: 1,
            all_ids,
            postings: postings
                .into_iter()
                .map(|(term, ids)| (term, ids.into_iter().collect()))
                .collect(),
        };
        self.write_json(&self.root.join("search.enc"), &index)
    }
    pub fn search_ids(&self, query: &str) -> Result<Vec<String>, String> {
        let index = self.root.join("search.enc");
        if !index.exists() {
            self.rebuild_index()?;
        }
        let index: SearchIndex = self.read_json(&index)?;
        if index.schema_version != 1 {
            return Err("Unsupported search index version".into());
        }
        let terms = search_terms(query);
        if terms.is_empty() {
            return Ok(index.all_ids);
        }
        let mut matches: Option<BTreeSet<String>> = None;
        for term in terms {
            let matching_ids: BTreeSet<String> = index
                .postings
                .range(term.clone()..)
                .take_while(|(word, _)| word.starts_with(&term))
                .flat_map(|(_, ids)| ids.iter().cloned())
                .collect();
            matches = Some(match matches {
                Some(previous) => previous.intersection(&matching_ids).cloned().collect(),
                None => matching_ids,
            });
            if matches.as_ref().is_some_and(BTreeSet::is_empty) {
                return Ok(Vec::new());
            }
        }
        let matches = matches.unwrap_or_default();
        Ok(index
            .all_ids
            .into_iter()
            .filter(|id| matches.contains(id))
            .collect())
    }
    pub fn read_settings(&self) -> Result<Settings, String> {
        if self.is_locked() {
            return Err("Archive locked".into());
        }
        let path = self.root.join("settings.enc");
        if path.exists() {
            self.read_json(&path)
        } else {
            Ok(Settings::default())
        }
    }
    pub fn write_settings(&self, settings: &Settings) -> Result<(), String> {
        self.write_json(&self.root.join("settings.enc"), settings)
    }
}

fn acquire_lock(root: &Path) -> Result<fs::File, String> {
    let file = fs::OpenOptions::new()
        .create(true)
        .write(true)
        .truncate(false)
        .open(root.join("archive.lock"))
        .map_err(|e| e.to_string())?;
    file.try_lock().map_err(|error| {
        format!("Ritual archive is already open; use the app in the system tray ({error})")
    })?;
    Ok(file)
}

pub fn safe_id(id: &str) -> Result<&str, String> {
    if id.is_empty()
        || !id
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
    {
        Err("Invalid identifier".into())
    } else {
        Ok(id)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::Bounds;
    fn test_record(id: &str) -> CaptureRecord {
        CaptureRecord {
            schema_version: 1,
            id: id.into(),
            captured_at: "2026-10-02T10:00:00Z".into(),
            timezone: "+05:30".into(),
            application: "Editor".into(),
            executable: "editor.exe".into(),
            window_title: "Secret page".into(),
            capture_type: "window".into(),
            bounds: Bounds {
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
        }
    }
    #[cfg(target_os = "linux")]
    #[test]
    fn linux_archive_requires_unlock_after_restart() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().join("archive");
        let mut store = Store::open(root.clone()).unwrap();
        assert!(store.is_locked());
        assert!(store.needs_setup());
        assert!(store.read_settings().is_err());
        assert!(store
            .unlock("a strong archive passphrase", Some("mismatch"))
            .is_err());
        assert!(!root.join("archive.key.argon2").exists());
        store
            .unlock(
                "a strong archive passphrase",
                Some("a strong archive passphrase"),
            )
            .unwrap();
        store
            .commit_capture(&test_record("c1"), b"image", None)
            .unwrap();
        drop(store);
        let mut reopened = Store::open(root).unwrap();
        assert!(reopened.is_locked());
        assert!(!reopened.needs_setup());
        assert!(reopened.unlock("wrong passphrase", None).is_err());
        assert!(reopened.read_record("c1").is_err());
        reopened
            .unlock("a strong archive passphrase", None)
            .unwrap();
        assert_eq!(reopened.read_media("c1").unwrap(), b"image");
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn linux_refuses_new_key_for_existing_unkeyed_data() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().join("archive");
        let mut store = Store::open(root.clone()).unwrap();
        fs::write(root.join("records/old.enc"), b"existing ciphertext").unwrap();
        assert!(store
            .unlock(
                "a strong archive passphrase",
                Some("a strong archive passphrase")
            )
            .is_err());
        assert!(!root.join("archive.key.argon2").exists());
    }
    #[test]
    fn archive_rejects_a_second_writer() {
        let dir = tempfile::tempdir().unwrap();
        let first = Store::test(dir.path().join("archive"));
        assert!(acquire_lock(&first.root).is_err());
        let root = first.root.clone();
        drop(first);
        let reopened = acquire_lock(&root);
        assert!(reopened.is_ok(), "{reopened:?}");
    }
    #[test]
    fn encrypted_capture_search_and_delete() {
        let dir = tempfile::tempdir().unwrap();
        let store = Store::test(dir.path().to_path_buf());
        let record = test_record("c1");
        store
            .commit_capture(&record, b"fakepng", Some("Chronicle error"))
            .unwrap();
        store
            .write_derivative(&DerivedArtifact {
                schema_version: 1,
                capture_id: "c1".into(),
                kind: "ocr_text".into(),
                extractor: "test".into(),
                extractor_version: "1".into(),
                created_at: "2026-10-02T10:01:00Z".into(),
                text: "OCRonlyphrase".into(),
            })
            .unwrap();
        assert_eq!(store.search_ids("chronicle").unwrap(), vec!["c1"]);
        assert_eq!(store.search_ids("chronic err").unwrap(), vec!["c1"]);
        assert!(store.search_ids("chronix").unwrap().is_empty());
        assert_eq!(store.search_ids("OCRonlyphrase").unwrap(), vec!["c1"]);
        assert_eq!(store.read_media("c1").unwrap(), b"fakepng");
        for path in [
            "records/c1.enc",
            "media/c1.enc",
            "search.enc",
            "derivatives/c1-uia_text.enc",
        ] {
            let bytes = fs::read(dir.path().join(path)).unwrap();
            assert!(!bytes.windows(9).any(|w| w == b"Chronicle"));
            assert!(!bytes.windows(9).any(|w| w == b"chronicle"));
            assert!(!bytes.windows(6).any(|w| w == b"Secret"));
            assert!(!bytes.windows(7).any(|w| w == b"fakepng"));
        }
        store.delete_capture("c1").unwrap();
        assert!(store.search_ids("chronicle").unwrap().is_empty());
        assert!(store.search_ids("OCRonlyphrase").unwrap().is_empty());
        assert!(store.list_records().unwrap().is_empty());
        assert!(!dir.path().join("media/c1.enc").exists());
        assert!(store
            .write_derivative(&DerivedArtifact {
                schema_version: 1,
                capture_id: "c1".into(),
                kind: "ocr_text".into(),
                extractor: "test".into(),
                extractor_version: "1".into(),
                created_at: "2026-10-02T10:02:00Z".into(),
                text: "late OCR".into(),
            })
            .is_err());
        assert!(!dir.path().join("derivatives/c1-ocr_text.enc").exists());
    }

    #[test]
    fn failed_index_write_rolls_back_new_capture() {
        let dir = tempfile::tempdir().unwrap();
        let store = Store::test(dir.path().to_path_buf());
        store
            .commit_capture(&test_record("c1"), b"first", Some("original"))
            .unwrap();
        fs::create_dir(store.root.join("search.tmp")).unwrap();
        assert!(store
            .commit_capture(&test_record("c2"), b"second", Some("new term"))
            .is_err());
        for path in [
            "records/c2.enc",
            "media/c2.enc",
            "derivatives/c2-uia_text.enc",
            "records/c2.tmp",
            "media/c2.tmp",
            "derivatives/c2-uia_text.tmp",
        ] {
            assert!(
                !store.root.join(path).exists(),
                "{path} was not rolled back"
            );
        }
        assert_eq!(store.search_ids("original").unwrap(), vec!["c1"]);
        assert_eq!(store.read_media("c1").unwrap(), b"first");
        assert!(store.search_ids("new").unwrap().is_empty());
        fs::remove_dir(store.root.join("search.tmp")).unwrap();
        store
            .commit_capture(&test_record("c2"), b"second", Some("new term"))
            .unwrap();
        assert_eq!(store.search_ids("new").unwrap(), vec!["c2"]);
        assert!(store
            .commit_capture(&test_record("c1"), b"replacement", None)
            .is_err());
        assert_eq!(store.read_media("c1").unwrap(), b"first");
    }

    #[test]
    fn failed_index_write_restores_annotation_and_derivative() {
        let dir = tempfile::tempdir().unwrap();
        let store = Store::test(dir.path().to_path_buf());
        let record = test_record("c1");
        store.commit_capture(&record, b"image", None).unwrap();
        let artifact = DerivedArtifact {
            schema_version: 1,
            capture_id: "c1".into(),
            kind: "ocr_text".into(),
            extractor: "test".into(),
            extractor_version: "1".into(),
            created_at: "2026-10-02T10:01:00Z".into(),
            text: "ocrphrase".into(),
        };
        fs::create_dir(store.root.join("search.tmp")).unwrap();
        assert!(store.write_derivative(&artifact).is_err());
        assert!(!store.root.join("derivatives/c1-ocr_text.enc").exists());
        let mut annotated = record.clone();
        annotated.annotation = "annotationphrase".into();
        assert!(store.update_record(&annotated).is_err());
        assert!(store.read_record("c1").unwrap().annotation.is_empty());
        assert!(store.search_ids("ocrphrase").unwrap().is_empty());
        assert!(store.search_ids("annotationphrase").unwrap().is_empty());
        fs::remove_dir(store.root.join("search.tmp")).unwrap();
        store.write_derivative(&artifact).unwrap();
        store.update_record(&annotated).unwrap();
        assert_eq!(store.search_ids("ocrphrase").unwrap(), vec!["c1"]);
        assert_eq!(store.search_ids("annotationphrase").unwrap(), vec!["c1"]);
    }

    #[test]
    fn failed_index_rebuild_after_deletion_cannot_leave_stale_index() {
        let dir = tempfile::tempdir().unwrap();
        let store = Store::test(dir.path().to_path_buf());
        store
            .commit_capture(&test_record("c1"), b"image", Some("deletedphrase"))
            .unwrap();
        fs::create_dir(store.root.join("search.tmp")).unwrap();
        assert!(store.delete_capture("c1").is_err());
        assert!(!store.root.join("search.enc").exists());
        assert!(!store.root.join("records/c1.enc").exists());
        assert!(!store.root.join("media/c1.enc").exists());
        assert!(!store.root.join("derivatives/c1-uia_text.enc").exists());
        fs::remove_dir(store.root.join("search.tmp")).unwrap();
        assert!(store.search_ids("deletedphrase").unwrap().is_empty());
    }

    #[test]
    fn recovery_purges_orphans_and_rebuilds_index() {
        let dir = tempfile::tempdir().unwrap();
        let store = Store::test(dir.path().to_path_buf());
        fs::write(store.root.join("media/orphan.enc"), b"encrypted orphan").unwrap();
        fs::write(
            store.root.join("derivatives/orphan-ocr_text.enc"),
            b"encrypted orphan",
        )
        .unwrap();
        fs::write(store.root.join("records/interrupted.tmp"), b"ciphertext").unwrap();
        fs::write(store.root.join("search.tmp"), b"encrypted index temp").unwrap();
        store.recover().unwrap();
        assert!(!store.root.join("media/orphan.enc").exists());
        assert!(!store.root.join("derivatives/orphan-ocr_text.enc").exists());
        assert!(!store.root.join("records/interrupted.tmp").exists());
        assert!(!store.root.join("search.tmp").exists());
        assert!(fs::read(store.root.join("search.enc"))
            .unwrap()
            .starts_with(b"RITUAL01"));
    }
}
