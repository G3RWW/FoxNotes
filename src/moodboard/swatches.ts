// Colour swatches taken from the pictures on a moodboard.

const HEX = /^#[0-9a-f]{6}$/i;
// Colours closer than this (squared RGB distance) look like the same swatch.
const CLOSE = 48 * 48;
// Colours this much rarer than the main one are mostly blurred edges from shrinking the picture.
const RARE = 0.03;

type Group = { key: number; weight: number; r: number; g: number; b: number };

const hex = (channels: number[]) =>
  `#${channels.map((c) => Math.round(c).toString(16).padStart(2, "0")).join("")}`.toUpperCase();

/** The main colours of RGBA pixel arrays (one per picture, equal weight each), biggest first. */
export function palette(pixels: Uint8ClampedArray[], count = 5): string[] {
  const groups = new Map<number, Group>();
  for (const data of pixels) {
    const opaque: number[] = [];
    for (let i = 0; i + 3 < data.length; i += 4) if ((data[i + 3] ?? 0) >= 128) opaque.push(i);
    const weight = 1 / opaque.length;
    for (const i of opaque) {
      const [r = 0, g = 0, b = 0] = data.subarray(i, i + 3);
      const key = ((r >> 4) << 8) | ((g >> 4) << 4) | (b >> 4);
      let group = groups.get(key);
      if (!group) {
        group = { key, weight: 0, r: 0, g: 0, b: 0 };
        groups.set(key, group);
      }
      group.weight += weight;
      group.r += r * weight;
      group.g += g * weight;
      group.b += b * weight;
    }
  }
  const picked: number[][] = [];
  const sorted = [...groups.values()].sort((a, b) => b.weight - a.weight || a.key - b.key);
  const least = (sorted[0]?.weight ?? 0) * RARE;
  for (const group of sorted) {
    if (picked.length >= count || group.weight < least) break;
    const colour = [group.r, group.g, group.b].map((sum) => sum / group.weight);
    if (picked.every((p) => p.reduce((d, c, i) => d + (c - (colour[i] ?? 0)) ** 2, 0) >= CLOSE))
      picked.push(colour);
  }
  return picked.map(hex);
}

/** The pixels of a picture shrunk to at most 64x64. */
export async function samplePicture(bytes: ArrayBuffer): Promise<Uint8ClampedArray> {
  const bitmap = await createImageBitmap(new Blob([bytes]));
  try {
    const shrink = Math.min(1, 64 / Math.max(bitmap.width, bitmap.height));
    const width = Math.max(1, Math.round(bitmap.width * shrink));
    const height = Math.max(1, Math.round(bitmap.height * shrink));
    const context = new OffscreenCanvas(width, height).getContext("2d");
    if (!context) throw new Error("cannot read the picture");
    context.drawImage(bitmap, 0, 0, width, height);
    return context.getImageData(0, 0, width, height).data;
  } finally {
    bitmap.close();
  }
}

/** Black or white, whichever contrasts better with `colour` (#RRGGBB), by WCAG relative luminance. */
export function inkOn(colour: string): "#000000" | "#FFFFFF" {
  const [r = 0, g = 0, b = 0] = [1, 3, 5].map((i) => {
    const c = Number.parseInt(colour.slice(i, i + 2), 16) / 255;
    return c <= 0.04045 ? c / 12.92 : ((c + 0.055) / 1.055) ** 2.4;
  });
  const light = 0.2126 * r + 0.7152 * g + 0.0722 * b;
  return (light + 0.05) / 0.05 >= 1.05 / (light + 0.05) ? "#000000" : "#FFFFFF";
}

/** The colour of a swatch card: a text card holding exactly its own `#RRGGBB` colour. */
export function swatchColour(card: {
  type: string;
  text?: string;
  color?: unknown;
}): string | null {
  const { type, text, color } = card;
  if (type !== "text" || typeof color !== "string" || !HEX.test(color)) return null;
  return typeof text === "string" && text.toLowerCase() === color.toLowerCase() ? color : null;
}
