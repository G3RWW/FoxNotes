import { describe, expect, it } from "vitest";
import { type Layer, newLayer, undo } from "./layers";

const stroke = { color: "#000000", size: 1, erase: false, points: [] };

describe("drawing layers", () => {
  it("numbers new layers after the highest", () => {
    const first = newLayer([]);
    expect(first.name).toBe("Layer 1");
    expect(newLayer([first, { ...first, id: 4 }]).name).toBe("Layer 5");
  });

  it("undoes the latest stroke on whichever layer it was drawn", () => {
    const a: Layer = { id: 1, name: "A", visible: true, strokes: [stroke] };
    const b: Layer = { id: 2, name: "B", visible: true, strokes: [stroke] };
    const history = [1, 2];
    expect(undo([a, b], history)).toBe(2);
    expect([a.strokes.length, b.strokes.length]).toEqual([1, 0]);
    expect(undo([a, b], history)).toBe(1);
    expect(undo([a, b], history)).toBeUndefined();
  });
});
