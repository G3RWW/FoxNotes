import { describe, expect, it } from "vitest";
import { natureFoxDark, tokensToCss } from "./theme";

describe("theme tokens", () => {
  it("uses six-digit hex colours for every token", () => {
    for (const value of Object.values(natureFoxDark)) {
      expect(value).toMatch(/^#[0-9A-F]{6}$/);
    }
  });

  it("turns tokens into CSS custom properties", () => {
    expect(tokensToCss({ bg: "#14110E", accent: "#F28C3A" })).toBe(
      "--bg: #14110E; --accent: #F28C3A;",
    );
  });
});
