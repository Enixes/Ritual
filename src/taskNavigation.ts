export function nextTaskId(
  ids: string[],
  currentId: string | null,
  direction: "j" | "k",
): string | null {
  if (ids.length === 0) return null;
  const current = currentId === null ? -1 : ids.indexOf(currentId);
  if (current < 0) return direction === "j" ? ids[0] : ids[ids.length - 1];
  const next = Math.max(
    0,
    Math.min(ids.length - 1, current + (direction === "j" ? 1 : -1)),
  );
  return ids[next];
}
