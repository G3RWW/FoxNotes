import { describe, expect, it } from "vitest";
import { themes, tokensToCss } from "./theme";

describe("theme tokens", () => {
  it("gives every look the same tokens, as six-digit hex colours", () => {
    const keys = Object.keys(themes["nature-dark"].tokens).sort();
    for (const { tokens } of Object.values(themes)) {
      expect(Object.keys(tokens).sort()).toEqual(keys);
      for (const value of Object.values(tokens)) expect(value).toMatch(/^#[0-9A-F]{6}$/);
    }
  });

  it("turns tokens into CSS custom properties", () => {
    expect(tokensToCss({ bg: "#14110E", accent: "#F28C3A" })).toBe(
      "--bg: #14110E; --accent: #F28C3A;",
    );
  });
});
