import { VoiceSettings } from "./Voice";
import { InsightSettings } from "./InsightSettings";
import { useLayoutEffect, useRef, useState, type RefObject } from "react";
import {
  AppearanceSettings,
  type Appearance,
  type Display,
} from "./Appearance";
import { Icon } from "./Icons";
import "./setup.css";

const steps = [
  {
    id: "appearance",
    label: "Appearance",
    title: "Choose your writing surface",
    detail: "Choose a theme to preview its ink and margin marks.",
  },
  {
    id: "folder",
    label: "Notes folder",
    title: "Give your notes a home",
    detail:
      "Choose a Markdown folder. Daily pages go in Daily/. Earlier versions stay in .ritual/history, including deleted text, and may sync with your folder.",
  },
  {
    id: "capture",
    label: "Quick Note",
    title: "Catch a thought from anywhere",
    detail:
      "While Ritual is open, use this shortcut in any app to bring up a small writing window.",
  },
  {
    id: "voice",
    label: "Voice capture",
    title: "Hold a thought",
    detail:
      "Point at something and speak without leaving the app you’re in. This is optional. You can set it up later in Writing settings.",
  },
  {
    id: "insights",
    label: "Note insights",
    title: "Make sense of your notes",
    detail:
      "Note insights are optional. You can change your choice later in Writing settings.",
  },
] as const;

export function SetupSteps({ index }: { index: number }) {
  return (
    <ol className="setup-steps" aria-label="Setup steps">
      {steps.map((item, i) => (
        <li key={item.id} aria-current={i === index ? "step" : undefined}>
          <span className="setup-indicator" aria-hidden="true">
            {i < index && <Icon name="check" />}
          </span>
          {item.label}
        </li>
      ))}
    </ol>
  );
}

type Props = {
  panelRef: RefObject<HTMLElement | null>;
  index: number;
  navigate: (index: number) => void;
  leaving: boolean;
  previewReady: boolean;
  display: Display;
  change: (patch: Partial<Appearance>) => Promise<void>;
  folder: string;
  available: boolean;
  chooseFolder: () => Promise<void>;
  shortcutLabel: string;
  warning: string | null;
  applyShortcut: (value: string) => Promise<void>;
  finish: (transition: boolean) => Promise<void>;
};

export function SetupWizard(props: Props) {
  const index = props.index;
  const [error, setError] = useState("");
  const [busy, setBusy] = useState(false);
  const [recording, setRecording] = useState(false);
  const locked = useRef(false);
  const heading = useRef<HTMLHeadingElement>(null);
  const step = steps[index];
  useLayoutEffect(() => {
    heading.current?.closest(".setup-scroll")?.scrollTo(0, 0);
    heading.current?.focus({ preventScroll: true });
  }, [index]);
  async function perform(action: () => Promise<void>) {
    if (locked.current) return;
    locked.current = true;
    setError("");
    setBusy(true);
    try {
      await action();
    } catch (e) {
      setError(String(e));
    } finally {
      locked.current = false;
      setBusy(false);
    }
  }
  function navigate(next: number) {
    setError("");
    setRecording(false);
    props.navigate(next);
  }
  return (
    <section
      ref={props.panelRef}
      inert={props.leaving}
      aria-hidden={props.leaving || undefined}
      className="setup"
      role="dialog"
      aria-modal="true"
      aria-label="Set up Ritual"
    >
      <div className="setup-page">
        <div className="setup-drag" data-tauri-drag-region />
        <div className="setup-scroll">
          <div className="setup-content" key={step.id}>
            <h1 ref={heading} tabIndex={-1}>
              {step.title}
            </h1>
            <p>{step.detail}</p>
            <fieldset className="setup-controls" disabled={busy}>
              {step.id === "voice" && <VoiceSettings />}
              {step.id === "insights" && (
                <InsightSettings onSavingChange={setBusy} />
              )}
              {step.id === "appearance" && (
                <AppearanceSettings
                  display={props.display}
                  previewReady={props.previewReady}
                  change={(patch) => void perform(() => props.change(patch))}
                />
              )}
              {step.id === "folder" && (
                <>
                  <div className="setup-location">
                    <Icon name="folder" />
                    <span>{props.folder}</span>
                  </div>
                  {!props.available && (
                    <p role="alert">
                      This folder is unavailable. Choose a folder to save your
                      notes.
                    </p>
                  )}
                  <button
                    className="setup-secondary"
                    onClick={() => void perform(props.chooseFolder)}
                  >
                    {props.available
                      ? "Open Existing Folder…"
                      : "Locate folder…"}
                  </button>
                </>
              )}
              {step.id === "capture" && (
                <>
                  <button
                    className="shortcut-recorder"
                    aria-label={
                      recording
                        ? "Press your new shortcut"
                        : `Change Quick Note shortcut, currently ${props.shortcutLabel}`
                    }
                    aria-pressed={recording}
                    onClick={() => {
                      setError("");
                      setRecording(!recording);
                    }}
                    onBlur={() => setRecording(false)}
                    onKeyDown={(event) => {
                      if (!recording || event.key === "Tab") return;
                      event.preventDefault();
                      event.stopPropagation();
                      if (event.key === "Escape") {
                        setRecording(false);
                        return;
                      }
                      if (
                        event.repeat ||
                        ["Control", "Alt", "Shift", "Meta"].includes(event.key)
                      )
                        return;
                      const modifiers = [
                        event.ctrlKey && "Ctrl",
                        event.altKey && "Alt",
                        event.shiftKey && "Shift",
                        event.metaKey && "Super",
                      ].filter(Boolean);
                      if (!modifiers.length) {
                        setError(
                          "Hold a modifier such as Control or Option as you press a key.",
                        );
                        return;
                      }
                      const key = event.code.replace(
                        /^(Key|Digit)(?=[A-Z0-9]$)/,
                        "",
                      );
                      setRecording(false);
                      void perform(() =>
                        props.applyShortcut([...modifiers, key].join("+")),
                      );
                    }}
                  >
                    <kbd>
                      {recording ? "Press shortcut…" : props.shortcutLabel}
                    </kbd>
                    <span>
                      {recording ? "Esc to cancel" : "Change shortcut"}
                    </span>
                  </button>
                  {props.warning && <p role="alert">{props.warning}</p>}
                  <p className="setup-hint">
                    ⌘Return saves a quick note. Escape keeps a draft for next
                    time. You can also open Quick Note from the menu bar.
                  </p>
                </>
              )}
            </fieldset>
            {error && (
              <p className="setup-error" role="alert">
                {error}
              </p>
            )}
          </div>
        </div>
        <footer className="setup-footer">
          {index < steps.length - 1 && (
            <button
              disabled={busy}
              onClick={() => void perform(() => props.finish(false))}
            >
              Skip setup
            </button>
          )}
          <div>
            {index > 0 && (
              <button disabled={busy} onClick={() => navigate(index - 1)}>
                Back
              </button>
            )}
            <button
              className="setup-primary"
              disabled={busy}
              onClick={() =>
                index === steps.length - 1
                  ? void perform(() => props.finish(true))
                  : navigate(index + 1)
              }
            >
              {index === steps.length - 1 ? "Start writing" : "Continue"}
            </button>
          </div>
        </footer>
      </div>
    </section>
  );
}
