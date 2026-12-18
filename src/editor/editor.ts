// The note editor: CodeMirror 6 with our lean Markdown. Loaded with a lazy import() the first
// time a note opens, so none of this is in the first load (TECH.md budget: < 120 KB gzip).
import { defaultKeymap, history, historyKeymap } from "@codemirror/commands";
import { HighlightStyle, syntaxHighlighting } from "@codemirror/language";
import { Annotation } from "@codemirror/state";
import { EditorView, keymap } from "@codemirror/view";
import { tags } from "@lezer/highlight";
import { linkAt } from "./links";
import { markdown } from "./markdown-lite";

const markdownStyle = HighlightStyle.define([
  { tag: tags.heading1, fontSize: "1.6em", fontWeight: "600" },
  { tag: tags.heading2, fontSize: "1.35em", fontWeight: "600" },
  { tag: [tags.heading3, tags.heading4, tags.heading5, tags.heading6], fontWeight: "600" },
  { tag: tags.strong, fontWeight: "600" },
  { tag: tags.emphasis, fontStyle: "italic" },
  { tag: tags.strikethrough, textDecoration: "line-through" },
  { tag: [tags.link, tags.url], color: "var(--accent)" },
  { tag: tags.monospace, fontFamily: "var(--font-mono)" },
  { tag: [tags.processingInstruction, tags.meta, tags.quote], color: "var(--text-muted)" },
]);

const theme = EditorView.theme(
  {
    "&": { color: "var(--text)", backgroundColor: "transparent", fontSize: "16px", height: "100%" },
    "&.cm-focused": { outline: "none" },
    ".cm-scroller": { fontFamily: "var(--font-ui)", fontSize: "17px", lineHeight: "1.75" },
    ".cm-content": { caretColor: "var(--accent)", padding: "0" },
    ".cm-cursor": { borderLeftColor: "var(--accent)" },
  },
  { dark: true },
);

// Marks text loaded from disk, so it is not saved straight back.
const fromDisk = Annotation.define<boolean>();

/** Replace the whole text with the note as it is on disk, keeping the cursor where it can. */
export function replaceText(view: EditorView, text: string) {
  if (view.state.doc.toString() === text) return;
  const head = Math.min(view.state.selection.main.head, text.length);
  view.dispatch({
    changes: { from: 0, to: view.state.doc.length, insert: text },
    selection: { anchor: head },
    annotations: fromDisk.of(true),
  });
}

export function createEditor(
  parent: HTMLElement,
  doc: string,
  onChange: (text: string) => void,
  onLink: (target: string) => void,
) {
  return new EditorView({
    parent,
    doc,
    extensions: [
      history(),
      keymap.of([...defaultKeymap, ...historyKeymap]),
      markdown(),
      syntaxHighlighting(markdownStyle),
      EditorView.lineWrapping,
      EditorView.contentAttributes.of({ "aria-label": "Note text" }),
      theme,
      // Ctrl+click (Cmd on Mac) follows a wikilink; a plain click just places the cursor.
      EditorView.domEventHandlers({
        mousedown(e, view) {
          if (!(e.ctrlKey || e.metaKey)) return false;
          const pos = view.posAtCoords({ x: e.clientX, y: e.clientY });
          if (pos === null) return false;
          const line = view.state.doc.lineAt(pos);
          const target = linkAt(line.text, pos - line.from);
          if (!target) return false;
          e.preventDefault();
          onLink(target);
          return true;
        },
      }),
      EditorView.updateListener.of((u) => {
        if (u.docChanged && !u.transactions.some((t) => t.annotation(fromDisk))) {
          onChange(u.state.doc.toString());
        }
      }),
    ],
  });
}
