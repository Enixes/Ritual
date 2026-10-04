import assert from "node:assert/strict";
import { matchingNotes, newNoteFromTitle } from "../src/quickAction.ts";

const notes = [
  { title: "Design notes", path: "Design notes.md" },
  { title: "Review", path: "Projects/Review.md" },
];

assert.deepEqual(newNoteFromTitle("  First thought  ", notes), {
  title: "First thought",
  path: "First thought.md",
});
assert.deepEqual(newNoteFromTitle("Résumé / Q&A", notes), {
  title: "Résumé / Q&A",
  path: "Résumé - Q-A.md",
});
assert.throws(() => newNoteFromTitle("!!!", notes), /Enter a note title/);
assert.throws(() => newNoteFromTitle("design notes", notes), /already exists/);
assert.deepEqual(matchingNotes(notes, "projects"), [notes[1]]);
assert.deepEqual(matchingNotes(notes, "DESIGN"), [notes[0]]);
assert.deepEqual(matchingNotes(notes, "missing"), []);
