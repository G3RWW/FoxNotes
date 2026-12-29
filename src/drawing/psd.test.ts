import { initializeCanvas, type Psd, readPsd, writePsd } from "ag-psd";
import { beforeAll, describe, expect, it } from "vitest";
import type { Layer } from "./layers";
import { hasOnlyOurParts, isPlain, openPsd, psdLayers } from "./psd";

const WIDTH = 5;
const HEIGHT = 3;

const pixels = (width: number, height: number, alpha = 255) => {
  const data = new Uint8ClampedArray(width * height * 4);
  for (let i = 0; i < data.length; i += 4) data.set([i, 7, 200, i ? alpha : 0], i);
  return { width, height, data };
};
const layer = (id: number, more: Partial<Layer> = {}): Layer => ({
  id,
  name: `Layer ${id}`,
  visible: true,
  opacity: 1,
  blend: "normal",
  locked: false,
  base: { ...pixels(WIDTH, HEIGHT, 90), left: 0, top: 0 },
  strokes: [],
  ...more,
});
/** A file as Save writes it. */
const written = (layers: Layer[], alpha = 90, more: Partial<Psd> = {}) =>
  writePsd(
    {
      width: WIDTH,
      height: HEIGHT,
      imageData: pixels(WIDTH, HEIGHT, alpha),
      children: psdLayers(layers, () => undefined),
      ...more,
    },
    { noBackground: true },
  );
/** The same file with one layer changed the way another program would. */
const foreign = (change: object, more: Partial<Psd> = {}) =>
  writePsd({
    width: WIDTH,
    height: HEIGHT,
    imageData: pixels(WIDTH, HEIGHT),
    children: [{ name: "A", imageData: pixels(WIDTH, HEIGHT), ...change }],
    ...more,
  });
const open = (bytes: ArrayBuffer) => openPsd(readPsd, bytes);

beforeAll(() => {
  // Node has no canvas; only the pixels are needed.
  initializeCanvas(
    () => {
      throw new Error("no canvas here");
    },
    (width, height) =>
      ({ width, height, data: new Uint8ClampedArray(width * height * 4) }) as ImageData,
  );
});

describe("drawings as PSD", () => {
  it("opens what it saved, exactly, and calls it plain", () => {
    const layers = [
      layer(1, { name: "Ąžuolas 日", visible: false, opacity: 128 / 255, blend: "soft light" }),
      layer(2, { base: { ...pixels(2, 1, 40), left: 3, top: 2 }, blend: "difference" }),
      layer(3, { base: undefined, name: "An empty layer", locked: true }),
    ];
    let bytes = written(layers);
    for (let i = 0; i < 2; i++) {
      const opened = open(bytes);
      expect(opened).toEqual({ width: WIDTH, height: HEIGHT, layers, plain: true });
      bytes = written(opened.layers);
    }
  });

  it("keeps every opacity, however often it is opened and saved", () => {
    const steps = Array.from({ length: 256 }, (_, i) => i);
    let layers = steps.map((i) => layer(i + 1, { base: undefined, opacity: i / 255 }));
    for (let i = 0; i < 3; i++) layers = open(written(layers)).layers;
    expect(layers.map((l) => l.opacity)).toEqual(steps.map((i) => i / 255));
    // What the slider sets, in whole per cents, is also what it shows after opening.
    const set = Array.from({ length: 101 }, (_, i) => i);
    layers = set.map((i) => layer(i + 1, { base: undefined, opacity: i / 100 }));
    expect(open(written(layers)).layers.map((l) => Math.round(l.opacity * 100))).toEqual(set);
  });

  it("keeps a lock of everything, and calls a lock of a part not plain", () => {
    const locked = open(written([layer(1, { locked: true }), layer(2)]));
    expect(locked.plain).toBe(true);
    expect(locked.layers.map((l) => l.locked)).toEqual([true, false]);

    const none = { transparency: false, composite: false, position: false };
    expect(open(foreign({ protected: none })).plain).toBe(true);
    for (const part of ["transparency", "composite", "position", "artboards"]) {
      for (const all of [false, true]) {
        const bytes = foreign({ protected: { ...none, [part]: true, all } });
        const psd = readPsd(bytes, { useImageData: true, skipCompositeImageData: true });
        expect(isPlain(psd), part).toBe(false);
        expect(hasOnlyOurParts(new DataView(bytes)), part).toBe(false);
        expect(open(bytes).layers[0]?.locked, part).toBe(all);
      }
    }
    // A bit that ag-psd doesn't know.
    const view = new DataView(foreign({ protected: none }));
    const text = String.fromCharCode(...new Uint8Array(view.buffer));
    view.setUint32(text.indexOf("lspf") + 8, 0x10);
    expect(hasOnlyOurParts(view)).toBe(false);
  });

  it("calls it plain whatever the pictures' transparency, also from before drawings opened", () => {
    for (const alpha of [0, 90, 255]) expect(open(written([layer(1)], alpha)).plain).toBe(true);
    const solid = { width: 1, height: 1, data: new Uint8ClampedArray([1, 2, 3, 255]) };
    // Without `noBackground` an opaque bottom layer has no transparency channel.
    const bytes = writePsd({
      width: 1,
      height: 1,
      imageData: solid,
      children: [{ imageData: solid }],
    });
    expect(open(bytes).plain).toBe(true);
  });

  it("finds everything it could not write back", () => {
    expect(open(foreign({})).plain).toBe(true);
    const box = { left: 0, top: 0, right: WIDTH, bottom: HEIGHT };
    const changes: Record<string, [object, Partial<Psd>?]> = {
      group: [{ imageData: undefined, children: [{ name: "B" }] }],
      mask: [{ mask: { ...box, defaultColor: 255, imageData: pixels(WIDTH, HEIGHT) } }],
      effects: [{ effects: { solidFill: [{ enabled: true, color: { r: 1, g: 2, b: 3 } }] } }],
      adjustment: [{ adjustment: { type: "invert" } }],
      clipping: [{ clipping: true }],
      fill: [{ fillOpacity: 0.5 }],
      transparencyLock: [{ transparencyProtected: true }],
      lock: [{ protected: { position: true } }],
      colour: [{ layerColor: "red" }],
      blend: [{ blendMode: "hue" }],
      link: [{ linkGroup: 1 }],
      left: [{ left: -1 }],
      right: [{ left: 1 }],
      guides: [
        {},
        {
          imageResources: {
            gridAndGuidesInformation: { guides: [{ location: 1, direction: "vertical" }] },
          },
        },
      ],
      depth: [{}, { bitsPerChannel: 16 }],
      grey: [{}, { colorMode: 1 }],
      globalMask: [
        {},
        {
          globalLayerMaskInfo: {
            overlayColorSpace: 0,
            colorSpace1: 0,
            colorSpace2: 0,
            colorSpace3: 0,
            colorSpace4: 0,
            opacity: 1,
            kind: 0,
          },
        },
      ],
    };
    for (const [what, [change, more]] of Object.entries(changes)) {
      const opened = open(foreign(change, more));
      expect(opened.plain, what).toBe(false);
      expect(opened.layers.length, what).toBe(1);
    }
  });

  it("treats a part it has never heard of as not plain", () => {
    const read = () =>
      readPsd(written([layer(1)]), { useImageData: true, skipCompositeImageData: true });
    const sky = { something: 1 };
    expect(isPlain(read())).toBe(true);
    expect(isPlain({ ...read(), ...sky })).toBe(false);
    expect(isPlain({ ...read(), toString: 1 } as unknown as Psd)).toBe(false);
    const [child] = read().children ?? [];
    expect(isPlain({ ...read(), children: [{ ...child, ...sky }] })).toBe(false);
    expect(isPlain({ ...read(), children: [{ ...child, imageData: undefined }] })).toBe(false);
    expect(isPlain({ ...read(), children: [] })).toBe(false);
  });

  it("looks at the bytes for what ag-psd leaves out without a word", () => {
    const opaque = pixels(WIDTH, HEIGHT);
    opaque.data.fill(255);
    const ours = new Uint8Array(written([layer(1)], 255, { imageData: opaque }));
    const check = (change?: (view: DataView, bytes: Uint8Array) => void) => {
      const bytes = ours.slice();
      const view = new DataView(bytes.buffer);
      change?.(view, bytes);
      return hasOnlyOurParts(view);
    };
    const text = String.fromCharCode(...ours);
    const luni = text.indexOf("luni");
    const norm = text.indexOf("8BIMnorm");
    expect(check()).toBe(true);
    expect(check((v) => v.setUint16(4, 2))).toBe(false); // the large-file version
    expect(check((v) => v.setUint16(12, 4))).toBe(false); // a saved selection
    expect(check((v) => v.setUint32(26, 1))).toBe(false); // colour data
    expect(check((v) => v.setUint16(38, 1005))).toBe(false); // another image resource
    expect(check((v) => v.setUint16(norm - 6, 3))).toBe(false); // another channel
    expect(check((v) => v.setUint8(norm + 10, 0x18))).toBe(false); // another flag
    expect(check((_, b) => b.set([71, 101, 110, 73], luni))).toBe(false); // "GenI"
    expect(hasOnlyOurParts(new DataView(ours.buffer, 0, 90))).toBe(false);
  });

  it("shows the whole picture when a file has no layers of its own", () => {
    const flat = foreign({ imageData: undefined, children: [{ name: "B" }] });
    const { layers, plain } = open(flat);
    expect(plain).toBe(false);
    expect(layers[0]?.base).toEqual({ ...pixels(WIDTH, HEIGHT), left: 0, top: 0 });
  });

  it("refuses files that are too large or not a PSD", () => {
    const large = written([layer(1)]);
    new DataView(large).setUint32(18, 8193);
    expect(() => open(large)).toThrow("larger than 8192 pixels");
    expect(() => open(new ArrayBuffer(4))).toThrow("not a PSD");
    expect(() => open(new ArrayBuffer(40))).toThrow("not a PSD");
    expect(() => open(written([layer(1)]).slice(0, 60))).toThrow();
  });
});
