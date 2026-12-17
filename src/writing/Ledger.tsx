import {
  useEffect,
  useLayoutEffect,
  useMemo,
  useRef,
  useState,
  type FormEvent,
} from "react";
import { invoke } from "@tauri-apps/api/core";
import type { Note, Task } from "../types";
import { Agenda, TaskForm, Tasks, type TaskActions } from "./Tasks";
import { TodayInsights } from "./TodayInsights";
import type { Insights } from "./useInsights";
import {
  label,
  localDay,
  monthDay,
  monthGrid,
  offsetDay,
  taskOrder,
} from "./dates";
import { Icon } from "./Icons";
import "./ledger.css";

export const destinations = ["Today", "Notes", "Tasks", "Calendar"] as const;
export type Destination = (typeof destinations)[number];
export type Version = { id: string; day: string; path: string };
type Entry = {
  id: string;
  path: string;
  kind: string;
  at: string | null;
  removed: boolean;
  voice_task?: {
    revision: string;
    text: string;
    scheduled: string | null;
    due: string | null;
  };
};
type Thought = { line: number; time: string; text: string };
type LedgerDay = {
  day: string;
  entries: Entry[];
  thoughts: Thought[];
  reflection: string;
  journal: string | null;
  revision: string;
};
type Summary = {
  day: string;
  count: number;
  scheduled: number;
  completed: number;
  journal: boolean;
};
type History = {
  id: string;
  created: string;
  estimated: boolean;
  days: string[];
};
type Props = {
  today: string;
  insights: Insights;
  view: Exclude<Destination, "Notes">;
  folder: string;
  notes: Note[];
  resume: string | null;
  selected: string;
  open: (path: string, line?: number) => void;
  resumeNote: () => void;
  calendar: (day: string) => void;
  version: (v: Version) => void;
  focus: boolean;
};
const title = (path: string) =>
  path.split("/").pop()?.replace(/\.md$/, "") || path;
const fullDate = (day: string) =>
  label(day, { month: "long", day: "numeric", year: "numeric" });
export function useToday() {
  const [today, setToday] = useState(() => localDay());
  useEffect(() => {
    let timer = 0;
    function refresh() {
      const date = new Date();
      setToday(localDay(date));
      clearTimeout(timer);
      const next = new Date(date);
      next.setHours(24, 0, 0, 50);
      timer = window.setTimeout(
        refresh,
        Math.min(60_000, next.getTime() - date.getTime()),
      );
    }
    refresh();
    window.addEventListener("focus", refresh);
    document.addEventListener("visibilitychange", refresh);
    return () => {
      clearTimeout(timer);
      window.removeEventListener("focus", refresh);
      document.removeEventListener("visibilitychange", refresh);
    };
  }, []);
  return today;
}
function Underline() {
  return (
    <svg
      className="date-stroke"
      aria-hidden="true"
      viewBox="0 0 235 15"
      preserveAspectRatio="none"
    >
      <path pathLength="1" d="M3 11Q98 -1 232 6Q191 5 120 11" />
    </svg>
  );
}
function Sun() {
  return (
    <svg className="day-sun" viewBox="0 0 125 82" aria-hidden="true">
      <path className="sun-wash" d="M30 59Q35 27 64 27Q91 28 94 58Z" />
      <g>
        <path d="M31 56C32 20 90 14 93 55M14 58Q53 55 112 57M28 64L98 63M46 70L76 69" />
        <path d="M23 46L12 43M32 31L21 22M46 23L40 10M61 17L62 4M78 20L83 8M92 29L102 18M101 44L115 39" />
      </g>
    </svg>
  );
}
function Composer({
  folder,
  focus,
  mutate,
}: {
  folder: string;
  focus: boolean;
  mutate: TaskActions["mutate"];
}) {
  const key = "ritual.thought:" + folder;
  const [text, setText] = useState(() => localStorage.getItem(key) || "");
  const [busy, setBusy] = useState(false),
    [error, setError] = useState("");
  const ref = useRef<HTMLInputElement>(null);
  useLayoutEffect(() => {
    if (focus) ref.current?.focus();
  }, [focus]);
  async function submit(e: FormEvent) {
    e.preventDefault();
    if (!text.trim() || busy) return;
    setBusy(true);
    setError("");
    try {
      await mutate("ledger_add_thought", { text });
      setText("");
      localStorage.removeItem(key);
    } catch (e) {
      setError(String(e));
    } finally {
      setBusy(false);
      ref.current?.focus();
    }
  }
  return (
    <>
      <form className="thought-composer" onSubmit={submit}>
        <Icon name="pen" />
        <input
          ref={ref}
          readOnly={busy}
          value={text}
          placeholder="What’s on your mind?"
          aria-label="New thought"
          onChange={(e) => {
            setText(e.target.value);
            localStorage.setItem(key, e.target.value);
          }}
        />
        <button
          disabled={busy || !text.trim()}
          title="Save thought (Return)"
          aria-label="Save thought"
        >
          <Icon name="enter" />
        </button>
      </form>
      {error && <small role="alert">{error}</small>}
    </>
  );
}
function Thumbnail({ folder, id }: { folder: string; id: string }) {
  const [image, setImage] = useState("");
  useEffect(() => {
    let live = true;
    void invoke<string>("voice_attachment", { folder, id, open: false })
      .then((src) => {
        if (live) setImage(src);
      })
      .catch(() => {});
    return () => {
      live = false;
    };
  }, [folder, id]);
  return image ? (
    <button
      className="stream-clip"
      onClick={() =>
        void invoke("voice_attachment", { folder, id, open: true }).catch(() =>
          setImage(""),
        )
      }
    >
      <img alt="Open pointer clipping" src={image} />
    </button>
  ) : null;
}
function Stream({
  data,
  tasks,
  insights,
  notes,
  folder,
  actions,
  version,
}: {
  data: LedgerDay;
  tasks: Task[];
  insights: Insights;
  notes: Note[];
  folder: string;
  actions: TaskActions;
  version: Props["version"];
}) {
  const [error, setError] = useState("");
  const [pending, setPending] = useState(false);
  const [makingTask, setMakingTask] = useState<string>();
  const taskById = useMemo(
    () => new Map(tasks.map((task) => [task.id, task])),
    [tasks],
  );
  const byPath = useMemo(() => new Map(notes.map((n) => [n.path, n])), [notes]);
  const spoken = new Map(
    insights?.briefs
      .find((b) => b.day === data.day)
      ?.readings.filter((r) => r.voice)
      .map((r) => [r.path, r]),
  );
  const rows = [
    ...data.entries.map((entry) => ({
      time: entry.at?.slice(11, 16) || "",
      entry,
      thought: null,
    })),
    ...data.thoughts.map((thought) => ({
      time: thought.time,
      thought,
      entry: null,
    })),
  ].sort((a, b) => b.time.localeCompare(a.time));
  async function promote(thought: Thought) {
    if (pending) return;
    setPending(true);
    setError("");
    try {
      const path = await invoke<string>("ledger_promote", {
        folder,
        day: data.day,
        line: thought.line,
        revision: data.revision,
      });
      actions.open(path);
    } catch (e) {
      setError(String(e));
    } finally {
      setPending(false);
    }
  }
  return (
    <section className="stream">
      <h2>On your mind</h2>
      {!rows.length && (
        <p className="ledger-empty">
          {data.day === actions.today
            ? "Your notes, thoughts and voice captures will gather here as you write."
            : "No recorded thoughts for this day."}
        </p>
      )}
      {rows.map(({ time, entry, thought }) => {
        if (thought) {
          const match = /^\[.*\]\(\.\.\/(.+)\)$/.exec(thought.text);
          let target = "";
          try {
            if (match) target = decodeURIComponent(match[1]);
          } catch {
            /* literal text */
          }
          return (
            <article key={"t" + thought.line}>
              <time>{time}</time>
              <div>
                {target && byPath.has(target) ? (
                  <button onClick={() => actions.open(target)}>
                    {title(target)} ↗
                  </button>
                ) : (
                  <>
                    <p>{thought.text}</p>
                    <button
                      className="turn-into"
                      disabled={pending}
                      onClick={() => void promote(thought)}
                    >
                      Turn into note ↗
                    </button>
                  </>
                )}
              </div>
            </article>
          );
        }
        const n = byPath.get(entry.path);
        const reading = spoken.get(entry.path);
        const draft = entry.voice_task;
        const linked =
          draft &&
          (taskById.get("voice-" + entry.id) ??
            reading?.tasks.map((t) => taskById.get(t.id)).find(Boolean));
        const clip =
          entry.kind === "voice"
            ? n?.content.match(/Attachments\/Ritual\/([a-f0-9-]{36})\.png/)?.[1]
            : null;
        const type =
          (
            {
              voice: "Voice note",
              quick: "Quick note",
              edited: "Revisited",
              estimated: "Estimated date",
              created: "New note",
              task: "Task updated",
            } as Record<string, string>
          )[entry.kind] || "Note";
        const past = data.day !== actions.today;
        const showVersion = () =>
          version({ id: entry.id, day: data.day, path: entry.path });
        return (
          <article key={entry.id}>
            <time>{time || "~"}</time>
            <div>
              <button
                className="stream-title"
                disabled={entry.removed && !time}
                onClick={() =>
                  time && (past || entry.removed)
                    ? showVersion()
                    : actions.open(entry.path)
                }
              >
                {entry.kind === "voice" && !past
                  ? reading?.title ||
                    n?.content.split("\n")[0] ||
                    title(entry.path)
                  : title(entry.path)}
              </button>
              <small>
                {type}
                {entry.removed ? " · Removed" : ""}
                {time && <button onClick={showVersion}>Saved version</button>}
                {linked ? (
                  <button
                    onClick={() => actions.open(linked.path, linked.line)}
                    title={linked.text}
                  >
                    {linked.completed ? "Task completed" : "Task added"} ↗
                  </button>
                ) : draft && !past && makingTask !== entry.id ? (
                  <button onClick={() => setMakingTask(entry.id)}>
                    Make task
                  </button>
                ) : null}
                {past && !entry.removed && time && (
                  <button onClick={() => actions.open(entry.path)}>
                    Current ↗
                  </button>
                )}
              </small>
              {reading?.cleaned && (
                <details className="transcript-preview">
                  <summary>Cleaned transcript</summary>
                  <p>{reading.cleaned}</p>
                </details>
              )}
              {clip && <Thumbnail id={clip} folder={folder} />}
            </div>
            {!past && draft && !linked && makingTask === entry.id && (
              <TaskForm
                key={draft.revision}
                suggestion={draft}
                close={() => setMakingTask(undefined)}
                mutate={(command, args) =>
                  actions.mutate(command, {
                    ...args,
                    voice: { id: entry.id, revision: draft.revision },
                  })
                }
              />
            )}
          </article>
        );
      })}
      {error && <small role="alert">{error}</small>}
    </section>
  );
}
function Reflection({
  folder,
  data,
  mutate,
}: {
  folder: string;
  data: LedgerDay;
  mutate: TaskActions["mutate"];
}) {
  const storage = "ritual.reflection:" + folder + ":" + data.day;
  const [draft, setDraft] = useState<{ expected: string; text: string } | null>(
    () => JSON.parse(localStorage.getItem(storage) || "null"),
  );
  function remember(next: typeof draft) {
    setDraft(next);
    if (next) localStorage.setItem(storage, JSON.stringify(next));
    else localStorage.removeItem(storage);
  }
  const [error, setError] = useState("");
  const [busy, setBusy] = useState(false);
  async function save() {
    if (!draft || busy) return;
    setBusy(true);
    try {
      await mutate("ledger_reflect", { ...draft, day: data.day });
      remember(null);
      setError("");
    } catch (e) {
      setError(String(e));
    } finally {
      setBusy(false);
    }
  }
  return (
    <details className="reflection" open={!!data.reflection || !!draft}>
      <summary>Reflection</summary>
      <textarea
        aria-label="Daily reflection"
        readOnly={busy}
        placeholder="What would you like to remember?"
        value={draft?.text ?? data.reflection}
        onChange={(e) =>
          remember({
            expected: draft?.expected ?? data.reflection,
            text: e.target.value,
          })
        }
      />
      {error && <small role="alert">{error}</small>}
      {draft && (
        <div className="ledger-actions">
          <button
            onClick={() => {
              remember(null);
              setError("");
            }}
          >
            Cancel
          </button>
          <button
            className="ink-button"
            onClick={() => void save()}
            disabled={busy}
          >
            Save reflection
          </button>
        </div>
      )}
    </details>
  );
}

function Month({
  selected,
  today,
  select,
  stats,
  grid,
}: {
  selected: string;
  today: string;
  select: (s: string) => void;
  stats: Summary[];
  grid: string[];
}) {
  const days = new Map(stats.map((s) => [s.day, s]));
  return (
    <div className="month">
      <div className="ledger-head">
        <h1>{label(selected, { month: "long", year: "numeric" })}</h1>
        <div className="month-buttons">
          <button
            aria-label="Previous month"
            onClick={() => select(monthDay(selected, -1))}
          >
            <Icon name="chevron" />
          </button>
          <button onClick={() => select(today)}>Today</button>
          <button
            aria-label="Next month"
            onClick={() => select(monthDay(selected, 1))}
          >
            <Icon name="chevron" />
          </button>
        </div>
      </div>
      <div className="weekdays">
        {["Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun"].map((n) => (
          <span key={n}>{n}</span>
        ))}
      </div>
      <div className="month-grid" key={selected.slice(0, 7)}>
        {grid.map((day) => {
          const info = days.get(day);
          const description = [
            fullDate(day),
            info?.journal ? "Daily note" : "",
            info?.count ? info.count + " thoughts" : "",
            info?.scheduled ? info.scheduled + " planned" : "",
            info?.completed ? info.completed + " completed" : "",
          ]
            .filter(Boolean)
            .join(", ");
          return (
            <button
              key={day}
              aria-current={day === today ? "date" : undefined}
              aria-pressed={selected === day}
              aria-label={description}
              title={description}
              data-out={day.slice(0, 7) !== selected.slice(0, 7)}
              data-written={!!info?.journal || !!info?.count}
              onClick={() => select(day)}
            >
              <span>
                {Number(day.slice(-2))}
                {selected === day && (
                  <svg viewBox="0 0 40 36" aria-hidden="true">
                    <path
                      pathLength="1"
                      d="M28 4C10 -1 -2 13 4 26S37 36 37 17C37 7 27 1 16 5"
                    />
                  </svg>
                )}
              </span>
              <div>
                {!!info?.count && <i />}
                {!!info?.scheduled && <i className="plan-mark" />}
                {!!info?.completed && <Icon name="check" />}
              </div>
            </button>
          );
        })}
      </div>
      <div className="month-key">
        <i /> Thoughts <i className="plan-mark" /> Planned or due{" "}
        <Icon name="check" /> Completed
      </div>
    </div>
  );
}

export function Ledger(props: Props) {
  const { folder, notes, view, calendar, open, version } = props;
  const today = props.today,
    day = view === "Calendar" ? props.selected : today;
  const [data, setData] = useState<LedgerDay>(),
    [tasks, setTasks] = useState<Task[]>([]),
    [stats, setStats] = useState<Summary[]>([]);
  const [error, setError] = useState("");
  const grid = useMemo(() => monthGrid(day), [day]);
  useEffect(() => {
    let live = true;
    const request = { folder, day };
    void Promise.all([
      invoke<Task[]>("task_list", { folder }),
      view !== "Tasks" ? invoke<LedgerDay>("ledger_day", request) : undefined,
      view === "Calendar"
        ? invoke<Summary[]>("ledger_range", {
            folder,
            start: grid[0],
            end: grid.at(-1),
          })
        : [],
    ])
      .then(([tasks, result, stats]) => {
        if (!live) return;
        setData(result);
        setStats(stats);
        setTasks(tasks.sort(taskOrder));
        setError("");
      })
      .catch((e) => {
        if (live) setError(String(e));
      });
    return () => {
      live = false;
    };
  }, [folder, day, grid, notes, view]);
  const actions: TaskActions = {
    today,
    open,
    mutate: (command, args) => invoke<void>(command, { folder, ...args }),
  };
  const yesterday = offsetDay(today, -1);
  const unfinished = tasks.filter(
    (t) => !t.completed && (t.scheduled === yesterday || t.due === yesterday),
  );
  const isToday = view === "Today";
  return (
    <div className="ledger-scroll" key={view}>
      <div className="ledger-content">
        {error && <small role="alert">{error}</small>}
        {view === "Tasks" ? (
          <Tasks tasks={tasks} actions={actions} />
        ) : (
          <>
            {isToday ? (
              <>
                <div className="ledger-head day-head">
                  <div>
                    <div className="dateline">
                      {label(today, { weekday: "long" })} · {today.slice(0, 4)}
                    </div>
                    <h1>
                      {label(today, { day: "numeric", month: "long" })}
                      <Underline />
                    </h1>
                  </div>
                  <Sun />
                </div>
                <Composer
                  folder={folder}
                  focus={props.focus}
                  mutate={actions.mutate}
                />
                <div className="page-links">
                  {props.resume && (
                    <button onClick={props.resumeNote}>
                      <Icon name="note" />
                      Resume {title(props.resume)} ↗
                    </button>
                  )}
                  {data?.journal && (
                    <button onClick={() => open(data.journal!)}>
                      Daily note ↗
                    </button>
                  )}
                </div>
                <TodayInsights
                  insights={props.insights}
                  tasks={tasks}
                  actions={actions}
                />
              </>
            ) : (
              <Month
                selected={day}
                today={today}
                select={calendar}
                stats={stats}
                grid={grid}
              />
            )}
            {data?.day === day && (
              <>
                {!isToday && (
                  <div className="day-detail-title">
                    <h2>
                      {label(day, {
                        weekday: "long",
                        month: "long",
                        day: "numeric",
                      })}
                    </h2>
                    {data.journal && (
                      <button onClick={() => open(data.journal!)}>
                        Daily note ↗
                      </button>
                    )}
                  </div>
                )}
                <div className="journal-columns">
                  <Stream
                    data={data}
                    tasks={tasks}
                    insights={isToday ? props.insights : null}
                    notes={notes}
                    actions={actions}
                    folder={folder}
                    version={version}
                  />
                  <Agenda
                    actions={actions}
                    calendar={!isToday}
                    day={day}
                    tasks={tasks}
                  />
                </div>
                {isToday && (
                  <section className="looking-back">
                    <h2>Looking back</h2>
                    <button
                      className="yesterday"
                      onClick={() => calendar(yesterday)}
                    >
                      Yesterday · {label(yesterday)} <Icon name="chevron" />
                    </button>
                    {notes.some(
                      (n) => n.path === "Daily/" + yesterday + ".md",
                    ) && (
                      <button
                        className="yesterday"
                        onClick={() => open("Daily/" + yesterday + ".md")}
                      >
                        Open yesterday’s journal ↗
                      </button>
                    )}
                    {unfinished.map((t) => (
                      <button
                        className="carry"
                        key={t.id}
                        onClick={() => open(t.path, t.line)}
                      >
                        {t.text} ↗
                      </button>
                    ))}
                  </section>
                )}
                {(isToday || !!data.reflection) && (
                  <Reflection
                    folder={folder}
                    key={day}
                    data={data}
                    mutate={actions.mutate}
                  />
                )}
              </>
            )}
          </>
        )}
      </div>
    </div>
  );
}

export function HistoryPanel({
  folder,
  path,
  initial,
  close,
  calendar,
  restore,
}: {
  folder: string;
  path: string;
  initial?: Version;
  close: () => void;
  calendar: (day: string) => void;
  restore: (text: string) => Promise<void>;
}) {
  const dialog = useRef<HTMLDialogElement>(null);
  const [history, setHistory] = useState<History>();
  const [selected, setSelected] = useState(initial);
  const [body, setBody] = useState<string>();
  const [error, setError] = useState("");
  const [busy, setBusy] = useState(false);
  useLayoutEffect(() => {
    const el = dialog.current!;
    el.showModal();
    return () => el.close();
  }, []);
  useEffect(() => {
    let live = true;
    setBody(undefined);
    setError("");
    if (selected)
      void invoke<string>("note_snapshot", {
        folder,
        id: selected.id,
        day: selected.day,
      })
        .then((v) => {
          if (live) setBody(v);
        })
        .catch((e) => {
          if (live) setError(String(e));
        });
    else
      void invoke<History>("note_history", { folder, path })
        .then((h) => {
          if (live) setHistory(h);
        })
        .catch((e) => {
          if (live) setError(String(e));
        });
    return () => {
      live = false;
    };
  }, [folder, path, selected]);
  return (
    <dialog
      ref={dialog}
      className="history-sheet"
      onCancel={(e) => {
        e.preventDefault();
        close();
      }}
    >
      <div className="ledger-head">
        <h2>{title(path)}</h2>
        <button aria-label="Close history" onClick={close}>
          <Icon name="hide" />
        </button>
      </div>
      {error && <small role="alert">{error}</small>}
      {selected ? (
        <>
          <div className="history-date">
            {!initial && (
              <button onClick={() => setSelected(undefined)}>‹ All days</button>
            )}
            {fullDate(selected.day)} · Read only
          </div>
          {body !== undefined && (
            <>
              <pre>{body}</pre>
              <div className="ledger-actions">
                <button
                  onClick={() =>
                    void navigator.clipboard
                      .writeText(body)
                      .catch((e) => setError(String(e)))
                  }
                >
                  Copy text
                </button>
                <button
                  className="ink-button"
                  disabled={busy}
                  onClick={() => {
                    setBusy(true);
                    void restore(body)
                      .then(close)
                      .catch((e) => {
                        setError(String(e));
                        setBusy(false);
                      });
                  }}
                >
                  Restore as new note
                </button>
              </div>
            </>
          )}
        </>
      ) : (
        history && (
          <>
            <p>
              Created {fullDate(history.created)}
              {history.estimated ? " · Estimated" : ""}
            </p>
            {history.days.length > 0 && (
              <p>Last edited {fullDate(history.days[0])}</p>
            )}
            <h3>Writing days</h3>
            {history.days.map((day) => (
              <div key={day} className="history-row">
                <button
                  onClick={() => setSelected({ id: history.id, day, path })}
                >
                  {fullDate(day)}
                </button>
                <button
                  onClick={() => {
                    close();
                    calendar(day);
                  }}
                >
                  View day ↗
                </button>
              </div>
            ))}
            {!history.days.length && (
              <p>Versions will appear here when you edit this note.</p>
            )}
            <small>
              Daily versions stay in .ritual/history inside your vault,
              including earlier text of deleted notes.
            </small>
          </>
        )
      )}
    </dialog>
  );
}
