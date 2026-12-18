import assert from "node:assert/strict";
import { readFile } from "node:fs/promises";
import { stripTypeScriptTypes } from "node:module";
import test from "node:test";

const source = await readFile(new URL("./index.ts", import.meta.url), "utf8");
const javascript = stripTypeScriptTypes(
  source.replace(
    'import { MediaDetection } from "nsh-aincrad/native";',
    "const MediaDetection = globalThis.__mediaDetectionTest;",
  ),
);
globalThis.__mediaDetectionTest = { snapshot: () => Promise.resolve('{"sessions":[]}') };
const { monitorMediaSessions } = await import(
  `data:text/javascript,${encodeURIComponent(javascript)}`
);

const session = (sourceId, title, state = "playing") => ({
  sourceId,
  sourceName: null,
  state,
  title,
  artists: [],
  album: null,
});
const waitFor = async (condition) => {
  const deadline = Date.now() + 2000;
  while (!condition()) {
    if (Date.now() > deadline) throw new Error("Timed out waiting for monitor");
    await new Promise((resolve) => setTimeout(resolve, 2));
  }
};

test("tracks multiple sources, pauses, transient states and track changes", async () => {
  const snapshots = [
    [session("a", "one"), session("b", "other")],
    [session("a", "one", "changing"), session("b", "other", "paused")],
    [session("a", "two"), session("b", "other")],
    [],
  ];
  const events = [];
  let calls = 0;
  globalThis.__mediaDetectionTest.snapshot = async () =>
    JSON.stringify({ sessions: snapshots[calls++] ?? [] });
  const stop = monitorMediaSessions({
    intervalMs: 5,
    onStart: (s) => {
      events.push(`start ${s.sourceId} ${s.title}`);
    },
    onEnd: (s) => {
      events.push(`end ${s.sourceId} ${s.title}`);
    },
    onError: (error) => {
      throw error;
    },
  });
  try {
    await waitFor(() => events.length === 8);
    assert.deepEqual(events, [
      "start a one",
      "start b other",
      "end b other",
      "end a one",
      "start a two",
      "start b other",
      "end a two",
      "end b other",
    ]);
  } finally {
    stop();
  }
});

test("errors preserve state and callback failures are reported", async () => {
  let calls = 0;
  const errors = [];
  const events = [];
  globalThis.__mediaDetectionTest.snapshot = async () => {
    calls++;
    if (calls === 2) throw new Error("offline");
    if (calls === 3)
      return JSON.stringify({ sessions: [session("a", "one"), session("a", "two")] });
    return JSON.stringify({ sessions: calls < 4 ? [session("a", "one")] : [] });
  };
  const stop = monitorMediaSessions({
    intervalMs: 5,
    onStart: () => {
      events.push("start");
      throw new Error("callback");
    },
    onEnd: () => {
      events.push("end");
    },
    onError: (error) => {
      errors.push(error.message);
    },
  });
  try {
    await waitFor(() => events.includes("end"));
    assert.deepEqual(events, ["start", "end"]);
    assert.deepEqual(errors, ["callback", "offline", "Duplicate media source ID: a"]);
  } finally {
    stop();
  }
});

test("does not overlap requests and cancellation ignores an in-flight result", async () => {
  let resolveSnapshot;
  let calls = 0;
  const events = [];
  globalThis.__mediaDetectionTest.snapshot = () => {
    calls++;
    return new Promise((resolve) => {
      resolveSnapshot = resolve;
    });
  };
  const stop = monitorMediaSessions({
    intervalMs: 5,
    onStart: () => {
      events.push("start");
    },
    onEnd: () => {
      events.push("end");
    },
    onError: () => {
      events.push("error");
    },
  });
  await new Promise((resolve) => setTimeout(resolve, 30));
  assert.equal(calls, 1);
  stop();
  stop();
  resolveSnapshot(JSON.stringify({ sessions: [session("a", "one")] }));
  await new Promise((resolve) => setTimeout(resolve, 20));
  assert.equal(calls, 1);
  assert.deepEqual(events, []);
});

test("rejects invalid polling intervals", () => {
  for (const intervalMs of [0, -1, Infinity, NaN, 2147483648]) {
    assert.throws(
      () => monitorMediaSessions({ intervalMs, onStart() {}, onEnd() {}, onError() {} }),
      RangeError,
    );
  }
});
