import { useEffect, useState } from "react";
import type { Task } from "../types";
import { TaskForm, type TaskActions } from "./Tasks";
import { label, dueNow } from "./dates";
import { resolveInsightDate } from "./insightDates";
import type { Insights, Reading, Suggestion } from "./useInsights";
import { Icon } from "./Icons";
import "./insights.css";

function sourceName(source: Reading) {
  const filename = source.path.split("/").pop()?.replace(/\.md$/, "");
  return source.path === `Daily/${source.day}.md`
    ? "Daily note"
    : source.voice
      ? "Voice note"
      : filename;
}

function ReviewTask({
  source,
  task,
  actions,
  onReview,
}: {
  source: Reading;
  task: Suggestion;
  actions: TaskActions;
  onReview: (added: boolean) => void;
}) {
  const [editing, setEditing] = useState(false);
  const scheduled = resolveInsightDate(task.scheduled, source.day);
  const due = resolveInsightDate(task.due, source.day);
  const dateLabel = (day: string) =>
    label(day, {
      weekday: "short",
      month: "short",
      day: "numeric",
      ...(day.slice(0, 4) !== actions.today.slice(0, 4) && { year: "numeric" }),
    });
  const dateInfo = [
    scheduled
      ? "Plan for " + dateLabel(scheduled)
      : task.scheduled && "Check “" + task.scheduled + "”",
    due ? "Due " + dateLabel(due) : task.due && "Check “" + task.due + "”",
  ]
    .filter(Boolean)
    .join(" · ");
  return (
    <article className="insight-task">
      <div>
        <p>{task.text}</p>
        {dateInfo && <small className="suggested-date">{dateInfo}</small>}
        <button
          className="insight-quote"
          onClick={() => actions.open(source.path, source.line)}
          title={source.path}
        >
          “{task.evidence}”{" "}
          <span>
            {sourceName(source)} ·{" "}
            {source.day === actions.today ? "Today" : "Yesterday"} ↗
          </span>
        </button>
      </div>
      {editing ? (
        <TaskForm
          suggestion={{ text: task.text, scheduled, due }}
          close={() => setEditing(false)}
          mutate={async (command, args) => {
            const { path, day, key } = source;
            await actions.mutate(command, {
              ...args,
              review: {
                path,
                day,
                key,
                text: task.text,
                evidence: task.evidence,
              },
            });
            onReview(true);
          }}
        />
      ) : (
        <div className="ledger-actions">
          <button onClick={() => onReview(false)}>Dismiss</button>
          <button className="ink-button" onClick={() => setEditing(true)}>
            Review task
          </button>
        </div>
      )}
    </article>
  );
}

function Sources({
  readings,
  open,
}: {
  readings: Reading[];
  open: TaskActions["open"];
}) {
  return (
    <details className="insight-sources">
      <summary>Sources · {readings.length}</summary>
      {readings.map((source) => (
        <div key={source.key}>
          <button
            onClick={() => open(source.path, source.line)}
            title={source.path}
          >
            {source.title || sourceName(source)} ↗
          </button>
          <small>{source.summary}</small>
        </div>
      ))}
    </details>
  );
}

export function TodayInsights({
  insights,
  tasks,
  actions,
}: {
  insights: Insights;
  tasks: Task[];
  actions: TaskActions;
}) {
  const [lastReview, setLastReview] = useState<{ added: boolean }>();
  useEffect(() => {
    if (!lastReview) return;
    if (!insights) {
      setLastReview(undefined);
      return;
    }
    const timer = window.setTimeout(() => setLastReview(undefined), 3500);
    return () => clearTimeout(timer);
  }, [lastReview, !!insights]);
  if (!insights) return null;
  const { briefs, pending, error } = insights;
  const seen = new Set(tasks.map((task) => task.id));
  const proposals = briefs.flatMap(({ readings }) =>
    readings.flatMap((source) =>
      source.tasks.flatMap((task) => {
        if (
          (source.voice && seen.has("voice-" + source.id)) ||
          seen.has(task.id) ||
          localStorage.getItem("ritual.review:" + task.id)
        )
          return [];
        seen.add(task.id);
        return [{ source, task }];
      }),
    ),
  );
  const now = new Date().getHours();
  const morning = now < 12;
  const open = tasks.filter((task) => dueNow(task, actions.today));
  const first = briefs.find((b) => b.summary);
  const showYesterday = first?.day !== actions.today;
  return (
    <section className="today-insights" aria-label="Note insights">
      {first && (
        <div className="daily-brief">
          <div className="brief-heading">
            <Icon name="pen" />
            {morning
              ? "Good morning"
              : showYesterday
                ? "Yesterday in brief"
                : "Today so far"}
          </div>
          <p>
            {morning && showYesterday && <em>Yesterday · </em>}
            {first.summary}
          </p>
          {morning && open.length > 0 && (
            <small>
              {open.length} {open.length === 1 ? "task needs" : "tasks need"}{" "}
              your attention today.
            </small>
          )}
          <div className="brief-topics">
            {[...new Set(first.readings.flatMap((s) => s.topics))]
              .slice(0, 5)
              .join("  ·  ")}
          </div>
          <Sources readings={first.readings} open={actions.open} />
          {briefs
            .filter((b) => b !== first && b.summary)
            .map((b) => (
              <details key={b.day}>
                <summary>Yesterday in brief</summary>
                <p>{b.summary}</p>
                <Sources readings={b.readings} open={actions.open} />
              </details>
            ))}
        </div>
      )}
      {!!proposals.length && (
        <div className="insight-proposals">
          <h2>Suggested tasks</h2>
          {proposals.map(({ source, task }) => (
            <ReviewTask
              key={task.id}
              task={task}
              source={source}
              actions={actions}
              onReview={(added) => {
                localStorage.setItem("ritual.review:" + task.id, "1");
                setLastReview({ added });
              }}
            />
          ))}
        </div>
      )}
      {lastReview?.added && <small role="status">Added to Tasks.</small>}
      {pending && <small role="status">Reviewing notes on this Mac…</small>}
      {error && !pending && (
        <small role="status">
          {error} <button onClick={insights.retry}>Try again</button>
        </small>
      )}
    </section>
  );
}
