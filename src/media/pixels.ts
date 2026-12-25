// The pixels two pictures differ in, found by pixelmatch.
import pixelmatch from "pixelmatch";

/** Pictures with more pixels are not compared: it would take long and a lot of memory. */
const MOST = 60_000_000;

export interface PixelDiff {
  /** The changed pixels in pink over a pale copy of the picture. */
  url: string;
  /** How much of the picture changed, 0 to 1. */
  share: number;
}

type Picture = HTMLImageElement | HTMLCanvasElement;
const size = (p: Picture) => (p instanceof HTMLImageElement ? [p.naturalWidth || p.width, p.naturalHeight || p.height] : [p.width, p.height]);

function pixels(p: Picture, width: number, height: number) {
  const canvas = Object.assign(document.createElement("canvas"), { width, height });
  const ctx = canvas.getContext("2d", { willReadFrequently: true })!;
  const [w, h] = size(p);
  ctx.drawImage(p, 0, 0, w, h);
  return ctx.getImageData(0, 0, width, height).data;
}

/** How much of two pictures differs, and with `out` where. Null when they are too large. */
function compare(a: Picture, b: Picture, draw: boolean) {
  const width = Math.max(size(a)[0], size(b)[0]);
  const height = Math.max(size(a)[1], size(b)[1]);
  if (!width || !height || width * height > MOST) return null;
  const out = draw ? new ImageData(width, height) : null;
  const n = pixelmatch(pixels(a, width, height), pixels(b, width, height), out?.data, width, height, {
    threshold: 0.03,
    includeAA: true,
    alpha: 0.25,
    diffColor: [229, 0, 110],
  });
  return { share: n / (width * height), out };
}

export const share = (a: Picture, b: Picture): number => compare(a, b, false)?.share ?? 1;

export async function pixelDiff(a: Picture, b: Picture): Promise<PixelDiff | null> {
  const found = compare(a, b, true);
  if (!found?.out) return null;
  const canvas = Object.assign(document.createElement("canvas"), { width: found.out.width, height: found.out.height });
  canvas.getContext("2d")!.putImageData(found.out, 0, 0);
  const blob = await new Promise<Blob | null>((done) => canvas.toBlob(done));
  return blob && { url: URL.createObjectURL(blob), share: found.share };
}
