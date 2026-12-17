import {
  Ledger,
  HistoryPanel,
  useToday,
  destinations,
  type Destination,
  type Version,
} from "./Ledger";
import { localDay } from "./dates";
import { VoiceSettings, VoiceDrafts } from "./Voice";
import { InsightSettings } from "./InsightSettings";
import { useInsights } from "./useInsights";
import { useEffect, useLayoutEffect, useRef, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { open } from "@tauri-apps/plugin-dialog";
import type { EditorView } from "@codemirror/view";
import type { Note } from "../types";
import { blank, fromNote, remember, restore, type Page } from "./session";
import { Editor } from "./Editor";
import { SetupSteps, SetupWizard } from "./SetupWizard";
import { Icon, HandwrittenR } from "./Icons";
import {
  AppearanceSettings,
  useAppearance,
  useMarginMarks,
} from "./Appearance";
import "./writing.css";
import "./themes.css";

type Workspace = {
  setup_version: number;
  vault: string;
  shortcut: string;
  warning: string | null;
  available: boolean;
};
const day = new Intl.DateTimeFormat(undefined, {
  weekday: "long",
  month: "long",
  day: "numeric",
});
const when = new Intl.DateTimeFormat(undefined, {
  month: "short",
  day: "numeric",
});
const titleFor = (path: string | null) =>
  path?.split("/").pop()?.replace(/\.md$/, "") || "New note";
const ordered = (notes: Note[]) =>
  notes.sort(
    (a, b) =>
      b.modified_at.localeCompare(a.modified_at) ||
      a.path.localeCompare(b.path),
  );
const shortcutLabel = (key: string) =>
  key
    .replace(/Control|Ctrl/i, "⌃")
    .replace(/Alt|Option/i, "⌥")
    .replace(/Shift/i, "⇧")
    .replace(/Command|Super|Meta/i, "⌘")
    .replaceAll("+", "");

export function Writing({ quick }: { quick: boolean }) {
  const [view, setView] = useState<Destination>(quick ? "Notes" : "Today");
  const [selectedDay, setSelectedDay] = useState(() => localDay());
  const [history, setHistory] = useState<{
    path: string;
    initial?: Version;
  } | null>(null);
  const [ledgerWarning, setLedgerWarning] = useState("");
  const [workspace, setWorkspace] = useState<Workspace | null>(null),
    currentFolder = useRef<Workspace | null>(null);
  const [notes, setNotes] = useState<Note[]>([]),
    [query, setQuery] = useState("");
  const [sidebar, setSidebar] = useState(
    () => localStorage.getItem("ritual.sidebar") !== "closed",
  );
  const [opening, setOpening] = useState<
    "waiting" | "drawing" | "settling" | "done"
  >(quick ? "done" : "waiting");
  const [error, setError] = useState(""),
    [conflict, setConflict] = useState(false),
    [status, setStatus] = useState("");
  const [revisitSetup, setRevisitSetup] = useState(false);
  const [setupStep, setSetupStep] = useState(0);
  const [leavingSetup, setLeavingSetup] = useState(false);
  const setupPanel = useRef<HTMLElement>(null);
  const setupActive =
    !quick && (workspace?.setup_version === 0 || revisitSetup);
  const today = useToday();
  const insights = useInsights(
    !quick && !setupActive && workspace?.available ? workspace.vault : null,
    today,
    notes,
  );
  const [settings, setSettings] = useState(false),
    [shortcut, setShortcut] = useState("");
  const [epoch, setEpoch] = useState(0),
    [, render] = useState(0);
  const page = useRef<Page>(blank()),
    editor = useRef<EditorView | null>(null),
    search = useRef<HTMLInputElement>(null);
  const timer = useRef(0),
    queue = useRef(Promise.resolve()),
    busy = useRef(false),
    generation = useRef(0);
  const { display, change } = useAppearance(setError);
  const [selectedRow, setSelectedRow] = useState<HTMLButtonElement | null>(
    null,
  );
  const mark = useMarginMarks(
    Boolean(!setupActive && display?.animateMargins && !display.reduceMotion),
    quick,
    sidebar ? selectedRow : null,
    display?.theme ?? "warm-paper",
  );
  const presented = useRef(false);
  useEffect(() => {
    if (display?.reduceMotion) setOpening("done");
    if (!display || (!workspace && !error) || presented.current) return;
    presented.current = true;
    void invoke<boolean>("writing_window_ready")
      .then((quiet) => {
        setOpening((phase) =>
          phase === "waiting" &&
          !quiet &&
          !display.reduceMotion &&
          !window.matchMedia("(prefers-reduced-motion: reduce)").matches
            ? "drawing"
            : "done",
        );
      })
      .catch((e) => {
        setOpening("done");
        setError(String(e));
      });
  }, [display, workspace, error]);
  const openingMark = useRef<HTMLSpanElement>(null);
  const sidebarMark = useRef<HTMLSpanElement>(null);
  useLayoutEffect(() => {
    if (!leavingSetup) return;
    const panel = setupPanel.current;
    const reduced = window.matchMedia("(prefers-reduced-motion: reduce)");
    const finish = () => setLeavingSetup(false);
    if (!panel || reduced.matches || display?.reduceMotion) {
      finish();
      return;
    }
    const fade = panel.animate([{ opacity: 1 }, { opacity: 0 }], {
      duration: 420,
      easing: "cubic-bezier(.32,0,.2,1)",
      fill: "forwards",
    });
    fade.finished.then(finish, () => {});
    reduced.addEventListener("change", finish);
    return () => {
      reduced.removeEventListener("change", finish);
      fade.cancel();
    };
  }, [leavingSetup, display?.reduceMotion]);
  const wasInSetup = useRef(false);
  useLayoutEffect(() => {
    if (!setupActive && wasInSetup.current) editor.current?.focus();
    wasInSetup.current = setupActive;
  }, [setupActive]);
  useLayoutEffect(() => {
    const start = openingMark.current,
      end = sidebarMark.current;
    if (opening !== "settling" || (!sidebar && !setupActive) || !start || !end)
      return;
    // Measure the stationary wrappers. The inner signature moves independently.
    const align = () => {
      const from = start.getBoundingClientRect(),
        to = end.getBoundingClientRect();
      start.style.setProperty("--land-x", to.x - from.x + "px");
      start.style.setProperty("--land-y", to.y - from.y + "px");
      start.style.setProperty("--land-scale", String(to.width / from.width));
    };
    align();
    window.addEventListener("resize", align);
    return () => window.removeEventListener("resize", align);
  }, [opening, sidebar, setupActive]);
  const channel = quick ? "quick" : "main";
  function key(folder: string) {
    return "ritual.writing." + channel + ":" + folder;
  }
  function persist() {
    const w = currentFolder.current;
    if (w)
      try {
        localStorage.setItem(key(w.vault), remember(page.current));
      } catch {
        setError(
          "Draft recovery storage is full. Save this note before closing Ritual.",
        );
      }
  }
  function replace(next: Page) {
    page.current = next;
    setEpoch((v) => v + 1);
    setConflict(false);
    setError("");
    setStatus(next.path ? "Saved" : "");
    persist();
  }
  function enqueue(action: () => Promise<void>) {
    const task = queue.current.then(action);
    queue.current = task.catch(() => {});
    return task;
  }
  function run(action: () => Promise<void>) {
    return enqueue(action).catch((e: unknown) => {
      const message = String(e);
      if (message.includes("folder is unavailable") && currentFolder.current) {
        const missing = { ...currentFolder.current, available: false };
        currentFolder.current = missing;
        setWorkspace(missing);
      }
      setError(message);
    });
  }
  async function refresh() {
    const w = currentFolder.current;
    if (!w?.available || quick) return;
    const seq = ++generation.current;
    const rows = await invoke<Note[]>("writing_list", {
      folder: w.vault,
      editing: latest.current.view === "Notes" ? page.current.path : null,
    });
    if (currentFolder.current === w && seq === generation.current) {
      setNotes(ordered(rows));
      const current = page.current;
      const row = rows.find((n) => n.path === current.path);
      if (
        latest.current.view !== "Notes" &&
        row &&
        current.base === current.text &&
        row.content !== current.base
      ) {
        replace({
          ...fromNote(row),
          caret: current.caret,
          scroll: current.scroll,
        });
      }
      setLedgerWarning((await invoke<string | null>("ledger_status")) || "");
    }
  }
  async function load() {
    const w = await invoke<Workspace>("writing_workspace");
    const rows =
      w.available && !quick
        ? await invoke<Note[]>("writing_list", { folder: w.vault })
        : [];
    const restored = restore(localStorage.getItem(key(w.vault)), rows);
    if (!quick) {
      setLedgerWarning((await invoke<string | null>("ledger_status")) || "");
      setView(restored.page.text !== restored.page.base ? "Notes" : "Today");
      setHistory(null);
    }
    currentFolder.current = w;
    setWorkspace(w);
    setShortcut(w.shortcut);
    setNotes(ordered(rows));
    if (restored.moved && !quick && w.available) {
      setSidebar(true);
    }
    replace(restored.page);
    if (restored.page.text !== restored.page.base && w.available && !quick)
      schedule();
  }
  async function save(copy = false) {
    clearTimeout(timer.current);
    const w = currentFolder.current,
      p = page.current;
    if (!w) return;
    if (!copy && (p.text === p.base || (!p.path && !p.text.trim()))) return;
    if (!w.available)
      throw new Error("Locate the notes folder to save this draft.");
    const content = p.text;
    setStatus("Saving…");
    try {
      const saved = await invoke<Note>("writing_save", {
        folder: w.vault,
        path: copy ? null : p.path,
        content,
        expected: p.base,
      });
      p.path = saved.path;
      p.base = saved.content;
      persist();
      setConflict(false);
      setError("");
      setStatus(p.text === p.base ? "Saved" : "Editing");
      render((n) => n + 1);
    } catch (e) {
      const message = String(e);
      if (p.path && /outside Ritual|No such file/i.test(message))
        setConflict(true);
      setStatus("Draft retained");
      throw e;
    }
  }
  function schedule() {
    clearTimeout(timer.current);
    timer.current = window.setTimeout(() => {
      void run(() => save());
    }, 650);
  }
  // Keyboard commands, timers, and window events all use this same queue.
  // Finish edits that arrived while the preceding disk write was in flight.
  async function flush() {
    do {
      await save();
    } while (
      page.current.text !== page.current.base &&
      (page.current.path || page.current.text.trim())
    );
  }
  async function navigate(next: Destination, day?: string) {
    await flush();
    setSettings(false);
    if (next === "Calendar") setSelectedDay(day || localDay());
    setView(next);
    if (next !== "Notes" && view === "Notes")
      requestAnimationFrame(() => void run(latest.current.refresh));
    if (next === "Notes") requestAnimationFrame(() => editor.current?.focus());
  }
  async function changePage(path?: string, line?: number) {
    await flush();
    const w = currentFolder.current;
    if (!w) return;
    const p = page.current;
    const n = path
      ? await invoke<Note>("writing_read", { folder: w.vault, path })
      : null;
    if (p.base !== p.text && (p.path || p.text.trim())) await flush();
    const next = n ? fromNote(n) : blank();
    if (n && line !== undefined) {
      next.caret = n.content
        .replace(/\r\n?/g, "\n")
        .split("\n")
        .slice(0, line)
        .reduce((sum, s) => sum + s.length + 1, 0);
      next.scroll = -1;
    }
    setView("Notes");
    setSettings(false);
    replace(next);
    setQuery("");
    if (p.path?.startsWith("Daily/") && p.path !== path)
      requestAnimationFrame(() => void run(latest.current.refresh));
  }
  async function choose() {
    const w = currentFolder.current;
    const selected = await open({
      directory: true,
      multiple: false,
      title: w?.available ? "Open Notes Folder" : "Locate Notes Folder",
    });
    if (!selected || !w) return;
    if (w.available) await flush();
    const pending =
      page.current.text !== page.current.base ? { ...page.current } : null;
    await invoke("writing_folder", { path: selected });
    if (pending && !w.available && pending.text.trim()) {
      // Save the recovered text independently of the destination folder's draft.
      const destination = await invoke<Workspace>("writing_workspace");
      await invoke("writing_save", {
        folder: destination.vault,
        path: null,
        content: pending.text,
        expected: "",
      });
      localStorage.removeItem(key(w.vault));
    }
    await load();
    setSettings(false);
  }
  async function applyShortcut(value: string) {
    await invoke("writing_shortcut", { value });
    const w = await invoke<Workspace>("writing_workspace");
    currentFolder.current = w;
    setWorkspace(w);
    setShortcut(w.shortcut);
  }
  async function finishSetup(transition: boolean) {
    await invoke("finish_writing_setup");
    setLeavingSetup(transition && !display?.reduceMotion);
    const w = currentFolder.current;
    if (w) {
      const completed = { ...w, setup_version: Math.max(1, w.setup_version) };
      currentFolder.current = completed;
      setWorkspace(completed);
    }
    setRevisitSetup(false);
  }
  function toggleSidebar() {
    setSidebar((open) => {
      localStorage.setItem("ritual.sidebar", open ? "closed" : "open");
      return !open;
    });
  }
  async function dismiss(quit = false) {
    if (!quick) await flush();
    persist();
    await invoke("writing_dismiss", { quit });
  }
  async function commitQuick() {
    if (busy.current) return;
    busy.current = true;
    try {
      await flush();
      replace(blank());
      await dismiss();
    } finally {
      busy.current = false;
    }
  }
  const latest = useRef({
    view,
    navigate,
    refresh,
    load,
    dismiss,
    commitQuick,
    setupActive,
    changePage,
    flush,
  });
  latest.current = {
    view,
    navigate,
    refresh,
    load,
    dismiss,
    commitQuick,
    setupActive,
    changePage,
    flush,
  };
  useEffect(() => {
    const unsubs = [
      listen("library-changed", () => void run(latest.current.refresh)),
      listen("folder-changed", () => void run(latest.current.load)),
      listen<string>("writing-action", ({ payload }) => {
        if (latest.current.setupActive) return;
        if (payload === "new-page") void run(() => latest.current.changePage());
        if (payload === "choose-folder") void run(choose);
        if (payload === "save-page")
          void run(quick ? latest.current.commitQuick : latest.current.flush);
      }),
      listen("quick-focus", () => editor.current?.focus()),
      listen<boolean>(
        "writing-close",
        (e) => void run(() => latest.current.dismiss(e.payload)),
      ),
    ];
    void run(load);
    const onFocus = () => {
      if (currentFolder.current) void run(latest.current.refresh);
    };
    const keys = (e: KeyboardEvent) => {
      if (
        e.isComposing ||
        latest.current.setupActive ||
        document.querySelector("dialog[open]")
      )
        return;
      const mod = e.metaKey && !e.ctrlKey && !e.altKey;
      if (quick && (e.key === "Escape" || (mod && e.key === "Enter"))) {
        e.preventDefault();
        void run(
          e.key === "Escape"
            ? () => latest.current.dismiss()
            : latest.current.commitQuick,
        );
        return;
      }
      if (!mod || e.shiftKey) return;
      if (!quick && /^[1-4]$/.test(e.key)) {
        e.preventDefault();
        void run(() =>
          latest.current.navigate(destinations[Number(e.key) - 1]),
        );
        return;
      }
      switch (e.key.toLowerCase()) {
        case "s":
          e.preventDefault();
          void run(quick ? latest.current.commitQuick : latest.current.flush);
          break;
        case "n":
          if (!quick) {
            e.preventDefault();
            void run(() => latest.current.changePage());
          }
          break;
        case "f":
          if (!quick) {
            e.preventDefault();
            setSidebar(true);
            requestAnimationFrame(() => search.current?.focus());
          }
          break;
        case ",":
          if (!quick) {
            e.preventDefault();
            setSettings((v) => !v);
          }
          break;
      }
    };
    const poll = window.setInterval(() => {
      const w = currentFolder.current;
      if (!quick && w?.available && !document.hidden) {
        void run(async () => {
          if (await invoke<boolean>("ledger_poll", { folder: w.vault }))
            await latest.current.refresh();
        });
      }
    }, 15000);
    window.addEventListener("keydown", keys, true);
    window.addEventListener("focus", onFocus);
    return () => {
      clearInterval(poll);
      clearTimeout(timer.current);
      for (const u of unsubs) void u.then((f) => f());
      window.removeEventListener("keydown", keys, true);
      window.removeEventListener("focus", onFocus);
    };
  }, []);
  const p = page.current;
  const filtered = notes.filter((n) =>
    (n.path + " " + n.content)
      .toLocaleLowerCase()
      .includes(query.trim().toLocaleLowerCase()),
  );
  const words = p.text.trim() ? p.text.trim().split(/\s+/u).length : 0;
  const folderName = workspace?.vault.split("/").pop() || "Notes";
  const alert = error || workspace?.warning;
  const noteEditor = workspace && (
    <Editor
      folder={workspace?.vault}
      key={epoch}
      initial={p.text}
      caret={p.caret}
      scroll={p.scroll}
      focus={!setupActive && (!quick || document.hasFocus())}
      quick={quick}
      onOpenLink={(path) => void run(() => changePage(path))}
      onReady={(v) => {
        editor.current = v;
      }}
      onEdit={(text) => {
        page.current.text = text;
        setOpening("done");
        setStatus("Editing");
        persist();
        render((n) => n + 1);
        if (!quick && !conflict) schedule();
      }}
      onPosition={(caret, scroll) => {
        page.current.caret = caret;
        page.current.scroll = scroll;
        persist();
      }}
    />
  );
  function enterWorkspace() {
    setOpening("done");
    setLeavingSetup(false);
  }
  return (
    <div
      data-entering-note={leavingSetup}
      data-opening={opening}
      data-setup={setupActive}
      data-marks={!!display?.animateMargins}
      onKeyDownCapture={
        opening !== "done" || leavingSetup ? enterWorkspace : undefined
      }
      onPointerDownCapture={
        opening !== "done" || leavingSetup ? enterWorkspace : undefined
      }
      className={
        "ritual-window" +
        (quick ? " quick-window" : "") +
        (sidebar || setupActive ? "" : " collapsed")
      }
    >
      {opening !== "done" && !display?.reduceMotion && (
        <div className="startup-sheet" aria-hidden="true">
          {opening !== "waiting" && (
            <span
              className="startup-position"
              ref={openingMark}
              onAnimationEnd={(event) => {
                if (
                  event.animationName === "signature-land" ||
                  event.animationName === "signature-dismiss"
                )
                  setOpening("done");
              }}
            >
              <HandwrittenR
                full
                animate={opening === "drawing"}
                onHighlight={() => {
                  void invoke("play_marker_swipe").catch(() => {});
                }}
                onComplete={() => setOpening("settling")}
              />
            </span>
          )}
        </div>
      )}
      {(setupActive || leavingSetup) && workspace && display && (
        <SetupWizard
          panelRef={setupPanel}
          index={setupStep}
          navigate={setSetupStep}
          leaving={leavingSetup}
          previewReady={opening === "done" && setupActive}
          display={display}
          change={(patch) => enqueue(() => change(patch))}
          folder={workspace.vault}
          available={workspace.available}
          chooseFolder={() => enqueue(choose)}
          shortcutLabel={shortcutLabel(workspace.shortcut)}
          warning={workspace.warning}
          applyShortcut={(value) => enqueue(() => applyShortcut(value))}
          finish={(transition) => enqueue(() => finishSetup(transition))}
        />
      )}
      {!quick && (
        <aside className="library" inert={!sidebar && !setupActive}>
          <div className="traffic-space" data-tauri-drag-region />
          <header className="wordmark">
            <span ref={sidebarMark}>
              <HandwrittenR full />
            </span>
          </header>
          {setupActive && <SetupSteps index={setupStep} />}
          <div
            className="destinations"
            role="navigation"
            aria-label="Workspace"
          >
            {destinations.map((name, i) => (
              <button
                key={name}
                onClick={() => void run(() => navigate(name))}
                aria-current={view === name ? "page" : undefined}
              >
                <Icon
                  name={(["today", "note", "tasks", "calendar"] as const)[i]}
                />
                {name}
                <kbd>⌘{i + 1}</kbd>
              </button>
            ))}
          </div>
          <button
            className="new-note"
            onClick={() => void run(() => changePage())}
          >
            <Icon name="new" />
            New note<kbd>⌘N</kbd>
          </button>
          <label className="search-box">
            <Icon name="search" />
            <input
              ref={search}
              aria-label="Search notes"
              placeholder="Search notes"
              value={query}
              onChange={(e) => setQuery(e.target.value)}
            />
            <kbd>⌘F</kbd>
          </label>
          <div className="library-label">
            <span>{query ? "Search results" : "Your notes"}</span>
            <span>{filtered.length}</span>
          </div>
          <nav aria-label="Notes">
            {filtered.map((n) => (
              <button
                key={n.path}
                ref={p.path === n.path ? setSelectedRow : undefined}
                className={
                  "note-row" +
                  (view === "Notes" && p.path === n.path ? " selected" : "")
                }
                aria-current={
                  view === "Notes" && p.path === n.path ? "page" : undefined
                }
                onClick={() => void run(() => changePage(n.path))}
              >
                <span className="row-icon">
                  <Icon name="note" />
                  {p.path === n.path &&
                    display?.theme === "white-paper" &&
                    mark("row")}
                </span>
                <span>
                  <strong>
                    <span className="row-title">
                      {n.title}
                      {p.path === n.path &&
                        display?.theme !== "white-paper" &&
                        mark("row")}
                    </span>
                  </strong>
                  <small>
                    {n.path.includes("/")
                      ? n.path.slice(0, n.path.lastIndexOf("/"))
                      : when.format(new Date(n.modified_at || 0))}
                  </small>
                </span>
              </button>
            ))}
            {!filtered.length && (
              <p>
                {query
                  ? "No matching notes"
                  : "Your saved notes will appear here."}
              </p>
            )}
          </nav>
          <button
            className="library-folder"
            onClick={() => setSettings((v) => !v)}
          >
            <Icon name="folder" />
            <span>{folderName}</span>
            <Icon name="sliders" />
          </button>
        </aside>
      )}
      <main className="paper" inert={setupActive}>
        <header className="paper-bar" data-tauri-drag-region>
          {!quick ? (
            <>
              <button
                className="icon-button"
                title="Toggle sidebar"
                aria-label="Toggle sidebar"
                onClick={toggleSidebar}
              >
                <Icon name="side" />
              </button>
              <span className="crumb">
                {view}
                {view === "Notes" && (
                  <>
                    {" "}
                    <Icon name="chevron" /> {titleFor(p.path)}
                  </>
                )}
              </span>
              {view === "Notes" && p.path && (
                <button
                  className="history-trigger"
                  title="Writing history"
                  onClick={() =>
                    void run(async () => {
                      await flush();
                      setHistory({ path: page.current.path! });
                    })
                  }
                >
                  <Icon name="history" />
                  History
                </button>
              )}
              <button
                className="icon-button align-end"
                title="Writing settings"
                aria-label="Writing settings"
                onClick={() => setSettings((v) => !v)}
              >
                <Icon name="sliders" />
              </button>
            </>
          ) : (
            <span className="quick-title">
              <HandwrittenR />
              <span className="mark-anchor">
                Quick Note{mark("quick-title")}
              </span>
            </span>
          )}
        </header>
        {settings && !quick && (
          <section className="settings-sheet" aria-label="Writing settings">
            <div className="sheet-head">
              <strong>Writing settings</strong>
              <button
                className="icon-button"
                aria-label="Close settings"
                onClick={() => {
                  setSettings(false);
                  editor.current?.focus();
                }}
              >
                <Icon name="hide" />
              </button>
            </div>
            {display && (
              <AppearanceSettings
                display={display}
                change={(patch) => void run(() => change(patch))}
              />
            )}
            <span>Notes folder</span>
            <small>{workspace?.vault}</small>
            <small>
              Daily notes live in Daily/. Earlier versions stay in
              .ritual/history, even after a note is deleted. They may sync with
              your folder.
            </small>
            <div className="setting-actions">
              <button onClick={() => void run(choose)}>
                Open Existing Folder…
              </button>
              <button onClick={() => void run(() => invoke("writing_reveal"))}>
                Reveal in Finder
              </button>
            </div>
            <label>
              Quick Note shortcut
              <input
                value={shortcut}
                onChange={(e) => setShortcut(e.target.value)}
                placeholder="Ctrl+Alt+N"
              />
            </label>
            <button
              onClick={() =>
                void run(async () => {
                  await applyShortcut(shortcut);
                  setError("");
                  setSettings(false);
                })
              }
            >
              Apply shortcut
            </button>
            <VoiceSettings />
            <InsightSettings />
            <button
              onClick={() => {
                setSettings(false);
                setSetupStep(0);
                setRevisitSetup(true);
              }}
            >
              Open setup…
            </button>
          </section>
        )}
        {!quick && !setupActive && <VoiceDrafts />}
        {workspace && !workspace.available && (
          <div className="notice">
            Your notes folder is unavailable.{" "}
            <button onClick={() => void run(choose)}>Locate folder…</button>
          </div>
        )}
        {alert && (
          <div className="notice" role="alert">
            {alert}
            {conflict && (
              <div>
                <button onClick={() => void run(() => save(true))}>
                  Save as Copy
                </button>{" "}
                <button
                  onClick={() =>
                    void run(async () => {
                      const n = await invoke<Note>("writing_read", {
                        folder: workspace?.vault,
                        path: p.path,
                      });
                      replace(fromNote(n));
                    })
                  }
                >
                  Use Disk Version
                </button>
              </div>
            )}
          </div>
        )}
        {!quick && ledgerWarning && (
          <div className="notice" role="alert">
            History pending · {ledgerWarning}{" "}
            <button onClick={() => void run(refresh)}>Retry</button>
          </div>
        )}
        {history && workspace && (
          <HistoryPanel
            folder={workspace.vault}
            path={history.path}
            initial={history.initial}
            close={() => setHistory(null)}
            calendar={(day) => void run(() => navigate("Calendar", day))}
            restore={(text) =>
              enqueue(async () => {
                await flush();
                const saved = await invoke<Note>("writing_save", {
                  folder: workspace.vault,
                  path: null,
                  content: text,
                  expected: "",
                });
                replace(fromNote(saved));
                setView("Notes");
              })
            }
          />
        )}
        {view !== "Notes" ? (
          workspace?.available &&
          !setupActive && (
            <Ledger
              key={workspace.vault}
              today={today}
              insights={insights}
              view={view}
              folder={workspace.vault}
              notes={notes}
              selected={selectedDay}
              resume={p.path}
              focus={!settings && !history}
              resumeNote={() => void run(() => navigate("Notes"))}
              open={(path, line) => void run(() => changePage(path, line))}
              calendar={(day) => void run(() => navigate("Calendar", day))}
              version={(initial) => setHistory({ path: initial.path, initial })}
            />
          )
        ) : (
          <>
            {!quick && workspace && (
              <div className="folio-head">
                <HandwrittenR />
                <span className="mark-anchor">
                  {day.format(new Date())}
                  {mark("date")}
                </span>
              </div>
            )}
            <div className="writing-lane">
              {!quick && mark("margin")}
              {noteEditor}
            </div>
            <footer className="paper-footer">
              {quick ? (
                <>
                  <span className="mark-anchor">
                    Esc to tuck away{mark("quick-footer")}
                  </span>
                  <button onClick={() => void run(commitQuick)}>
                    Save note <kbd>⌘↵</kbd>
                  </button>
                </>
              ) : (
                <>
                  <span className="save-state">
                    {status === "Saved" && <Icon name="check" />}
                    {status || "Markdown"}
                  </span>
                  {!notes.length && !p.path && (
                    <button onClick={() => void run(choose)}>
                      Open Existing Folder…
                    </button>
                  )}
                  <span className="words">
                    {words} {words === 1 ? "word" : "words"}
                  </span>
                </>
              )}
            </footer>
          </>
        )}
      </main>
    </div>
  );
}
