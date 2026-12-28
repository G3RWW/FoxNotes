import { expect, test } from "vitest";
import { plainLines } from "./paste";

test("Windows and old Mac line breaks become plain ones, the rest stays", () => {
  expect(plainLines("a\r\nb\rc\n\r\n  d ")).toBe("a\nb\nc\n\n  d ");
  expect(plainLines("")).toBe("");
});
