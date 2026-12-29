import { describe, expect, it } from "vitest";
import {
  add,
  BLEND_MODES,
  blendLabel,
  canvasBlend,
  cssBlend,
  isBlend,
  type Layer,
  moveLayer,
  newLayer,
  shown,
  undo,
} from "./layers";

const stroke = { color: "#000000", size: 1, erase: false, points: [] };
const base = { width: 1, height: 1, data: new Uint8ClampedArray(4), left: 0, top: 0 };

describe("drawing layers", () => {
  it("numbers new layers after the highest", () => {
    const first = newLayer([]);
    expect(first.name).toBe("Layer 1");
    expect(newLayer([first, { ...first, id: 4 }]).name).toBe("Layer 5");
  });

  it("undoes the latest stroke on whichever layer it was drawn", () => {
    const a: Layer = { ...newLayer([]), strokes: [stroke] };
    const b: Layer = { ...newLayer([a]), strokes: [stroke] };
    const history = [1, 2];
    expect(undo([a, b], history)).toBe(b);
    expect([a.strokes.length, b.strokes.length]).toEqual([1, 0]);
    expect(undo([a, b], history)).toBe(a);
    expect(undo([a, b], history)).toBeUndefined();
  });

  it("moves a layer one place and stops at the ends", () => {
    const layers = [1, 2, 3].map((id) => ({ ...newLayer([]), id }));
    const ids = (id: number, by: 1 | -1) => moveLayer(layers, id, by).map((l) => l.id);
    expect(ids(1, 1)).toEqual([2, 1, 3]);
    expect(ids(3, -1)).toEqual([1, 3, 2]);
    expect(ids(3, 1)).toEqual([1, 2, 3]);
    expect(ids(1, -1)).toEqual([1, 2, 3]);
    expect(ids(9, 1)).toEqual([1, 2, 3]);
    expect(moveLayer(layers, 1, 1)[1]).toBe(layers[0]);
  });

  it("leaves a locked layer alone: no stroke, no clear, no undo, also not of another layer", () => {
    const a = newLayer([]);
    const b = newLayer([a]);
    const history: number[] = [];
    expect(add(a, stroke, history)).toBe(true);
    expect(add(b, stroke, history)).toBe(true);
    b.locked = true;
    expect(add(b, stroke, history)).toBe(false);
    expect(add(b, "clear", history)).toBe(false);
    expect(undo([a, b], history)).toBe(b);
    expect([a.strokes.length, b.strokes.length, history]).toEqual([1, 1, [1, 2]]);
    b.locked = false;
    undo([a, b], history);
    expect([a.strokes.length, b.strokes.length, history]).toEqual([1, 0, [1]]);
  });

  it("clears the opened pixels too, and undo brings them back but never goes further", () => {
    const l: Layer = { ...newLayer([]), base };
    const history: number[] = [];
    for (const step of [stroke, "clear", stroke] as const) {
      l.strokes.push(step);
      history.push(l.id);
    }
    expect(shown(l)).toEqual({ base: undefined, strokes: [stroke] });
    undo([l], history);
    expect(shown(l)).toEqual({ base: undefined, strokes: [] });
    undo([l], history);
    expect(shown(l)).toEqual({ base, strokes: [stroke] });
    undo([l], history);
    undo([l], history);
    expect(shown(l)).toEqual({ base, strokes: [] });
  });

  it("names every blend mode as CSS and the canvas do", () => {
    expect(BLEND_MODES.map(cssBlend)).toEqual([
      "normal",
      "multiply",
      "screen",
      "overlay",
      "darken",
      "lighten",
      "soft-light",
      "hard-light",
      "difference",
    ]);
    expect(blendLabel("soft light")).toBe("Soft light");
    expect(canvasBlend("normal")).toBe("source-over");
    expect(canvasBlend("soft light")).toBe("soft-light");
    expect([isBlend("hue"), isBlend(undefined), isBlend("screen")]).toEqual([false, false, true]);
  });
});
