import { invoke } from "@tauri-apps/api/core";
import type {
  ArchiveStatus,
  Bounds,
  CaptureDetail,
  CaptureOutcome,
  CaptureRecord,
  Note,
  Task,
  TaskChanges,
  DaySummary,
  CalendarDay,
  Reflection,
  ShortcutStatus,
  SearchHit,
  Settings,
} from "./types";
export const api = {
  archiveStatus: () => invoke<ArchiveStatus>("archive_status"),
  unlockArchive: (passphrase: string, confirmation?: string) =>
    invoke<void>("unlock_archive", {
      passphrase,
      confirmation: confirmation ?? null,
    }),
  captureWindow: () => invoke<CaptureOutcome>("capture_window"),
  captureRegion: () => invoke<CaptureOutcome>("capture_region"),
  ocrStatus: () => invoke<string>("ocr_status"),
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
  shortcutStatus: () => invoke<ShortcutStatus[]>("shortcut_status"),
  rebindShortcuts: () => invoke<void>("rebind_shortcuts"),
  saveSettings: (settings: Settings) =>
    invoke<void>("save_settings", { settings }),
  listNotes: () => invoke<Note[]>("list_notes"),
  listTasks: () => invoke<Task[]>("list_tasks"),
  createTask: (changes: TaskChanges) =>
    invoke<Task>("create_task", { changes }),
  updateTask: (original: Task, changes: TaskChanges) =>
    invoke<Task>("update_task", { original, changes }),
  daySummary: (date: string) => invoke<DaySummary>("day_summary", { date }),
  calendarRange: (start: string, end: string) =>
    invoke<CalendarDay[]>("calendar_range", { start, end }),
  saveDailyReflection: (
    date: string,
    value: Reflection,
    expected: Reflection,
  ) => invoke<Reflection>("save_daily_reflection", { date, value, expected }),
  readNote: (path: string) => invoke<Note>("read_note", { path }),
  saveNote: (path: string, content: string, expectedContent: string) =>
    invoke<Note>("save_note", { path, content, expectedContent }),
  createNote: (path: string, content: string) =>
    invoke<Note>("create_note", { path, content }),
  promote: (id: string, title: string) =>
    invoke<Note>("promote_capture", { id, title }),
  link: (id: string, path: string) =>
    invoke<void>("link_capture", { id, path }),
  ledger: (date: string) => invoke<string>("day_ledger", { date }),
  export: (destination: string) =>
    invoke<string>("export_archive", { destination }),
  hideOverlay: () => invoke<void>("hide_search_overlay"),
  latestToast: () => invoke<CaptureOutcome | null>("latest_capture_toast"),
  hideToast: (id?: string) =>
    invoke<void>("hide_capture_toast", { id: id ?? null }),
  openToastCapture: (id: string, annotate: boolean) =>
    invoke<void>("open_capture_from_toast", { id, annotate }),
  openOverlayResult: (kind: string, id: string) =>
    invoke<void>("open_overlay_result", { kind, id }),
};
