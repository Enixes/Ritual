import { useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import "./voice.css";

interface VoiceStatus {
  available: boolean;
  loginAvailable: boolean;
  login: boolean;
  approval: boolean;
  microphone: boolean;
  screen: boolean;
  model: boolean;
  registered: boolean;
  testArmed: boolean;
  options: {
    enabled: boolean;
    shortcut: string;
    pointer: boolean;
    language: string;
  };
}

function configure(action: string, enabled = false, value = "") {
  return invoke<void>("voice_configure", { action, enabled, value });
}

export function VoiceSettings() {
  const [state, setState] = useState<VoiceStatus>();
  const [pending, setPending] = useState("");
  const [feedback, setFeedback] = useState("");
  const [armed, setArmed] = useState(false);
  const [recording, setRecording] = useState(false);
  const [error, setError] = useState("");
  useEffect(() => {
    const refresh = () =>
      void invoke<VoiceStatus>("voice_status")
        .then((status) => {
          setState(status);
          setArmed(status.testArmed);
        })
        .catch((e) => setError(String(e)));
    refresh();
    const listener = listen<string>("voice-feedback", ({ payload }) => {
      setFeedback(payload);
      setArmed(false);
    });
    window.addEventListener("focus", refresh);
    return () => {
      window.removeEventListener("focus", refresh);
      void listener.then((f) => f());
      void configure("test", false).catch(() => {});
    };
  }, []);
  async function update(action: string, enabled = false, value = "") {
    setError("");
    setFeedback("");
    setPending(action);
    try {
      await configure(action, enabled, value);
      if (action === "test") setArmed(enabled);
      if (action === "enable" && !enabled) setArmed(false);
      setState(await invoke<VoiceStatus>("voice_status"));
    } catch (e) {
      setError(String(e));
    } finally {
      setPending("");
    }
  }
  const options = state?.options;
  const label = options?.shortcut
    .replace(/Ctrl|Control/i, "⌃")
    .replace(/Alt|Option/i, "⌥")
    .replace(/Shift/i, "⇧")
    .replace(/Super|Meta|Command/i, "⌘")
    .replaceAll("+", "");
  return (
    <fieldset className="voice-settings" disabled={!!pending}>
      <legend>Voice capture</legend>
      {state && options && (
        <>
          {state.available ? (
            <>
              <label className="voice-option">
                <input
                  type="checkbox"
                  checked={options.enabled}
                  onChange={(e) => void update("enable", e.target.checked)}
                />
                Hold to speak
              </label>
              <small>
                Hold <kbd>{label}</kbd> and speak. Release to save a note. The
                microphone is off between holds.
              </small>
              <button
                type="button"
                className="voice-key"
                aria-pressed={recording}
                onClick={() => setRecording(!recording)}
                onBlur={() => setRecording(false)}
                onKeyDown={(e) => {
                  if (!recording || e.key === "Tab") return;
                  e.preventDefault();
                  e.stopPropagation();
                  if (e.key === "Escape") {
                    setRecording(false);
                    return;
                  }
                  if (
                    e.repeat ||
                    ["Control", "Alt", "Shift", "Meta"].includes(e.key)
                  )
                    return;
                  const mods = [
                    e.ctrlKey && "Ctrl",
                    e.altKey && "Alt",
                    e.shiftKey && "Shift",
                    e.metaKey && "Super",
                  ].filter(Boolean);
                  if (!mods.length) {
                    setError("Include Control, Option, Shift or Command.");
                    return;
                  }
                  setRecording(false);
                  void update(
                    "shortcut",
                    false,
                    [
                      ...mods,
                      e.code.replace(/^(Key|Digit)(?=[A-Z0-9]$)/, ""),
                    ].join("+"),
                  );
                }}
              >
                <kbd>{recording ? "Press shortcut…" : label}</kbd>
                <span>{recording ? "Esc to cancel" : "Change shortcut"}</span>
              </button>
              {options.enabled && (
                <>
                  {!state.registered && (
                    <small role="alert">
                      Shortcut unavailable. Choose another combination.
                    </small>
                  )}
                  <small>
                    {state.microphone
                      ? "On-device speech · " +
                        options.language.replace("_", "–")
                      : "Allow Ritual in Privacy & Security → Microphone."}
                  </small>
                  <button
                    type="button"
                    onClick={() => void update("enable", true)}
                  >
                    Prepare speech language
                  </button>
                  <label className="voice-option">
                    <input
                      type="checkbox"
                      checked={options.pointer}
                      onChange={(e) => void update("pointer", e.target.checked)}
                    />
                    Include a pointer clipping
                  </label>
                  <small>
                    Save one 480 × 320 pt image around the pointer.{" "}
                    {options.pointer && !state.screen
                      ? "Allow Screen Recording and reopen Ritual. Voice still works."
                      : state.model
                        ? "Apple Intelligence can add context on this Mac."
                        : "Your note works without Apple Intelligence."}
                  </small>
                  <button
                    type="button"
                    disabled={!state.registered || !state.microphone}
                    onClick={() => void update("test", !armed)}
                  >
                    {armed ? "Cancel test" : "Try a disposable thought"}
                  </button>
                  {armed && (
                    <small role="status">
                      Hold {label} until you finish speaking. This next capture
                      will be deleted.
                    </small>
                  )}
                </>
              )}
            </>
          ) : (
            <small>
              Voice capture requires macOS 26 or later and a Mac with on-device
              speech transcription.
            </small>
          )}
          {state.loginAvailable && (
            <label className="voice-option">
              <input
                type="checkbox"
                checked={state.login}
                onChange={(e) => void update("login", e.target.checked)}
              />
              Start Ritual at login
            </label>
          )}
          {state.approval && (
            <button type="button" onClick={() => void update("login", true)}>
              Approve in Login Items…
            </button>
          )}
        </>
      )}
      {pending && (
        <small role="status">
          {pending === "enable" ? "Preparing on-device speech…" : "Updating…"}
        </small>
      )}
      {feedback && <small role="status">{feedback}</small>}
      {error && <small role="alert">{error}</small>}
    </fieldset>
  );
}

type Draft = {
  id: string;
  vault: string;
  path?: string;
  error?: string;
  transcript?: string;
  suggestion?: string;
};

export function VoiceDrafts() {
  const [items, setItems] = useState<Draft[]>([]);
  const [error, setError] = useState("");
  function refresh() {
    void invoke<Draft[]>("voice_drafts")
      .then(setItems)
      .catch((e) => setError(String(e)));
  }
  useEffect(() => {
    const listener = listen("voice-drafts-changed", refresh);
    refresh();
    return () => {
      void listener.then((f) => f());
    };
  }, []);
  async function recover(id: string, discard: boolean) {
    setError("");
    try {
      await invoke("voice_recover", { id, discard });
      refresh();
    } catch (e) {
      setError(String(e));
    }
  }
  if (!items.length && !error) return null;
  return (
    <details className="voice-drafts">
      <summary>
        {items.length === 1
          ? items[0].suggestion
            ? "Context available"
            : "Recover a spoken thought"
          : items.length + " voice updates"}
      </summary>
      {items.map((d) => (
        <div key={d.id}>
          <strong>{d.path || "Spoken thought"}</strong>
          {d.suggestion ? (
            <p>{d.suggestion}</p>
          ) : (
            <>
              <small>{d.vault}</small>
              <p>{d.transcript}</p>
              <small>
                {d.error ||
                  "Recording interrupted. A local draft is available."}
              </small>
              <button onClick={() => void recover(d.id, false)}>Retry</button>
            </>
          )}
          <button onClick={() => void recover(d.id, true)}>
            {d.suggestion ? "Dismiss" : "Discard"}
          </button>
        </div>
      ))}
      {error && <small role="alert">{error}</small>}
    </details>
  );
}
