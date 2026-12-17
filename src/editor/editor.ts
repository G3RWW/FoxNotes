// The note editor: CodeMirror 6 with our lean Markdown. Loaded with a lazy import() the first
// time a note opens, so none of this is in the first load (TECH.md budget: < 120 KB gzip).
import { defaultKeymap, history, historyKeymap } from "@codemirror/commands";
import { HighlightStyle, syntaxHighlighting } from "@codemirror/language";
import { EditorView, keymap } from "@codemirror/view";
import { tags } from "@lezer/highlight";
import { markdown } from "./markdown-lite";

const markdownStyle = HighlightStyle.define([
  { tag: tags.heading1, fontSize: "1.6em", fontWeight: "600" },
  { tag: tags.heading2, fontSize: "1.35em", fontWeight: "600" },
  { tag: [tags.heading3, tags.heading4, tags.heading5, tags.heading6], fontWeight: "600" },
  { tag: tags.strong, fontWeight: "600" },
  { tag: tags.emphasis, fontStyle: "italic" },
  { tag: tags.strikethrough, textDecoration: "line-through" },
  { tag: [tags.link, tags.url], color: "var(--accent)" },
  { tag: tags.monospace, fontFamily: "'JetBrains Mono', monospace" },
  { tag: [tags.processingInstruction, tags.meta, tags.quote], color: "var(--text-muted)" },
]);

const theme = EditorView.theme(
  {
    "&": { color: "var(--text)", backgroundColor: "transparent", fontSize: "16px", height: "100%" },
    "&.cm-focused": { outline: "none" },
    ".cm-scroller": { fontFamily: "Inter, system-ui, sans-serif", lineHeight: "1.7" },
    ".cm-content": { caretColor: "var(--accent)", padding: "0" },
    ".cm-cursor": { borderLeftColor: "var(--accent)" },
  },
  { dark: true },
);

export function createEditor(parent: HTMLElement, doc: string, onChange: (text: string) => void) {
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
      EditorView.updateListener.of((u) => {
        if (u.docChanged) onChange(u.state.doc.toString());
      }),
    ],
  });
}
