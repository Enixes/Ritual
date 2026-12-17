import test from "node:test";
import assert from "node:assert/strict";
import { resolveInsightDate } from "../src/writing/insightDates.ts";

test("relative dates follow the writing day, including leap and DST boundaries", () => {
  assert.equal(resolveInsightDate("Today", "2026-12-16"), "2026-12-16");
  assert.equal(resolveInsightDate("yesterday", "2027-01-01"), "2026-12-31");
  assert.equal(
    resolveInsightDate("by tomorrow morning", "2024-02-28"),
    "2024-02-29",
  );
  assert.equal(
    resolveInsightDate("the day after tomorrow", "2026-12-31"),
    "2027-01-02",
  );
  assert.equal(resolveInsightDate("in 2 days", "2026-03-07"), "2026-03-09");
  assert.equal(resolveInsightDate("in two weeks", "2026-10-27"), "2026-11-10");
  for (const text of ["kal subah", "कल सुबह।"]) {
    assert.equal(resolveInsightDate(text, "2026-12-31"), "2027-01-01");
  }
});

test("weekdays use Monday calendar weeks and accept a stated time", () => {
  const day = "2026-12-16"; // Wednesday
  assert.equal(resolveInsightDate("Wednesday", day), day);
  assert.equal(resolveInsightDate("Monday", day), "2026-12-21");
  assert.equal(resolveInsightDate("this Friday", day), "2026-12-18");
  assert.equal(resolveInsightDate("Next Fri.", day), "2026-12-25");
  assert.equal(resolveInsightDate("by Friday at 3 pm", day), "2026-12-18");
  assert.equal(
    resolveInsightDate("tomorrow morning at 09:00", day),
    "2026-12-17",
  );
});

test("explicit dates retain the year, missing years use the next occurrence", () => {
  const day = "2026-12-16";
  assert.equal(resolveInsightDate("due on 2025-10-04", day), "2025-10-04");
  assert.equal(resolveInsightDate("Jan. 2nd, 2028", day), "2028-01-02");
  assert.equal(resolveInsightDate("21st of March", day), "2027-03-21");
  assert.equal(resolveInsightDate("16 Dec", day), day);
});

test("unresolved phrases and impossible days do not receive guessed dates", () => {
  for (const text of [
    "",
    "03/04",
    "4 pm",
    "morning",
    "kal",
    "कल",
    "next week",
    "soon",
    "Friday or Saturday",
    "Jan 32",
    "2026-02-29",
    "Feb 29, 2026",
    "in -1 days",
    "Saturday at 29:42",
    "remind me tomorrow",
  ]) {
    assert.equal(resolveInsightDate(text, "2026-12-16"), null, text);
  }
  assert.equal(resolveInsightDate("tomorrow", "2026-02-29"), null);
});
