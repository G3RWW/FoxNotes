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
  /** Its pixels stay as they are until it is unlocked. */
  locked: boolean;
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

/** The same for people: "Soft light". */
export const blendLabel = (blend: Blend) => blend.charAt(0).toUpperCase() + blend.slice(1);

/** The same for a 2D canvas (`globalCompositeOperation`). */
export function canvasBlend(blend: Blend): GlobalCompositeOperation {
  const css = cssBlend(blend);
  return css === "normal" ? "source-over" : css;
}

/** A new empty layer, numbered after the highest so far ("Layer 3"). */
export function newLayer(layers: Layer[]): Layer {
  const id = Math.max(0, ...layers.map((l) => l.id)) + 1;
  return {
    id,
    name: `Layer ${id}`,
    visible: true,
    opacity: 1,
    blend: "normal",
    locked: false,
    strokes: [],
  };
}

/** The layers with one moved a place up (1) or down (-1); the last one is on top. */
export function moveLayer(layers: Layer[], id: number, by: 1 | -1): Layer[] {
  const from = layers.findIndex((l) => l.id === id);
  const moved = layers[from];
  const other = layers[from + by];
  if (!moved || !other) return layers;
  return layers.map((l) => (l === moved ? other : l === other ? moved : l));
}

/** Put a stroke or a clear on a layer; false, and nothing done, when it is locked. */
export function add(layer: Layer, what: Stroke | "clear", history: number[]): boolean {
  if (layer.locked) return false;
  layer.strokes.push(what);
  history.push(layer.id);
  return true;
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
 * the layer it was on. When that one is locked, nothing is undone.
 */
export function undo(layers: Layer[], history: number[]): Layer | undefined {
  const id = history[history.length - 1];
  const layer = layers.find((l) => l.id === id);
  if (layer?.locked) return layer;
  history.pop();
  layer?.strokes.pop();
  return layer;
}
