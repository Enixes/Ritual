import { useEffect, useMemo, useRef, useState } from "react";
import { api } from "./api";
import { nextTaskId } from "./taskNavigation";
import type {
  CalendarDay,
  CaptureRecord,
  DaySummary,
  Note,
  Reflection,
  Task,
  TaskChanges,
} from "./types";

type Props = {
  mode: "Tasks" | "Calendar";
  tasks: Task[];
  focusedTask: { id: string; nonce: number } | null;
  summary: DaySummary | null;
  notes: Note[];
  records: CaptureRecord[];
  onCreate: (changes: TaskChanges) => Promise<void>;
  onUpdate: (task: Task, changes: TaskChanges) => Promise<void>;
  onReflection: (
    date: string,
    value: Reflection,
    expected: Reflection,
  ) => Promise<void>;
  onOpenNote: (path: string) => void;
  onOpenCapture: (id: string) => void;
  onChooseVault: () => void;
  onRefresh: () => Promise<void>;
  vault: boolean;
};
const dateKey = (date: Date) =>
  `${date.getFullYear()}-${String(date.getMonth() + 1).padStart(2, "0")}-${String(date.getDate()).padStart(2, "0")}`;
const addDays = (date: Date, count: number) =>
  new Date(date.getFullYear(), date.getMonth(), date.getDate() + count);
const todayKey = () => dateKey(new Date());
const yesterdayKey = () => dateKey(addDays(new Date(), -1));
const changesOf = (task: Task): TaskChanges => ({
  text: task.text,
  scheduled: task.scheduled,
  due: task.due,
  priority: task.priority,
  repeat: task.repeat,
  completed: task.completed,
});
const priorityOrder = { high: 0, normal: 1, low: 2 };
const sortTasks = (a: Task, b: Task) =>
  priorityOrder[a.priority] - priorityOrder[b.priority] ||
  (a.scheduled ?? a.due ?? "9999").localeCompare(
    b.scheduled ?? b.due ?? "9999",
  ) ||
  a.text.localeCompare(b.text);
const empty: Reflection = {
  highlights: "",
  improve_tomorrow: "",
  source_revision: null,
};

export function TaskWorkspace(props: Props) {
  const { tasks, summary, notes, records, mode } = props;
  const [selectedId, setSelectedId] = useState<string | null>(null);
  const [newText, setNewText] = useState("");
  const [newScheduled, setNewScheduled] = useState(todayKey());
  const [newDue, setNewDue] = useState("");
  const [newPriority, setNewPriority] = useState<Task["priority"]>("normal");
  const [newRepeat, setNewRepeat] = useState<Task["repeat"]>(null);
  const [draft, setDraft] = useState<TaskChanges | null>(null);
  const [linkPath, setLinkPath] = useState("");
  const [captureId, setCaptureId] = useState("");
  const [calendarDate, setCalendarDate] = useState(new Date());
  const [calendarMode, setCalendarMode] = useState<"month" | "week">("month");
  const [calendarDays, setCalendarDays] = useState<CalendarDay[]>([]);
  const [activeDay, setActiveDay] = useState(todayKey());
  const [reflectionDay, setReflectionDay] = useState(todayKey());
  const [reflectionDraft, setReflectionDraft] = useState<Reflection>(empty);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState("");
  const previousToday = useRef(todayKey());
  const selected = tasks.find((task) => task.id === selectedId) ?? null;
  useEffect(() => {
    if (props.focusedTask?.id) setSelectedId(props.focusedTask.id);
  }, [props.focusedTask?.nonce]);
  const today = todayKey();
  useEffect(() => {
    if (previousToday.current !== today) {
      const prior = previousToday.current;
      setNewScheduled((current) => (current === prior ? today : current));
      previousToday.current = today;
    }
  }, [today]);
  const dueToday = useMemo(
    () => (summary?.today ?? []).slice().sort(sortTasks),
    [summary],
  );
  const plannedCount = dueToday.filter(
    (task) => task.scheduled === today,
  ).length;
  const dueCount = dueToday.filter((task) => task.due === today).length;
  const carryover = dueToday.filter(
    (task) => task.scheduled !== null && task.scheduled < today,
  );
  const topPriorities = dueToday.filter((task) => task.priority === "high");
  const upcoming = useMemo(
    () =>
      tasks
        .filter(
          (t) =>
            !t.completed &&
            !dueToday.some((todayTask) => todayTask.id === t.id) &&
            !!(t.scheduled || t.due),
        )
        .sort(sortTasks),
    [tasks, dueToday],
  );
  const backlog = useMemo(
    () =>
      tasks
        .filter((t) => !t.completed && !t.scheduled && !t.due)
        .sort(sortTasks),
    [tasks],
  );
  const selectedReflection =
    reflectionDay === today
      ? (summary?.today_reflection ?? empty)
      : (summary?.yesterday_reflection ?? empty);
  useEffect(() => {
    setDraft(selected ? changesOf(selected) : null);
  }, [selected?.id, selected?.source_line]);
  useEffect(() => {
    setReflectionDraft(selectedReflection);
  }, [reflectionDay, summary]);

  const create = async (event: React.FormEvent) => {
    event.preventDefault();
    if (!newText.trim() || busy) return;
    setBusy(true);
    try {
      await props.onCreate({
        text: newText.trim(),
        scheduled: newScheduled || null,
        due: newDue || null,
        priority: newPriority,
        repeat: newRepeat,
        completed: false,
      });
      setNewText("");
      setError("");
    } catch (error) {
      setError(String(error));
    } finally {
      setBusy(false);
    }
  };
  const update = async (task: Task, changes: TaskChanges) => {
    if (busy) return;
    setBusy(true);
    try {
      await props.onUpdate(task, changes);
      setError("");
    } catch (error) {
      setError(String(error));
    } finally {
      setBusy(false);
    }
  };
  const pinTask = async (task: Task) => {
    const expected = summary?.today_reflection ?? empty;
    const line = `- ${task.text}`;
    if (expected.highlights.split("\n").includes(line)) return;
    try {
      await props.onReflection(
        today,
        {
          ...expected,
          highlights: [expected.highlights.trim(), line]
            .filter(Boolean)
            .join("\n"),
        },
        expected,
      );
      setError("");
    } catch (error) {
      setError(String(error));
    }
  };
  const taskRow = (task: Task) => (
    <div
      className={`task-row ${selectedId === task.id ? "selected" : ""}`}
      key={`${task.path}:${task.id}`}
    >
      <button
        className="task-check"
        aria-label={`Complete ${task.text}`}
        disabled={task.completed || busy}
        onClick={() =>
          void update(task, { ...changesOf(task), completed: true })
        }
      >
        {task.completed ? "✓" : "○"}
      </button>
      <button className="task-main" onClick={() => setSelectedId(task.id)}>
        <strong>{task.text}</strong>
        <small>
          {task.path}
          {task.scheduled ? ` · Plan ${task.scheduled}` : ""}
          {task.due ? ` · Due ${task.due}` : ""}
        </small>
      </button>
      {task.priority !== "normal" && (
        <span className={`priority ${task.priority}`}>{task.priority}</span>
      )}
    </div>
  );
  const section = (name: string, list: Task[], emptyText: string) => (
    <section className="task-section">
      <div className="task-section-heading">
        <h3>{name}</h3>
        <span>{list.length}</span>
      </div>
      {list.length ? list.map(taskRow) : <p className="muted">{emptyText}</p>}
    </section>
  );
  const visibleDates = useMemo(() => {
    const year = calendarDate.getFullYear();
    const month = calendarDate.getMonth();
    const first =
      calendarMode === "month" ? new Date(year, month, 1) : calendarDate;
    const mondayOffset = (first.getDay() + 6) % 7;
    const start = addDays(first, -mondayOffset);
    const count =
      calendarMode === "month"
        ? Math.ceil(
            (mondayOffset + new Date(year, month + 1, 0).getDate()) / 7,
          ) * 7
        : 7;
    return Array.from({ length: count }, (_, index) => addDays(start, index));
  }, [calendarDate, calendarMode]);
  useEffect(() => {
    setActiveDay(dateKey(calendarDate));
  }, [calendarDate]);
  useEffect(() => {
    if (mode !== "Calendar" || !props.vault) return;
    let active = true;
    const start = dateKey(visibleDates[0]);
    const end = dateKey(visibleDates[visibleDates.length - 1]);
    void api
      .calendarRange(start, end)
      .then((days) => {
        if (active) setCalendarDays(days);
      })
      .catch((error) => {
        if (active) setError(String(error));
      });
    return () => {
      active = false;
    };
  }, [mode, props.vault, visibleDates, tasks]);
  const activeCalendarDay = calendarDays.find((day) => day.date === activeDay);
  const activeTasks = activeCalendarDay?.tasks ?? [];
  const linkedNotes = activeCalendarDay?.notes ?? [];
  useEffect(() => {
    const handler = (event: KeyboardEvent) => {
      const target = event.target as HTMLElement;
      if (event.key === "Escape" && selected) {
        setSelectedId(null);
        return;
      }
      if (target.tagName === "BUTTON" && event.key === " ") return;
      if (
        target.isContentEditable ||
        ["INPUT", "TEXTAREA", "SELECT"].includes(target.tagName) ||
        event.altKey ||
        event.ctrlKey ||
        event.metaKey
      )
        return;
      if (mode === "Tasks" && (event.key === "j" || event.key === "k")) {
        const list = [...dueToday, ...upcoming, ...backlog];
        const next = nextTaskId(
          list.map((task) => task.id),
          selectedId,
          event.key,
        );
        if (next) {
          event.preventDefault();
          setSelectedId(next);
        }
      } else if (
        mode === "Tasks" &&
        event.key === " " &&
        selected &&
        !selected.completed
      ) {
        event.preventDefault();
        void update(selected, { ...changesOf(selected), completed: true });
      } else if (mode === "Tasks" && event.key.toLowerCase() === "n") {
        event.preventDefault();
        document.querySelector<HTMLInputElement>("#quick-task")?.focus();
      } else if (
        mode === "Tasks" &&
        selected &&
        ["s", "d", "p"].includes(event.key.toLowerCase())
      ) {
        event.preventDefault();
        const field = { s: "scheduled", d: "due", p: "priority" }[
          event.key.toLowerCase()
        ];
        document
          .querySelector<HTMLElement>(`[data-task-field="${field}"]`)
          ?.focus();
      } else if (
        mode === "Calendar" &&
        ["ArrowLeft", "ArrowRight", "ArrowUp", "ArrowDown"].includes(event.key)
      ) {
        event.preventDefault();
        const delta =
          { ArrowLeft: -1, ArrowRight: 1, ArrowUp: -7, ArrowDown: 7 }[
            event.key
          ] ?? 0;
        const next = addDays(new Date(`${activeDay}T12:00:00`), delta);
        setActiveDay(dateKey(next));
        if (!visibleDates.some((day) => dateKey(day) === dateKey(next)))
          setCalendarDate(next);
      }
    };
    window.addEventListener("keydown", handler);
    return () => window.removeEventListener("keydown", handler);
  });
  if (!props.vault)
    return (
      <div className="task-workspace empty-tasks">
        <h1>Make today count.</h1>
        <p>Open a Markdown vault to see your tasks and notes together.</p>
        <button className="primary" onClick={props.onChooseVault}>
          Open vault
        </button>
      </div>
    );
  return (
    <div className="task-workspace">
      {error && (
        <div className="task-error" role="alert">
          <span>{error}</span>
          <button
            onClick={() => void props.onRefresh().then(() => setError(""))}
          >
            Reload vault
          </button>
        </div>
      )}
      {mode === "Tasks" ? (
        <>
          <div className="task-header">
            <div>
              <div className="eyebrow">TODAY · {today}</div>
              <h1>Your day</h1>
              <p>Focus on what matters, with your notes close by.</p>
            </div>
            <div className="progress-card">
              <strong>{summary?.completed_today.length ?? 0}</strong>
              <span>done today</span>
              <small>
                {dueToday.length} remaining · {summary?.overdue ?? 0} overdue
              </small>
            </div>
          </div>
          <div className="task-metrics" aria-label="Today's task summary">
            <div>
              <strong>{plannedCount}</strong>
              <span>planned today</span>
            </div>
            <div>
              <strong>{dueCount}</strong>
              <span>due today</span>
            </div>
            <div>
              <strong>{carryover.length}</strong>
              <span>carryover</span>
            </div>
            <div>
              <strong>{topPriorities.length}</strong>
              <span>high priority</span>
            </div>
          </div>
          <div className="task-columns">
            <div className="task-primary">
              <form
                className="quick-task"
                onSubmit={(event) => void create(event)}
              >
                <input
                  id="quick-task"
                  aria-label="New task"
                  placeholder="Add a task…"
                  value={newText}
                  onChange={(event) => setNewText(event.target.value)}
                />
                <button type="submit" disabled={!newText.trim() || busy}>
                  Add <kbd>↵</kbd>
                </button>
                <div className="quick-task-options">
                  <label>
                    Plan{" "}
                    <input
                      aria-label="Schedule new task"
                      type="date"
                      value={newScheduled}
                      onChange={(event) => setNewScheduled(event.target.value)}
                    />
                  </label>
                  <label>
                    Due{" "}
                    <input
                      aria-label="Due date for new task"
                      type="date"
                      value={newDue}
                      onChange={(event) => setNewDue(event.target.value)}
                    />
                  </label>
                  <label>
                    Priority{" "}
                    <select
                      aria-label="New task priority"
                      value={newPriority}
                      onChange={(event) =>
                        setNewPriority(event.target.value as Task["priority"])
                      }
                    >
                      <option value="normal">Normal</option>
                      <option value="high">High</option>
                      <option value="low">Low</option>
                    </select>
                  </label>
                  <label>
                    Repeat{" "}
                    <select
                      aria-label="New task repeat"
                      value={newRepeat ?? ""}
                      onChange={(event) =>
                        setNewRepeat(
                          (event.target.value || null) as Task["repeat"],
                        )
                      }
                    >
                      <option value="">Never</option>
                      <option value="daily">Daily</option>
                      <option value="weekly">Weekly</option>
                      <option value="monthly">Monthly</option>
                    </select>
                  </label>
                </div>
              </form>
              {section("Today", dueToday, "Nothing needs doing today.")}
              {topPriorities.length > 0 && (
                <p className="task-priority-line">
                  Top priorities:{" "}
                  {topPriorities
                    .slice(0, 3)
                    .map((task) => task.text)
                    .join(" · ")}
                </p>
              )}
              {section("Upcoming", upcoming, "No upcoming tasks.")}
              {section("Backlog", backlog, "No undated tasks.")}
              {section(
                "Completed today",
                summary?.completed_today ?? [],
                "Your completed tasks will appear here.",
              )}
            </div>
            <aside className="task-aside">
              <section className="task-card">
                <div className="eyebrow">YESTERDAY</div>
                <h2>What you accomplished</h2>
                <strong>
                  {summary?.completed_yesterday.length ?? 0} completed
                </strong>
                {(summary?.completed_yesterday ?? [])
                  .slice(0, 5)
                  .map((task) => (
                    <button
                      key={task.id}
                      className="compact-task"
                      onClick={() => setSelectedId(task.id)}
                    >
                      ✓ {task.text}
                    </button>
                  ))}
                {summary?.yesterday_reflection.highlights ? (
                  summary.yesterday_reflection.highlights
                    .split("\n")
                    .filter(Boolean)
                    .map((line, index) => {
                      const target = line
                        .match(/\[\[([^\]]+)\]\]/)?.[1]
                        ?.split("|")[0];
                      const note = notes.find(
                        (item) =>
                          item.path === target ||
                          item.path === `${target}.md` ||
                          item.title === target,
                      );
                      return note ? (
                        <button
                          key={index}
                          className="compact-task"
                          onClick={() => props.onOpenNote(note.path)}
                        >
                          ↗ {line.replace(/\[\[([^\]]+)\]\]/, note.title)}
                        </button>
                      ) : (
                        <p key={index}>{line}</p>
                      );
                    })
                ) : (
                  <p>Pin a highlight or write a short reflection.</p>
                )}
              </section>
              <section className="task-card">
                <div className="eyebrow">TODAY'S FOCUS</div>
                <h2>Improve one thing</h2>
                <p>
                  {summary?.yesterday_reflection.improve_tomorrow ||
                    "Review yesterday and choose one improvement for today."}
                </p>
              </section>
              <section className="task-card reflection-card">
                <div className="task-section-heading">
                  <h3>Daily reflection</h3>
                  <select
                    aria-label="Reflection day"
                    value={reflectionDay}
                    onChange={(event) => setReflectionDay(event.target.value)}
                  >
                    <option value={today}>Today</option>
                    <option value={yesterdayKey()}>Yesterday</option>
                  </select>
                </div>
                <label>
                  Highlights
                  <textarea
                    value={reflectionDraft.highlights}
                    onChange={(event) =>
                      setReflectionDraft({
                        ...reflectionDraft,
                        highlights: event.target.value,
                      })
                    }
                    placeholder="What went well? Add note links with [[Note]]."
                  />
                </label>
                <label>
                  Improve tomorrow
                  <textarea
                    value={reflectionDraft.improve_tomorrow}
                    onChange={(event) =>
                      setReflectionDraft({
                        ...reflectionDraft,
                        improve_tomorrow: event.target.value,
                      })
                    }
                    placeholder="One thing to do better."
                  />
                </label>
                <button
                  disabled={busy}
                  onClick={() =>
                    void props
                      .onReflection(
                        reflectionDay,
                        reflectionDraft,
                        selectedReflection,
                      )
                      .then(() => setError(""))
                      .catch((error) => setError(String(error)))
                  }
                >
                  Save reflection
                </button>
              </section>
            </aside>
          </div>
        </>
      ) : (
        <>
          <div className="calendar-toolbar">
            <div>
              <div className="eyebrow">VAULT CALENDAR</div>
              <h1>
                {calendarDate.toLocaleDateString([], {
                  month: "long",
                  year: "numeric",
                })}
              </h1>
              <p>Tasks and the notes that support them.</p>
            </div>
            <div className="calendar-controls">
              <button
                onClick={() =>
                  setCalendarDate(
                    calendarMode === "month"
                      ? new Date(
                          calendarDate.getFullYear(),
                          calendarDate.getMonth() - 1,
                          1,
                        )
                      : addDays(calendarDate, -7),
                  )
                }
              >
                ←
              </button>
              <button
                onClick={() => {
                  setCalendarDate(new Date());
                  setActiveDay(todayKey());
                }}
              >
                Today
              </button>
              <button
                onClick={() =>
                  setCalendarDate(
                    calendarMode === "month"
                      ? new Date(
                          calendarDate.getFullYear(),
                          calendarDate.getMonth() + 1,
                          1,
                        )
                      : addDays(calendarDate, 7),
                  )
                }
              >
                →
              </button>
              <select
                aria-label="Calendar view"
                value={calendarMode}
                onChange={(event) =>
                  setCalendarMode(event.target.value as "month" | "week")
                }
              >
                <option value="month">Month</option>
                <option value="week">Week</option>
              </select>
            </div>
          </div>
          <div className="calendar-layout">
            <div className="calendar-grid">
              {["Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun"].map((day) => (
                <div className="calendar-weekday" key={day}>
                  {day}
                </div>
              ))}
              {visibleDates.map((day) => {
                const key = dateKey(day);
                const dayTasks =
                  calendarDays.find((item) => item.date === key)?.tasks ?? [];
                return (
                  <button
                    key={key}
                    className={`calendar-cell ${key === activeDay ? "active" : ""} ${day.getMonth() !== calendarDate.getMonth() && calendarMode === "month" ? "outside" : ""}`}
                    onClick={() => setActiveDay(key)}
                  >
                    <strong>{day.getDate()}</strong>
                    {dayTasks.slice(0, 3).map((task) => (
                      <span
                        key={task.id}
                        className={task.completed ? "done" : ""}
                      >
                        {task.text}
                      </span>
                    ))}
                    {dayTasks.length > 3 && (
                      <small>+{dayTasks.length - 3} more</small>
                    )}
                  </button>
                );
              })}
            </div>
            <aside className="calendar-day">
              <div className="eyebrow">{activeDay}</div>
              <h2>Plan and context</h2>
              <h3>Tasks</h3>
              {activeTasks.length ? (
                activeTasks.map(taskRow)
              ) : (
                <p className="muted">No dated tasks.</p>
              )}
              <h3>Relevant notes</h3>
              {linkedNotes.length ? (
                linkedNotes.map((path) => (
                  <button
                    className="compact-task"
                    key={path}
                    onClick={() => props.onOpenNote(path)}
                  >
                    ▧ {path}
                  </button>
                ))
              ) : (
                <p className="muted">No linked notes yet.</p>
              )}
            </aside>
          </div>
        </>
      )}
      {selected && draft && (
        <div
          className="task-detail-backdrop"
          onMouseDown={(event) => {
            if (event.target === event.currentTarget) setSelectedId(null);
          }}
        >
          <div
            className="task-detail"
            role="dialog"
            aria-modal="true"
            aria-label="Task details"
          >
            <div className="task-section-heading">
              <h2>Task</h2>
              <button onClick={() => setSelectedId(null)}>×</button>
            </div>
            <label>
              Task
              <input
                value={draft.text}
                onChange={(event) =>
                  setDraft({ ...draft, text: event.target.value })
                }
              />
            </label>
            <div className="task-detail-dates">
              <label>
                Scheduled
                <input
                  data-task-field="scheduled"
                  type="date"
                  value={draft.scheduled ?? ""}
                  onChange={(event) =>
                    setDraft({
                      ...draft,
                      scheduled: event.target.value || null,
                    })
                  }
                />
              </label>
              <label>
                Due
                <input
                  data-task-field="due"
                  type="date"
                  value={draft.due ?? ""}
                  onChange={(event) =>
                    setDraft({ ...draft, due: event.target.value || null })
                  }
                />
              </label>
            </div>
            <div className="task-detail-dates">
              <label>
                Priority
                <select
                  data-task-field="priority"
                  value={draft.priority}
                  onChange={(event) =>
                    setDraft({
                      ...draft,
                      priority: event.target.value as Task["priority"],
                    })
                  }
                >
                  <option value="high">High</option>
                  <option value="normal">Normal</option>
                  <option value="low">Low</option>
                </select>
              </label>
              <label>
                Repeat
                <select
                  value={draft.repeat ?? ""}
                  onChange={(event) =>
                    setDraft({
                      ...draft,
                      repeat: (event.target.value || null) as Task["repeat"],
                    })
                  }
                >
                  <option value="">Never</option>
                  <option value="daily">Daily</option>
                  <option value="weekly">Weekly</option>
                  <option value="monthly">Monthly</option>
                </select>
              </label>
            </div>
            <div className="task-detail-actions">
              <button onClick={() => props.onOpenNote(selected.path)}>
                Open source note
              </button>
              <button onClick={() => void pinTask(selected)}>
                Pin highlight
              </button>
              <button
                className="primary"
                disabled={busy}
                onClick={() => void update(selected, draft)}
              >
                Save task
              </button>
            </div>
            <div className="task-links">
              <h3>Knowledge for this task</h3>
              {selected.links.map((link) => (
                <button
                  key={link}
                  onClick={() =>
                    link.startsWith("ritual:capture:")
                      ? props.onOpenCapture(
                          link.slice("ritual:capture:".length),
                        )
                      : props.onOpenNote(
                          notes.find(
                            (note) =>
                              note.path === link ||
                              note.path === `${link}.md` ||
                              note.title === link,
                          )?.path ?? link,
                        )
                  }
                >
                  ↗ {link}
                </button>
              ))}
              <div className="task-link-add">
                <select
                  aria-label="Link note"
                  value={linkPath}
                  onChange={(event) => setLinkPath(event.target.value)}
                >
                  <option value="">Choose a note</option>
                  {notes.map((note) => (
                    <option key={note.path} value={note.path}>
                      {note.title}
                    </option>
                  ))}
                </select>
                <button
                  disabled={!linkPath}
                  onClick={() =>
                    void update(selected, {
                      ...changesOf(selected),
                      text: `${selected.text} [[${linkPath.replace(/\.md$/, "")}]]`,
                    })
                  }
                >
                  Link note
                </button>
              </div>
              <div className="task-link-add">
                <select
                  aria-label="Link capture"
                  value={captureId}
                  onChange={(event) => setCaptureId(event.target.value)}
                >
                  <option value="">Choose a capture</option>
                  {records.map((record) => (
                    <option key={record.id} value={record.id}>
                      {record.window_title || record.application}
                    </option>
                  ))}
                </select>
                <button
                  disabled={!captureId}
                  onClick={() =>
                    void update(selected, {
                      ...changesOf(selected),
                      text: `${selected.text} [[ritual:capture:${captureId}]]`,
                    })
                  }
                >
                  Link capture
                </button>
              </div>
            </div>
          </div>
        </div>
      )}
    </div>
  );
}
