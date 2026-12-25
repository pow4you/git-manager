// PDF pages as pictures, drawn by pdf.js. Loaded only when a PDF is shown. Its fonts, character maps and
// decoders are served from /pdfjs/ (see vite.config.ts).
import type { PDFDocumentProxy } from "pdfjs-dist";

export type Pdf = PDFDocumentProxy;

let loading: Promise<typeof import("pdfjs-dist")> | null = null;
/** The build for older browsers: the system's web view may be one. */
const library = () =>
  (loading ??= Promise.all([import("pdfjs-dist/legacy/build/pdf.mjs"), import("pdfjs-dist/legacy/build/pdf.worker.min.mjs?url")]).then(([pdfjs, worker]) => {
    pdfjs.GlobalWorkerOptions.workerSrc = worker.default;
    return pdfjs as unknown as typeof import("pdfjs-dist");
  }));

export async function openPdf(data: Uint8Array): Promise<Pdf> {
  const pdfjs = await library();
  // The library keeps the bytes it is given, so it gets a copy.
  return pdfjs.getDocument({
    data: data.slice(),
    cMapUrl: "/pdfjs/cmaps/",
    standardFontDataUrl: "/pdfjs/standard_fonts/",
    wasmUrl: "/pdfjs/wasm/",
    iccUrl: "/pdfjs/iccs/",
    enableXfa: false,
  }).promise;
}

/** How high page `n` is for its width. */
export async function pageShape(pdf: Pdf, n: number): Promise<number> {
  const { width, height } = (await pdf.getPage(n)).getViewport({ scale: 1 });
  return height / width;
}

/** Page `n`, from 1, at a scale or so many pixels wide; null when the document has no such page. */
export async function drawPage(pdf: Pdf, n: number, size: { scale: number } | { width: number }): Promise<HTMLCanvasElement | null> {
  if (n > pdf.numPages) return null;
  const page = await pdf.getPage(n);
  const viewport = page.getViewport({ scale: "scale" in size ? size.scale : size.width / page.getViewport({ scale: 1 }).width });
  const canvas = Object.assign(document.createElement("canvas"), { width: Math.ceil(viewport.width), height: Math.ceil(viewport.height) });
  await page.render({ canvas, viewport }).promise;
  return canvas;
}
