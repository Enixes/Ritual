import type { Note } from "./types";

export function newNoteFromTitle(titleInput: string, notes: Note[]) {
  const title = titleInput.trim();
  const stem = title.replace(/[^\p{L}\p{N} _-]/gu, "-").trim();
  if (!/[\p{L}\p{N}]/u.test(stem)) throw new Error("Enter a note title.");
  const path = `${stem}.md`;
  if (notes.some((note) => note.path.toLowerCase() === path.toLowerCase()))
    throw new Error("A note with that title already exists.");
  return { title, path };
}

export function matchingNotes(notes: Note[], query: string) {
  const needle = query.trim().toLocaleLowerCase();
  return notes.filter((note) =>
    `${note.title} ${note.path}`.toLocaleLowerCase().includes(needle),
  );
}
