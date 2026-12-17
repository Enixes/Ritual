import { useState, useRef, useEffect, type FormEvent } from "react";
import type { Task, TaskChanges } from "../types";
import {
  completedDay,
  dueNow,
  label,
  nextDate,
  offsetDay,
  taskOrder,
} from "./dates";
import { Icon } from "./Icons";

export type TaskActions = {
  today: string;
  open: (path: string, line?: number) => void;
  mutate: (name: string, args: Record<string, unknown>) => Promise<void>;
};
const filters = [
  "Today",
  "Upcoming",
  "Backlog",
  "Completed",
  "All tasks",
] as const;
type Filter = (typeof filters)[number];

export function TaskForm({
  task,
  suggestion,
  date,
  close,
  mutate,
}: {
  task?: Task;
  suggestion?: Pick<TaskChanges, "text" | "scheduled" | "due">;
  date?: string;
  close: () => void;
  mutate: TaskActions["mutate"];
}) {
  const [values, setValues] = useState<TaskChanges>(() => ({
    text: task?.text || suggestion?.text || "",
    scheduled: task ? task.scheduled : suggestion?.scheduled || date || null,
    due: task?.due || suggestion?.due || null,
    priority: task?.priority || "normal",
    repeat: task?.repeat || null,
    completed: task?.completed || false,
  }));
  const [pending, setPending] = useState(false);
  const [details, setDetails] = useState(!!task || !!suggestion);
  const [error, setError] = useState("");
  const input = useRef<HTMLInputElement>(null);
  useEffect(() => input.current?.focus(), []);
  async function submit(e: FormEvent) {
    e.preventDefault();
    if (pending || !values.text.trim()) return;
    setPending(true);
    setError("");
    try {
      await mutate(task ? "task_update" : "task_create", {
        original: task,
        changes: values,
      });
      close();
    } catch (e) {
      setError(String(e));
      setPending(false);
    }
  }
  return (
    <form
      className="task-form"
      onSubmit={submit}
      onKeyDown={(e) => {
        if (e.key === "Escape") close();
      }}
    >
      <input
        ref={input}
        aria-label="Task description"
        placeholder="What needs doing?"
        value={values.text}
        onChange={(e) => setValues({ ...values, text: e.target.value })}
      />
      {details && (
        <div className="task-attributes">
          <label data-date-empty={!values.scheduled}>
            Scheduled
            <input
              type="date"
              value={values.scheduled || ""}
              onChange={(e) =>
                setValues({ ...values, scheduled: e.target.value || null })
              }
            />
          </label>
          <label data-date-empty={!values.due}>
            Deadline
            <input
              type="date"
              value={values.due || ""}
              onChange={(e) =>
                setValues({ ...values, due: e.target.value || null })
              }
            />
          </label>
          <label>
            Priority
            <select
              value={values.priority}
              onChange={(e) =>
                setValues({
                  ...values,
                  priority: e.target.value as Task["priority"],
                })
              }
            >
              {["high", "normal", "low"].map((p) => (
                <option key={p} value={p}>
                  {p}
                </option>
              ))}
            </select>
          </label>
          <label>
            Repeat
            <select
              value={values.repeat || ""}
              onChange={(e) =>
                setValues({
                  ...values,
                  repeat: (e.target.value || null) as Task["repeat"],
                })
              }
            >
              <option value="">Never</option>
              {["daily", "weekly", "monthly"].map((p) => (
                <option key={p} value={p}>
                  {p}
                </option>
              ))}
            </select>
          </label>
        </div>
      )}
      {error && <small role="alert">{error}</small>}
      <div className="ledger-actions">
        <button
          type="button"
          aria-expanded={details}
          onClick={() => setDetails(!details)}
        >
          {details
            ? "Less"
            : values.scheduled
              ? label(values.scheduled) + " · Details"
              : "Dates & details"}
        </button>
        <button type="button" onClick={close}>
          Cancel
        </button>
        <button
          className="ink-button"
          disabled={pending || !values.text.trim()}
        >
          {task ? "Save" : "Add task"}
        </button>
      </div>
    </form>
  );
}

export function AddTask({
  date,
  actions,
}: {
  date?: string;
  actions: TaskActions;
}) {
  const [adding, setAdding] = useState(false);
  return adding ? (
    <TaskForm
      date={date}
      mutate={actions.mutate}
      close={() => setAdding(false)}
    />
  ) : (
    <button className="add-task" onClick={() => setAdding(true)}>
      <Icon name="new" />
      Add task
    </button>
  );
}
function TaskRow({ task: t, actions }: { task: Task; actions: TaskActions }) {
  const [editing, setEditing] = useState(false);
  const [pending, setPending] = useState(false);
  const [error, setError] = useState("");
  async function toggle() {
    if (pending) return;
    setPending(true);
    setError("");
    try {
      const { text, scheduled, due, priority, repeat } = t;
      await actions.mutate("task_update", {
        original: t,
        changes: {
          text,
          scheduled,
          due,
          priority,
          repeat,
          completed: !t.completed,
        },
      });
    } catch (e) {
      setError(String(e));
    } finally {
      setPending(false);
    }
  }
  if (editing)
    return (
      <TaskForm
        task={t}
        close={() => setEditing(false)}
        mutate={actions.mutate}
      />
    );
  const locked = t.completed && !!t.repeat;
  return (
    <div
      className={"task-item" + (t.completed || pending ? " done" : "")}
      data-priority={t.priority}
    >
      <button
        className="task-check"
        role="checkbox"
        aria-checked={t.completed}
        aria-label={t.text}
        disabled={!!locked || pending}
        title={
          locked
            ? "Completed repeating occurrence"
            : t.completed
              ? "Reopen"
              : "Complete"
        }
        onClick={() => void toggle()}
      >
        {(t.completed || pending) && <Icon name="check" />}
      </button>
      <div>
        <button
          className="task-text"
          title="Edit task"
          onClick={() => setEditing(true)}
        >
          {t.text}
        </button>
        <div className="task-meta">
          {!t.completed && t.scheduled && (
            <span className={t.scheduled < actions.today ? "late" : ""}>
              Plan {label(t.scheduled)}
            </span>
          )}
          {!t.completed && t.due && (
            <span className={t.due < actions.today ? "late" : ""}>
              Due {label(t.due)}
            </span>
          )}
          {t.priority !== "normal" && <span>{t.priority} priority</span>}
          {t.repeat && <span>↻ {t.repeat}</span>}
          <button
            title={"Open " + t.path + " at line " + (t.line + 1)}
            onClick={() => actions.open(t.path, t.line)}
          >
            {t.path.split("/").pop()?.replace(/\.md$/, "")} ↗
          </button>
        </div>
        {error && <small role="alert">{error}</small>}
      </div>
    </div>
  );
}
export function TaskRows({
  tasks,
  actions,
}: {
  tasks: Task[];
  actions: TaskActions;
}) {
  return (
    <>
      {tasks.map((t) => (
        <TaskRow key={t.path + ":" + t.id} task={t} actions={actions} />
      ))}
    </>
  );
}
export function Agenda({
  tasks,
  day,
  actions,
  calendar = false,
}: {
  tasks: Task[];
  day: string;
  actions: TaskActions;
  calendar?: boolean;
}) {
  const open = tasks.filter((t) =>
    calendar
      ? !t.completed && (t.scheduled === day || t.due === day)
      : dueNow(t, day),
  );
  const soon = calendar
    ? []
    : tasks.filter(
        (t) =>
          !t.completed &&
          !!t.due &&
          t.due > day &&
          t.due <= offsetDay(day, 3) &&
          !open.includes(t),
      );
  const done = tasks.filter((t) => t.completed && completedDay(t) === day);
  const addedToday = calendar
    ? []
    : tasks.filter(
        (t) => !t.completed && !nextDate(t) && t.path === `Daily/${day}.md`,
      );
  const historical = calendar
    ? tasks.filter(
        (t) =>
          t.completed &&
          completedDay(t) !== day &&
          (t.scheduled === day || t.due === day),
      )
    : [];
  return (
    <section className="agenda">
      <h2>{calendar ? "Tasks" : "Things to do"}</h2>
      <TaskRows tasks={open} actions={actions} />
      <AddTask actions={actions} date={day} key={day} />
      {addedToday.length > 0 && (
        <>
          <h3>Added today · Unscheduled</h3>
          <TaskRows tasks={addedToday} actions={actions} />
        </>
      )}
      {soon.length > 0 && (
        <>
          <h3>Due soon</h3>
          <TaskRows tasks={soon} actions={actions} />
        </>
      )}
      {done.length > 0 && (
        <details open={calendar}>
          <summary>Completed · {done.length}</summary>
          <TaskRows tasks={done} actions={actions} />
        </details>
      )}
      {historical.length > 0 && (
        <>
          <h3>Also planned for this day</h3>
          <TaskRows tasks={historical} actions={actions} />
        </>
      )}
    </section>
  );
}

export function Tasks({
  tasks,
  actions,
}: {
  tasks: Task[];
  actions: TaskActions;
}) {
  const [filter, setFilter] = useState<Filter>("Today");
  const [query, setQuery] = useState("");
  const { today } = actions;
  const groups = new Map<string, Task[]>();
  const ordered = tasks
    .slice()
    .sort(
      filter === "Completed"
        ? (a, b) => (b.completed_at || "").localeCompare(a.completed_at || "")
        : taskOrder,
    );
  for (const t of ordered) {
    if (
      !(t.text + " " + t.path)
        .toLowerCase()
        .includes(query.toLowerCase().trim())
    )
      continue;
    const date = nextDate(t);
    const key =
      filter === "Today"
        ? dueNow(t, today)
          ? date < today
            ? "Overdue"
            : "Today"
          : null
        : filter === "Upcoming"
          ? !t.completed && date > today
            ? date
            : null
          : filter === "Backlog"
            ? !t.completed && !date
              ? "Unscheduled"
              : null
            : filter === "Completed"
              ? t.completed
                ? completedDay(t) || "Date unknown"
                : null
              : t.completed
                ? "Completed"
                : date
                  ? "Scheduled or due"
                  : "Unscheduled";
    if (!key) continue;
    if (!groups.has(key)) groups.set(key, []);
    groups.get(key)!.push(t);
  }
  return (
    <div className="task-page">
      <div className="ledger-head">
        <h1>Tasks</h1>
        <label className="task-search">
          <Icon name="search" />
          <input
            type="search"
            value={query}
            placeholder="Find a task"
            aria-label="Find a task"
            onChange={(e) => setQuery(e.target.value)}
          />
        </label>
      </div>
      <div className="task-tabs" aria-label="Filter tasks">
        {filters.map((f) => (
          <button
            key={f}
            aria-pressed={filter === f}
            onClick={() => setFilter(f)}
          >
            {f}
          </button>
        ))}
      </div>
      {filter !== "Completed" && (
        <AddTask
          key={filter}
          actions={actions}
          date={
            filter === "Today"
              ? today
              : filter === "Upcoming"
                ? offsetDay(today, 1)
                : undefined
          }
        />
      )}
      {[...groups].map(([key, items]) => (
        <section key={key}>
          <h2>
            {/^\d{4}-/.test(key)
              ? label(key, {
                  weekday: "long",
                  month: "long",
                  day: "numeric",
                  year: "numeric",
                })
              : key}
          </h2>
          <TaskRows tasks={items} actions={actions} />
        </section>
      ))}
      {!groups.size && (
        <p className="ledger-empty">
          {query
            ? "No matching tasks."
            : filter === "Today"
              ? "Nothing scheduled for today."
              : filter === "Backlog"
                ? "Undated checkboxes from your notes will appear here."
                : "No tasks here yet."}
        </p>
      )}
    </div>
  );
}
