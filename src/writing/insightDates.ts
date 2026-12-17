import { localDay, noon, offsetDay } from "./dates.ts";

const weekdays =
  "monday tuesday wednesday thursday friday saturday sunday".split(" ");
const months =
  "january february march april may june july august september october november december".split(
    " ",
  );
const numbers =
  "one two three four five six seven eight nine ten eleven twelve".split(" ");

function validDay(day: string) {
  return /^[1-9]\d{3}-\d{2}-\d{2}$/.test(day) && localDay(noon(day)) === day;
}

function namedDate(text: string, day: string) {
  // Normalize “21st of March” and “March 21st” to the same order.
  const ordered = text.replace(
    /^(\d{1,2}(?:st|nd|rd|th)?) (?:of )?([a-z]+)\.?(?=$|,| )/,
    "$2 $1",
  );
  const match = /^([a-z]+)\.? (\d{1,2})(?:st|nd|rd|th)?(?:,? (\d{4}))?$/.exec(
    ordered,
  );
  if (!match) return null;
  const [, name, date, year] = match;
  const month =
    months.findIndex(
      (m) =>
        name === m ||
        name === m.slice(0, 3) ||
        (m === "september" && name === "sept"),
    ) + 1;
  if (!month) return null;
  const suffix = String(month).padStart(2, "0") + "-" + date.padStart(2, "0");
  const currentYear = Number(day.slice(0, 4));
  const inferredYear = suffix < day.slice(5) ? currentYear + 1 : currentYear;
  const result = `${year ?? inferredYear}-${suffix}`;
  return validDay(result) ? result : null;
}

// Only resolve an entire phrase quoted from a task, anchored to its writing day.
export function resolveInsightDate(phrase: string, day: string): string | null {
  if (!validDay(day)) return null;
  const text = phrase
    .trim()
    .toLowerCase()
    .replace(/\s+/g, " ")
    .replace(/[.,!?।]+$/, "")
    .replace(/^due /, "")
    .replace(/^(?:by|on|for) /, "")
    .replace(/ at (?:[01]?\d|2[0-3]):[0-5]\d$/, "")
    .replace(/ at (?:0?[1-9]|1[0-2])(?::[0-5]\d)? ?[ap]m$/, "")
    .replace(/ (?:morning|afternoon|evening|night|at noon)$/, "");
  if (validDay(text)) return text;
  if (text === "today" || text === "tonight") return day;
  if (text === "yesterday") return offsetDay(day, -1);
  if (["tomorrow", "कल सुबह", "kal subah"].includes(text))
    return offsetDay(day, 1);
  if (/^(?:the )?day after tomorrow$/.test(text)) return offsetDay(day, 2);

  const relative = /^in ([1-9]\d{0,2}|[a-z]+) (day|week)s?$/.exec(text);
  if (relative) {
    const count = Number(relative[1]) || numbers.indexOf(relative[1]) + 1;
    return count
      ? offsetDay(day, count * (relative[2] === "week" ? 7 : 1))
      : null;
  }

  const weekday = /^(?:(this|next) )?([a-z]+)$/.exec(text);
  if (weekday) {
    const target = weekdays.findIndex(
      (d) => d === weekday[2] || d.slice(0, 3) === weekday[2],
    );
    if (target < 0) return null;
    // Calendar weeks start on Monday. Bare weekdays include the writing day.
    const delta = target - ((noon(day).getDay() + 6) % 7);
    if (weekday[1] === "this") return offsetDay(day, delta);
    if (weekday[1] === "next") return offsetDay(day, delta + 7);
    return offsetDay(day, (delta + 7) % 7);
  }
  return namedDate(text, day);
}
