import { expect, test } from "vitest";
import { importedText, savedPdfText, savedText, sizeText } from "./summary";

test("sizes are short and never reach 1024", () => {
  expect(sizeText(0)).toBe("0 B");
  expect(sizeText(1023)).toBe("1023 B");
  expect(sizeText(1024)).toBe("1.0 KB");
  expect(sizeText(1.44 * 1024 ** 2)).toBe("1.4 MB");
  expect(sizeText(36.4 * 1024 ** 2)).toBe("36 MB");
  expect(sizeText(1024 ** 2 - 1)).toBe("1.0 MB");
  expect(sizeText(5 * 1024 ** 3)).toBe("5.0 GB");
});

test("the result names the zip, and links only when some were skipped", () => {
  const done = { name: "Notes 2026-12-28.zip", files: 120, size: 2048, links: 0 };
  expect(savedText(done)).toBe("Saved Notes 2026-12-28.zip · 120 files · 2.0 KB");
  expect(savedText({ ...done, files: 1, links: 1 })).toBe(
    "Saved Notes 2026-12-28.zip · 1 file · 2.0 KB · 1 link skipped",
  );
  expect(savedText({ ...done, links: 3 })).toMatch(/3 links skipped$/);
});

test("the result of a PDF has only its name and size", () => {
  expect(savedPdfText({ name: "Plan.pdf", size: 84 * 1024 })).toBe("Saved Plan.pdf · 84 KB");
});

test("the import result says where the files went", () => {
  const done = { folder: "Recipes", files: 12, links: 0 };
  expect(importedText(done)).toBe('Imported 12 files into "Recipes"');
  expect(importedText({ ...done, links: 1 })).toBe(
    'Imported 12 files into "Recipes" · 1 link skipped',
  );
  expect(importedText({ folder: "inbox", files: 1, links: 2 })).toBe(
    'Imported 1 file into "inbox" · 2 links skipped',
  );
});
