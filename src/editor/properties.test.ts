import { history, undo } from "@codemirror/commands";
import { EditorState, Text, type TransactionSpec } from "@codemirror/state";
import { describe, expect, it } from "vitest";
import {
  blockOf,
  foldedProperties,
  foldTo,
  openAtEnd,
  outOfFold,
  properties,
  startOf,
} from "./properties";
import cases from "./properties.cases.json";

const textOf = (text: string) => Text.of(text.split(/\r\n?|\n/));
const NOTE = "---\ntags: a\nupdated: 2020-01-01\n---\ntext\nmore";
const BODY = NOTE.indexOf("text");

const open = (doc: string) => {
  const state = EditorState.create({ doc, extensions: [foldedProperties, history()] });
  return state.update({ selection: { anchor: startOf(state.doc) } }).state;
};
const does = (state: EditorState, spec: TransactionSpec) => state.update(spec).state;
const folded = (state: EditorState) => state.field(properties).folded;
const handsOff = (state: EditorState) => state.field(properties).handsOff;

describe("the properties at the top of a note", () => {
  // Rust has the same cases (dates.rs).
  it.each(cases.properties as [string, number][])("%j are properties", (text, keys) => {
    const doc = textOf(text);
    const block = blockOf(doc);
    expect(block?.keys).toBe(keys);
    expect(doc.sliceString(0, block?.end)).toMatch(/\n---$/);
    expect(block?.body ?? doc.length).toBeLessThanOrEqual(doc.length);
  });

  it.each([...cases.unsure, ...cases.text])("%j are not", (text) => {
    expect(blockOf(textOf(text))).toBeNull();
    expect(folded(open(text))).toBe(false);
  });

  it("are folded in a note that opens, with the cursor after them", () => {
    const state = open(NOTE);
    expect(folded(state)).toBe(true);
    expect(state.selection.main.head).toBe(BODY);
    expect(state.doc.toString()).toBe(NOTE);
    expect(folded(open("---\na: 1\n---"))).toBe(false);
    expect(folded(open("---\n---\ntext"))).toBe(false);
  });

  it("unfold and fold again without a change to the text", () => {
    let state = open(NOTE);
    state = does(state, foldTo(state, false));
    expect(folded(state)).toBe(false);
    state = does(state, { selection: { anchor: 0 } });
    state = does(state, foldTo(state, true));
    expect(folded(state)).toBe(true);
    expect(state.selection.main.head).toBe(BODY);
    state = does(state, openAtEnd(state) ?? {});
    expect(folded(state)).toBe(false);
    expect(state.selection.main.head).toBe(BODY - 1);
    expect(state.doc.toString()).toBe(NOTE);
  });

  it("keep the cursor and typing out while folded", () => {
    const state = open(NOTE);
    expect(does(state, { selection: { anchor: 0 } }).selection.main.head).toBe(BODY);
    const all = does(state, { selection: { anchor: 0, head: NOTE.length } });
    expect(all.selection.main).toMatchObject({ from: BODY, to: NOTE.length });
    // Backspace at the start of the text, and something dropped above the note.
    for (const changes of [
      { from: BODY - 1, to: BODY },
      { from: 0, insert: "x" },
      { from: 0, to: NOTE.length, insert: "x" },
    ]) {
      const after = does(state, { changes, userEvent: "delete.backward" });
      expect(after.doc.toString()).toBe(NOTE);
      expect(folded(after)).toBe(false);
    }
    const typed = does(state, { changes: { from: BODY, insert: "x" } });
    expect(typed.doc.toString()).toBe(NOTE.replace("text", "xtext"));
    expect(folded(typed)).toBe(true);
  });

  it("show what Undo changes in them, and let it land nowhere else in them", () => {
    let state = open(NOTE);
    state = does(state, foldTo(state, false));
    state = does(state, { changes: { from: 4, insert: "a: 1\n" } });
    state = does(state, foldTo(state, true));
    undo({
      state,
      dispatch: (tr) => {
        state = tr.state;
      },
    });
    expect(state.doc.toString()).toBe(NOTE);
    expect(folded(state)).toBe(false);
    expect(outOfFold(state)).toBeNull();
  });

  it("have their dates left alone once those were typed over or deleted here", () => {
    const start = open(NOTE);
    const state = does(start, foldTo(start, false));
    const date = NOTE.indexOf("2020");
    const change = (from: number, to: number, insert = "") =>
      handsOff(does(state, { changes: { from, to, insert } }));
    expect(change(date, date + 4, "2021")).toBe(true);
    expect(change(date - 9, date + 11)).toBe(true);
    expect(change(0, NOTE.length)).toBe(true);
    expect(change(BODY - 2, BODY - 1)).toBe(true);
    // Another property.
    expect(change(4, 4, "b: 2020-01-01\n")).toBe(false);
    expect(change(3, 3, "\nb: 1")).toBe(false);
    expect(change(4, 11, "tags: b")).toBe(false);
    expect(change(BODY, BODY, "updated: 1\n---\n")).toBe(false);
    // A block that is typed or pasted.
    expect(handsOff(does(open("text"), { changes: { from: 0, insert: "---\na: 1\n---\n" } }))).toBe(
      true,
    );
  });
});
