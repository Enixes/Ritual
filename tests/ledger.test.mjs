import test from "node:test";
import assert from "node:assert/strict";
import {
  monthDay,
  monthGrid,
  offsetDay,
  dueNow,
  taskOrder,
  completedDay,
  localDay,
} from "../src/writing/dates.ts";

test("calendar handles leap years, year boundaries and six-row months", () => {
  assert.equal(monthDay("2024-01-31", 1), "2024-02-29");
  assert.equal(monthDay("2026-12-31", 1), "2027-01-31");
  assert.equal(offsetDay("2026-01-01", -1), "2025-12-31");
  const days = monthGrid("2026-03-10");
  assert.equal(days.length, 42);
  assert.equal(days[0], "2026-02-23");
  assert.equal(days.at(-1), "2026-04-05");
  assert.equal(localDay(new Date(2026, 10, 1, 0, 5)), "2026-11-01");
});
test("tasks use the earliest commitment and local completion day", () => {
  const base = {
    text: "Test",
    completed: false,
    scheduled: null,
    due: null,
    priority: "normal",
  };
  const overdue = { ...base, scheduled: "2026-11-01", due: "2026-12-30" };
  const deadline = { ...base, scheduled: "2027-02-07", due: "2026-12-15" };
  assert.equal(dueNow(base, "2026-12-15"), false);
  assert.equal(dueNow(overdue, "2026-12-15"), true);
  assert.equal(dueNow(deadline, "2026-12-15"), true);
  assert.equal(dueNow({ ...overdue, completed: true }, "2026-12-15"), false);
  assert.deepEqual([deadline, base, overdue].sort(taskOrder), [
    overdue,
    deadline,
    base,
  ]);
  assert.equal(
    completedDay({ completed_at: "2027-01-01T00:05:00+05:30" }),
    "2027-01-01",
  );
  assert.equal(completedDay({ completed_at: null }), undefined);
});
