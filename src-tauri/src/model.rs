use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct Bounds {
    pub x: i32,
    pub y: i32,
    pub width: u32,
    pub height: u32,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct CaptureRecord {
    pub schema_version: u32,
    pub id: String,
    pub captured_at: String,
    pub timezone: String,
    pub application: String,
    pub executable: String,
    pub window_title: String,
    pub capture_type: String,
    pub bounds: Bounds,
    pub mime: String,
    pub plaintext_sha256: String,
    pub annotation: String,
    pub linked_note: Option<String>,
    pub created_with: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct DerivedArtifact {
    pub schema_version: u32,
    pub capture_id: String,
    pub kind: String,
    pub extractor: String,
    pub extractor_version: String,
    pub created_at: String,
    pub text: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct CaptureDetail {
    pub record: CaptureRecord,
    pub screenshot_data_url: String,
    pub derivatives: Vec<DerivedArtifact>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct SearchHit {
    pub kind: String,
    pub id: String,
    pub title: String,
    pub subtitle: String,
    pub snippet: String,
    pub timestamp: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Note {
    pub path: String,
    pub title: String,
    pub content: String,
    pub modified_at: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Settings {
    pub paused: bool,
    pub capture_shortcut: String,
    #[serde(default = "default_region_shortcut")]
    pub region_shortcut: String,
    pub search_shortcut: String,
    pub vault: Option<String>,
    pub app_policies: std::collections::BTreeMap<String, String>,
}

fn default_region_shortcut() -> String {
    "Ctrl+Shift+R".into()
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            paused: false,
            capture_shortcut: "Ctrl+Shift+Space".into(),
            region_shortcut: default_region_shortcut(),
            search_shortcut: "Ctrl+Alt+Space".into(),
            vault: None,
            app_policies: Default::default(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::Settings;

    #[test]
    fn existing_settings_gain_region_shortcut() {
        let existing = r#"{"paused":false,"capture_shortcut":"Ctrl+Shift+Space","search_shortcut":"Ctrl+Alt+Space","vault":null,"app_policies":{}}"#;
        let settings: Settings = serde_json::from_str(existing).unwrap();
        assert_eq!(settings.region_shortcut, "Ctrl+Shift+R");
    }
}
