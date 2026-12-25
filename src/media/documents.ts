// Word files, spreadsheets and Markdown as a page of HTML. The page comes from a file anyone may have
// written, so it is shown in a frame that runs no scripts, and `sealed` also takes out its links and
// keeps it from loading anything.
import { t } from "@/i18n";
import type { DocumentKind } from "./kinds";

/** Rows and columns shown of a sheet. */
const ROWS = 1000;
const COLUMNS = 100;

const POLICY = "default-src 'none'; style-src 'unsafe-inline'; img-src data:; font-src data:";
const LOOK = `
  body { margin: 0; padding: 1.25rem; background: #fff; color: #1f2328; font: 14px/1.55 system-ui, sans-serif; overflow-wrap: anywhere; }
  img { max-width: 100%; }
  pre, code { font-family: ui-monospace, monospace; font-size: 0.92em; background: #f3f4f6; border-radius: 4px; }
  code { padding: 0.1em 0.3em; } pre { padding: 0.75rem; overflow: auto; } pre code { padding: 0; }
  blockquote { margin-inline: 0; padding-inline-start: 1rem; border-inline-start: 3px solid #d0d7de; color: #59636e; }
  table { border-collapse: collapse; } td, th { border: 1px solid #d0d7de; padding: 0.25rem 0.6rem; text-align: start; }
  a { color: #0969da; }`;

/** The page with nothing in it that leads or loads from elsewhere. */
export function sealed(body: string, styles = ""): string {
  const page = new DOMParser().parseFromString(body, "text/html");
  // A template keeps what is in it out of every search here, and an animation can put a link back.
  for (const el of page.querySelectorAll("script, iframe, frame, object, embed, link, meta, base, form, template, animate, animateMotion, animateTransform, set")) el.remove();
  for (const el of page.querySelectorAll("*"))
    for (const { name } of [...el.attributes]) if (/^on/i.test(name) || ["href", "xlink:href", "srcset", "action"].includes(name)) el.removeAttribute(name);
  for (const img of page.querySelectorAll("img")) if (!img.src.startsWith("data:")) img.replaceWith(img.alt);
  const css = styles.replace(/<\//g, "<\\/");
  return `<!doctype html><meta charset="utf-8"><meta http-equiv="Content-Security-Policy" content="${POLICY}"><style>${LOOK}</style><style>${css}</style>${page.body.innerHTML}`;
}

const escape = (s: string) => s.replace(/[&<>"]/g, (c) => `&#${c.charCodeAt(0)};`);

async function markdown(data: Uint8Array) {
  const { default: MarkdownIt } = await import("markdown-it");
  return sealed(new MarkdownIt({ html: true, linkify: false }).render(new TextDecoder().decode(data)));
}

async function word(data: Uint8Array) {
  const { renderAsync } = await import("docx-preview");
  const body = document.createElement("div");
  const styles = document.createElement("div");
  await renderAsync(new Blob([data as BlobPart]), body, styles, { useBase64URL: true, renderAltChunks: false, inWrapper: false, ignoreWidth: true, ignoreHeight: true });
  return sealed(body.innerHTML, [...styles.querySelectorAll("style")].map((s) => s.textContent ?? "").join("\n"));
}

async function sheet(data: Uint8Array) {
  const { default: readSheets } = await import("read-excel-file/browser");
  const sheets = await readSheets(new Blob([data as BlobPart]));
  const cell = (v: unknown) => `<td>${v === null || v === undefined ? "" : escape(v instanceof Date ? v.toLocaleString() : String(v))}</td>`;
  return sealed(
    sheets
      .map(({ sheet, data: rows }) => {
        const more = rows.length > ROWS ? `<p>${escape(t("media.moreRows", { n: rows.length - ROWS }, rows.length - ROWS))}</p>` : "";
        return `<h3>${escape(sheet)}</h3><table>${rows.slice(0, ROWS).map((r) => `<tr>${r.slice(0, COLUMNS).map(cell).join("")}</tr>`).join("")}</table>${more}`;
      })
      .join(""),
  );
}

export const renderDocument = (kind: DocumentKind, data: Uint8Array): Promise<string> => ({ markdown, word, sheet })[kind](data);
