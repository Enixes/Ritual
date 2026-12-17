import { useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import "./voice.css";

type SpeechLanguage = { id: string; name: string; installed: boolean };

interface VoiceStatus {
  available: boolean;
  systemLanguage?: string;
  languages?: SpeechLanguage[];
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
    direct_tasks: boolean;
    language: string;
  };
}

function configure(action: string, enabled = false, value = "") {
  return invoke<void>("voice_configure", { action, enabled, value });
}

function LanguageGroup({
  label,
  languages,
}: {
  label: string;
  languages: SpeechLanguage[];
}) {
  if (!languages.length) return null;
  return (
    <optgroup label={label}>
      {languages.map((item) => (
        <option key={item.id} value={item.id}>
          {item.name}
        </option>
      ))}
    </optgroup>
  );
}

export function VoiceSettings() {
  const [state, setState] = useState<VoiceStatus>();
  const [pending, setPending] = useState("");
  const [requestedLanguage, setRequestedLanguage] = useState("");
  const [feedback, setFeedback] = useState("");
  const [armed, setArmed] = useState(false);
  const [recording, setRecording] = useState(false);
  const [error, setError] = useState("");
  useEffect(() => {
    let revision = 0;
    function receive(status: VoiceStatus) {
      revision++;
      setState(status);
      setArmed(status.testArmed);
    }
    const changed = (event: Event) =>
      receive((event as CustomEvent<VoiceStatus>).detail);
    async function refresh() {
      const request = ++revision;
      try {
        const status = await invoke<VoiceStatus>("voice_status");
        if (request === revision) receive(status);
      } catch (e) {
        if (request === revision) setError(String(e));
      }
    }
    refresh();
    const listener = listen<string>("voice-feedback", ({ payload }) => {
      setFeedback(payload);
      setArmed(false);
    });
    window.addEventListener("focus", refresh);
    window.addEventListener("voice-settings-changed", changed);
    return () => {
      revision++;
      window.removeEventListener("focus", refresh);
      window.removeEventListener("voice-settings-changed", changed);
      void listener.then((f) => f());
      void configure("test", false).catch(() => {});
    };
  }, []);
  async function update(action: string, enabled = false, value = "") {
    setError("");
    setFeedback("");
    setPending(action === "enable" && !enabled ? "disable" : action);
    if (action === "language") setRequestedLanguage(value);
    try {
      await configure(action, enabled, value);
      // A download may finish after moving from setup to Writing settings.
      const detail = await invoke<VoiceStatus>("voice_status");
      window.dispatchEvent(
        new CustomEvent("voice-settings-changed", { detail }),
      );
    } catch (e) {
      setError(String(e));
    } finally {
      setRequestedLanguage("");
      setPending("");
    }
  }
  const options = state?.options;
  const languages = [...(state?.languages ?? [])].sort((a, b) =>
    a.name.localeCompare(b.name),
  );
  const languageId =
    requestedLanguage || options?.language || state?.systemLanguage || "";
  const language = languages.find((item) => item.id === languageId);
  const preparing =
    pending === "enable" || (pending === "language" && options?.enabled);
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
                  disabled={!options.enabled && !language}
                  onChange={(e) => void update("enable", e.target.checked)}
                />
                Hold to speak
              </label>
              <small>
                Hold <kbd>{label}</kbd> and speak. Release to save a note. The
                microphone is off between holds.
              </small>
              <label className="voice-language">
                Speech language
                <select
                  value={languageId}
                  disabled={!languages.length}
                  onChange={(e) =>
                    void update("language", false, e.target.value)
                  }
                >
                  {!language && (
                    <option value={languageId} disabled>
                      {languageId
                        ? "Language unavailable"
                        : "Choose a language…"}
                    </option>
                  )}
                  <LanguageGroup
                    label="On this Mac"
                    languages={languages.filter((item) => item.installed)}
                  />
                  <LanguageGroup
                    label="Available to download"
                    languages={languages.filter((item) => !item.installed)}
                  />
                </select>
              </label>
              {language?.id === "mul_IN" && (
                <small>
                  Speak Hindi and English in one thought. Hindi may appear in
                  Latin letters. Try a disposable thought to check the result.
                </small>
              )}
              {preparing && language ? (
                <small role="status">
                  Preparing {language.name} on this Mac…
                </small>
              ) : !languages.length ? (
                <small role="alert">
                  No speech languages available on this Mac.
                </small>
              ) : !language ? (
                <small role="alert">Choose an available speech language.</small>
              ) : !options.enabled && !language.installed ? (
                <small>Turning on Hold to speak downloads this language.</small>
              ) : null}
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
                  {!state.microphone && (
                    <small>
                      Allow Ritual in Privacy & Security → Microphone.
                    </small>
                  )}
                  {language && !language.installed && !preparing && (
                    <button
                      type="button"
                      onClick={() => void update("enable", true)}
                    >
                      Download speech language
                    </button>
                  )}
                  <label className="voice-option">
                    <input
                      type="checkbox"
                      checked={options.direct_tasks ?? true}
                      onChange={(e) =>
                        void update("direct_tasks", e.target.checked)
                      }
                    />
                    Add tasks from spoken commands
                  </label>
                  <small>
                    Start with “Remind me to…” or “Add a task to…” to save both
                    a note and a task. Works without Apple Intelligence. Tasks
                    track dates. Times stay in the text.
                  </small>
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
                        ? "Note insights can add context on this Mac."
                        : "Your note works without Apple Intelligence."}
                  </small>
                  <button
                    type="button"
                    disabled={
                      !state.registered ||
                      !state.microphone ||
                      !language?.installed
                    }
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
      {(!state && !error) || (pending && !preparing) ? (
        <small role="status">
          {state ? "Updating…" : "Loading voice settings…"}
        </small>
      ) : null}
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
