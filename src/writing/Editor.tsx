import { invoke } from "@tauri-apps/api/core";
import { useLayoutEffect, useRef } from "react";
import { EditorState, Range, Prec } from "@codemirror/state";
import {
  EditorView,
  Decoration,
  ViewPlugin,
  WidgetType,
  type ViewUpdate,
  keymap,
  placeholder,
} from "@codemirror/view";
import { history, historyKeymap, defaultKeymap } from "@codemirror/commands";
import { markdown, markdownLanguage } from "@codemirror/lang-markdown";
import { syntaxTree } from "@codemirror/language";
import { applySourceChanges } from "./source";

class Glyph extends WidgetType {
  constructor(readonly text: string) {
    super();
  }
  eq(other: Glyph) {
    return this.text === other.text;
  }
  toDOM() {
    const el = document.createElement("span");
    el.className = "md-glyph";
    el.textContent = this.text;
    return el;
  }
}
class Clipping extends WidgetType {
  constructor(
    readonly folder: string,
    readonly id: string,
  ) {
    super();
  }
  eq(other: Clipping) {
    return other.id === this.id && other.folder === this.folder;
  }
  toDOM(view: EditorView) {
    const button = document.createElement("button");
    button.type = "button";
    button.className = "voice-image";
    button.title = "Open original clipping";
    button.textContent = "Pointer clipping";
    const args = { folder: this.folder, id: this.id };
    const unavailable = () => {
      button.textContent = "Clipping unavailable";
    };
    button.onclick = () =>
      void invoke("voice_attachment", { ...args, open: true }).catch(
        unavailable,
      );
    void invoke<string>("voice_attachment", { ...args, open: false })
      .then((src) => {
        const img = new Image();
        img.alt = "Open pointer clipping";
        img.onload = () => view.requestMeasure();
        img.src = src;
        button.replaceChildren(img);
      })
      .catch(unavailable);
    return button;
  }
}
function decorate(view: EditorView, folder?: string) {
  const ranges: Range<Decoration>[] = [];
  const doc = view.state.doc,
    selection = view.state.selection.main;
  const activeStart = doc.lineAt(selection.from).from,
    activeEnd = doc.lineAt(selection.to).to;
  for (const { from, to } of view.visibleRanges) {
    syntaxTree(view.state).iterate({
      from,
      to,
      enter(n) {
        const { name, from: start, to: end } = n;
        const reveal = start <= activeEnd && end >= activeStart;
        if (name === "Image" && folder && !reveal) {
          const id =
            /^!\[[^\]]*\]\(Attachments\/Ritual\/([a-f0-9-]{36})\.png\)$/.exec(
              doc.sliceString(start, end),
            )?.[1];
          if (id) {
            ranges.push(
              Decoration.replace({ widget: new Clipping(folder, id) }).range(
                start,
                end,
              ),
            );
            return false;
          }
        }
        const cls = name.startsWith("ATXHeading")
          ? "md-heading md-h" + name.slice(-1)
          : (
              {
                StrongEmphasis: "md-strong",
                Emphasis: "md-em",
                InlineCode: "md-code",
                Link: "md-link",
                FencedCode: "md-code",
                TaskMarker: "md-task",
              } as Record<string, string>
            )[name];
        if (cls && end > start)
          ranges.push(Decoration.mark({ class: cls }).range(start, end));
        if (reveal || start === end) return;
        if (["HeaderMark", "EmphasisMark"].includes(name))
          ranges.push(Decoration.replace({}).range(start, end));
        if (name === "TaskMarker")
          ranges.push(
            Decoration.replace({
              widget: new Glyph(
                doc.sliceString(start, end).toLowerCase() === "[x]" ? "☑" : "☐",
              ),
            }).range(start, end),
          );
        if (name === "ListMark" && /^[-*+]$/.test(doc.sliceString(start, end)))
          ranges.push(
            Decoration.replace({ widget: new Glyph("•") }).range(start, end),
          );
      },
    });
  }
  return Decoration.set(ranges, true);
}
const reading = (folder?: string) =>
  ViewPlugin.fromClass(
    class {
      decorations;
      constructor(view: EditorView) {
        this.decorations = decorate(view, folder);
      }
      update(update: ViewUpdate) {
        if (
          update.docChanged ||
          update.selectionSet ||
          update.viewportChanged ||
          syntaxTree(update.state) !== syntaxTree(update.startState)
        )
          this.decorations = decorate(update.view, folder);
      }
    },
    { decorations: (v) => v.decorations },
  );

type Props = {
  folder?: string;
  initial: string;
  caret: number;
  scroll: number;
  quick: boolean;
  focus: boolean;
  onEdit: (source: string) => void;
  onPosition: (caret: number, scroll: number) => void;
  onReady: (v: EditorView | null) => void;
  onOpenLink: (path: string) => void;
};
export function Editor(props: Props) {
  const host = useRef<HTMLDivElement>(null),
    callbacks = useRef(props);
  callbacks.current = props;
  useLayoutEffect(() => {
    let raw = props.initial;
    const doc = raw.replace(/\r\n?/g, "\n");
    const view = new EditorView({
      parent: host.current!,
      state: EditorState.create({
        doc,
        selection: { anchor: Math.min(Math.max(0, props.caret), doc.length) },
        extensions: [
          history(),
          markdown({ base: markdownLanguage }),
          reading(props.folder),
          EditorView.domEventHandlers({
            click(event, view) {
              if (!event.metaKey || props.quick) return false;
              const at = view.posAtCoords({
                x: event.clientX,
                y: event.clientY,
              });
              if (at === null) return false;
              let node = syntaxTree(view.state).resolveInner(at, 1);
              while (node.parent && node.name !== "Link") node = node.parent;
              if (node.name !== "Link") return false;
              const url = node.getChild("URL");
              if (!url) return false;
              const target = view.state.sliceDoc(url.from, url.to);
              if (!target.startsWith("../") || !target.endsWith(".md"))
                return false;
              try {
                callbacks.current.onOpenLink(
                  decodeURIComponent(target.slice(3)),
                );
                return true;
              } catch {
                return false;
              }
            },
          }),
          keymap.of([...historyKeymap, ...defaultKeymap]),
          EditorView.lineWrapping,
          EditorView.contentAttributes.of({
            "aria-label": props.quick ? "Quick note text" : "Note text",
            spellcheck: "true",
            autocapitalize: "sentences",
          }),
          placeholder(props.quick ? "Catch a thought…" : "Begin a note…"),
          Prec.highest(
            EditorView.updateListener.of((update) => {
              if (update.docChanged) {
                const edits: { from: number; to: number; text: string }[] = [];
                update.changes.iterChanges((from, to, _a, _b, insert) =>
                  edits.push({ from, to, text: insert.toString() }),
                );
                raw = applySourceChanges(raw, edits);
                callbacks.current.onEdit(raw);
              }
              if (update.selectionSet || update.docChanged)
                callbacks.current.onPosition(
                  update.state.selection.main.head,
                  update.view.scrollDOM.scrollTop,
                );
            }),
          ),
        ],
      }),
    });
    callbacks.current.onReady(view);
    if (props.focus) view.focus();
    view.requestMeasure({
      read: () => 0,
      write: () => {
        if (props.scroll < 0)
          requestAnimationFrame(() => {
            if (view.dom.isConnected)
              view.dispatch({
                effects: EditorView.scrollIntoView(
                  view.state.selection.main.head,
                  { y: "center" },
                ),
              });
          });
        else view.scrollDOM.scrollTop = props.scroll;
      },
    });
    const position = () =>
      callbacks.current.onPosition(
        view.state.selection.main.head,
        view.scrollDOM.scrollTop,
      );
    view.scrollDOM.addEventListener("scroll", position);
    return () => {
      view.scrollDOM.removeEventListener("scroll", position);
      callbacks.current.onReady(null);
      view.destroy();
    };
  }, []);
  return <div className="writing-editor" ref={host} />;
}
