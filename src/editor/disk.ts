// Brings text from the file into the open editor: the dates that a save added, and changes made
// outside FoxNotes. Only what differs is changed, so the cursor, the scrolling and Undo survive.
import { Transaction } from "@codemirror/state";
import type { EditorView } from "@codemirror/view";
import { blockOf, fromDisk, properties } from "./properties";

/** What this needs of an EditorView, so it can be tested without a browser. */
type View = Pick<EditorView, "state" | "dispatch" | "composing" | "compositionStarted">;

const composing = (view: View) => view.composing || view.compositionStarted;

/** The smallest change that turns `before`, which is at `at` in the note, into `now`. */
export function smallestChange(before: string, now: string, at = 0) {
  if (before === now) return null;
  const least = Math.min(before.length, now.length);
  let start = 0;
  while (start < least && before[start] === now[start]) start++;
  let end = 0;
  while (end < least - start && before.at(-1 - end) === now.at(-1 - end)) end++;
  // Never between the two halves of an emoji.
  if (/[\ud800-\udbff]/.test(before[start - 1] ?? "")) start--;
  if (/[\udc00-\udfff]/.test(before[before.length - end] ?? "")) end--;
  return {
    from: at + start,
    to: at + before.length - end,
    insert: now.slice(start, now.length - end),
  };
}

/** Make the editor show `text`, the note as it is on disk. The properties at its top change
 * outside the undo history, so Undo never brings back an old date. */
export function replaceText(view: View, text: string) {
  const { doc } = view.state;
  const next = view.state.toText(text);
  if (doc.eq(next)) return;
  const [before, now] = [doc.toString(), next.toString()];
  const old = blockOf(doc);
  const block = blockOf(next);
  // Without properties the note starts after a byte order mark, as in dates.rs.
  const top = (found: typeof old, whole: string) =>
    found ? (found.body ?? whole.length) : whole.startsWith("\ufeff") ? 1 : 0;
  const [oldTop, newTop] = [top(old, before), top(block, now)];

  const above = smallestChange(before.slice(0, oldTop), now.slice(0, newTop));
  if (above) {
    const changes = view.state.changes(above);
    // A cursor at the start of the text stays there, below properties that are new.
    const selection = view.state.selection.map(changes, 1);
    // After the dates or the `---` were typed here, only an exact Undo is safe.
    const { handsOff } = view.state.field(properties);
    view.dispatch({
      changes,
      selection,
      annotations: [fromDisk.of(true), Transaction.addToHistory.of(handsOff)],
    });
  }
  const below = smallestChange(before.slice(oldTop), now.slice(newTop), newTop);
  if (below) view.dispatch({ changes: below, annotations: fromDisk.of(true) });
}

/** What a save dates: a new note, or one that was edited. */
export type Dating = "new" | "edited";

/** Whether the note's dates may change now: not under the cursor, and not while text is being
 * composed. */
function canDate(view: View) {
  const { block, handsOff } = view.state.field(properties);
  if (handsOff || composing(view)) return false;
  return !block || view.state.selection.ranges.every((r) => r.from > block.end);
}

/** Saves the editor's text through `write`, which returns the text as written, with its dates, and
 * then shows those. `fresh`: the note has no file yet. */
export function createSaver(
  view: View,
  write: (text: string, date: Dating | null) => Promise<string>,
  fresh = false,
) {
  // Until the dates of a new note are in the editor too, each save writes them as new.
  let isNew = fresh;
  return async (text: string) => {
    const { doc } = view.state;
    const date = canDate(view) ? (isNew ? "new" : "edited") : null;
    const written = await write(text, date);
    // Typed meanwhile: the save that already waits dates that text.
    if (!date || view.state.doc !== doc || !canDate(view)) return;
    replaceText(view, written);
    if (written) isNew = false;
  };
}
