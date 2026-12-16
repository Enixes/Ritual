import type { Note } from "../types";

export type Page = {
  path: string | null;
  text: string;
  base: string;
  caret: number;
  scroll: number;
};
export const blank = (): Page => ({
  path: null,
  text: "",
  base: "",
  caret: 0,
  scroll: 0,
});
export const fromNote = (note: Note): Page => ({
  ...blank(),
  path: note.path,
  text: note.content,
  base: note.content,
});
type Saved = {
  path: string | null;
  caret: number;
  scroll: number;
  pending?: { text: string; base: string };
};
export function remember(page: Page): string {
  const { path, caret, scroll, text, base } = page;
  const saved: Saved = { path, caret, scroll };
  if (text !== base) saved.pending = { text, base };
  return JSON.stringify(saved);
}
export function restore(
  raw: string | null,
  notes: Note[],
): { page: Page; moved: boolean } {
  if (!raw) return { page: blank(), moved: false };
  const saved: Saved = JSON.parse(raw);
  const note = notes.find((n) => n.path === saved.path);
  const moved = Boolean(saved.path && !note);
  const page = note ? fromNote(note) : blank();
  if (saved.pending) {
    page.path = saved.path;
    page.text = saved.pending.text;
    page.base = saved.pending.base;
  }
  page.caret = saved.caret || 0;
  page.scroll = saved.scroll || 0;
  return { page, moved };
}
