import { useEffect, useRef, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import type { Note } from "../types";
import type { InsightStatus } from "./InsightSettings";

type Source = {
  key: string;
  id: string;
  path: string;
  day: string;
  line: number;
  voice: boolean;
  text: string;
};

export type Suggestion = {
  id: string;
  text: string;
  evidence: string;
  scheduled: string;
  due: string;
};
type Analysis = {
  title: string;
  summary: string;
  topics: string[];
  cleaned: string;
  tasks: Suggestion[];
};
export type Reading = Source & Analysis;
type Brief = { day: string; summary: string; readings: Reading[] };
type Feed = {
  folder: string;
  today: string;
  briefs: Brief[];
  pending: boolean;
  error: string;
};
export type Insights = (Feed & { retry: () => void }) | null;

// Summarize busy days in batches so that early thoughts still reach the recap.
async function recap(
  folder: string,
  summaries: string[],
  active: () => boolean,
): Promise<string> {
  const batches: string[] = [];
  let batch = "";
  for (const summary of summaries) {
    if (batch && batch.length + summary.length + 1 > 3000) {
      batches.push(batch);
      batch = "";
    }
    batch += (batch ? "\n" : "") + summary;
  }
  if (batch) batches.push(batch);
  const parts: string[] = [];
  for (const text of batches) {
    if (!active()) return "";
    const result = await invoke<{ summary: string }>("insights_generate", {
      folder,
      text,
      source: null,
      voice: false,
    });
    if (!result.summary)
      throw new Error("Apple Intelligence couldn’t summarize these notes.");
    parts.push(result.summary);
  }
  if (parts.length >= summaries.length) return parts.join(" ");
  return parts.length < 2 ? parts[0] : recap(folder, parts, active);
}

// Keep results in the main window only. Source keys include the writing day,
// note identity and exact prose, so checkbox edits don't restart analysis.
export function useInsights(
  folder: string | null,
  today: string,
  notes: Note[],
): Insights {
  const [feed, setFeed] = useState<Feed | null>(null);
  const [refresh, setRefresh] = useState(0);
  const readings = useRef(new Map<string, Analysis>());
  const recaps = useRef(new Map<string, string>());
  const queue = useRef(Promise.resolve());

  useEffect(() => {
    const reset = () => {
      readings.current.clear();
      recaps.current.clear();
      setFeed(null);
    };
    reset();
    if (!folder) return;
    const listener = listen("insights-changed", () => {
      reset();
      setRefresh((n) => n + 1);
    });
    return () => {
      void listener.then((stop) => stop());
    };
  }, [folder]);

  useEffect(() => {
    if (!folder) return;
    let live = true;
    let timer = 0;
    const current = { folder, today };
    const fail = (error: unknown) => {
      if (live)
        setFeed({
          ...current,
          briefs: [],
          pending: false,
          error: String(error),
        });
    };
    async function collect() {
      const sources = await invoke<Source[] | null>("insights_sources", {
        folder,
        day: today,
      });
      if (!live) return;
      if (!sources?.length) {
        readings.current.clear();
        recaps.current.clear();
        setFeed(null);
        return;
      }
      const keys = new Set(sources.map((s) => s.key));
      for (const key of readings.current.keys()) {
        if (!keys.has(key)) readings.current.delete(key);
      }
      const days = [...new Set(sources.map((s) => s.day))];
      const groups = days.map((day) => {
        const entries = sources.filter((s) => s.day === day);
        return { day, entries, key: entries.map((s) => s.key).join(",") };
      });
      for (const key of recaps.current.keys()) {
        if (!groups.some((g) => g.key === key)) recaps.current.delete(key);
      }
      let error = "";
      function publish(pending: boolean) {
        if (!live) return;
        const briefs = groups.map(({ day, entries, key }) => {
          const items = entries.flatMap((source) => {
            const result = readings.current.get(source.key);
            return result ? [{ ...source, ...result }] : [];
          });
          const summary =
            recaps.current.get(key) ??
            (entries.length === 1 || !pending
              ? items
                  .slice(0, 2)
                  .map((item) => item.summary)
                  .join(" ")
              : "");
          return { day, summary: summary || "", readings: items };
        });
        setFeed({ ...current, briefs, pending, error });
      }
      const needsWork = groups.some(
        ({ entries, key }) =>
          entries.some((s) => !readings.current.has(s.key)) ||
          (entries.length > 1 && !recaps.current.has(key)),
      );
      publish(needsWork);
      if (!needsWork) return;

      async function process() {
        if (!live) return;
        const status = await invoke<InsightStatus>("insights_status");
        if (!live) return;
        if (!status.enabled) return setFeed(null);
        if (!status.available) return fail(status.reason);
        for (const { entries, key } of groups) {
          for (const source of entries) {
            if (!live) return;
            if (readings.current.has(source.key)) continue;
            try {
              const result = await invoke<Analysis>("insights_generate", {
                folder,
                text: source.text,
                source: source.id,
                voice: source.voice,
              });
              if (!live) return;
              readings.current.set(source.key, result);
              publish(true);
            } catch (e) {
              error = String(e);
            }
          }
          if (!live) return;
          if (entries.length < 2 || recaps.current.has(key)) continue;
          const summaries = entries.map(
            (s) => readings.current.get(s.key)?.summary ?? "",
          );
          if (summaries.some((s) => !s)) continue;
          try {
            const result = await recap(current.folder, summaries, () => live);
            if (!live) return;
            recaps.current.set(key, result);
            publish(true);
          } catch (e) {
            error = String(e);
          }
        }
        publish(false);
      }
      // Coalesce autosaves. Let a running session finish before loading another.
      timer = window.setTimeout(() => {
        queue.current = queue.current.then(process).catch(fail);
      }, 1200);
    }
    void collect().catch(fail);
    return () => {
      live = false;
      clearTimeout(timer);
    };
  }, [folder, today, notes, refresh]);

  if (!feed || feed.folder !== folder || feed.today !== today) return null;
  return { ...feed, retry: () => setRefresh((n) => n + 1) };
}
