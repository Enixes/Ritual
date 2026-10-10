import assert from "node:assert/strict";
import { nextTaskId } from "../src/taskNavigation.ts";

const tasks = ["high", "due", "backlog"];
assert.equal(nextTaskId(tasks, null, "j"), "high");
assert.equal(nextTaskId(tasks, null, "k"), "backlog");
assert.equal(nextTaskId(tasks, "high", "j"), "due");
assert.equal(nextTaskId(tasks, "backlog", "k"), "due");
assert.equal(nextTaskId(tasks, "backlog", "j"), "backlog");
assert.equal(nextTaskId(tasks, "high", "k"), "high");
assert.equal(nextTaskId([], null, "j"), null);
