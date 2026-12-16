import { useEffect, useLayoutEffect, useRef, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { HandwrittenR } from "./Icons";

export const themes = {
  "warm-paper": "Warm Paper",
  "frosted-glass": "Frosted Glass",
  "white-paper": "White Paper",
} as const;
export type Theme = keyof typeof themes;
export type Appearance = { theme: Theme; animateMargins: boolean };
export type Display = Appearance & {
  reduceMotion: boolean;
  reduceTransparency: boolean;
};

export function useAppearance(report: (error: string) => void) {
  const [display, setDisplay] = useState<Display | null>(null);
  const current = useRef<Display | null>(null);
  function apply(next: Display) {
    current.current = next;
    setDisplay(next);
  }
  useEffect(() => {
    let active = true,
      received = false;
    const subscription = listen<Display>("appearance-changed", (event) => {
      if (active) {
        received = true;
        apply(event.payload);
      }
    });
    subscription
      .then(() => invoke<Display>("writing_appearance"))
      .then((initial) => {
        if (active && !received) apply(initial);
      })
      .catch((e) => {
        if (active) {
          report(String(e));
          apply({
            theme: "warm-paper",
            animateMargins: false,
            reduceMotion: false,
            reduceTransparency: false,
          });
        }
      });
    return () => {
      active = false;
      void subscription.then((remove) => remove());
    };
  }, []);
  useLayoutEffect(() => {
    if (!display) return;
    const root = document.documentElement;
    root.dataset.theme = display.theme;
    root.dataset.reduceMotion = String(display.reduceMotion);
    root.dataset.reduceTransparency = String(display.reduceTransparency);
  }, [display]);
  async function change(patch: Partial<Appearance>) {
    if (!current.current) return;
    const { theme, animateMargins } = current.current;
    apply(
      await invoke<Display>("change_appearance", {
        appearance: { theme, animateMargins, ...patch },
      }),
    );
  }
  return { display, change };
}

const penCircle = "M28 8C19 -1 3 6 3 17S23 34 30 22 22 2 11 5";
const penLine = "M3 10Q36 3 64 6T97 4";

function ThemePreview({
  display,
  ready,
}: {
  display: Display;
  ready: boolean;
}) {
  const [replay, setReplay] = useState(0);
  const circle = display.theme === "white-paper";
  return (
    <div
      className="ink-preview"
      role="group"
      aria-label={themes[display.theme] + " motion preview"}
    >
      <span className="preview-sentence">
        A thought for{" "}
        <span className="preview-word">
          later.
          {ready && (
            <svg
              key={display.theme + replay}
              aria-hidden="true"
              className="preview-ink"
              viewBox={circle ? "0 0 34 32" : "0 0 100 14"}
              preserveAspectRatio="none"
            >
              <path d={circle ? penCircle : penLine} pathLength="1" />
            </svg>
          )}
        </span>
      </span>
      {ready && !display.reduceMotion && (
        <button
          className="preview-replay"
          type="button"
          onClick={() => setReplay((n) => n + 1)}
          aria-label="Replay theme animation"
        >
          Replay
        </button>
      )}
    </div>
  );
}

export function AppearanceSettings({
  previewReady,
  display,
  change,
}: {
  display: Display;
  change: (patch: Partial<Appearance>) => void;
  previewReady?: boolean;
}) {
  return (
    <fieldset className="appearance-settings">
      <legend>Appearance</legend>
      <div className="theme-choices">
        {(Object.keys(themes) as Theme[]).map((theme) => (
          <label key={theme} className="theme-choice">
            <input
              type="radio"
              name="writing-theme"
              checked={display.theme === theme}
              onChange={() => change({ theme })}
            />
            <span
              className="theme-sample"
              data-sample={theme}
              aria-hidden="true"
            >
              <span className="sample-sheet">
                <HandwrittenR />
                <i />
                <b />
              </span>
            </span>
            <span>{themes[theme]}</span>
          </label>
        ))}
      </div>
      {previewReady !== undefined && (
        <ThemePreview display={display} ready={previewReady} />
      )}
      <label className="motion-choice">
        <input
          type="checkbox"
          checked={display.animateMargins}
          onChange={(e) => change({ animateMargins: e.target.checked })}
        />
        Animate margins
      </label>
    </fieldset>
  );
}

type MarkPlace = "date" | "row" | "margin" | "quick-title" | "quick-footer";
export function useMarginMarks(
  enabled: boolean,
  quick: boolean,
  selected: Element | null,
  theme: Theme,
) {
  const [active, setActive] = useState(
    () => document.hasFocus() && !document.hidden,
  );
  const [rowVisible, setRowVisible] = useState(false);
  const [step, setStep] = useState(0);
  useEffect(() => {
    const sync = () => setActive(document.hasFocus() && !document.hidden);
    window.addEventListener("focus", sync);
    window.addEventListener("blur", sync);
    document.addEventListener("visibilitychange", sync);
    return () => {
      window.removeEventListener("focus", sync);
      window.removeEventListener("blur", sync);
      document.removeEventListener("visibilitychange", sync);
    };
  }, []);
  useEffect(() => {
    setRowVisible(false);
    if (!enabled || !selected) return;
    const observer = new IntersectionObserver(
      ([entry]) => setRowVisible(entry.intersectionRatio >= 0.8),
      { threshold: 0.8 },
    );
    observer.observe(selected);
    return () => observer.disconnect();
  }, [selected, enabled]);
  const places: MarkPlace[] = quick
    ? ["quick-title", "quick-footer"]
    : rowVisible
      ? ["date", "row", "margin"]
      : ["date", "margin"];
  const place = enabled && active ? places[step % places.length] : null;
  return (at: MarkPlace) =>
    place === at ? (
      <svg
        key={at}
        className={"margin-stroke stroke-" + at}
        viewBox={
          theme === "white-paper" && at === "row" ? "0 0 34 32" : "0 0 100 14"
        }
        preserveAspectRatio="none"
        aria-hidden="true"
      >
        <path
          className="mark-line"
          pathLength="1"
          d={theme === "white-paper" && at === "row" ? penCircle : penLine}
          onAnimationEnd={() => setStep((s) => s + 1)}
        />
      </svg>
    ) : null;
}
