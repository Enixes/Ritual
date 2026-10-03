import type { Bounds } from "./types";

export function moveRegion(
  selection: Bounds | null,
  image: { width: number; height: number } | null,
  key: string,
  resize: boolean,
): Bounds | null {
  if (!image || image.width < 1 || image.height < 1) return null;
  const { width, height } = image;
  const initial: Bounds =
    selection && selection.width > 0 && selection.height > 0
      ? selection
      : {
          x: Math.floor(width / 4),
          y: Math.floor(height / 4),
          width: Math.max(1, Math.floor(width / 2)),
          height: Math.max(1, Math.floor(height / 2)),
        };
  const delta = key === "ArrowLeft" || key === "ArrowUp" ? -8 : 8;
  const horizontal = key === "ArrowLeft" || key === "ArrowRight";
  if (resize) {
    return {
      ...initial,
      width: horizontal
        ? Math.max(1, Math.min(width - initial.x, initial.width + delta))
        : initial.width,
      height: horizontal
        ? initial.height
        : Math.max(1, Math.min(height - initial.y, initial.height + delta)),
    };
  }
  return {
    ...initial,
    x: horizontal
      ? Math.max(0, Math.min(width - initial.width, initial.x + delta))
      : initial.x,
    y: horizontal
      ? initial.y
      : Math.max(0, Math.min(height - initial.height, initial.y + delta)),
  };
}
