import { expect, test } from "vitest";
import { bookmarkCode, withClip } from "./clip";

const page = { url: "https://example.com/a", title: "A page", text: "" };

test("a clip is a link, with the selected text quoted under it", () => {
  expect(withClip("", page)).toBe("[A page](https://example.com/a)");
  expect(withClip("", { ...page, text: "one\n\ntwo" })).toBe(
    "[A page](https://example.com/a)\n\n> one\n> \n> two",
  );
});

test("a clip goes after an earlier draft, with a blank line between", () => {
  const link = "[A page](https://example.com/a)";
  expect(withClip("note", page)).toBe(`note\n\n${link}`);
  expect(withClip("  note\n\n\n", page)).toBe(`  note\n\n${link}`);
  expect(withClip(" \n", page)).toBe(link);
  expect(withClip(withClip("", { ...page, text: "one" }), page)).toBe(
    `${link}\n\n> one\n\n${link}`,
  );
});

test("a page without a title is named after its site", () => {
  expect(withClip("", { ...page, title: " " })).toBe("[example.com](https://example.com/a)");
});

test("characters that would break the link are made safe", () => {
  const clip = {
    url: "https://example.com/a_(b)?c=<d> e\\)`",
    title: "[x](y) \\ ![[z]] $&",
    text: "",
  };
  expect(withClip("", clip)).toBe(
    "[\\[x\\](y) \\\\ !\\[\\[z\\]\\] $&](https://example.com/a_%28b%29?c=%3Cd%3E%20e%5C%29%60)",
  );
});

/** Run the bookmark on a pretend page, as a browser would; returns the link it opens. */
function clipPage(title: string, selected: string, url = page.url) {
  const location = { href: url };
  let alerted = "";
  const code = decodeURIComponent(bookmarkCode().slice("javascript:".length));
  const run = new Function("location", "document", "getSelection", "alert", `return ${code}`);
  const result = run(
    location,
    { title },
    () => ({ toString: () => selected }),
    (message: string) => {
      alerted = message;
    },
  );
  // Anything else would replace the page.
  expect(result).toBeUndefined();
  if (alerted) return { alerted, link: location.href, title: "", text: "", url: "" };
  expect(location.href.length).toBeLessThanOrEqual(2000);
  const link = new URL(location.href);
  expect(link.protocol + link.host).toBe("foxnotes:clip");
  const value = (key: string) => link.searchParams.get(key) ?? "";
  return {
    alerted,
    link: link.href,
    url: value("url"),
    title: value("title"),
    text: value("text"),
  };
}

test("the bookmark is one plain line that survives being pasted as an address", () => {
  expect(bookmarkCode()).toMatch(/^javascript:[ -~]+$/);
  expect(bookmarkCode()).not.toMatch(/[%#]/);
  expect(bookmarkCode().length).toBeLessThan(2000);
});

test("the bookmark sends the page's address, title and selected text", () => {
  const url = "https://example.com/a?b=1&c=%C5%BE#d";
  expect(clipPage("Tom & Jerry + 100%", "one\ntwo", url)).toMatchObject({
    url,
    title: "Tom & Jerry + 100%",
    text: "one\ntwo",
  });
  expect(clipPage("", "")).toMatchObject({ url: page.url, title: "", text: "" });
  expect(clipPage("Žalgirio mūšis 🦊", "Ąžuolas ir ėglė 👩‍🚀")).toMatchObject({
    title: "Žalgirio mūšis 🦊",
    text: "Ąžuolas ir ėglė 👩‍🚀",
  });
});

test("the bookmark shortens a long selection, never in the middle of a character", () => {
  for (const piece of ["word ", "ąčęėįšųūž", "🦊", "a🦊", "ab🦊"]) {
    const long = piece.repeat(5000);
    const { title, text, link } = clipPage("Žalgirio mūšis", long);
    expect(title).toBe("Žalgirio mūšis");
    expect(text.endsWith("…")).toBe(true);
    expect(long.startsWith(text.slice(0, -1))).toBe(true);
    // Throws on half a character.
    encodeURIComponent(text);
    // Not cut more than needed: the next character is at most 12 long when encoded.
    expect(link.length).toBeGreaterThan(2000 - 12);
  }
});

test("the bookmark shortens a title that alone is too long", () => {
  const { title, text } = clipPage("🦊".repeat(1000), "word ".repeat(100));
  expect(title).toMatch(/^(🦊){100,}…$/u);
  expect(text.length).toBeLessThan(5);
});

test("the bookmark drops half characters and gives up on a too long address", () => {
  expect(clipPage("a\ud83e", "\udd8ab")).toMatchObject({ title: "a", text: "b" });
  const url = `https://example.com/${"a".repeat(2000)}`;
  const { alerted, link } = clipPage("a", "b", url);
  expect(alerted).toContain("too long");
  expect(link).toBe(url);
});
