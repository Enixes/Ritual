import { useId } from "react";
import signature from "../assets/little-r.svg?no-inline";

const shapes = {
  today:
    "M2 14.5h16M5 17h10M5 12a5 5 0 0 1 10 0M10 2v2M3 5l1.5 1.5M17 5l-1.5 1.5M1 10l1.8.4M19 10l-1.8.4",
  tasks: "M8 4h9M8 10h9M8 16h9M2 4l1.4 1.5L6 2M2 10l1.4 1.5L6 8M2 16h2",
  calendar:
    "M3 5q0-1 1-1h12q1 0 1 1v11q0 1-1 1H4q-1 0-1-1ZM3 8h14M6 2v4M14 2v4M6 11h1m3 0h1m3 0h.5M6 14h1m3 0h1",
  history: "M2.5 9a7.5 7.5 0 1 1 1.8 6M2 4v5h5M10 6v5l3 1",
  pen: "M3 17l1-4L14 3q1-1 2 0l1 1q1 1 0 2L7 16ZM12 5l3 3M4 13l3 3",
  enter: "M16 4v6q0 2-2 2H3m5-5-5 5 5 5",

  side: "M5 3.5h10A1.5 1.5 0 0 1 16.5 5v10a1.5 1.5 0 0 1-1.5 1.5H5A1.5 1.5 0 0 1 3.5 15V5A1.5 1.5 0 0 1 5 3.5ZM8 4v12",
  new: "M10 3.75v12.5M3.75 10h12.5",
  search:
    "M12.9 12.9 17 17M14.5 8.75a5.75 5.75 0 1 1-11.5 0 5.75 5.75 0 0 1 11.5 0Z",
  folder:
    "M2.5 6V5a1.5 1.5 0 0 1 1.5-1.5h4l2 2h6a1.5 1.5 0 0 1 1.5 1.5v7.5A1.5 1.5 0 0 1 16 16H4a1.5 1.5 0 0 1-1.5-1.5V6Z",
  sliders:
    "M3 6h3m4 0h7M3 14h7m4 0h3M10 6a2 2 0 1 1-4 0 2 2 0 1 1 4 0Zm4 8a2 2 0 1 1-4 0 2 2 0 1 1 4 0Z",
  note: "M5.5 2.5h6L16 7v9a1.5 1.5 0 0 1-1.5 1.5h-9A1.5 1.5 0 0 1 4 16V4a1.5 1.5 0 0 1 1.5-1.5ZM11 3v4.5h4.5M7.5 11h5m-5 3h3.5",
  chevron: "m7.5 4.5 5.5 5.5-5.5 5.5",
  check: "m3.5 10 4.25 4.25L16.5 5.5",
  hide: "m5 5 10 10M15 5 5 15",
} as const;

export function Icon({ name }: { name: keyof typeof shapes }) {
  return (
    <svg
      width="17"
      height="17"
      viewBox="0 0 20 20"
      aria-hidden="true"
      fill="none"
      stroke="currentColor"
      strokeWidth="1.45"
      strokeLinecap="round"
      strokeLinejoin="round"
    >
      <path d={shapes[name]} />
    </svg>
  );
}

// Follow the pen through the connected letters, then lift to dot and cross.
const strokes = [
  {
    part: "ink",
    duration: 480,
    trace:
      "M59 240Q91 247 143 162L165 121 118 230Q176 134 207 133C223 126 198 192 245 186",
  },
  {
    part: "pen-i",
    duration: 220,
    trace: "M236 186Q254 188 280 165Q249 213 253 225Q261 248 321 170",
  },
  {
    part: "pen-t",
    duration: 265,
    trace: "M298 203Q321 168 357 105C347 136 303 199 300 222Q295 254 363 183",
  },
  {
    part: "pen-u",
    duration: 310,
    trace:
      "M344 212L380 168Q336 239 357 233Q374 235 422 170Q385 230 399 231Q410 237 445 195",
  },
  {
    part: "pen-a",
    duration: 255,
    trace:
      "M488 179C463 163 424 211 432 229Q446 248 493 177Q459 231 475 231Q488 232 516 199",
  },
  {
    part: "pen-l",
    duration: 310,
    trace:
      "M494 221C531 179 581 94 562 98C542 98 483 209 499 229Q523 254 587 185",
  },
  { part: "pen-dot", duration: 82, trace: "M296 127L287 143" },
  { part: "pen-cross", duration: 135, trace: "M297 165Q333 156 383 152" },
] as const;
const penLift = 130;
const highlightDelay =
  strokes.reduce((time, stroke) => time + stroke.duration, penLift) + 125;

type SignatureProps = {
  full?: boolean;
  animate?: boolean;
  onHighlight?: () => void;
  onComplete?: () => void;
};

export function HandwrittenR({
  full,
  animate,
  onHighlight,
  onComplete,
}: SignatureProps) {
  const id = useId();
  const join = id + "-join",
    marker = id + "-marker";
  let delay = 0;
  return (
    <svg
      className={full ? "ritual-signature" : "handwritten-r"}
      viewBox={full ? "52 77 545 176" : "52 77 270 176"}
      role={full ? "img" : undefined}
      aria-label={full ? "Ritual" : undefined}
      aria-hidden={full ? undefined : true}
      focusable="false"
    >
      {full && (
        <defs>
          <clipPath id={join}>
            <rect x="52" y="77" width="192" height="176" />
          </clipPath>
        </defs>
      )}
      {animate && (
        <defs>
          {strokes.map(({ part, trace, duration }) => {
            if (part === "pen-dot") delay += penLift;
            const start = delay;
            delay += duration;
            return (
              <mask
                key={part}
                id={id + part}
                maskUnits="userSpaceOnUse"
                x="52"
                y="77"
                width="545"
                height="176"
              >
                <path
                  className="pen-reveal"
                  d={trace}
                  fill="none"
                  stroke="white"
                  strokeWidth="28"
                  pathLength="1"
                  strokeLinejoin="round"
                  strokeLinecap="round"
                  style={{
                    animationDuration: duration + "ms",
                    animationDelay: start + "ms",
                  }}
                />
              </mask>
            );
          })}
          <mask
            id={marker}
            maskUnits="userSpaceOnUse"
            x="52"
            y="77"
            width="270"
            height="176"
          >
            <path
              className="marker-reveal"
              d="M43 179Q122 120 219 99"
              fill="none"
              stroke="white"
              strokeWidth="58"
              pathLength="1"
              style={{ animationDelay: highlightDelay + "ms" }}
              onAnimationStart={onHighlight}
              onAnimationEnd={onComplete}
            />
          </mask>
        </defs>
      )}
      <use
        href={signature + "#marker"}
        mask={animate ? `url(#${marker})` : undefined}
      />
      {animate ? (
        strokes.map(({ part }) => (
          <use
            key={part}
            href={signature + "#" + part}
            fill="currentColor"
            mask={`url(#${id}${part})`}
            clipPath={part === "ink" ? `url(#${join})` : undefined}
          />
        ))
      ) : (
        <>
          <use
            href={signature + "#ink"}
            fill="currentColor"
            clipPath={full ? `url(#${join})` : undefined}
          />
          {full && <use href={signature + "#word-tail"} />}
        </>
      )}
    </svg>
  );
}
