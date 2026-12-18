import { describe, expect, it } from "vitest";
import { newId, parseCanvas, pictureName, toCanvasText } from "./canvas";

describe("JSON Canvas", () => {
  it("round-trips a board and keeps keys FoxNotes does not know", () => {
    const text = toCanvasText({
      nodes: [
        {
          id: "a",
          type: "file",
          file: "pic.png",
          x: 0,
          y: 0,
          width: 200,
          height: 100,
          "x-rotate": 15,
        },
      ],
      edges: [{ id: "e", fromNode: "a", toNode: "a", fromSide: "left" }],
      metadata: { v: 1 },
    });
    const board = parseCanvas(text);
    expect(board.nodes[0]?.["x-rotate"]).toBe(15);
    expect(board.edges[0]?.fromSide).toBe("left");
    expect(toCanvasText(board)).toBe(text);
  });

  it("treats an empty file as an empty board and refuses broken ones", () => {
    expect(parseCanvas("")).toEqual({ nodes: [], edges: [] });
    expect(() => parseCanvas("[]")).toThrow();
    expect(() => parseCanvas('{"nodes":[{"id":"a","type":"text"}]}')).toThrow();
  });

  it("makes 16-character hex ids", () => {
    expect(newId()).toMatch(/^[0-9a-f]{16}$/);
  });

  it("names pictures in plain ASCII and refuses other files", () => {
    expect(pictureName("Sky 1.PNG")).toEqual(["Sky 1", "png"]);
    expect(pictureName("Žolė (copy).jpeg")).toEqual(["ol- -copy", "jpeg"]);
    expect(pictureName("ė.webp")).toEqual(["Picture", "webp"]);
    expect(pictureName("notes.md")).toBeNull();
  });
});
