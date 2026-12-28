// Lean Markdown support for CodeMirror, ported from the first scaffold.
// @codemirror/lang-markdown pulls in the HTML, CSS and JS language packages (~170 KB gzip).
// FoxNotes only needs Markdown, so the language is built straight from the Lezer parser
// with the GFM extensions Obsidian notes use (tables, task lists, strikethrough).
// Loaded lazily with the editor (TECH.md performance budget).
import { defineLanguageFacet, Language, LanguageSupport } from "@codemirror/language";
import { GFM, parser } from "@lezer/markdown";

const data = defineLanguageFacet({ commentTokens: { block: { open: "<!--", close: "-->" } } });

const markdownLanguage = new Language(data, parser.configure(GFM), [], "markdown");

export function markdown(): LanguageSupport {
  return new LanguageSupport(markdownLanguage);
}

export { markdownLanguage };
