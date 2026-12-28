import { history, redo, undo } from "@codemirror/commands";
import { EditorState, type TransactionSpec } from "@codemirror/state";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { createAutosave } from "./autosave";
import { createSaver, type Dating, replaceText, smallestChange } from "./disk";
import { foldedProperties, foldTo, fromDisk, outOfFold, properties, startOf } from "./properties";

const block = (time: string, created = false) =>
  `---\n${created ? "created: 2026-12-28T09:00:00\n" : ""}updated: 2026-12-28T${time}\n---\n`;

/** An open note without a browser: the editor's state, and its file with the rule of dates.rs. */
function openNote(file: string, fresh = false) {
  let minute = 0;
  const note = {
    file,
    dates: [] as (Dating | null)[],
    fails: false,
    /** Runs while a save is on its way. */
    during: () => {},
    composing: false,
    compositionStarted: false,
    state: EditorState.create({ doc: file, extensions: [foldedProperties, history()] }),
    dispatch(...specs: TransactionSpec[]) {
      const tr = note.state.update(...specs);
      note.state = tr.state;
      const selection = outOfFold(note.state);
      if (selection) note.state = note.state.update({ selection }).state;
      if (tr.docChanged && !tr.annotation(fromDisk)) autosave.changed(note.state.doc.toString());
    },
    get text() {
      return note.state.doc.toString();
    },
    get head() {
      return note.state.selection.main.head;
    },
    /** Type `insert` at the cursor. */
    type(insert: string) {
      const { from, to } = note.state.selection.main;
      note.dispatch({
        changes: { from, to, insert },
        selection: { anchor: from + insert.length },
        userEvent: "input.type",
      });
    },
    // The commands expect a real view; these two only use `state` and `dispatch`.
    undo: () => undo({ state: note.state, dispatch: (tr) => note.apply(tr.state) }),
    redo: () => redo({ state: note.state, dispatch: (tr) => note.apply(tr.state) }),
    apply(state: EditorState) {
      note.state = state;
      const selection = outOfFold(state);
      if (selection) note.state = state.update({ selection }).state;
      autosave.changed(note.text);
    },
    save: () => autosave.flush(),
  };
  const write = async (text: string, date: Dating | null) => {
    note.dates.push(date);
    note.during();
    if (note.fails) throw new Error("disk full");
    if (text === note.file) return text;
    const time = `10:0${minute++}:00`;
    if (!date) note.file = text;
    else if (/^---\n[\s\S]*?updated: .*\n[\s\S]*?---\n/.test(text)) {
      note.file = text.replace(/updated: .*/, `updated: 2026-12-28T${time}`);
    } else {
      const created = date === "new" ? "created: 2026-12-28T09:00:00\n" : "";
      note.file = `---\n${created}updated: 2026-12-28T${time}\n---\n${text}`;
    }
    return note.file;
  };
  const save = createSaver(note as unknown as Parameters<typeof createSaver>[0], write, fresh);
  const autosave = createAutosave(save, 500);
  note.state = note.state.update({ selection: { anchor: startOf(note.state.doc) } }).state;
  return note;
}

describe("smallestChange", () => {
  it("covers only what differs", () => {
    expect(smallestChange("same", "same")).toBeNull();
    expect(smallestChange("abc", "aXc", 10)).toEqual({ from: 11, to: 12, insert: "X" });
    expect(smallestChange("aa", "aaa")).toEqual({ from: 2, to: 2, insert: "a" });
    expect(smallestChange("aaa", "a")).toEqual({ from: 1, to: 3, insert: "" });
    expect(smallestChange("", "x")).toEqual({ from: 0, to: 0, insert: "x" });
  });

  it("keeps emoji whole and always gives the new text", () => {
    // 🦊 and 🦋 share their first half, 🦊 and 𝔊 their last.
    expect(smallestChange("a🦊b", "a🦋b")).toEqual({ from: 1, to: 3, insert: "🦋" });
    const pieces = ["🦊", "🦋", "𞤊", "a", "b", "\n", "---"];
    let seed = 7;
    const random = (n: number) => {
      seed = (seed * 48271) % 2147483647;
      return seed % n;
    };
    const text = () => Array.from({ length: random(6) }, () => pieces[random(7)]).join("");
    for (let i = 0; i < 20_000; i++) {
      const [before, now] = [text(), text()];
      const change = smallestChange(before, now);
      if (!change) {
        expect(now).toBe(before);
        continue;
      }
      const { from, to, insert } = change;
      expect(before.slice(0, from) + insert + before.slice(to)).toBe(now);
      expect(insert).not.toMatch(/\p{Cs}/u);
      expect(before.slice(from, to)).not.toMatch(/\p{Cs}/u);
    }
  });
});

describe("saving with dates", () => {
  beforeEach(() => vi.useFakeTimers());
  afterEach(() => vi.useRealTimers());

  it("shows the date and keeps the cursor and Undo", async () => {
    const note = openNote(`${block("08:00:00")}one`);
    note.dispatch({ selection: { anchor: note.text.length } });
    note.type(" two");
    const { head } = note;
    await vi.advanceTimersByTimeAsync(500);
    expect(note.text).toBe(`${block("10:00:00")}one two`);
    expect(note.file).toBe(note.text);
    expect(note.head).toBe(head);

    // Showing the date is not a change to save.
    await vi.advanceTimersByTimeAsync(5000);
    expect(note.dates).toEqual(["edited"]);

    note.undo();
    expect(note.text).toBe(`${block("10:00:00")}one`);
    expect(note.undo()).toBe(false);
    await note.save();
    expect(note.text).toBe(`${block("10:01:00")}one`);
    note.redo();
    expect(note.text).toBe(`${block("10:01:00")}one two`);
  });

  it("adds the block above the cursor, folded, and Undo leaves it", async () => {
    const note = openNote("");
    note.type("hello");
    await note.save();
    expect(note.text).toBe(`${block("10:00:00")}hello`);
    expect(note.state.field(properties).folded).toBe(true);
    expect(note.head).toBe(note.text.length);
    note.undo();
    expect(note.text).toBe(block("10:00:00"));
    expect(note.head).toBe(note.text.length);
    await note.save();
    note.redo();
    expect(note.text).toBe(`${block("10:01:00")}hello`);
    note.undo();
    note.type("again");
    expect(note.text).toBe(`${block("10:01:00")}again`);
  });

  it("keeps a cursor at the very start in front of the text, not of the block", async () => {
    for (const mark of ["", "\ufeff"]) {
      const note = openNote(`${mark}abc`);
      note.dispatch({ changes: { from: mark.length, to: mark.length + 1 } });
      replaceText(note as never, `${mark}${block("10:00:00")}bc`);
      expect(note.text).toBe(`${mark}${block("10:00:00")}bc`);
      expect(note.head).toBe(note.text.length - 2);
      note.undo();
      expect(note.text).toBe(`${mark}${block("10:00:00")}abc`);
    }
  });

  it("survives a note that is emptied and brought back", async () => {
    const note = openNote("one\ntwo");
    note.dispatch({ selection: { anchor: 0, head: 7 } });
    note.type("");
    await note.save();
    note.undo();
    expect(note.text).toBe(`${block("10:00:00")}one\ntwo`);
    note.type("x");
    expect(note.text).toBe(`${block("10:00:00")}x`);

    // The same with the block unfolded, so that it goes too.
    note.dispatch(foldTo(note.state, false));
    note.dispatch({ selection: { anchor: 0, head: note.text.length } });
    const before = note.text;
    note.type("");
    await note.save();
    expect(note.file).toBe("");
    note.undo();
    expect(note.text).toBe(before);
  });

  it("changes nothing on screen when the note was typed in meanwhile", async () => {
    const note = openNote("", true);
    note.type("a");
    note.during = () => note.type("b");
    await note.save();
    expect(note.file).toBe(`${block("10:00:00", true)}a`);
    expect(note.text).toBe("ab");
    note.during = () => {};
    await vi.advanceTimersByTimeAsync(500);
    // Still a new note, since the editor never had its dates.
    expect(note.dates).toEqual(["new", "new"]);
    expect(note.text).toBe(`${block("10:01:00", true)}ab`);
    note.type("c");
    await note.save();
    expect(note.dates.at(-1)).toBe("edited");
  });

  it("does not date while the cursor is in the properties or a word is composed", async () => {
    const note = openNote(`---\ntags: a\nupdated: 2026-12-28T08:00:00\n---\none`);
    note.dispatch(foldTo(note.state, false));
    note.dispatch({ selection: { anchor: 11 } });
    note.type("b");
    await note.save();
    expect(note.file).toBe("---\ntags: ab\nupdated: 2026-12-28T08:00:00\n---\none");
    note.dispatch({ selection: { anchor: note.text.length } });
    note.composing = true;
    note.type("x");
    await note.save();
    note.composing = false;
    note.type("y");
    // The cursor goes into the block while the save runs.
    note.during = () => note.dispatch({ selection: { anchor: 5 } });
    const { text } = note;
    await note.save();
    expect(note.dates).toEqual([null, null, "edited"]);
    expect(note.text).toBe(`${text.slice(0, text.indexOf("one"))}onexy`);
    expect(note.file).toContain("T10:02:00");
  });

  it("leaves a date typed by hand alone, so Undo can't leave half of one", async () => {
    const note = openNote("---\ntags: a\n---\none");
    note.dispatch(foldTo(note.state, false));
    note.dispatch({ selection: { anchor: 11 } });
    note.type("\nupdated: 2020-01-01");
    note.dispatch({ selection: { anchor: note.text.length } });
    note.type("!");
    await note.save();
    expect(note.dates).toEqual([null]);
    expect(note.file).toBe("---\ntags: a\nupdated: 2020-01-01\n---\none!");
  });

  it("keeps everything after a failed save, and dates it on the next one", async () => {
    const note = openNote("one");
    note.type("x");
    note.fails = true;
    expect(await note.save()).toBe(false);
    expect([note.text, note.file]).toEqual(["xone", "one"]);
    note.fails = false;
    expect(await note.save()).toBe(true);
    expect(note.text).toBe(`${block("10:00:00")}xone`);
    expect(note.file).toBe(note.text);
  });

  it("dates nothing when typing was undone", async () => {
    const note = openNote("one");
    note.type("x");
    note.undo();
    await note.save();
    expect([note.text, note.file]).toEqual(["one", "one"]);
    const empty = openNote("", true);
    empty.type("x");
    empty.undo();
    await empty.save();
    empty.type("y");
    await empty.save();
    expect(empty.dates).toEqual(["new", "new"]);
  });
});

describe("a change from outside", () => {
  it("is undone without its date", () => {
    const note = openNote(`${block("08:00:00")}one\ntwo`);
    note.dispatch({ selection: { anchor: note.text.length } });
    replaceText(note as never, `${block("11:00:00")}one\ntwo\nthree`.replace(/\n/g, "\r\n"));
    expect(note.text).toBe(`${block("11:00:00")}one\ntwo\nthree`);
    note.undo();
    expect(note.text).toBe(`${block("11:00:00")}one\ntwo`);
  });

  it("changes nothing when only the line endings differ", () => {
    const note = openNote("one\r\ntwo");
    const { state } = note;
    replaceText(note as never, "one\r\ntwo");
    expect(note.state).toBe(state);
  });

  it("can add and take away the properties", () => {
    const note = openNote("---\na: 1\n---\n---\nb: 2\n---\n");
    for (const text of ["---\nb: 2\n---\n", "text", "---\nx: 1\n---\ntext", "", "\ufeffa"]) {
      replaceText(note as never, text);
      expect(note.text).toBe(text);
    }
  });
});
