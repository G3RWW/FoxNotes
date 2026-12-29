import type { Stroke } from "./strokes";

/** Pixels from a file, which lie under a layer's strokes at `left`, `top`. */
export type Base = {
  width: number;
  height: number;
  data: Uint8ClampedArray<ArrayBuffer>;
  left: number;
  top: number;
};

export type Layer = {
  id: number;
  name: string;
  visible: boolean;
  /** 0 to 1. */
  opacity: number;
  blend: Blend;
  base?: Base;
  /** What was done since the drawing was opened, in order. "clear" hides all before it. */
  strokes: (Stroke | "clear")[];
};

/** The blend modes that drawing apps agree on (TECH.md), by their names in `ag-psd`. */
export const BLEND_MODES = [
  "normal",
  "multiply",
  "screen",
  "overlay",
  "darken",
  "lighten",
  "soft light",
  "hard light",
  "difference",
] as const;

export type Blend = (typeof BLEND_MODES)[number];

/** Whether it is a blend mode that FoxNotes can show and write. */
export const isBlend = (name: unknown): name is Blend => BLEND_MODES.includes(name as Blend);

type CssBlend =
  | "normal"
  | "multiply"
  | "screen"
  | "overlay"
  | "darken"
  | "lighten"
  | "soft-light"
  | "hard-light"
  | "difference";

/** A blend mode's name in CSS (`mix-blend-mode`). */
export const cssBlend = (blend: Blend) => blend.replace(" ", "-") as CssBlend;

/** The same for a 2D canvas (`globalCompositeOperation`). */
export function canvasBlend(blend: Blend): GlobalCompositeOperation {
  const css = cssBlend(blend);
  return css === "normal" ? "source-over" : css;
}

/** A new empty layer, numbered after the highest so far ("Layer 3"). */
export function newLayer(layers: Layer[]): Layer {
  const id = Math.max(0, ...layers.map((l) => l.id)) + 1;
  return { id, name: `Layer ${id}`, visible: true, opacity: 1, blend: "normal", strokes: [] };
}

/** What is left to see of a layer: its pixels from the file, and the strokes over them. */
export function shown(layer: Layer): { base: Base | undefined; strokes: Stroke[] } {
  const cleared = layer.strokes.lastIndexOf("clear");
  return {
    base: cleared < 0 ? layer.base : undefined,
    strokes: layer.strokes.slice(cleared + 1) as Stroke[],
  };
}

/**
 * Undo the latest stroke or clear across all layers: `history` lists the layer id of each. Returns
 * the layer it was on.
 */
export function undo(layers: Layer[], history: number[]): number | undefined {
  const id = history.pop();
  layers.find((l) => l.id === id)?.strokes.pop();
  return id;
}
