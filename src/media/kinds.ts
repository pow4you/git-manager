// What a file is shown as when lines say little: a picture, a sound, a video, a PDF, or a document.
export type MediaKind = "image" | "audio" | "video" | "pdf" | "document";
export type DocumentKind = "markdown" | "notebook" | "word" | "sheet";

const TYPES: Record<string, [MediaKind, string]> = {
  png: ["image", "image/png"],
  apng: ["image", "image/apng"],
  jpg: ["image", "image/jpeg"],
  jpeg: ["image", "image/jpeg"],
  gif: ["image", "image/gif"],
  webp: ["image", "image/webp"],
  avif: ["image", "image/avif"],
  bmp: ["image", "image/bmp"],
  ico: ["image", "image/x-icon"],
  svg: ["image", "image/svg+xml"],
  mp3: ["audio", "audio/mpeg"],
  wav: ["audio", "audio/wav"],
  ogg: ["audio", "audio/ogg"],
  oga: ["audio", "audio/ogg"],
  opus: ["audio", "audio/ogg"],
  flac: ["audio", "audio/flac"],
  m4a: ["audio", "audio/mp4"],
  aac: ["audio", "audio/aac"],
  aif: ["audio", "audio/aiff"],
  aiff: ["audio", "audio/aiff"],
  mp4: ["video", "video/mp4"],
  m4v: ["video", "video/mp4"],
  mov: ["video", "video/quicktime"],
  webm: ["video", "video/webm"],
  ogv: ["video", "video/ogg"],
  pdf: ["pdf", "application/pdf"],
  md: ["document", "text/markdown"],
  markdown: ["document", "text/markdown"],
  ipynb: ["document", "application/x-ipynb+json"],
  docx: ["document", "application/vnd.openxmlformats-officedocument.wordprocessingml.document"],
  xlsx: ["document", "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet"],
};

const ending = (path: string) => /\.([^./\\]+)$/.exec(path)?.[1].toLowerCase() ?? "";

export const mediaKind = (path: string): MediaKind | null => TYPES[ending(path)]?.[0] ?? null;
export const mimeType = (path: string): string => TYPES[ending(path)]?.[1] ?? "application/octet-stream";
/** Files git also has lines for: those show first, the preview is a button. */
export const hasLines = (path: string): boolean => ["svg", "md", "markdown", "ipynb"].includes(ending(path));

export function documentKind(path: string): DocumentKind {
  const end = ending(path);
  return end === "docx" ? "word" : end === "xlsx" ? "sheet" : end === "ipynb" ? "notebook" : "markdown";
}
