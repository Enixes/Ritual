import assert from "node:assert/strict";
import { applySourceChanges } from "../src/writing/source.ts";
import { blank, remember, restore, fromNote } from "../src/writing/session.ts";
const note = {
  path: "Projects/Ideas.md",
  title: "Ideas",
  content: "---\r\ntags: [work]\r\n---\nA thought\r\n",
  modified_at: "2026-12-05T00:00:00Z",
};
const offset = note.content.replace(/\r\n/g, "\n").indexOf("thought");
assert.equal(
  applySourceChanges(note.content, [
    { from: offset, to: offset + 7, text: "new thought" },
  ]),
  note.content.replace("A thought", "A new thought"),
);
assert.equal(
  applySourceChanges("a\r\nb\nc", [
    { from: 0, to: 1, text: "A" },
    { from: 4, to: 5, text: "C\nD" },
  ]),
  "A\r\nb\nC\r\nD",
);
const edited = {
  ...fromNote(note),
  text: note.content + "Unsaved",
  caret: 12,
  scroll: 80,
};
assert.deepEqual(restore(remember(edited), [note]).page, edited);
assert.equal(restore(remember(edited), []).page.text, edited.text);
assert.deepEqual(restore(remember(fromNote(note)), []), {
  page: blank(),
  moved: true,
});
assert.equal(JSON.parse(remember(fromNote(note))).pending, undefined);
