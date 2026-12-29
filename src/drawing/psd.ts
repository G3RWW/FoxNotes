import type { PixelData, Psd, Layer as PsdLayer, ReadOptions } from "ag-psd";
import { isBlend, type Layer, newLayer } from "./layers";

// Reading a PSD as a drawing, and deciding whether FoxNotes can write it back without losing
// anything. `ag-psd` itself is loaded by the caller, only when it is needed.

const MAX_SIDE = 8192;
/** For all layers together, at 4 bytes a pixel. */
const MAX_BYTES = 1024 ** 3;

export type Opened = { width: number; height: number; layers: Layer[]; plain: boolean };

/** Read a PSD. Throws a sentence part ("it is …") when it can't be opened. */
export function openPsd(
  readPsd: (bytes: ArrayBuffer, options: ReadOptions) => Psd,
  bytes: ArrayBuffer,
): Opened {
  const view = new DataView(bytes);
  if (bytes.byteLength < 26 || view.getUint32(0) !== 0x38425053) throw new Error("it is not a PSD");
  // Before anything is decoded.
  const height = view.getUint32(14);
  const width = view.getUint32(18);
  if (!width || !height) throw new Error("it is empty");
  if (width > MAX_SIDE || height > MAX_SIDE) {
    throw new Error(`it is larger than ${MAX_SIDE} pixels on a side`);
  }
  // ag-psd leaves out what it doesn't know or can't decode, and only tells the log.
  let complete = true;
  const options: ReadOptions = {
    useImageData: true,
    skipThumbnail: true,
    totalMemoryLimit: MAX_BYTES,
  };
  const psd = readPsd(bytes, {
    ...options,
    skipCompositeImageData: true,
    logMissingFeatures: true,
    log: () => {
      complete = false;
    },
  });
  const layers = layersOf(psd);
  if (!layers.length) {
    // No layers, or only groups: the picture of the whole file.
    const whole =
      psd.imageData ?? readPsd(bytes, { ...options, skipLayerImageData: true }).imageData;
    if (!whole) throw new Error("it has no picture in it");
    layers.push({ ...newLayer([]), base: { ...to8bit(whole), left: 0, top: 0 } });
  }
  // Each layer gets a canvas as large as the drawing.
  if (width * height * 4 * layers.length > MAX_BYTES) throw new Error("it needs too much memory");
  return { width, height, layers, plain: complete && isPlain(psd) && hasOnlyOurParts(view) };
}

/** Every top-level layer that has pixels, or is an ordinary empty one, the bottom one first. */
export function layersOf(psd: Psd): Layer[] {
  const layers: Layer[] = [];
  for (const l of psd.children ?? []) {
    if (l.children || !(l.imageData || Object.keys(l).every((key) => key in PLAIN_LAYER))) continue;
    const next = newLayer(layers);
    layers.push({
      ...next,
      name: l.name || next.name,
      visible: !l.hidden,
      opacity: l.opacity ?? 1,
      blend: isBlend(l.blendMode) ? l.blendMode : "normal",
      locked: !!l.protected?.all,
      base: l.imageData && { ...to8bit(l.imageData), left: l.left ?? 0, top: l.top ?? 0 },
    });
  }
  return layers;
}

/** The layers for `writePsd`. One that wasn't touched goes back with exactly the pixels it had. */
export const psdLayers = (
  layers: Layer[],
  canvasOf: (layer: Layer) => HTMLCanvasElement | undefined,
): PsdLayer[] =>
  layers.map((l) => ({
    name: l.name,
    hidden: !l.visible,
    opacity: l.opacity,
    blendMode: l.blend,
    ...(l.locked && { protected: { all: true } }),
    ...(l.base && !l.strokes.length
      ? {
          left: l.base.left,
          top: l.base.top,
          imageData: { width: l.base.width, height: l.base.height, data: l.base.data },
        }
      : { canvas: canvasOf(l) }),
  }));

/** Pixels as 8-bit RGBA; files with 16 or 32 bits a channel have finer ones. */
function to8bit({ width, height, data }: PixelData) {
  let out: Uint8ClampedArray<ArrayBuffer>;
  if (data instanceof Float32Array) {
    // Colours are linear there; alpha is not.
    out = Uint8ClampedArray.from(data, (v, i) => (i % 4 === 3 ? v : v ** (1 / 2.2)) * 255);
  } else if (data instanceof Uint16Array) {
    out = Uint8ClampedArray.from(data, (v) => v / 257);
  } else {
    out = new Uint8ClampedArray(data.buffer as ArrayBuffer, data.byteOffset, data.length);
  }
  return { width, height, data: out };
}

type Rule<T> = (value: unknown, of: T, psd: Psd) => boolean;

const PLAIN_PSD: Record<string, Rule<Psd>> = {
  width: () => true,
  height: () => true,
  channels: (v) => v === 3 || v === 4,
  bitsPerChannel: (v) => v === 8,
  colorMode: (v) => v === 3,
  children: (v) => Array.isArray(v) && v.length > 0,
};

const PLAIN_LAYER: Record<string, Rule<PsdLayer>> = {
  name: (v) => typeof v === "string",
  hidden: () => true,
  opacity: (v) => typeof v === "number",
  blendMode: isBlend,
  // Pixels outside the drawing would be cut off.
  left: (v) => (v as number) >= 0,
  top: (v) => (v as number) >= 0,
  right: (v, _, psd) => (v as number) <= psd.width,
  bottom: (v, _, psd) => (v as number) <= psd.height,
  imageData: (v, l) => {
    const { width, height, data } = v as PixelData;
    const box = [(l.right ?? 0) - (l.left ?? 0), (l.bottom ?? 0) - (l.top ?? 0)];
    return data.BYTES_PER_ELEMENT === 1 && width === box[0] && height === box[1];
  },
  clipping: (v) => v === false,
  transparencyProtected: (v) => v === false,
  linkGroup: (v) => v === 0,
  linkGroupEnabled: (v) => v === true,
  // Nothing locked or everything; not only the position, the pixels or the transparency.
  protected: (v) =>
    Object.entries(v as object).every(
      ([part, on]) =>
        part === "all" || (["transparency", "composite", "position"].includes(part) && !on),
    ),
};

/**
 * Whether what `ag-psd` read has only what FoxNotes writes back. An allow-list: anything not named
 * above, such as a mask, an effect or something a later version reads, makes it not plain.
 */
export function isPlain(psd: Psd): boolean {
  const passes = <T extends object>(of: T, rules: Record<string, Rule<T>>) =>
    Object.entries(of).every(
      ([key, value]) =>
        value === undefined || (Object.hasOwn(rules, key) && rules[key]?.(value, of, psd)),
    );
  return (
    passes(psd, PLAIN_PSD) &&
    !!psd.children?.length &&
    psd.children.every(
      (l) =>
        passes(l, PLAIN_LAYER) &&
        // A layer with a size but no pixels could not be decoded.
        (!!l.imageData || l.right === l.left || l.bottom === l.top),
    )
  );
}

/** Image resources that `ag-psd` always writes: the layers' link groups, and whether they're on. */
const OUR_RESOURCES = [1026, 1072];

/** The lock of a layer as the file has it: nothing, or "Lock all". */
const OUR_LOCKS = [0, 0x80000000];

/**
 * The same question asked of the file's own structure, because `ag-psd` drops some parts without a
 * word: extra channels, colour data, image resources it can't read, the large-file version.
 */
export function hasOnlyOurParts(view: DataView): boolean {
  let at = 0;
  const skip = (n: number) => {
    at += n;
    return at - n;
  };
  const u8 = () => view.getUint8(skip(1));
  const u16 = () => view.getUint16(skip(2));
  const u32 = () => view.getUint32(skip(4));
  const tag = () => String.fromCharCode(u8(), u8(), u8(), u8());
  const even = (n: number) => n + (n % 2);
  try {
    if (tag() !== "8BPS" || u16() !== 1) return false;
    skip(6);
    const channels = u16();
    skip(8);
    if (u16() !== 8 || u16() !== 3 || u32() !== 0) return false;

    const resourcesEnd = u32() + at;
    while (at < resourcesEnd) {
      // An empty name is two zero bytes.
      if (tag() !== "8BIM" || !OUR_RESOURCES.includes(u16()) || u16() !== 0) return false;
      skip(even(u32()));
    }
    if (at !== resourcesEnd) return false;

    const partsEnd = u32() + at;
    const layersEnd = u32() + at;
    const count = view.getInt16(skip(2));
    // A negative count says the fourth channel is transparency; otherwise it is a saved selection.
    if (count === 0 || channels !== (count < 0 ? 4 : 3)) return false;
    let pixels = 0;
    for (let i = 0; i < Math.abs(count); i++) {
      skip(16);
      const ids: number[] = [];
      for (let n = u16(); n > 0; n--) {
        ids.push(view.getInt16(skip(2)));
        pixels += u32();
      }
      ids.sort((a, b) => a - b);
      if (!["0,1,2", "-1,0,1,2"].includes(ids.join())) return false;
      if (tag() !== "8BIM") return false;
      skip(5); // blend mode, opacity
      if (u8() !== 0) return false; // clipping
      if ((u8() & ~0x0a) !== 0) return false; // flags other than "hidden" and "Photoshop 5"
      skip(1);
      const layerEnd = u32() + at;
      if (u32() !== 0 || u32() !== 0) return false; // mask, blending ranges
      skip(4 * Math.ceil((view.getUint8(at) + 1) / 4)); // the short name
      while (at < layerEnd) {
        if (tag() !== "8BIM") return false;
        const part = tag();
        if (part === "lspf") {
          if (u32() !== 4 || !OUR_LOCKS.includes(u32())) return false;
        } else if (part === "luni") {
          skip(even(u32())); // the name in Unicode
        } else return false;
      }
      if (at !== layerEnd) return false;
    }
    // Up to 3 bytes fill the layers up to a multiple of 4; then an empty global mask and no more.
    const left = layersEnd - (at + pixels);
    if (left < 0 || left > 3) return false;
    at = layersEnd;
    return u32() === 0 && at === partsEnd;
  } catch {
    return false; // It ends too early.
  }
}
