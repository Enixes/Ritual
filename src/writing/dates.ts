import type { Task } from "../types";
const pad = (v: number) => String(v).padStart(2, "0");
export function localDay(date = new Date()) {
  return [
    date.getFullYear(),
    pad(date.getMonth() + 1),
    pad(date.getDate()),
  ].join("-");
}
export function noon(day: string) {
  return new Date(day + "T12:00:00");
}
export function offsetDay(day: string, by: number) {
  const date = noon(day);
  date.setDate(date.getDate() + by);
  return localDay(date);
}
export function monthDay(day: string, by: number) {
  const d = noon(day);
  const wanted = d.getDate();
  d.setDate(1);
  d.setMonth(d.getMonth() + by);
  const last = new Date(d.getFullYear(), d.getMonth() + 1, 0).getDate();
  d.setDate(Math.min(wanted, last));
  return localDay(d);
}
export function monthGrid(day: string) {
  const first = day.slice(0, 8) + "01";
  const before = (noon(first).getDay() + 6) % 7;
  const count = noon(offsetDay(monthDay(first, 1), -1)).getDate();
  return Array.from({ length: Math.ceil((before + count) / 7) * 7 }, (_, i) =>
    offsetDay(first, i - before),
  );
}
export function label(
  day: string,
  options: Intl.DateTimeFormatOptions = { month: "short", day: "numeric" },
) {
  const date = noon(day);
  return isNaN(date.getTime())
    ? day
    : date.toLocaleDateString(undefined, options);
}
export function nextDate(t: Task) {
  return [t.scheduled, t.due].filter((v): v is string => !!v).sort()[0] || "";
}
export const completedDay = (t: Task) => t.completed_at?.slice(0, 10);
export const dueNow = (t: Task, today: string) =>
  !t.completed && !!nextDate(t) && nextDate(t) <= today;
export function taskOrder(a: Task, b: Task) {
  const priorities = { high: 0, normal: 1, low: 2 };
  return (
    Number(a.completed) - Number(b.completed) ||
    (nextDate(a) || "9999").localeCompare(nextDate(b) || "9999") ||
    priorities[a.priority] - priorities[b.priority] ||
    a.text.localeCompare(b.text)
  );
}
