export type Bounds = { x: number; y: number; width: number; height: number };
export type CaptureRecord = {
  schema_version: number;
  id: string;
  captured_at: string;
  timezone: string;
  application: string;
  executable: string;
  window_title: string;
  capture_type: string;
  bounds: Bounds;
  mime: string;
  plaintext_sha256: string;
  annotation: string;
  linked_note: string | null;
  created_with: string;
};
export type DerivedArtifact = {
  schema_version: number;
  capture_id: string;
  kind: string;
  extractor: string;
  extractor_version: string;
  created_at: string;
  text: string;
};
export type CaptureDetail = {
  record: CaptureRecord;
  screenshot_data_url: string;
  derivatives: DerivedArtifact[];
};
export type SearchHit = {
  kind: string;
  id: string;
  title: string;
  subtitle: string;
  snippet: string;
  timestamp: string;
};
export type Note = {
  path: string;
  title: string;
  content: string;
  modified_at: string;
};
export type Settings = {
  paused: boolean;
  capture_shortcut: string;
  region_shortcut: string;
  search_shortcut: string;
  vault: string | null;
  app_policies: Record<string, string>;
};
export type ArchiveStatus = {
  locked: boolean;
  needs_setup: boolean;
};
export type CaptureOutcome = {
  status: string;
  id: string | null;
  preview: string | null;
  application: string | null;
  window_title: string | null;
};
