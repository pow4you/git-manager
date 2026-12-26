// Word files, spreadsheets, Markdown and notebooks as a page of HTML. The page comes from a file anyone may have
// written, so it is shown in a frame that runs no scripts, and `sealed` also takes out its links and
// keeps it from loading anything.
import { t } from "@/i18n";
import { escape } from "./code";
import type { DocumentKind } from "./kinds";
import { markdownPage } from "./markdown";
import { notebookPage } from "./notebook";

/** Rows and columns shown of a sheet. */
const ROWS = 1000;
const COLUMNS = 100;

const POLICY = "default-src 'none'; style-src 'unsafe-inline'; img-src data:; font-src data:";
/** White like paper, unless `painted` says otherwise. */
const LOOK = `
  :root { --bg: #fff; --bg-subtle: #f3f4f6; --text: #1f2328; --text-muted: #59636e; --border: #d0d7de; --accent: #0969da; --danger: #cf222e; }
  body { margin: 0; padding: 1.25rem; background: var(--bg); color: var(--text); font: 14px/1.55 system-ui, sans-serif; overflow-wrap: anywhere; }
  img { max-width: 100%; }
  pre, code { font-family: ui-monospace, monospace; font-size: 0.92em; background: var(--bg-subtle); border-radius: 4px; }
  code { padding: 0.1em 0.3em; } pre { padding: 0.75rem; overflow: auto; } pre code { padding: 0; }
  blockquote { margin-inline: 0; padding-inline-start: 1rem; border-inline-start: 3px solid var(--border); color: var(--text-muted); }
  table { border-collapse: collapse; } td, th { border: 1px solid var(--border); padding: 0.25rem 0.6rem; text-align: start; }
  a { color: var(--accent); }
  .code { margin: 1em 0; background: var(--bg-subtle); border-radius: 4px; }
  .code pre { margin: 0; } .code span { color: var(--light); } .dark .code span { color: var(--dark); }
  .code figcaption { padding: 0 0.75rem 0.4rem; color: var(--text-muted); font-size: 0.8em; text-align: end; }
  .cell { display: grid; grid-template-columns: 3.5rem minmax(0, 1fr); margin-block: 1rem; }
  .cell > * { grid-column: 2; min-width: 0; } .cell > .count { grid-column: 1; grid-row: 1; padding-top: 0.75rem; color: var(--text-muted); font: 0.8em ui-monospace, monospace; }
  .cell > div > :first-child { margin-top: 0; } .cell > div > :last-child { margin-bottom: 0; }
  .cell .code { margin: 0; } .out { padding: 0.5rem 0.75rem; overflow: auto; } .out pre { margin: 0; padding: 0; background: none; }
  .out .problem { padding: 0.5rem; background: color-mix(in srgb, var(--danger) 14%, var(--bg)); }
  .out img { background: #fff; }`;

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

/** The colours of the app a page takes on. */
const COLOURS = ["--bg", "--bg-subtle", "--text", "--text-muted", "--border", "--accent", "--danger"];

/** The app's colours as they are now, for `painted`. */
export function appColours(): string {
  const root = document.documentElement;
  const css = getComputedStyle(root);
  const dark = root.dataset.theme === "dark";
  return `<html class="${dark ? "dark" : ""}"><style>:root:root { color-scheme: ${dark ? "dark" : "light"}; ${COLOURS.map((c) => `${c}: ${css.getPropertyValue(c)};`).join(" ")} }</style>`;
}

/** A sealed page in the app's colours. Word files bring their own, made for white paper. */
export const painted = (kind: DocumentKind, page: string, colours: string): string =>
  kind === "word" ? page : page.replace("<!doctype html>", (start) => start + colours);

/** HTML with every tag closed, so that one part of a page cannot take in the next; "" when it shows
 * nothing without its scripts. */
function closed(html: string): string {
  const { body } = new DOMParser().parseFromString(html, "text/html");
  for (const el of body.querySelectorAll("script, noscript")) el.remove();
  const bare = body.cloneNode(true) as HTMLElement;
  for (const el of bare.querySelectorAll("style")) el.remove();
  return bare.textContent?.trim() || bare.querySelector("img, svg, table, hr") ? body.innerHTML : "";
}

const text = (data: Uint8Array) => new TextDecoder().decode(data);
const markdown = async (data: Uint8Array) => sealed(await markdownPage(text(data)));
const notebook = async (data: Uint8Array) => sealed(await notebookPage(text(data), closed));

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

export const renderDocument = (kind: DocumentKind, data: Uint8Array): Promise<string> => ({ markdown, notebook, word, sheet })[kind](data);
