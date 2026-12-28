import { expect, test } from "vitest";
import { plainLines, stampName, withPicture } from "./paste";

test("Windows and old Mac line breaks become plain ones, the rest stays", () => {
  expect(plainLines("a\r\nb\rc\n\r\n  d ")).toBe("a\nb\nc\n\n  d ");
  expect(plainLines("")).toBe("");
});

test("a picture's name holds the local date and time", () => {
  expect(stampName(new Date(2026, 0, 2, 3, 4, 5))).toBe("2026-01-02 030405");
});

test("a picture link gets its own line, with the cursor on the next one", () => {
  const at = (marked: string) => {
    const { text, cursor } = withPicture(marked.replace("|", ""), marked.indexOf("|"), "a.png");
    return `${text.slice(0, cursor)}|${text.slice(cursor)}`;
  };
  expect(at("|")).toBe("![[a.png]]\n|");
  expect(at(" \n |  \n")).toBe("![[a.png]]\n|");
  expect(at("one|")).toBe("one\n![[a.png]]\n|");
  expect(at("one\n|")).toBe("one\n![[a.png]]\n|");
  expect(at("one\n\n|two")).toBe("one\n\n![[a.png]]\n|two");
  expect(at("one | two")).toBe("one\n![[a.png]]\n|two");
  expect(at("one|\ntwo")).toBe("one\n![[a.png]]\n|two");
});
