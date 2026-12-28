// The properties at the top of a note, folded to one row, "Properties · 3". Only a view: the text
// stays as it is. While they are folded, neither the cursor nor typing gets into them.
import {
  Annotation,
  EditorSelection,
  EditorState,
  type Extension,
  Prec,
  type Range,
  StateEffect,
  StateField,
  type Text,
  type Transaction,
} from "@codemirror/state";
import { Decoration, type DecorationSet, EditorView, keymap, WidgetType } from "@codemirror/view";

/** Marks text loaded from disk, so it is not saved straight back. */
export const fromDisk = Annotation.define<boolean>();

export type Block = {
  /** How many properties there are. */
  keys: number;
  /** The end of the closing `---`. */
  end: number;
  /** Where the note's text starts; null when nothing, not even a line break, follows. */
  body: number | null;
};

const KEY =
  /^(?:"[^"]+"[ \t]*|'[^']+'[ \t]*|[^ \t#\-?:,[\]{}&*!|>%@`"'](?:[^:]|:(?![ \t]|$))*):(?:[ \t]|$)/;

/** The properties `doc` starts with, or null when what is there isn't plainly properties.
 * Rust dates the same block: keep `top` in src-tauri/src/dates.rs the same. */
export function blockOf(doc: Text): Block | null {
  let keys = 0;
  let comment = false;
  let at = 0;
  let first = true;
  for (const line of doc.iterLines()) {
    if (first) {
      first = false;
      if (line.replace(/^\ufeff/, "") !== "---") return null;
    } else if (line === "---") {
      // A comment alone can as well be a heading between two horizontal lines.
      if (!keys && comment) return null;
      const end = at + line.length;
      return { keys, end, body: end < doc.length ? end + 1 : null };
    } else if (line.startsWith("#")) {
      comment = true;
    } else if (KEY.test(line)) {
      keys++;
    } else if (/[^ \t]/.test(line) && !(keys && /^(?:[ \t]|-(?: |$))/.test(line))) {
      return null;
    }
    at += line.length + 1;
  }
  return null;
}

type Properties = {
  block: Block | null;
  folded: boolean;
  /** The note's dates, or a `---` around the properties, were typed or deleted here. Undo can then
   * bring back or take away parts of them, so FoxNotes leaves the dates alone while the note is
   * open. */
  handsOff: boolean;
  shown: DecorationSet;
};

const setFolded = StateEffect.define<boolean>();

/** Nothing to hide without properties, and without a line after them the cursor has no place. */
const canFold = (block: Block | null): block is Block & { body: number } =>
  !!block?.keys && block.body !== null;

// More than the names that dates.rs knows.
const DATE_LINE = /^[^:]*(?:creat|updat|modif|edit)[^:]*:/i;

/** Whether text from `from` to `to` is part of a date's line or of a `---` around the block. */
function onDates(doc: Text, block: Block | null, from: number, to: number) {
  if (!block || from >= to || from >= block.end) return false;
  const last = doc.lineAt(block.end).number;
  for (let n = doc.lineAt(from).number; n <= last; n++) {
    const line = doc.line(n);
    if (line.from >= to) return false;
    const touched = from < line.to && to > line.from;
    if (touched && (n === 1 || n === last || DATE_LINE.test(line.text))) return true;
  }
  return false;
}

class Row extends WidgetType {
  constructor(
    readonly keys: number,
    readonly folded: boolean,
  ) {
    super();
  }

  eq(other: Row) {
    return other.keys === this.keys && other.folded === this.folded;
  }

  /** Until it is on screen, so the text below doesn't move much then. */
  get estimatedHeight() {
    return 29;
  }

  toDOM(view: EditorView) {
    const row = document.createElement("div");
    row.className = "meta";
    const button = document.createElement("button");
    button.type = "button";
    button.className = "bar-button properties-row";
    button.textContent = `Properties · ${this.keys}`;
    button.setAttribute("aria-expanded", String(!this.folded));
    button.addEventListener("click", (e) => {
      view.dispatch(foldTo(view.state, !this.folded));
      // From the keyboard the focus stays on the row, which is drawn anew.
      if (e.detail) view.focus();
      else view.dom.querySelector<HTMLElement>(".properties-row")?.focus();
    });
    row.append(button);
    return row;
  }
}

function show(block: Block | null, folded: boolean): DecorationSet {
  if (!canFold(block)) return Decoration.none;
  const widget = new Row(block.keys, folded);
  const shown: Range<Decoration> = folded
    ? Decoration.replace({ widget, block: true }).range(0, block.end)
    : Decoration.widget({ widget, block: true, side: -1 }).range(0);
  return Decoration.set(shown);
}

export const properties = StateField.define<Properties>({
  create(state) {
    const block = blockOf(state.doc);
    const folded = canFold(block);
    return { block, folded, handsOff: false, shown: show(block, folded) };
  },
  update(value, tr) {
    let { block, folded, handsOff } = value;
    // Typing in the text can't change the block.
    if (tr.docChanged && (!block || tr.changes.touchesRange(0, block.end))) {
      const before = block;
      block = blockOf(tr.newDoc);
      if (tr.annotation(fromDisk)) {
        folded = canFold(block) && (folded || !canFold(before));
      } else {
        // Only Undo gets here while folded. It shows what it changed.
        folded = false;
        tr.changes.iterChangedRanges((fromA, toA, fromB, toB) => {
          handsOff ||=
            onDates(tr.startState.doc, before, fromA, toA) || onDates(tr.newDoc, block, fromB, toB);
        });
      }
    }
    for (const effect of tr.effects) {
      if (effect.is(setFolded)) folded = effect.value && canFold(block);
    }
    if (block === value.block && folded === value.folded) return value;
    return { block, folded, handsOff, shown: show(block, folded) };
  },
  provide: (field) => EditorView.decorations.from(field, (value) => value.shown),
});

/** Where the cursor of a note that was just opened goes: after the folded properties. */
export function startOf(doc: Text) {
  const block = blockOf(doc);
  return canFold(block) ? block.body : 0;
}

/** `selection` without the part of it before `from`. */
const after = (selection: EditorSelection, from: number) =>
  EditorSelection.create(
    selection.ranges.map((r) =>
      EditorSelection.range(Math.max(from, r.anchor), Math.max(from, r.head)),
    ),
    selection.mainIndex,
  );

/** The selection moved out of the folded properties, or null when it isn't in them. */
export function outOfFold(state: EditorState, selection = state.selection) {
  const { block, folded } = state.field(properties);
  if (!folded || !canFold(block)) return null;
  const { body } = block;
  return selection.ranges.some((r) => r.from < body) ? after(selection, body) : null;
}

/** Fold or unfold. Folding takes the cursor out of the block. */
export function foldTo(state: EditorState, folded: boolean) {
  const { block } = state.field(properties);
  return {
    effects: setFolded.of(folded),
    selection: folded && canFold(block) ? after(state.selection, block.body) : undefined,
  };
}

/** Unfold with the cursor on the last line of the block. */
export function openAtEnd(state: EditorState) {
  const { block, folded } = state.field(properties);
  if (!folded || !block) return null;
  return {
    effects: setFolded.of(false),
    selection: { anchor: block.end },
    scrollIntoView: true,
    userEvent: "select",
  };
}

function keepOut(tr: Transaction) {
  const { block, folded } = tr.startState.field(properties);
  if (!folded || !block) return tr;
  if (tr.annotation(fromDisk) || tr.effects.some((e) => e.is(setFolded))) return tr;
  // For example Backspace at the start of the text: show the block instead of breaking it.
  if (tr.docChanged && tr.changes.touchesRange(0, block.end)) {
    return openAtEnd(tr.startState) ?? tr;
  }
  const selection = tr.selection && outOfFold(tr.startState, tr.selection);
  return selection ? [tr, { selection, sequential: true }] : tr;
}

/** Arrow keys that leave the start of the text go into the block. */
function moveIn(view: EditorView, up: boolean) {
  const { block, folded } = view.state.field(properties);
  const { empty, head } = view.state.selection.main;
  if (!folded || !canFold(block) || !empty) return false;
  if (head !== block.body) {
    if (!up) return false;
    // Only from the first line as it is wrapped on screen.
    const [first, here] = [view.coordsAtPos(block.body), view.coordsAtPos(head)];
    if (!first || !here || here.top >= first.bottom) return false;
  }
  const open = openAtEnd(view.state);
  if (open) view.dispatch(open);
  return !!open;
}

export const foldedProperties: Extension = [
  properties,
  EditorState.transactionFilter.of(keepOut),
  EditorView.updateListener.of(({ view }) => {
    // Undo isn't filtered, and can put the cursor back where the block has come since.
    const selection = outOfFold(view.state);
    if (selection) view.dispatch({ selection });
  }),
  Prec.high(
    keymap.of([
      { key: "ArrowUp", run: (view) => moveIn(view, true) },
      { key: "ArrowLeft", run: (view) => moveIn(view, false) },
    ]),
  ),
];
