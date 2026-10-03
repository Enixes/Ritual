import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import { listen } from "@tauri-apps/api/event";
import { open } from "@tauri-apps/plugin-dialog";
import { api } from "./api";
import type {
  ArchiveStatus,
  Bounds,
  CaptureDetail,
  CaptureOutcome,
  CaptureRecord,
  Note,
  SearchHit,
  Settings,
} from "./types";

type View = "Today" | "Inbox" | "Notes";
type Scope = "All" | "Recall" | "Knowledge";
const localDate = () => new Date().toLocaleDateString("sv-SE");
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
  const [archiveStatus, setArchiveStatus] = useState<ArchiveStatus | null>(null);
  const [passphrase, setPassphrase] = useState("");
  const [confirmation, setConfirmation] = useState("");
  const [unlocking, setUnlocking] = useState(false);
  const [view, setView] = useState<View>("Today");
  const [records, setRecords] = useState<CaptureRecord[]>([]);
  const [notes, setNotes] = useState<Note[]>([]);
  const [settings, setSettings] = useState<Settings | null>(null);
  const [shortcutWarning, setShortcutWarning] = useState<string | null>(null);
  const [selectedCapture, setSelectedCapture] = useState<CaptureDetail | null>(
    null,
  );
  const [selectedNote, setSelectedNote] = useState<Note | null>(null);
  const [draft, setDraft] = useState("");
  const [query, setQuery] = useState("");
  const [scope, setScope] = useState<Scope>("All");
  const [hits, setHits] = useState<SearchHit[]>([]);
  const [searchOpen, setSearchOpen] = useState(false);
  const [settingsOpen, setSettingsOpen] = useState(false);
  const [ocrStatus, setOcrStatus] = useState("Checking local OCR…");
  const [pending, setPending] = useState<CaptureOutcome | null>(null);
  const [selection, setSelection] = useState<Bounds | null>(null);
  const [notice, setNotice] = useState("");
  const [focusAnnotationId, setFocusAnnotationId] = useState<string | null>(
    null,
  );
  const searchRef = useRef<HTMLInputElement>(null);
  const imageRef = useRef<HTMLImageElement>(null);
  const dragRef = useRef<{ x: number; y: number } | null>(null);
  const selectedCaptureIdRef = useRef<string | null>(null);
  useEffect(() => {
    selectedCaptureIdRef.current = selectedCapture?.record.id ?? null;
  }, [selectedCapture?.record.id]);

  const refresh = useCallback(async () => {
    try {
      const [nextRecords, nextSettings, warning] = await Promise.all([
        api.listCaptures(),
        api.settings(),
        api.shortcutWarning(),
      ]);
      setRecords(nextRecords);
      setSettings(nextSettings);
      setShortcutWarning(warning);
      if (nextSettings.vault) setNotes(await api.listNotes());
      else setNotes([]);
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
    const unlisteners = [
      listen<CaptureOutcome>("capture-pending", (e) => {
        setPending(e.payload);
        setSelection(null);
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
      listen<string>("open-capture", (e) => {
        void showCapture(e.payload);
      }),
      listen<string>("annotate-capture", (e) => {
        void showCapture(e.payload, true);
      }),
      listen<string>("open-note", (e) => {
        void showNote(e.payload);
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
    const timer = window.setTimeout(() => {
      void api
        .search(query, scope)
        .then(setHits)
        .catch((e) => setNotice(errorText(e)));
    }, 120);
    return () => window.clearTimeout(timer);
  }, [query, scope, searchOpen, records, notes]);
  useEffect(() => {
    const onKey = (event: KeyboardEvent) => {
      if (event.key === "Escape") {
        setSearchOpen(false);
        if (pending) {
          void api.finishCapture(false).catch((e) => setNotice(errorText(e)));
        }
        setPending(null);
        setSelection(null);
        setSettingsOpen(false);
      }
      if ((event.ctrlKey || event.metaKey) && event.key.toLowerCase() === "k") {
        event.preventDefault();
        setSearchOpen(true);
      }
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [pending]);
  useEffect(() => {
    if (notice) {
      const id = window.setTimeout(() => setNotice(""), 5000);
      return () => window.clearTimeout(id);
    }
  }, [notice]);

  const today = useMemo(
    () => records.filter((r) => r.captured_at.slice(0, 10) === localDate()),
    [records],
  );
  const inbox = useMemo(() => records.filter((r) => !r.linked_note), [records]);
  const items = view === "Today" ? today : inbox;
  const invokeCapture = async (region: boolean) => {
    try {
      const result = region
        ? await api.captureRegion()
        : await api.captureWindow();
      if (result.status === "ask" || result.status === "select-region")
        setPending(result);
      else if (result.status !== "committed")
        setNotice(`Capture ${result.status}`);
      else await refresh();
    } catch (e) {
      setNotice(errorText(e));
    }
  };
  const showCapture = async (id: string, annotate = false) => {
    try {
      setSelectedCapture(await api.getCapture(id));
      setFocusAnnotationId(annotate ? id : null);
      setSelectedNote(null);
      setSearchOpen(false);
    } catch (e) {
      setNotice(errorText(e));
    }
  };
  const showNote = async (path: string) => {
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
    try {
      const note = await api.saveNote(selectedNote.path, draft);
      setSelectedNote(note);
      await refresh();
      setNotice("Note saved");
    } catch (e) {
      setNotice(errorText(e));
    }
  };
  const createNote = async () => {
    const title = window.prompt("Note title");
    if (!title) return;
    const path = `${title.replace(/[^\p{L}\p{N} _-]/gu, "-").trim()}.md`;
    try {
      const note = await api.saveNote(path, `# ${title}\n\n`);
      await refresh();
      await showNote(note.path);
    } catch (e) {
      setNotice(errorText(e));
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
      if (result.status === "committed") await refresh();
    } catch (e) {
      setNotice(errorText(e));
      setPending(null);
      setSelection(null);
    }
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
    else void showNote(hit.id);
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
          <h1>{archiveStatus?.needs_setup ? "Create your archive" : "Unlock Ritual"}</h1>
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
                autoComplete={archiveStatus.needs_setup ? "new-password" : "current-password"}
                value={passphrase}
                onChange={(event) => setPassphrase(event.target.value)}
              />
              {archiveStatus.needs_setup && (
                <>
                  <label htmlFor="archive-confirmation">Confirm passphrase</label>
                  <input
                    id="archive-confirmation"
                    type="password"
                    autoComplete="new-password"
                    value={confirmation}
                    onChange={(event) => setConfirmation(event.target.value)}
                  />
                </>
              )}
              <button className="primary" type="submit" disabled={unlocking || !passphrase}>
                {unlocking
                  ? "Unlocking…"
                  : archiveStatus.needs_setup
                    ? "Create encrypted archive"
                    : "Unlock archive"}
              </button>
            </>
          )}
          {notice && <p className="unlock-error" role="alert">{notice}</p>}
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
          {(["Today", "Inbox", "Notes"] as View[]).map((name) => (
            <button
              key={name}
              className={view === name ? "active" : ""}
              onClick={() => {
                setView(name);
                setSelectedCapture(null);
                setSelectedNote(null);
              }}
            >
              <span>
                {name === "Today" ? "◷" : name === "Inbox" ? "▤" : "▧"}
              </span>
              {name}
              {name === "Inbox" && <em>{inbox.length}</em>}
            </button>
          ))}
        </nav>
        <button className="sidebar-search" onClick={() => setSearchOpen(true)}>
          ⌕ <span>Search everything</span>
          <kbd>Ctrl K</kbd>
        </button>
        <div className="sidebar-bottom">
          <span className={`status-dot ${settings?.paused ? "paused" : ""}`} />
          {settings?.paused ? "Capture paused" : "Local & private"}
          <button onClick={() => setSettingsOpen(true)}>⚙</button>
        </div>
      </aside>
      <main className="main">
        <header className="topbar">
          <div className="breadcrumb">
            Ritual <span>/</span> {view}
          </div>
          <div className="top-actions">
            <button className="quiet" onClick={() => void invokeCapture(true)}>
              Select region
            </button>
            <button
              className="primary"
              onClick={() => void invokeCapture(false)}
            >
              ＋ Capture window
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
        <div className="workspace">
          <section className="list-pane">
            <div className="pane-header">
              <div className="eyebrow">
                {view === "Today"
                  ? new Date().toLocaleDateString([], {
                      weekday: "long",
                      month: "long",
                      day: "numeric",
                    })
                  : view === "Inbox"
                    ? "CAPTURE FIRST, THINK LATER"
                    : settings?.vault
                      ? "YOUR MARKDOWN VAULT"
                      : "NO VAULT OPEN"}
              </div>
              <h1>{view}</h1>
              <p>
                {view === "Today"
                  ? "A clear record of what you captured today."
                  : view === "Inbox"
                    ? "Unprocessed captures waiting for your thoughts."
                    : "Ideas and knowledge you chose to keep."}
              </p>
            </div>
            {view === "Notes" ? (
              <>
                <div className="list-toolbar">
                  <button onClick={() => void createNote()}>＋ New note</button>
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
                    {view === "Today"
                      ? "No captures today yet."
                      : "Your inbox is clear."}
                    <br />
                    <span>Use the capture button or your global shortcut.</span>
                  </div>
                )}
              </>
            )}
          </section>
          <section className="detail-pane">
            {selectedCapture ? (
              <CaptureInspector
                detail={selectedCapture}
                notes={notes}
                focusAnnotation={
                  focusAnnotationId === selectedCapture.record.id
                }
                onAnnotate={async (annotation) => {
                  await api.annotate(selectedCapture.record.id, annotation);
                  await showCapture(selectedCapture.record.id);
                  await refresh();
                }}
                onDelete={async () => {
                  await api.deleteCapture(selectedCapture.record.id);
                  setSelectedCapture(null);
                  await refresh();
                }}
                onPromote={async (title) => {
                  const note = await api.promote(
                    selectedCapture.record.id,
                    title,
                  );
                  await refresh();
                  await showNote(note.path);
                }}
                onLink={async (path) => {
                  await api.link(selectedCapture.record.id, path);
                  await showCapture(selectedCapture.record.id);
                  await refresh();
                }}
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
                  <button
                    className="primary"
                    onClick={() => void saveCurrentNote()}
                  >
                    Save note
                  </button>
                </div>
                <textarea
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
            ) : view === "Today" ? (
              <TodayDashboard
                records={today}
                notes={notes}
                vault={!!settings?.vault}
                onOpenNote={(path) => void showNote(path)}
              />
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
          <div className="search-modal">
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
              {hits.map((hit) => (
                <button
                  key={`${hit.kind}-${hit.id}`}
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
          </div>
        </div>
      )}
      {pending && (
        <div className="modal-backdrop">
          <div className="capture-modal">
            <div className="eyebrow">
              {pending.status === "ask" ? "APP PERMISSION" : "SELECT REGION"}
            </div>
            <h2>
              {pending.status === "ask"
                ? `Capture ${pending.application}?`
                : "Drag over the area to keep"}
            </h2>
            <p>{pending.window_title}</p>
            {pending.preview && (
              <div className="region-preview">
                <img
                  ref={imageRef}
                  src={pending.preview}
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
          <div className="settings-modal">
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
                <strong>App permissions</strong>
                <button
                  onClick={() => {
                    const exe = window.prompt(
                      "Executable path (for example C:\\Program Files\\Browser\\browser.exe)",
                    );
                    if (exe)
                      void updateSettings({
                        ...settings,
                        app_policies: {
                          ...settings.app_policies,
                          [exe.toLowerCase()]: "ask",
                        },
                      });
                  }}
                >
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
    </div>
  );
}

function CaptureInspector({
  detail,
  notes,
  focusAnnotation,
  onAnnotate,
  onDelete,
  onPromote,
  onLink,
  onOpenNote,
}: {
  detail: CaptureDetail;
  notes: Note[];
  focusAnnotation: boolean;
  onAnnotate: (value: string) => Promise<void>;
  onDelete: () => Promise<void>;
  onPromote: (title: string) => Promise<void>;
  onLink: (path: string) => Promise<void>;
  onOpenNote: (path: string) => void;
}) {
  const [annotation, setAnnotation] = useState(detail.record.annotation);
  const annotationRef = useRef<HTMLTextAreaElement>(null);
  useEffect(
    () => setAnnotation(detail.record.annotation),
    [detail.record.id, detail.record.annotation],
  );
  useEffect(() => {
    if (focusAnnotation) {
      annotationRef.current?.scrollIntoView({
        behavior: "smooth",
        block: "center",
      });
      annotationRef.current?.focus();
    }
  }, [focusAnnotation, detail.record.id]);
  const promote = () => {
    const title = window.prompt(
      "New note title",
      detail.record.window_title || detail.record.application,
    );
    if (title) void onPromote(title);
  };
  const link = () => {
    const path = window.prompt(
      `Link to note path:\n${notes
        .map((n) => n.path)
        .slice(0, 15)
        .join("\n")}`,
    );
    if (path) void onLink(path);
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
        <button onClick={promote}>＋ Promote to note</button>
        <button onClick={link}>↗ Link to note</button>
        <button
          className="danger"
          onClick={() => {
            if (
              window.confirm(
                "Delete this capture, image, extracted text, and search entries?",
              )
            )
              void onDelete();
          }}
        >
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
          placeholder="Why did this matter?"
        />
        <button onClick={() => void onAnnotate(annotation)}>
          Save annotation
        </button>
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
  const [error, setError] = useState("");
  const input = useRef<HTMLInputElement>(null);
  useEffect(() => {
    const focusInput = () => input.current?.focus();
    focusInput();
    window.addEventListener("focus", focusInput);
    return () => window.removeEventListener("focus", focusInput);
  }, []);
  useEffect(() => {
    const timer = window.setTimeout(() => {
      void api
        .search(query, scope)
        .then(setHits)
        .catch((e) => setError(errorText(e)));
    }, 120);
    return () => window.clearTimeout(timer);
  }, [query, scope]);
  useEffect(() => {
    const onKey = (event: KeyboardEvent) => {
      if (event.key === "Escape") {
        void api.hideOverlay();
        setQuery("");
      }
      if (
        event.key === "Enter" &&
        hits[0] &&
        document.activeElement === input.current
      )
        void api.openOverlayResult(hits[0].kind, hits[0].id);
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [hits]);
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
        {hits.map((hit) => (
          <button
            key={`${hit.kind}-${hit.id}`}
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
    </div>
  );
}

export function CaptureToast() {
  const [capture, setCapture] = useState<CaptureOutcome | null>(null);
  const [error, setError] = useState("");
  useEffect(() => {
    let cancelled = false;
    const listener = listen<CaptureOutcome>("capture-committed", (event) => {
      setCapture(event.payload);
      setError("");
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
    if (!window.confirm("Delete this capture and its extracted text?")) return;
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
        <button onClick={() => void openCapture(true)} disabled={!capture?.id}>
          Annotate
        </button>
        <button onClick={() => void openCapture(false)} disabled={!capture?.id}>
          Open
        </button>
        <button onClick={() => void deleteCapture()} disabled={!capture?.id}>
          Delete
        </button>
      </div>
    </div>
  );
}

function TodayDashboard({
  records,
  notes,
  vault,
  onOpenNote,
}: {
  records: CaptureRecord[];
  notes: Note[];
  vault: boolean;
  onOpenNote: (path: string) => void;
}) {
  const todaysNotes = notes.filter(
    (note) =>
      note.modified_at &&
      new Date(note.modified_at).toLocaleDateString("sv-SE") === localDate(),
  );
  const dailyPath = `Daily/${localDate()}.md`;
  return (
    <div className="today-dashboard">
      <div className="eyebrow">DAILY HUB</div>
      <h2>
        {new Date().toLocaleDateString([], {
          weekday: "long",
          month: "long",
          day: "numeric",
        })}
      </h2>
      <p>Your day, grounded in what you captured.</p>
      <div className="today-stats">
        <div>
          <strong>{records.length}</strong>
          <span>captures</span>
        </div>
        <div>
          <strong>{todaysNotes.length}</strong>
          <span>notes touched</span>
        </div>
      </div>
      <div className="section">
        <h3>Today's notes</h3>
        {todaysNotes.length ? (
          todaysNotes.map((note) => (
            <button
              className="today-note"
              key={note.path}
              onClick={() => onOpenNote(note.path)}
            >
              ▧ {note.title}
              <small>{note.path}</small>
            </button>
          ))
        ) : (
          <p className="muted">No notes touched today.</p>
        )}
      </div>
      {vault && records.length > 0 && (
        <div className="section">
          <h3>Daily ledger</h3>
          <p className="muted">
            This section is generated from your captures and updates after
            annotation or deletion.
          </p>
          <button className="today-note" onClick={() => onOpenNote(dailyPath)}>
            ↗ Open {dailyPath}
          </button>
        </div>
      )}
    </div>
  );
}
