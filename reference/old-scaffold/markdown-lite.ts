// Lean Markdown support for CodeMirror.
// @codemirror/lang-markdown statically imports the HTML, CSS and JS language
// packages (~170 KB gzip). We only need Markdown itself, so we build the
// Language straight from the Lezer parser with GFM extensions (tables, task
// lists, strikethrough) that Obsidian notes use.
import { Language, LanguageSupport, defineLanguageFacet } from "@codemirror/language";
import { parser, GFM } from "@lezer/markdown";

const data = defineLanguageFacet({ commentTokens: { block: { open: "<!--", close: "-->" } } });

const markdownLanguage = new Language(data, parser.configure(GFM), [], "markdown");

export function markdown(): LanguageSupport {
  return new LanguageSupport(markdownLanguage);
}
