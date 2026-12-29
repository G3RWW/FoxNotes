import type { LeftNotes, OldDatesAdded, OldDatesPreview, OldDatesRemoved } from "../vault";

// What "Add dates to old notes" in Settings says.

export const notesText = (n: number) => `${n} ${n === 1 ? "note" : "notes"}`;

/** "Ideas, Projects/Plan and 3 more". */
function names({ count, paths }: LeftNotes) {
  const more = count - paths.length;
  const list = paths.map((path) => path.replace(/\.md$/i, "")).join(", ");
  return more > 0 ? `${list} and ${more} more` : list;
}

/** How many notes get at least one date. */
export const toAdd = (found: OldDatesPreview) => found.both + found.edited + found.created;

/** What adding would do, one line each. */
export function previewLines(found: OldDatesPreview): string[] {
  const { both, edited, created, have, templates, left } = found;
  const get = (n: number, what: string) => `${notesText(n)} ${n === 1 ? "gets" : "get"} ${what}.`;
  const lines: string[] = [];
  if (!toAdd(found)) lines.push("There are no dates to add.");
  if (both) lines.push(get(both, "both dates"));
  if (edited) lines.push(get(edited, "only the edited date"));
  if (created) lines.push(get(created, "only the created date"));
  if (have) lines.push(`${notesText(have)} already ${have === 1 ? "has" : "have"} dates.`);
  if (templates) {
    const are = templates === 1 ? "is" : "are";
    lines.push(
      `${notesText(templates)} in a templates folder ${are} left alone, so that new notes don't copy the dates.`,
    );
  }
  if (left.count) {
    const are = left.count === 1 ? "is" : "are";
    lines.push(
      `${notesText(left.count)} ${are} left alone, because the top of the note is unclear or the file can't be read or written: ${names(left)}.`,
    );
  }
  return lines;
}

export const addedText = (n: number) => `Dates added to ${notesText(n)}.`;

/** What to say besides `addedText`. */
export function addedLines({ added, failed }: OldDatesAdded): string[] {
  const lines = added ? [] : ["No dates were added."];
  if (failed.count) {
    lines.push(`${notesText(failed.count)} couldn't be read or written: ${names(failed)}.`);
  }
  return lines;
}

export function removedLines({ removed, changed, failed }: OldDatesRemoved): string[] {
  const lines = [`Dates removed from ${notesText(removed)}.`];
  if (changed) {
    lines[0] += ` ${changed} ${changed === 1 ? "was" : "were"} changed since and ${changed === 1 ? "was left as it is" : "were left as they are"}.`;
  }
  if (failed.count) {
    lines.push(
      `${notesText(failed.count)} couldn't be read or written: ${names(failed)}. Press Undo to try again.`,
    );
  }
  return lines;
}
