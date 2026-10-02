import { invoke } from "@tauri-apps/api/core";
import type {
  Bounds,
  CaptureDetail,
  CaptureOutcome,
  CaptureRecord,
  Note,
  SearchHit,
  Settings,
} from "./types";
export const api = {
  captureWindow: () => invoke<CaptureOutcome>("capture_window"),
  captureRegion: () => invoke<CaptureOutcome>("capture_region"),
  finishCapture: (allow: boolean, region?: Bounds) =>
    invoke<CaptureOutcome>("finish_capture", { allow, region: region ?? null }),
  listCaptures: () => invoke<CaptureRecord[]>("list_captures"),
  getCapture: (id: string) => invoke<CaptureDetail>("get_capture", { id }),
  annotate: (id: string, annotation: string) =>
    invoke<void>("annotate_capture", { id, annotation }),
  deleteCapture: (id: string) => invoke<void>("delete_capture", { id }),
  search: (query: string, scope: string) =>
    invoke<SearchHit[]>("search", { query, scope }),
  settings: () => invoke<Settings>("get_settings"),
  shortcutWarning: () => invoke<string | null>("shortcut_warning"),
  saveSettings: (settings: Settings) =>
    invoke<void>("save_settings", { settings }),
  listNotes: () => invoke<Note[]>("list_notes"),
  readNote: (path: string) => invoke<Note>("read_note", { path }),
  saveNote: (path: string, content: string) =>
    invoke<Note>("save_note", { path, content }),
  promote: (id: string, title: string) =>
    invoke<Note>("promote_capture", { id, title }),
  link: (id: string, path: string) =>
    invoke<void>("link_capture", { id, path }),
  ledger: (date: string) => invoke<string>("day_ledger", { date }),
  export: (destination: string) =>
    invoke<string>("export_archive", { destination }),
  hideOverlay: () => invoke<void>("hide_search_overlay"),
  openOverlayResult: (kind: string, id: string) =>
    invoke<void>("open_overlay_result", { kind, id }),
};
