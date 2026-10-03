import assert from "node:assert/strict";
import test from "node:test";
import { moveRegion } from "../src/selection.ts";

test("keyboard selection starts centered and stays within image bounds", () => {
  const image = { width: 100, height: 60 };
  let selection = moveRegion(null, image, "ArrowRight", false);
  assert.deepEqual(selection, { x: 33, y: 15, width: 50, height: 30 });
  for (let i = 0; i < 100; i++)
    selection = moveRegion(selection, image, "ArrowRight", false);
  assert.equal(selection.x + selection.width, image.width);
  for (let i = 0; i < 100; i++)
    selection = moveRegion(selection, image, "ArrowUp", false);
  assert.equal(selection.y, 0);
});

test("keyboard resizing preserves a valid region at every edge", () => {
  const image = { width: 12, height: 9 };
  let selection = moveRegion(
    { x: 11, y: 8, width: 0, height: 0 },
    image,
    "ArrowRight",
    true,
  );
  assert.ok(selection.width >= 1 && selection.height >= 1);
  for (let i = 0; i < 100; i++)
    selection = moveRegion(selection, image, "ArrowRight", true);
  assert.ok(selection.x + selection.width <= image.width);
  for (let i = 0; i < 100; i++)
    selection = moveRegion(selection, image, "ArrowDown", true);
  assert.ok(selection.y + selection.height <= image.height);
});
