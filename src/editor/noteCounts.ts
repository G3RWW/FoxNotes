// The words and links of a note's text, without its properties, for Note info.
import { linkAt } from "./links";

/** File types a link can point to that are not notes. */
const NOT_NOTES = /\.(png|jpe?g|gif|webp|avif|bmp|svg|psd|pdf|canvas|base|mp3|m4a|wav|mp4|webm)$/i;

export function countWords(text: string) {
  const shown = text
    // A link shows its words, not where it leads.
    .replace(/\[\[[^\]|\n]*\|/g, "[[")
    .replace(/\]\([^)\n]*\)/g, "]");
  return shown.match(/[\p{L}\p{M}\p{N}]+(?:['’.,_-][\p{L}\p{M}\p{N}]+)*/gu)?.length ?? 0;
}

/** [[Wikilinks]] and Markdown links to notes, outside code. */
export function countLinks(text: string) {
  const plain = text.replace(/^(```|~~~)[\s\S]*?(^\1|(?![\s\S]))/gm, "").replace(/`[^`\n]*`/g, "");
  let links = 0;
  for (const line of plain.split("\n")) {
    for (const found of line.matchAll(/\[\[/g)) {
      const target = linkAt(line, found.index);
      if (target && !NOT_NOTES.test(target)) links++;
    }
    for (const [, target] of line.matchAll(/\[[^[\]]*\]\((<[^>]*>|[^()\s]+)[^()]*\)/g)) {
      const path = target.replace(/^<|>$/g, "").split("#")[0];
      if (/\.md$/i.test(path) && !/^[a-z][a-z0-9+.-]*:/i.test(path)) links++;
    }
  }
  return links;
}
