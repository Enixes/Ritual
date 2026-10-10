import {
  useCallback,
  useEffect,
  useLayoutEffect,
  useMemo,
  useRef,
  useState,
} from "react";
import { listen } from "@tauri-apps/api/event";
import { open } from "@tauri-apps/plugin-dialog";
import { api } from "./api";
import { moveRegion } from "./selection";
import { matchingNotes, newNoteFromTitle } from "./quickAction";
import { TaskWorkspace } from "./TaskWorkspace";
import type {
  ArchiveStatus,
  Bounds,
  CaptureDetail,
  CaptureOutcome,
  CaptureRecord,
  Note,
  SearchHit,
  Settings,
  Task,
  TaskChanges,
  DaySummary,
  Reflection,
  ShortcutStatus,
} from "./types";

type View = "Tasks" | "Calendar" | "Inbox" | "Notes";
type Scope = "All" | "Recall" | "Knowledge";
type QuickAction =
  | { kind: "new-note" }
  | { kind: "promote" | "link" | "delete"; capture: CaptureRecord }
  | { kind: "reload-note"; path: string }
  | { kind: "add-app" };
const localDate = () => {
  const now = new Date();
  return `${now.getFullYear()}-${String(now.getMonth() + 1).padStart(2, "0")}-${String(now.getDate()).padStart(2, "0")}`;
};
const time = (value: string) => {
  const d = new Date(value);
  return Number.isNaN(d.getTime())
    ? value.slice(11, 16)
    : d.toLocaleTimeString([], { hour: "2-digit", minute: "2-digit" });
};
const date = (value: string) => {
  const d = new Date(value);
  return Number.isNaN(d.getTime())
    ? value.slice(0, 10)
    : d.toLocaleDateString([], { month: "short", day: "numeric" });
};
const errorText = (error: unknown) =>
  error instanceof Error ? error.message : String(error);

export function App() {
  const [archiveStatus, setArchiveStatus] = useState<ArchiveStatus | null>(
    null,
  );
  const [passphrase, setPassphrase] = useState("");
  const [confirmation, setConfirmation] = useState("");
  const [unlocking, setUnlocking] = useState(false);
  const [view, setView] = useState<View>("Tasks");
  const [records, setRecords] = useState<CaptureRecord[]>([]);
  const [notes, setNotes] = useState<Note[]>([]);
  const [tasks, setTasks] = useState<Task[]>([]);
  const [daySummary, setDaySummary] = useState<DaySummary | null>(null);
  const [focusedTask, setFocusedTask] = useState<{
    id: string;
    nonce: number;
  } | null>(null);
  const [settings, setSettings] = useState<Settings | null>(null);
  const [shortcutWarning, setShortcutWarning] = useState<string | null>(null);
  const [shortcutStatuses, setShortcutStatuses] = useState<ShortcutStatus[]>(
    [],
  );
  const [selectedCapture, setSelectedCapture] = useState<CaptureDetail | null>(
    null,
  );
  const [selectedNote, setSelectedNote] = useState<Note | null>(null);
  const [draft, setDraft] = useState("");
  const [query, setQuery] = useState("");
  const [scope, setScope] = useState<Scope>("All");
  const [hits, setHits] = useState<SearchHit[]>([]);
  const [activeHit, setActiveHit] = useState(0);
  const [searchOpen, setSearchOpen] = useState(false);
  const [helpOpen, setHelpOpen] = useState(false);
  const [settingsOpen, setSettingsOpen] = useState(false);
  const [ocrStatus, setOcrStatus] = useState("Checking local OCR…");
  const [pending, setPending] = useState<CaptureOutcome | null>(null);
  const [selection, setSelection] = useState<Bounds | null>(null);
  const [previewSize, setPreviewSize] = useState<{
    width: number;
    height: number;
  } | null>(null);
  const [notice, setNotice] = useState("");
  const [quickAction, setQuickAction] = useState<QuickAction | null>(null);
  const [actionError, setActionError] = useState("");
  const [actionBusy, setActionBusy] = useState(false);
  const [focusAnnotationId, setFocusAnnotationId] = useState<string | null>(
    null,
  );
  const [annotationFocusRequest, setAnnotationFocusRequest] = useState(0);
  const searchRef = useRef<HTMLInputElement>(null);
  const noteEditorRef = useRef<HTMLTextAreaElement>(null);
  const actionOriginRef = useRef<HTMLElement | null>(null);
  const captureModalRef = useRef<HTMLDivElement>(null);
  const settingsModalRef = useRef<HTMLDivElement>(null);
  const helpModalRef = useRef<HTMLDivElement>(null);
  const imageRef = useRef<HTMLImageElement>(null);
  const dragRef = useRef<{ x: number; y: number } | null>(null);
  const selectedCaptureIdRef = useRef<string | null>(null);
  const lastDayRef = useRef(localDate());
  const noteDraftRef = useRef<{ note: Note | null; content: string }>({
    note: null,
    content: "",
  });
  useLayoutEffect(() => {
    noteDraftRef.current = { note: selectedNote, content: draft };
  }, [selectedNote, draft]);
  useEffect(() => {
    selectedCaptureIdRef.current = selectedCapture?.record.id ?? null;
  }, [selectedCapture?.record.id]);

  const refresh = useCallback(async () => {
    try {
      const [nextRecords, nextSettings, warning, statuses] = await Promise.all([
        api.listCaptures(),
        api.settings(),
        api.shortcutWarning(),
        api.shortcutStatus(),
      ]);
      setRecords(nextRecords);
      setSettings(nextSettings);
      setShortcutWarning(warning);
      setShortcutStatuses(statuses);
      if (nextSettings.vault) {
        const [nextNotes, nextTasks, summary] = await Promise.all([
          api.listNotes(),
          api.listTasks(),
          api.daySummary(localDate()),
        ]);
        setNotes(nextNotes);
        setTasks(nextTasks);
        setDaySummary(summary);
      } else {
        setNotes([]);
        setTasks([]);
        setDaySummary(null);
      }
    } catch (e) {
      setNotice(errorText(e));
    }
  }, []);
  useEffect(() => {
    void api
      .archiveStatus()
      .then((status) => {
        setArchiveStatus(status);
        if (!status.locked) void refresh();
      })
      .catch((error) => setNotice(errorText(error)));
  }, [refresh]);
  useEffect(() => {
    const onFocus = () => {
      if (archiveStatus && !archiveStatus.locked) void refresh();
    };
    window.addEventListener("focus", onFocus);
    return () => window.removeEventListener("focus", onFocus);
  }, [archiveStatus?.locked, refresh]);
  useEffect(() => {
    const timer = window.setInterval(() => {
      const day = localDate();
      if (day !== lastDayRef.current) {
        lastDayRef.current = day;
        if (archiveStatus && !archiveStatus.locked) void refresh();
      }
    }, 60_000);
    return () => window.clearInterval(timer);
  }, [archiveStatus?.locked, refresh]);
  useEffect(() => {
    const unlisteners = [
      listen<CaptureOutcome>("capture-pending", (e) => {
        setPending(e.payload);
        setSelection(null);
        setPreviewSize(null);
      }),
      listen<CaptureOutcome>("capture-committed", () => void refresh()),
      listen<string>("capture-deleted", (e) => {
        if (selectedCaptureIdRef.current === e.payload)
          setSelectedCapture(null);
        void refresh();
      }),
      listen<string>("capture-failed", (e) => setNotice(e.payload)),
      listen<string>("ledger-error", (e) =>
        setNotice(`Daily note could not update: ${e.payload}`),
      ),
      listen<string>("capture-enriched", (e) => {
        void refresh();
        if (selectedCaptureIdRef.current === e.payload) {
          void api
            .getCapture(e.payload)
            .then(setSelectedCapture)
            .catch((error) => setNotice(errorText(error)));
        }
      }),
      listen("open-search", () => setSearchOpen(true)),
      listen<Settings>("settings-changed", (e) => setSettings(e.payload)),
      listen<string | null>("shortcut-warning", (e) =>
        setShortcutWarning(e.payload),
      ),
      listen<ShortcutStatus[]>("shortcut-status", (e) =>
        setShortcutStatuses(e.payload),
      ),
      listen<string>("open-capture", (e) => {
        void showCapture(e.payload);
      }),
      listen<string>("annotate-capture", (e) => {
        void showCapture(e.payload, true);
      }),
      listen<string>("open-note", (e) => {
        void showNote(e.payload);
      }),
      listen<string>("open-task", (e) => {
        void openTask(e.payload.split("#task=")[1] || "");
      }),
    ];
    return () => {
      void Promise.all(unlisteners).then((items) =>
        items.forEach((fn) => fn()),
      );
    };
  }, [refresh]);
  useEffect(() => {
    if (searchOpen) searchRef.current?.focus();
  }, [searchOpen]);
  useEffect(() => {
    if (pending) captureModalRef.current?.focus();
  }, [pending]);
  useEffect(() => {
    if (settingsOpen) settingsModalRef.current?.focus();
  }, [settingsOpen]);
  useEffect(() => {
    if (helpOpen) helpModalRef.current?.focus();
  }, [helpOpen]);
  useEffect(() => {
    if (selectedNote) noteEditorRef.current?.focus();
  }, [selectedNote?.path]);
  useEffect(() => setActiveHit(0), [query, scope]);
  useEffect(() => {
    if (!settingsOpen) return;
    let active = true;
    void api
      .ocrStatus()
      .then((status) => {
        if (active) setOcrStatus(status);
      })
      .catch((error) => {
        if (active) setOcrStatus(errorText(error));
      });
    return () => {
      active = false;
    };
  }, [settingsOpen]);
  useEffect(() => {
    if (!searchOpen) return;
    let active = true;
    const timer = window.setTimeout(() => {
      void api
        .search(query, scope)
        .then((results) => {
          if (active) setHits(results);
        })
        .catch((e) => {
          if (active) setNotice(errorText(e));
        });
    }, 120);
    return () => {
      active = false;
      window.clearTimeout(timer);
    };
  }, [query, scope, searchOpen, records, notes]);
  useEffect(() => {
    if (notice) {
      const id = window.setTimeout(() => setNotice(""), 5000);
      return () => window.clearTimeout(id);
    }
  }, [notice]);

  const inbox = useMemo(() => records.filter((r) => !r.linked_note), [records]);
  const items = inbox;
  const persistDraft = async () => {
    const { note, content } = noteDraftRef.current;
    if (!note || note.content === content) return true;
    try {
      const saved = await api.saveNote(note.path, content, note.content);
      noteDraftRef.current = { note: saved, content };
      setSelectedNote((current) =>
        current?.path === saved.path ? saved : current,
      );
      await refresh();
      return true;
    } catch (error) {
      setNotice(`Could not save note: ${errorText(error)}`);
      return false;
    }
  };
  const changeView = async (next: View) => {
    if (!(await persistDraft())) return;
    setView(next);
    setSelectedCapture(null);
    setSelectedNote(null);
  };
  const openTask = async (id: string) => {
    if (!(await persistDraft())) return;
    setSelectedCapture(null);
    setSelectedNote(null);
    setFocusedTask({ id, nonce: Date.now() });
    setView("Tasks");
    setSearchOpen(false);
  };
  const invokeCapture = async (region: boolean) => {
    try {
      const result = region
        ? await api.captureRegion()
        : await api.captureWindow();
      if (result.status === "ask" || result.status === "select-region") {
        setPending(result);
        setSelection(null);
        setPreviewSize(null);
      } else if (result.status !== "committed")
        setNotice(`Capture ${result.status}`);
      else await refresh();
    } catch (e) {
      setNotice(errorText(e));
    }
  };
  const showCapture = async (id: string, annotate = false) => {
    if (!(await persistDraft())) return;
    try {
      setSelectedCapture(await api.getCapture(id));
      if (view === "Tasks" || view === "Calendar") setView("Inbox");
      setFocusAnnotationId(annotate ? id : null);
      if (annotate) setAnnotationFocusRequest((value) => value + 1);
      setSelectedNote(null);
      setSearchOpen(false);
    } catch (e) {
      setNotice(errorText(e));
    }
  };
  const showNote = async (path: string) => {
    if (noteDraftRef.current.note?.path === path) {
      setView("Notes");
      setSearchOpen(false);
      return;
    }
    if (!(await persistDraft())) return;
    try {
      const note = await api.readNote(path);
      setSelectedNote(note);
      setDraft(note.content);
      setSelectedCapture(null);
      setSearchOpen(false);
      setView("Notes");
    } catch (e) {
      setNotice(errorText(e));
    }
  };
  const saveCurrentNote = async () => {
    if (!selectedNote) return;
    if (await persistDraft()) setNotice("Note saved");
  };
  const openAction = (action: QuickAction) => {
    actionOriginRef.current =
      document.activeElement instanceof HTMLElement
        ? document.activeElement
        : null;
    setActionError("");
    setQuickAction(action);
  };
  const closeAction = () => {
    setQuickAction(null);
    window.requestAnimationFrame(() => {
      if (actionOriginRef.current?.isConnected) actionOriginRef.current.focus();
      else
        document
          .querySelector<HTMLElement>(".list-item.selected, .sidebar-search")
          ?.focus();
    });
  };
  const submitAction = async (value: string) => {
    if (!quickAction || actionBusy) return;
    const action = quickAction;
    setActionBusy(true);
    setActionError("");
    try {
      if (action.kind === "new-note") {
        if (!(await persistDraft()))
          throw new Error("Save the current note first.");
        const { title, path } = newNoteFromTitle(value, notes);
        const note = await api.createNote(path, `# ${title}\n\n`);
        await refresh();
        await showNote(note.path);
      } else if (action.kind === "promote") {
        if (!value.trim()) throw new Error("Enter a note title.");
        const note = await api.promote(action.capture.id, value.trim());
        await refresh();
        await showNote(note.path);
      } else if (action.kind === "link") {
        await api.link(action.capture.id, value);
        await showCapture(action.capture.id);
        await refresh();
      } else if (action.kind === "delete") {
        await api.deleteCapture(action.capture.id);
        if (selectedCapture?.record.id === action.capture.id)
          setSelectedCapture(null);
        await refresh();
      } else if (action.kind === "reload-note") {
        const note = await api.readNote(action.path);
        setSelectedNote(note);
        setDraft(note.content);
        await refresh();
      } else if (settings) {
        const executable = value.trim();
        if (!executable) throw new Error("Enter an executable path.");
        const next = {
          ...settings,
          app_policies: {
            ...settings.app_policies,
            [executable.toLowerCase()]: "ask",
          },
        };
        await api.saveSettings(next);
        setSettings(next);
        await refresh();
        setNotice("App permission added");
      }
      setQuickAction(null);
      if (
        action.kind === "new-note" ||
        action.kind === "promote" ||
        action.kind === "reload-note"
      )
        window.requestAnimationFrame(() => noteEditorRef.current?.focus());
    } catch (e) {
      setActionError(errorText(e));
    } finally {
      setActionBusy(false);
    }
  };
  const decideCapture = async (allow: boolean) => {
    try {
      const result = await api.finishCapture(
        allow,
        pending?.status === "select-region" && selection
          ? selection
          : undefined,
      );
      setPending(null);
      setSelection(null);
      setPreviewSize(null);
      if (result.status === "committed") await refresh();
    } catch (e) {
      setNotice(errorText(e));
      setPending(null);
      setSelection(null);
      setPreviewSize(null);
    }
  };
  const moveSelection = (key: string, resize: boolean) => {
    const next = moveRegion(selection, previewSize, key, resize);
    if (next) setSelection(next);
  };
  const selectPoint = (event: React.PointerEvent<HTMLImageElement>) => {
    const image = imageRef.current;
    if (!image) return null;
    const rect = image.getBoundingClientRect();
    return {
      x: Math.max(
        0,
        Math.min(
          image.naturalWidth,
          Math.round(
            ((event.clientX - rect.left) * image.naturalWidth) / rect.width,
          ),
        ),
      ),
      y: Math.max(
        0,
        Math.min(
          image.naturalHeight,
          Math.round(
            ((event.clientY - rect.top) * image.naturalHeight) / rect.height,
          ),
        ),
      ),
    };
  };
  const onPointerDown = (event: React.PointerEvent<HTMLImageElement>) => {
    if (pending?.status !== "select-region") return;
    dragRef.current = selectPoint(event);
    setSelection(null);
    event.currentTarget.setPointerCapture(event.pointerId);
  };
  const onPointerMove = (event: React.PointerEvent<HTMLImageElement>) => {
    const start = dragRef.current;
    const end = selectPoint(event);
    if (!start || !end) return;
    setSelection({
      x: Math.min(start.x, end.x),
      y: Math.min(start.y, end.y),
      width: Math.abs(start.x - end.x),
      height: Math.abs(start.y - end.y),
    });
  };
  const onPointerUp = (event: React.PointerEvent<HTMLImageElement>) => {
    const start = dragRef.current;
    const end = selectPoint(event);
    dragRef.current = null;
    if (!start || !end) return;
    setSelection({
      x: Math.min(start.x, end.x),
      y: Math.min(start.y, end.y),
      width: Math.abs(start.x - end.x),
      height: Math.abs(start.y - end.y),
    });
  };
  const updateSettings = async (next: Settings) => {
    try {
      await api.saveSettings(next);
      setSettings(next);
      setShortcutWarning(null);
      setNotice("Settings saved");
      if (next.vault) await refresh();
    } catch (e) {
      setNotice(errorText(e));
      try {
        setSettings(await api.settings());
      } catch {
        /* keep the editable draft */
      }
    }
  };
  const chooseVault = async () => {
    const path = await open({ directory: true, multiple: false });
    if (typeof path === "string" && settings)
      await updateSettings({ ...settings, vault: path });
  };
  const createTask = async (changes: TaskChanges) => {
    try {
      await api.createTask(changes);
      await refresh();
    } catch (error) {
      setNotice(`Could not create task: ${errorText(error)}`);
      throw error;
    }
  };
  const updateTask = async (original: Task, changes: TaskChanges) => {
    try {
      await api.updateTask(original, changes);
      await refresh();
    } catch (error) {
      setNotice(`Could not update task: ${errorText(error)}`);
      throw error;
    }
  };
  const saveReflection = async (
    day: string,
    value: Reflection,
    expected: Reflection,
  ) => {
    try {
      await api.saveDailyReflection(day, value, expected);
      await refresh();
    } catch (error) {
      setNotice(`Could not save reflection: ${errorText(error)}`);
      throw error;
    }
  };
  const doExport = async () => {
    const parent = await open({ directory: true, multiple: false });
    if (typeof parent !== "string") return;
    const destination = `${parent.replace(/[\\/]$/, "")}/ritual-export-${new Date().toISOString().replace(/[:.]/g, "-")}`;
    try {
      setNotice(`Exported to ${await api.export(destination)}`);
    } catch (e) {
      setNotice(errorText(e));
    }
  };
  const onSearchHit = (hit: SearchHit) => {
    if (hit.kind === "capture") void showCapture(hit.id);
    else if (hit.kind === "task") {
      void openTask(hit.id.split("#task=")[1] || "");
    } else void showNote(hit.id);
  };
  const onWikiClick = (target: string) => {
    if (target.startsWith("ritual:capture:"))
      void showCapture(target.slice("ritual:capture:".length));
    else {
      const stem = target.split("|")[0];
      const match = notes.find(
        (n) => n.path === stem || n.path === `${stem}.md` || n.title === stem,
      );
      if (match) void showNote(match.path);
      else setNotice(`Note not found: ${stem}`);
    }
  };

  const unlock = async () => {
    if (!archiveStatus || unlocking) return;
    setUnlocking(true);
    try {
      await api.unlockArchive(
        passphrase,
        archiveStatus.needs_setup ? confirmation : undefined,
      );
      setPassphrase("");
      setConfirmation("");
      setArchiveStatus({ locked: false, needs_setup: false });
      setNotice("");
      await refresh();
    } catch (error) {
      setNotice(errorText(error));
    } finally {
      setUnlocking(false);
    }
  };

  useEffect(() => {
    const onKey = (event: KeyboardEvent) => {
      const key = event.key.toLowerCase();
      const editable =
        event.target instanceof HTMLElement &&
        (event.target.isContentEditable ||
          ["INPUT", "TEXTAREA", "SELECT"].includes(event.target.tagName));
      if (event.key === "Escape") {
        if (pending) {
          void api.finishCapture(false).catch((e) => setNotice(errorText(e)));
          setPending(null);
          setSelection(null);
          setPreviewSize(null);
        } else if (quickAction) {
          if (!actionBusy) closeAction();
        } else if (searchOpen) setSearchOpen(false);
        else if (settingsOpen) setSettingsOpen(false);
        else if (helpOpen) setHelpOpen(false);
        return;
      }
      if (!archiveStatus || archiveStatus.locked) return;
      if (pending) {
        if (
          pending.status === "select-region" &&
          event.key.startsWith("Arrow")
        ) {
          event.preventDefault();
          moveSelection(event.key, event.shiftKey);
        } else if (
          event.key === "Enter" &&
          !editable &&
          !(event.target instanceof HTMLButtonElement)
        ) {
          event.preventDefault();
          if (
            pending.status !== "select-region" ||
            (selection && selection.width && selection.height)
          )
            void decideCapture(true);
        }
        return;
      }
      if (quickAction || settingsOpen || helpOpen) return;
      if ((event.ctrlKey || event.metaKey) && key === "k") {
        event.preventDefault();
        setSearchOpen(true);
        return;
      }
      if (searchOpen) {
        if (event.key === "ArrowDown" || event.key === "ArrowUp") {
          event.preventDefault();
          setActiveHit((index) =>
            Math.max(
              0,
              Math.min(
                hits.length - 1,
                index + (event.key === "ArrowDown" ? 1 : -1),
              ),
            ),
          );
        } else if (
          event.key === "Enter" &&
          !(event.target instanceof HTMLButtonElement) &&
          hits[activeHit]
        ) {
          event.preventDefault();
          onSearchHit(hits[activeHit]);
        }
        return;
      }
      if ((event.ctrlKey || event.metaKey) && key === "s" && selectedNote) {
        event.preventDefault();
        void saveCurrentNote();
        return;
      }
      if (editable || event.altKey || event.ctrlKey || event.metaKey) return;
      if (key === "?") setHelpOpen(true);
      else if (key === "/") setSearchOpen(true);
      else if (["1", "2", "3", "4"].includes(key))
        void changeView(
          (["Tasks", "Calendar", "Notes", "Inbox"] as View[])[Number(key) - 1],
        );
      else if (key === "c") void invokeCapture(false);
      else if (key === "r") void invokeCapture(true);
      else if (key === "n" && view === "Notes")
        openAction({ kind: "new-note" });
      else if (selectedCapture && key === "e") {
        setFocusAnnotationId(selectedCapture.record.id);
        setAnnotationFocusRequest((value) => value + 1);
      } else if (selectedCapture && key === "p")
        openAction({ kind: "promote", capture: selectedCapture.record });
      else if (selectedCapture && key === "l")
        openAction({ kind: "link", capture: selectedCapture.record });
      else if (selectedCapture && event.key === "Delete")
        openAction({ kind: "delete", capture: selectedCapture.record });
      else if (
        (view === "Inbox" || view === "Notes") &&
        (key === "j" || key === "k")
      ) {
        const list =
          view === "Notes"
            ? notes.map((note) => note.path)
            : items.map((record) => record.id);
        const current =
          view === "Notes" ? selectedNote?.path : selectedCapture?.record.id;
        const next = Math.max(
          0,
          Math.min(
            list.length - 1,
            list.indexOf(current ?? "") + (key === "j" ? 1 : -1),
          ),
        );
        if (list[next]) {
          event.preventDefault();
          if (view === "Notes") void showNote(list[next]);
          else void showCapture(list[next]);
        }
      }
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  });

  if (!archiveStatus || archiveStatus.locked) {
    return (
      <div className="unlock-shell">
        <form
          className="unlock-card"
          onSubmit={(event) => {
            event.preventDefault();
            void unlock();
          }}
        >
          <span className="welcome-mark">◌</span>
          <div className="eyebrow">PRIVATE ARCHIVE</div>
          <h1>
            {archiveStatus?.needs_setup
              ? "Create your archive"
              : "Unlock Ritual"}
          </h1>
          <p>
            {archiveStatus?.needs_setup
              ? "Choose a passphrase to encrypt your local captures and search history. You will need it each time Ritual starts."
              : "Enter your archive passphrase to open your captures and notes."}
          </p>
          {archiveStatus && (
            <>
              <label htmlFor="archive-passphrase">Passphrase</label>
              <input
                id="archive-passphrase"
                type="password"
                autoFocus
                autoComplete={
                  archiveStatus.needs_setup
                    ? "new-password"
                    : "current-password"
                }
                value={passphrase}
                onChange={(event) => setPassphrase(event.target.value)}
              />
              {archiveStatus.needs_setup && (
                <>
                  <label htmlFor="archive-confirmation">
                    Confirm passphrase
                  </label>
                  <input
                    id="archive-confirmation"
                    type="password"
                    autoComplete="new-password"
                    value={confirmation}
                    onChange={(event) => setConfirmation(event.target.value)}
                  />
                </>
              )}
              <button
                className="primary"
                type="submit"
                disabled={unlocking || !passphrase}
              >
                {unlocking
                  ? "Unlocking…"
                  : archiveStatus.needs_setup
                    ? "Create encrypted archive"
                    : "Unlock archive"}
              </button>
            </>
          )}
          {notice && (
            <p className="unlock-error" role="alert">
              {notice}
            </p>
          )}
        </form>
      </div>
    );
  }

  return (
    <div className="app-shell">
      <aside className="sidebar">
        <div className="brand">
          <span className="brand-mark">◌</span>
          <div>
            <strong>Ritual</strong>
            <small>Your thought companion</small>
          </div>
        </div>
        <nav aria-label="Primary views">
          {(["Tasks", "Calendar", "Notes", "Inbox"] as View[]).map((name) => (
            <button
              key={name}
              className={view === name ? "active" : ""}
              onClick={() => void changeView(name)}
            >
              <span>
                {name === "Tasks"
                  ? "✓"
                  : name === "Calendar"
                    ? "▦"
                    : name === "Inbox"
                      ? "▤"
                      : "▧"}
              </span>
              {name}
              {name === "Inbox" && <em>{inbox.length}</em>}
              <kbd>
                {name === "Tasks"
                  ? "1"
                  : name === "Calendar"
                    ? "2"
                    : name === "Notes"
                      ? "3"
                      : "4"}
              </kbd>
            </button>
          ))}
        </nav>
        <button className="sidebar-search" onClick={() => setSearchOpen(true)}>
          ⌕ <span>Search everything</span>
          <kbd>/</kbd>
        </button>
        <div className="sidebar-bottom">
          <span className={`status-dot ${settings?.paused ? "paused" : ""}`} />
          {settings?.paused ? "Capture paused" : "Local & private"}
          <button
            aria-label="Keyboard shortcuts"
            title="Keyboard shortcuts (?)"
            onClick={() => setHelpOpen(true)}
          >
            ?
          </button>
          <button
            aria-label="Settings"
            title="Settings"
            onClick={() => setSettingsOpen(true)}
          >
            ⚙
          </button>
        </div>
      </aside>
      <main className="main">
        <header className="topbar">
          <div className="breadcrumb">
            Ritual <span>/</span> {view}
          </div>
          <div className="top-actions">
            <button className="quiet" onClick={() => void invokeCapture(true)}>
              Select region <kbd>R</kbd>
            </button>
            <button
              className="primary"
              onClick={() => void invokeCapture(false)}
            >
              ＋ Capture window <kbd>C</kbd>
            </button>
          </div>
        </header>
        {shortcutWarning && (
          <button
            className="shortcut-warning"
            onClick={() => setSettingsOpen(true)}
          >
            Some global shortcuts could not start. Open Settings to change them.{" "}
            {shortcutWarning}
          </button>
        )}
        {!shortcutWarning &&
          shortcutStatuses.some((status) => status.state === "pending") && (
            <button
              className="shortcut-warning"
              onClick={() => setSettingsOpen(true)}
            >
              Desktop shortcuts are waiting for permission. Open Settings to see
              their status.
            </button>
          )}
        {view === "Tasks" || view === "Calendar" ? (
          <TaskWorkspace
            mode={view}
            tasks={tasks}
            focusedTask={focusedTask}
            summary={daySummary}
            notes={notes}
            records={records}
            vault={!!settings?.vault}
            onCreate={createTask}
            onUpdate={updateTask}
            onReflection={saveReflection}
            onOpenNote={(path) => void showNote(path)}
            onOpenCapture={(id) => void showCapture(id)}
            onChooseVault={() => void chooseVault()}
            onRefresh={refresh}
          />
        ) : (
          <div className="workspace">
            <section className="list-pane">
              <div className="pane-header">
                <div className="eyebrow">
                  {view === "Inbox"
                    ? "CAPTURED CONTEXT"
                    : settings?.vault
                      ? "YOUR MARKDOWN VAULT"
                      : "NO VAULT OPEN"}
                </div>
                <h1>{view}</h1>
                <p>
                  {view === "Inbox"
                    ? "Selected moments waiting for your thoughts."
                    : "Ideas and knowledge you chose to keep."}
                </p>
              </div>
              {view === "Notes" ? (
                <>
                  <div className="list-toolbar">
                    <button onClick={() => openAction({ kind: "new-note" })}>
                      ＋ New note
                    </button>
                    {!settings?.vault && (
                      <button onClick={() => void chooseVault()}>
                        Open vault
                      </button>
                    )}
                  </div>
                  {notes.map((note) => (
                    <button
                      className={`list-item ${selectedNote?.path === note.path ? "selected" : ""}`}
                      key={note.path}
                      onClick={() => void showNote(note.path)}
                    >
                      <span className="item-icon note-icon">▧</span>
                      <span className="item-copy">
                        <strong>{note.title}</strong>
                        <small>{note.path}</small>
                      </span>
                    </button>
                  ))}
                </>
              ) : (
                <>
                  {items.map((record) => (
                    <button
                      className={`list-item ${selectedCapture?.record.id === record.id ? "selected" : ""}`}
                      key={record.id}
                      onClick={() => void showCapture(record.id)}
                    >
                      <span className="item-icon">▣</span>
                      <span className="item-copy">
                        <strong>
                          {record.window_title || record.application}
                        </strong>
                        <small>
                          {record.application} · {date(record.captured_at)} at{" "}
                          {time(record.captured_at)}
                        </small>
                        {record.annotation && (
                          <span className="item-annotation">
                            {record.annotation}
                          </span>
                        )}
                      </span>
                    </button>
                  ))}
                  {items.length === 0 && (
                    <div className="empty-list">
                      Your inbox is clear.
                      <br />
                      <span>
                        Use the capture button or your global shortcut.
                      </span>
                    </div>
                  )}
                </>
              )}
            </section>
            <section className="detail-pane">
              {selectedCapture ? (
                <CaptureInspector
                  detail={selectedCapture}
                  focusAnnotationRequest={
                    focusAnnotationId === selectedCapture.record.id
                      ? annotationFocusRequest
                      : 0
                  }
                  onAnnotate={async (annotation) => {
                    await api.annotate(selectedCapture.record.id, annotation);
                    await showCapture(selectedCapture.record.id);
                    await refresh();
                  }}
                  onDelete={() =>
                    openAction({
                      kind: "delete",
                      capture: selectedCapture.record,
                    })
                  }
                  onPromote={() =>
                    openAction({
                      kind: "promote",
                      capture: selectedCapture.record,
                    })
                  }
                  onLink={() =>
                    openAction({
                      kind: "link",
                      capture: selectedCapture.record,
                    })
                  }
                  onOpenNote={(path) => void showNote(path)}
                />
              ) : selectedNote ? (
                <div className="note-editor">
                  <div className="detail-heading">
                    <div>
                      <div className="eyebrow">KNOWLEDGE · MARKDOWN</div>
                      <h2>{selectedNote.title}</h2>
                      <p>{selectedNote.path}</p>
                    </div>
                    <div className="note-actions">
                      <button
                        onClick={() => {
                          const expected = daySummary?.today_reflection ?? {
                            highlights: "",
                            improve_tomorrow: "",
                            source_revision: null,
                          };
                          const line = `- [[${selectedNote.path.replace(/\.md$/, "")}]]`;
                          if (!expected.highlights.split("\n").includes(line)) {
                            void saveReflection(
                              localDate(),
                              {
                                ...expected,
                                highlights: [expected.highlights.trim(), line]
                                  .filter(Boolean)
                                  .join("\n"),
                              },
                              expected,
                            ).catch(() => {});
                          }
                        }}
                      >
                        Pin highlight
                      </button>
                      {draft !== selectedNote.content && (
                        <button
                          onClick={() =>
                            openAction({
                              kind: "reload-note",
                              path: selectedNote.path,
                            })
                          }
                        >
                          Reload from vault
                        </button>
                      )}
                      <button
                        className="primary"
                        onClick={() => void saveCurrentNote()}
                      >
                        Save note
                      </button>
                    </div>
                  </div>
                  <textarea
                    ref={noteEditorRef}
                    aria-label="Markdown editor"
                    value={draft}
                    onChange={(e) => setDraft(e.target.value)}
                    spellCheck={false}
                  />
                  <div className="wikilinks">
                    <strong>Links in this note</strong>
                    {[...draft.matchAll(/\[\[([^\]]+)\]\]/g)].map(
                      (match, index) => (
                        <button
                          key={`${match[1]}-${index}`}
                          onClick={() => onWikiClick(match[1].split("|")[0])}
                        >
                          ↗ {match[1]}
                        </button>
                      ),
                    )}
                  </div>
                </div>
              ) : (
                <div className="welcome">
                  <div className="welcome-mark">◌</div>
                  <h2>
                    {view === "Inbox"
                      ? "Everything starts with a capture."
                      : "Your notes, in your own folder."}
                  </h2>
                  <p>
                    {view === "Notes"
                      ? "Open an existing Markdown vault to begin."
                      : "Choose an item on the left to inspect its source and decide what to keep."}
                  </p>
                  {view === "Notes" && !settings?.vault && (
                    <button
                      className="primary"
                      onClick={() => void chooseVault()}
                    >
                      Open Markdown vault
                    </button>
                  )}
                </div>
              )}
            </section>
          </div>
        )}
      </main>
      {notice && (
        <div className="toast" role="status">
          {notice}
          <button onClick={() => setNotice("")}>×</button>
        </div>
      )}
      {searchOpen && (
        <div
          className="modal-backdrop"
          onMouseDown={(e) => {
            if (e.target === e.currentTarget) setSearchOpen(false);
          }}
        >
          <div
            className="search-modal"
            role="dialog"
            aria-modal="true"
            aria-label="Search Ritual"
          >
            <div className="search-input">
              ⌕{" "}
              <input
                ref={searchRef}
                placeholder="Search Ritual…"
                value={query}
                onChange={(e) => setQuery(e.target.value)}
              />
              <kbd>Esc</kbd>
            </div>
            <div className="scope-row">
              {(["All", "Recall", "Knowledge"] as Scope[]).map((item) => (
                <button
                  key={item}
                  className={scope === item ? "selected" : ""}
                  onClick={() => setScope(item)}
                >
                  {item}
                </button>
              ))}
            </div>
            <div className="search-results">
              {hits.map((hit, index) => (
                <button
                  key={`${hit.kind}-${hit.id}`}
                  className={index === activeHit ? "active-result" : ""}
                  onMouseEnter={() => setActiveHit(index)}
                  onClick={() => onSearchHit(hit)}
                >
                  <span className="result-kind">
                    {hit.kind === "capture" ? "▣" : "▧"}
                  </span>
                  <span>
                    <strong>{hit.title}</strong>
                    <small>{hit.subtitle}</small>
                    <span>{hit.snippet}</span>
                  </span>
                </button>
              ))}
              {hits.length === 0 && (
                <div className="empty-search">
                  {query
                    ? "No matches yet."
                    : "Start typing to search captures and notes."}
                </div>
              )}
            </div>
            <div className="keyboard-hint">
              ↑ ↓ navigate <span>↵ open</span> <span>Esc close</span>
            </div>
          </div>
        </div>
      )}
      {pending && (
        <div className="modal-backdrop">
          <div
            className="capture-modal"
            ref={captureModalRef}
            tabIndex={-1}
            role="dialog"
            aria-modal="true"
            aria-label={
              pending.status === "ask"
                ? "Capture permission"
                : "Select capture region"
            }
          >
            <div className="eyebrow">
              {pending.status === "ask" ? "APP PERMISSION" : "SELECT REGION"}
            </div>
            <h2>
              {pending.status === "ask"
                ? `Capture ${pending.application}?`
                : "Select what matters"}
            </h2>
            <p>{pending.window_title}</p>
            {pending.status === "select-region" && (
              <p className="capture-instructions">
                Drag to select · Arrows move · Shift + arrows resize · Enter
                saves · Esc cancels
              </p>
            )}
            {pending.preview && (
              <div className="region-preview">
                <div className="region-canvas">
                  <img
                    ref={imageRef}
                    src={pending.preview}
                    onLoad={(event) =>
                      setPreviewSize({
                        width: event.currentTarget.naturalWidth,
                        height: event.currentTarget.naturalHeight,
                      })
                    }
                    onPointerDown={onPointerDown}
                    onPointerMove={onPointerMove}
                    onPointerUp={onPointerUp}
                    alt="Capture preview"
                  />
                  {pending.status === "select-region" &&
                    selection &&
                    imageRef.current && (
                      <div
                        className="region-selection"
                        style={{
                          left: `${(selection.x / imageRef.current.naturalWidth) * 100}%`,
                          top: `${(selection.y / imageRef.current.naturalHeight) * 100}%`,
                          width: `${(selection.width / imageRef.current.naturalWidth) * 100}%`,
                          height: `${(selection.height / imageRef.current.naturalHeight) * 100}%`,
                        }}
                      />
                    )}
                </div>
              </div>
            )}
            {selection && (
              <small>
                Selected {selection.width} × {selection.height} pixels
              </small>
            )}
            <div className="modal-actions">
              <button onClick={() => void decideCapture(false)}>Cancel</button>
              <button
                className="primary"
                disabled={
                  pending.status === "select-region" &&
                  (!selection || !selection.width || !selection.height)
                }
                onClick={() => void decideCapture(true)}
              >
                Save capture
              </button>
            </div>
            {pending.status === "ask" && (
              <small>
                Set Allow or Deny in Settings to remember this choice for the
                app.
              </small>
            )}
          </div>
        </div>
      )}
      {settingsOpen && settings && (
        <div
          className="modal-backdrop"
          onMouseDown={(e) => {
            if (e.target === e.currentTarget) setSettingsOpen(false);
          }}
        >
          <div
            className="settings-modal"
            ref={settingsModalRef}
            tabIndex={-1}
            role="dialog"
            aria-modal="true"
            aria-label="Ritual settings"
          >
            <div className="detail-heading">
              <div>
                <div className="eyebrow">PREFERENCES</div>
                <h2>Settings</h2>
              </div>
              <button onClick={() => setSettingsOpen(false)}>×</button>
            </div>
            <label className="setting-row">
              <span>
                <strong>Pause capture</strong>
                <small>All capture shortcuts stop saving.</small>
              </span>
              <input
                type="checkbox"
                checked={settings.paused}
                onChange={(e) =>
                  void updateSettings({ ...settings, paused: e.target.checked })
                }
              />
            </label>
            <div className="setting-row">
              <span>
                <strong>Markdown vault</strong>
                <small>{settings.vault || "No folder selected"}</small>
              </span>
              <button onClick={() => void chooseVault()}>Choose folder</button>
            </div>
            <div className="setting-row">
              <span>
                <strong>Local OCR</strong>
                <small>{ocrStatus}</small>
              </span>
              <button
                onClick={() => {
                  setOcrStatus("Checking local OCR…");
                  void api
                    .ocrStatus()
                    .then(setOcrStatus)
                    .catch((error) => setOcrStatus(errorText(error)));
                }}
              >
                Check again
              </button>
            </div>
            <label className="setting-row">
              <span>
                <strong>Capture shortcut</strong>
              </span>
              <input
                value={settings.capture_shortcut}
                onChange={(e) =>
                  setSettings({ ...settings, capture_shortcut: e.target.value })
                }
                onBlur={() => void updateSettings(settings)}
              />
            </label>
            <label className="setting-row">
              <span>
                <strong>Select region shortcut</strong>
              </span>
              <input
                value={settings.region_shortcut}
                onChange={(e) =>
                  setSettings({ ...settings, region_shortcut: e.target.value })
                }
                onBlur={() => void updateSettings(settings)}
              />
            </label>
            <label className="setting-row">
              <span>
                <strong>Search shortcut</strong>
              </span>
              <input
                value={settings.search_shortcut}
                onChange={(e) =>
                  setSettings({ ...settings, search_shortcut: e.target.value })
                }
                onBlur={() => void updateSettings(settings)}
              />
            </label>
            <div className="settings-group">
              <div className="group-heading">
                <strong>Desktop shortcut status</strong>
                <button
                  onClick={() =>
                    void api
                      .rebindShortcuts()
                      .then(() => setNotice("Shortcut binding requested"))
                      .catch((error) => setNotice(errorText(error)))
                  }
                >
                  Rebind
                </button>
              </div>
              {shortcutStatuses.map((status) => (
                <div className="setting-row" key={status.id}>
                  <span>
                    <strong>
                      {status.id === "region"
                        ? "Select region"
                        : status.id === "capture"
                          ? "Capture window"
                          : "Search"}
                    </strong>
                    <small>{status.detail || status.trigger}</small>
                  </span>
                  <span className={`shortcut-state ${status.state}`}>
                    {status.state}
                  </span>
                </div>
              ))}
            </div>
            <div className="settings-group">
              <div className="group-heading">
                <strong>App permissions</strong>
                <button onClick={() => openAction({ kind: "add-app" })}>
                  ＋ Add app
                </button>
              </div>
              {[
                ...new Set([
                  ...records.map((r) => r.executable),
                  ...Object.keys(settings.app_policies),
                ]),
              ].map((exe) => (
                <div className="setting-row" key={exe}>
                  <span>
                    <strong>{exe.split(/[\\/]/).pop()}</strong>
                    <small>{exe}</small>
                  </span>
                  <select
                    value={settings.app_policies[exe.toLowerCase()] ?? "ask"}
                    onChange={(e) =>
                      void updateSettings({
                        ...settings,
                        app_policies: {
                          ...settings.app_policies,
                          [exe.toLowerCase()]: e.target.value,
                        },
                      })
                    }
                  >
                    <option value="allow">Allow</option>
                    <option value="ask">Ask</option>
                    <option value="deny">Deny</option>
                  </select>
                </div>
              ))}
            </div>
            <div className="setting-row">
              <span>
                <strong>Export your data</strong>
                <small>
                  Creates a plaintext copy you can inspect and keep.
                </small>
              </span>
              <button onClick={() => void doExport()}>Export…</button>
            </div>
          </div>
        </div>
      )}
      {helpOpen && (
        <div
          className="modal-backdrop"
          onMouseDown={(e) => {
            if (e.target === e.currentTarget) setHelpOpen(false);
          }}
        >
          <div
            className="help-modal"
            ref={helpModalRef}
            tabIndex={-1}
            role="dialog"
            aria-modal="true"
            aria-label="Keyboard shortcuts"
          >
            <div className="eyebrow">KEYBOARD FIRST</div>
            <h2>Move through Ritual</h2>
            <div className="shortcut-grid">
              <span>Tasks / Calendar / Notes / Inbox</span>
              <kbd>1 / 2 / 3 / 4</kbd>
              <span>Next / previous item</span>
              <kbd>J / K</kbd>
              <span>New task in Tasks</span>
              <kbd>N</kbd>
              <span>Complete selected task</span>
              <kbd>Space</kbd>
              <span>Schedule / due / priority</span>
              <kbd>S / D / P</kbd>
              <span>Capture window</span>
              <kbd>C</kbd>
              <span>Select region</span>
              <kbd>R</kbd>
              <span>Search</span>
              <kbd>/ or Ctrl K</kbd>
              <span>Save note</span>
              <kbd>Ctrl S</kbd>
              <span>Annotate capture</span>
              <kbd>E</kbd>
              <span>Promote / link capture</span>
              <kbd>P / L</kbd>
              <span>Delete capture</span>
              <kbd>Delete</kbd>
              <span>New note in Notes</span>
              <kbd>N</kbd>
              <span>Close dialog</span>
              <kbd>Esc</kbd>
            </div>
            <p>
              Global capture, region, and search shortcuts are configurable in
              Settings.
            </p>
            <button onClick={() => setHelpOpen(false)}>Close</button>
          </div>
        </div>
      )}
      {quickAction && (
        <QuickActionDialog
          key={`${quickAction.kind}-${"capture" in quickAction ? quickAction.capture.id : ""}`}
          action={quickAction}
          notes={notes}
          busy={actionBusy}
          error={actionError}
          onClose={closeAction}
          onSubmit={(value) => void submitAction(value)}
        />
      )}
    </div>
  );
}

function QuickActionDialog({
  action,
  notes,
  busy,
  error,
  onClose,
  onSubmit,
}: {
  action: QuickAction;
  notes: Note[];
  busy: boolean;
  error: string;
  onClose: () => void;
  onSubmit: (value: string) => void;
}) {
  const initialValue =
    action.kind === "promote"
      ? action.capture.window_title || action.capture.application
      : "";
  const [value, setValue] = useState(initialValue);
  const [activeNote, setActiveNote] = useState(0);
  const dialogRef = useRef<HTMLFormElement>(null);
  const inputRef = useRef<HTMLInputElement>(null);
  const filteredNotes = useMemo(() => {
    if (action.kind !== "link") return [];
    return matchingNotes(notes, value);
  }, [action.kind, notes, value]);
  useEffect(() => setActiveNote(0), [value]);
  useEffect(() => {
    if (action.kind === "delete" || action.kind === "reload-note")
      dialogRef.current
        ?.querySelector<HTMLButtonElement>(".danger-confirm")
        ?.focus();
    else {
      inputRef.current?.focus();
      if (action.kind === "promote") inputRef.current?.select();
    }
  }, [action.kind]);
  const title = {
    "new-note": "Create a note",
    promote: "Promote capture",
    link: "Link to a note",
    delete: "Delete capture?",
    "reload-note": "Reload from vault?",
    "add-app": "Add app permission",
  }[action.kind];
  const confirm = {
    "new-note": "Create note",
    promote: "Promote",
    link: "Link capture",
    delete: "Delete capture",
    "reload-note": "Discard edits and reload",
    "add-app": "Add app",
  }[action.kind];
  return (
    <div
      className="modal-backdrop quick-action-backdrop"
      onMouseDown={(event) => {
        if (event.target === event.currentTarget && !busy) onClose();
      }}
    >
      <form
        ref={dialogRef}
        className="quick-action-modal"
        role="dialog"
        aria-modal="true"
        aria-label={title}
        onSubmit={(event) => {
          event.preventDefault();
          onSubmit(
            action.kind === "link"
              ? (filteredNotes[activeNote]?.path ?? "")
              : value.trim(),
          );
        }}
        onKeyDown={(event) => {
          if (
            action.kind === "link" &&
            (event.key === "ArrowDown" || event.key === "ArrowUp")
          ) {
            event.preventDefault();
            setActiveNote((index) =>
              Math.max(
                0,
                Math.min(
                  filteredNotes.length - 1,
                  index + (event.key === "ArrowDown" ? 1 : -1),
                ),
              ),
            );
          }
          if (event.key === "Tab") {
            const focusable = Array.from(
              dialogRef.current?.querySelectorAll<HTMLElement>(
                "input:not(:disabled), button:not(:disabled)",
              ) ?? [],
            );
            const first = focusable[0];
            const last = focusable[focusable.length - 1];
            if (event.shiftKey && document.activeElement === first) {
              event.preventDefault();
              last?.focus();
            } else if (!event.shiftKey && document.activeElement === last) {
              event.preventDefault();
              first?.focus();
            }
          }
        }}
      >
        <div className="eyebrow">QUICK ACTION</div>
        <h2>{title}</h2>
        {"capture" in action && (
          <p className="quick-action-context">
            {action.capture.window_title || action.capture.application}
          </p>
        )}
        {action.kind === "delete" || action.kind === "reload-note" ? (
          <p className="quick-action-description">
            {action.kind === "delete"
              ? "This removes the image, extracted text, archive record, and search entry. The daily ledger will update."
              : "This discards your unsaved edits and loads the current Markdown file from the vault."}
          </p>
        ) : (
          <>
            <label htmlFor="quick-action-input">
              {action.kind === "link"
                ? "Find a note"
                : action.kind === "add-app"
                  ? "Executable path"
                  : "Note title"}
            </label>
            <input
              id="quick-action-input"
              ref={inputRef}
              value={value}
              onChange={(event) => setValue(event.target.value)}
              placeholder={
                action.kind === "add-app"
                  ? "/usr/bin/application"
                  : "Type to continue…"
              }
              disabled={busy}
            />
          </>
        )}
        {action.kind === "link" && (
          <div
            className="quick-note-list"
            role="listbox"
            aria-label="Matching notes"
          >
            {filteredNotes.map((note, index) => (
              <button
                type="button"
                role="option"
                aria-selected={index === activeNote}
                className={index === activeNote ? "active-result" : ""}
                key={note.path}
                onMouseEnter={() => setActiveNote(index)}
                onClick={() => onSubmit(note.path)}
                disabled={busy}
              >
                <strong>{note.title}</strong>
                <small>{note.path}</small>
              </button>
            ))}
            {filteredNotes.length === 0 && (
              <p>
                {notes.length
                  ? "No matching notes."
                  : "No notes in this vault yet."}
              </p>
            )}
          </div>
        )}
        {error && (
          <p className="quick-action-error" role="alert">
            {error}
          </p>
        )}
        <div className="modal-actions">
          <button type="button" onClick={onClose} disabled={busy}>
            Cancel <kbd>Esc</kbd>
          </button>
          <button
            type="submit"
            className={
              action.kind === "delete" || action.kind === "reload-note"
                ? "danger-confirm"
                : "primary"
            }
            disabled={
              busy ||
              (action.kind === "link"
                ? filteredNotes.length === 0
                : action.kind !== "delete" &&
                  action.kind !== "reload-note" &&
                  !value.trim())
            }
          >
            {busy ? "Working…" : confirm}
          </button>
        </div>
      </form>
    </div>
  );
}

function CaptureInspector({
  detail,
  focusAnnotationRequest,
  onAnnotate,
  onDelete,
  onPromote,
  onLink,
  onOpenNote,
}: {
  detail: CaptureDetail;
  focusAnnotationRequest: number;
  onAnnotate: (value: string) => Promise<void>;
  onDelete: () => void;
  onPromote: () => void;
  onLink: () => void;
  onOpenNote: (path: string) => void;
}) {
  const [annotation, setAnnotation] = useState(detail.record.annotation);
  const [annotationError, setAnnotationError] = useState("");
  const [savingAnnotation, setSavingAnnotation] = useState(false);
  const annotationRef = useRef<HTMLTextAreaElement>(null);
  useEffect(
    () => setAnnotation(detail.record.annotation),
    [detail.record.id, detail.record.annotation],
  );
  useEffect(() => {
    if (focusAnnotationRequest) {
      annotationRef.current?.scrollIntoView({
        behavior: "smooth",
        block: "center",
      });
      annotationRef.current?.focus();
    }
  }, [focusAnnotationRequest, detail.record.id]);
  const saveAnnotation = async () => {
    if (savingAnnotation) return;
    setSavingAnnotation(true);
    setAnnotationError("");
    try {
      await onAnnotate(annotation);
    } catch (error) {
      setAnnotationError(errorText(error));
    } finally {
      setSavingAnnotation(false);
    }
  };
  return (
    <div className="inspector">
      <div className="detail-heading">
        <div>
          <div className="eyebrow">CAPTURED EVIDENCE</div>
          <h2>{detail.record.window_title || detail.record.application}</h2>
          <p>
            {detail.record.application} · {date(detail.record.captured_at)} at{" "}
            {time(detail.record.captured_at)}
          </p>
        </div>
      </div>
      <div className="capture-actions">
        <button onClick={onPromote}>
          ＋ Promote to note <kbd>P</kbd>
        </button>
        <button onClick={onLink}>
          ↗ Link to note <kbd>L</kbd>
        </button>
        <button className="danger" onClick={onDelete}>
          Delete
        </button>
      </div>
      <div className="screenshot">
        <img
          src={detail.screenshot_data_url}
          alt={`Captured ${detail.record.window_title}`}
        />
      </div>
      <div className="section">
        <h3>Source</h3>
        <dl>
          <dt>Application</dt>
          <dd>{detail.record.application}</dd>
          <dt>Executable</dt>
          <dd>{detail.record.executable}</dd>
          <dt>Captured</dt>
          <dd>{detail.record.captured_at}</dd>
          <dt>Bounds</dt>
          <dd>
            {detail.record.bounds.width} × {detail.record.bounds.height} at{" "}
            {detail.record.bounds.x}, {detail.record.bounds.y}
          </dd>
        </dl>
      </div>
      <div className="section">
        <h3>Your annotation</h3>
        <textarea
          ref={annotationRef}
          value={annotation}
          onChange={(e) => setAnnotation(e.target.value)}
          onKeyDown={(event) => {
            if (
              (event.ctrlKey || event.metaKey) &&
              event.key.toLowerCase() === "s"
            ) {
              event.preventDefault();
              void saveAnnotation();
            }
          }}
          placeholder="Why did this matter?"
        />
        <button
          onClick={() => void saveAnnotation()}
          disabled={savingAnnotation}
        >
          {savingAnnotation ? "Saving…" : "Save annotation"}
        </button>
        {annotationError && (
          <p className="inline-error" role="alert">
            {annotationError}
          </p>
        )}
      </div>
      {detail.record.linked_note && (
        <div className="section">
          <h3>Linked knowledge</h3>
          <button
            className="text-link"
            onClick={() => onOpenNote(detail.record.linked_note!)}
          >
            ▧ {detail.record.linked_note}
          </button>
        </div>
      )}
      <div className="section">
        <h3>Extracted locally</h3>
        {detail.derivatives.length ? (
          detail.derivatives.map((d) => (
            <div className="extract" key={d.kind}>
              <small>
                {d.extractor} · {d.created_at}
              </small>
              <pre>{d.text}</pre>
            </div>
          ))
        ) : (
          <p className="muted">No text could be extracted yet.</p>
        )}
      </div>
    </div>
  );
}

export function SearchOverlay() {
  const [query, setQuery] = useState("");
  const [scope, setScope] = useState<Scope>("All");
  const [hits, setHits] = useState<SearchHit[]>([]);
  const [activeHit, setActiveHit] = useState(0);
  const [error, setError] = useState("");
  const input = useRef<HTMLInputElement>(null);
  useEffect(() => {
    const focusInput = () => input.current?.focus();
    focusInput();
    window.addEventListener("focus", focusInput);
    return () => window.removeEventListener("focus", focusInput);
  }, []);
  useEffect(() => {
    let active = true;
    const timer = window.setTimeout(() => {
      void api
        .search(query, scope)
        .then((results) => {
          if (active) setHits(results);
        })
        .catch((e) => {
          if (active) setError(errorText(e));
        });
    }, 120);
    return () => {
      active = false;
      window.clearTimeout(timer);
    };
  }, [query, scope]);
  useEffect(() => setActiveHit(0), [query, scope]);
  useEffect(() => {
    const onKey = (event: KeyboardEvent) => {
      if (event.key === "Escape") {
        void api.hideOverlay();
        setQuery("");
      }
      if (event.key === "ArrowDown" || event.key === "ArrowUp") {
        event.preventDefault();
        setActiveHit((index) =>
          Math.max(
            0,
            Math.min(
              hits.length - 1,
              index + (event.key === "ArrowDown" ? 1 : -1),
            ),
          ),
        );
      }
      if (
        event.key === "Enter" &&
        hits[activeHit] &&
        document.activeElement === input.current
      ) {
        event.preventDefault();
        void api.openOverlayResult(hits[activeHit].kind, hits[activeHit].id);
      }
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [hits, activeHit]);
  return (
    <div className="overlay-shell">
      <div className="search-input">
        ⌕{" "}
        <input
          ref={input}
          placeholder="Search Ritual…"
          value={query}
          onChange={(e) => setQuery(e.target.value)}
        />
        <button onClick={() => void api.hideOverlay()}>Esc</button>
      </div>
      <div className="scope-row">
        {(["All", "Recall", "Knowledge"] as Scope[]).map((item) => (
          <button
            key={item}
            className={scope === item ? "selected" : ""}
            onClick={() => setScope(item)}
          >
            {item}
          </button>
        ))}
      </div>
      <div className="search-results">
        {hits.map((hit, index) => (
          <button
            key={`${hit.kind}-${hit.id}`}
            className={index === activeHit ? "active-result" : ""}
            onMouseEnter={() => setActiveHit(index)}
            onClick={() => void api.openOverlayResult(hit.kind, hit.id)}
          >
            <span className="result-kind">
              {hit.kind === "capture" ? "▣" : "▧"}
            </span>
            <span>
              <strong>{hit.title}</strong>
              <small>{hit.subtitle}</small>
              <span>{hit.snippet}</span>
            </span>
          </button>
        ))}
        {!hits.length && (
          <div className="empty-search">
            {error ||
              (query ? "No matches yet." : "Search your captures and notes.")}
          </div>
        )}
      </div>
      <div className="keyboard-hint">
        ↑ ↓ navigate <span>↵ open</span> <span>Esc close</span>
      </div>
    </div>
  );
}

export function CaptureToast() {
  const [capture, setCapture] = useState<CaptureOutcome | null>(null);
  const [error, setError] = useState("");
  const [confirmDelete, setConfirmDelete] = useState(false);
  useEffect(() => {
    let cancelled = false;
    const listener = listen<CaptureOutcome>("capture-committed", (event) => {
      setCapture(event.payload);
      setError("");
      setConfirmDelete(false);
    });
    void listener
      .then(() => api.latestToast())
      .then((latest) => {
        if (!cancelled && latest?.id)
          setCapture((current) => current ?? latest);
      })
      .catch((reason) => setError(errorText(reason)));
    return () => {
      cancelled = true;
      void listener.then((unlisten) => unlisten());
    };
  }, []);
  useEffect(() => {
    if (!capture?.id) return;
    const timer = window.setTimeout(() => {
      void api.hideToast(capture.id!);
      setCapture(null);
    }, 15000);
    return () => window.clearTimeout(timer);
  }, [capture?.id]);
  useEffect(() => {
    const onKey = (event: KeyboardEvent) => {
      if (event.key === "Escape") void api.hideToast(capture?.id ?? undefined);
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [capture?.id]);
  const openCapture = async (annotate: boolean) => {
    if (!capture?.id) return;
    try {
      await api.openToastCapture(capture.id, annotate);
      setCapture(null);
    } catch (reason) {
      setError(errorText(reason));
    }
  };
  const deleteCapture = async () => {
    if (!capture?.id) return;
    try {
      await api.deleteCapture(capture.id);
      await api.hideToast(capture.id);
      setCapture(null);
    } catch (reason) {
      setError(errorText(reason));
    }
  };
  return (
    <div className="capture-toast-window" role="status">
      <div className="capture-toast-heading">
        <strong>✓ Captured {capture?.application ?? "window"}</strong>
        <button
          aria-label="Dismiss"
          onClick={() => void api.hideToast(capture?.id ?? undefined)}
        >
          ×
        </button>
      </div>
      <div className="capture-toast-title">
        {error || capture?.window_title || "Saved locally"}
      </div>
      <div className="capture-toast-buttons">
        {confirmDelete ? (
          <>
            <button onClick={() => setConfirmDelete(false)}>Cancel</button>
            <button
              onClick={() => void deleteCapture()}
              disabled={!capture?.id}
            >
              Confirm delete
            </button>
          </>
        ) : (
          <>
            <button
              onClick={() => void openCapture(true)}
              disabled={!capture?.id}
            >
              Annotate
            </button>
            <button
              onClick={() => void openCapture(false)}
              disabled={!capture?.id}
            >
              Open
            </button>
            <button
              onClick={() => setConfirmDelete(true)}
              disabled={!capture?.id}
            >
              Delete
            </button>
          </>
        )}
      </div>
    </div>
  );
}
