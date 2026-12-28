import { describe, expect, it } from "vitest";
import {
  bounds,
  type CanvasNode,
  inside,
  newId,
  parseCanvas,
  pictureName,
  removeNode,
  resetRotation,
  restoreNode,
  rotate,
  rotation,
  scale,
  toCanvasText,
} from "./canvas";

const card = (width = 200, height = 100): CanvasNode => ({
  id: "a",
  type: "text",
  x: 0,
  y: 0,
  width,
  height,
});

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

describe("card scale and rotation", () => {
  it("keeps the angle in (-180, 180] and drops the key at 0", () => {
    const n = card();
    rotate(n, 195);
    expect(n["foxnotes-rotation"]).toBe(-165);
    rotate(n, -15);
    expect(rotation(n)).toBe(180);
    rotate(n, 180);
    expect("foxnotes-rotation" in n).toBe(false);
    rotate(n, 15);
    resetRotation(n);
    expect("foxnotes-rotation" in n).toBe(false);
  });

  it("reads a broken angle as 0", () => {
    for (const v of ["15", Number.NaN, Number.POSITIVE_INFINITY, null])
      expect(rotation({ ...card(), "foxnotes-rotation": v })).toBe(0);
  });

  it("scales about the centre and keeps the shape", () => {
    const n = card();
    scale(n, 1.1);
    expect(n).toMatchObject({ x: -10, y: -5, width: 220, height: 110 });
  });

  it("stops at the size limits without going the other way", () => {
    const small = card();
    scale(small, 0.1);
    expect(small).toMatchObject({ width: 80, height: 40 });
    const big = card();
    scale(big, 100);
    expect(big).toMatchObject({ width: 4000, height: 2000 });
    const tiny = card(60, 20);
    scale(tiny, 0.5);
    expect(tiny).toMatchObject({ width: 60, height: 20 });
    const huge = card(5000, 100);
    scale(huge, 1.1);
    expect(huge).toMatchObject({ width: 5000, height: 100 });
  });

  it("boxes a rotated card", () => {
    const n = card();
    rotate(n, 90);
    const b = bounds(n);
    expect([b.x, b.y, b.width, b.height].map(Math.round)).toEqual([50, -50, 100, 200]);
  });
});

describe("inside", () => {
  const at = (id: string, x: number, y: number, width = 100, height = 100): CanvasNode => ({
    id,
    type: "text",
    x,
    y,
    width,
    height,
  });
  const group = (id: string): CanvasNode => ({ ...at(id, 0, 0, 400, 300), type: "group" });

  it("takes only what lies fully within, never the group itself", () => {
    const g = group("g");
    const within = at("a", 10, 10);
    const onEdge = at("b", 300, 200);
    const nodes = [g, within, onEdge, at("c", 350, 10), at("d", 500, 500)];
    expect(inside(g, nodes)).toEqual([within, onEdge]);
  });

  it("goes by the upright box of a turned card", () => {
    const g = group("g");
    const turned = at("a", 0, 0, 200, 100);
    rotate(turned, 90);
    expect(inside(g, [turned])).toEqual([]);
    turned.y = 50;
    expect(inside(g, [turned])).toEqual([turned]);
  });

  it("handles two groups with the same rectangle", () => {
    const [a, b] = [group("a"), group("b")];
    expect(inside(a, [a, b])).toEqual([b]);
    expect(inside(b, [a, b])).toEqual([a]);
  });
});

describe("removeNode and restoreNode", () => {
  const edge = (id: string, fromNode: string, toNode: string) => ({ id, fromNode, toNode });
  const board = () => ({
    nodes: ["a", "b", "c"].map((id) => ({ ...card(), id })),
    edges: [edge("1", "a", "b"), edge("2", "a", "c"), edge("3", "b", "c")],
  });
  const ids = (list: { id: string }[]) => list.map((x) => x.id);

  it("takes the node and its edges, and puts them back as they were", () => {
    const c = board();
    const before = toCanvasText(c);
    const removed = removeNode(c, "b");
    expect(ids(c.nodes)).toEqual(["a", "c"]);
    expect(ids(c.edges)).toEqual(["2"]);
    if (!removed) throw new Error("not removed");
    restoreNode(c, removed);
    expect(toCanvasText(c)).toBe(before);
  });

  it("returns null for an id that is not there", () => {
    const c = board();
    expect(removeNode(c, "x")).toBeNull();
    expect(toCanvasText(c)).toBe(toCanvasText(board()));
  });

  it("keeps later changes and skips edges with a missing end", () => {
    const c = board();
    const removed = removeNode(c, "c");
    if (!removed) throw new Error("not removed");
    removeNode(c, "a");
    c.nodes.push({ ...card(), id: "d" });
    c.edges.push(edge("4", "b", "d"));
    restoreNode(c, removed);
    expect(ids(c.nodes)).toEqual(["b", "d", "c"]);
    expect(ids(c.edges)).toEqual(["4", "3"]);
  });

  it("does nothing when the id is taken", () => {
    const c = board();
    const removed = removeNode(c, "b");
    if (!removed) throw new Error("not removed");
    c.nodes.push({ ...card(), id: "b" });
    const before = toCanvasText(c);
    restoreNode(c, removed);
    expect(toCanvasText(c)).toBe(before);
  });
});
