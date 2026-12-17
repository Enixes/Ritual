import { useCallback, useEffect, useId, useRef, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { Icon } from "./Icons";
import "./insight-settings.css";

export type InsightStatus = {
  enabled: boolean;
  available: boolean;
  reason: string;
};

export function InsightSettings({
  onSavingChange,
}: {
  onSavingChange?: (saving: boolean) => void;
}) {
  const description = useId();
  const [status, setStatus] = useState<InsightStatus>();
  const [pending, setPending] = useState<boolean | null>(null);
  const [checking, setChecking] = useState(false);
  const [error, setError] = useState("");
  const revision = useRef(0);
  const saving = useRef(false);

  const refresh = useCallback(async () => {
    if (saving.current) return;
    const request = ++revision.current;
    setChecking(true);
    try {
      const next = await invoke<InsightStatus>("insights_status");
      if (request === revision.current) {
        setStatus(next);
        setError("");
      }
    } catch (e) {
      if (request === revision.current) setError(String(e));
    } finally {
      if (request === revision.current) setChecking(false);
    }
  }, []);

  useEffect(() => {
    const listener = listen("insights-changed", refresh);
    void refresh();
    window.addEventListener("focus", refresh);
    return () => {
      revision.current++;
      window.removeEventListener("focus", refresh);
      void listener.then((remove) => remove());
    };
  }, [refresh]);

  async function change(enabled: boolean) {
    if (!status || saving.current) return;
    // A status check started before this change must not undo it.
    const request = ++revision.current;
    saving.current = true;
    onSavingChange?.(true);
    setChecking(false);
    setPending(enabled);
    setError("");
    try {
      await invoke("insights_configure", { enabled });
      if (request === revision.current) setStatus({ ...status, enabled });
    } catch (e) {
      if (request === revision.current) setError(String(e));
    } finally {
      saving.current = false;
      setPending(null);
      onSavingChange?.(false);
    }
  }

  return (
    <fieldset className="insight-settings" disabled={pending !== null}>
      <legend>Note insights</legend>
      <label className="insight-choice">
        <input
          type="checkbox"
          checked={pending ?? status?.enabled ?? false}
          disabled={!status?.available && !status?.enabled}
          aria-describedby={description}
          onChange={(event) => void change(event.target.checked)}
        />
        Use Apple Intelligence
        {status?.available && <span>Recommended</span>}
      </label>
      <small id={description}>
        Your Mac reviews notes you typed or dictated today and yesterday. All
        processing stays on this Mac, including context from pointer clippings
        if you enable them.
      </small>
      <ul>
        <li>
          <Icon name="today" /> See a summary and topics in Today.
        </li>
        <li>
          <Icon name="tasks" /> Review suggested tasks and dates before adding
          them.
        </li>
        <li>
          <Icon name="pen" /> Preview cleaned-up voice transcripts.
        </li>
      </ul>
      <small>
        Your original notes stay intact. Ritual keeps insights in memory and
        saves your decisions about suggested tasks.
      </small>
      {pending !== null ? (
        <small role="status">Saving preference…</small>
      ) : !status && checking ? (
        <small role="status">Checking Apple Intelligence…</small>
      ) : error || (status && !status.available) ? (
        <div className="insight-availability">
          <small role={error ? "alert" : "status"}>
            {error || status?.reason || "Apple Intelligence is unavailable."}
          </small>
          <button type="button" disabled={checking} onClick={refresh}>
            {checking ? "Checking…" : "Check again"}
          </button>
        </div>
      ) : null}
    </fieldset>
  );
}
