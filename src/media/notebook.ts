// A Jupyter notebook (.ipynb, format 4) as HTML: its cells in order, code in colour, and what the
// cells gave when they last ran. Nothing runs here. The HTML still has to be sealed (documents.ts).
import { codeBlock, escape } from "./code";
import { markdownPage } from "./markdown";

/** Text comes as one string or as its lines. */
type Text = string | string[];
type Bundle = Record<string, unknown>;
interface Output {
  output_type: string;
  name?: string;
  text?: Text;
  data?: Bundle;
  ename?: string;
  evalue?: string;
  traceback?: string[];
}
interface Cell {
  cell_type: string;
  source?: Text;
  execution_count?: number | null;
  outputs?: Output[];
  attachments?: Record<string, Bundle>;
}
interface Notebook {
  cells: Cell[];
  metadata?: { language_info?: { name?: string }; kernelspec?: { language?: string } };
}

const PICTURES = ["image/png", "image/jpeg", "image/gif", "image/webp"];
const joined = (text: unknown): string => (Array.isArray(text) ? text.join("") : typeof text === "string" ? text : "");
/** Without the colour codes meant for a terminal. */
const plain = (text: string) => text.replace(/\x1b\[[0-9;?]*[A-Za-z]/g, "");
const pre = (text: string, kind = "") => `<pre${kind && ` class="${kind}"`}>${escape(plain(text))}</pre>`;

function picture(data: Bundle): string | null {
  const type = PICTURES.find((p) => data[p]);
  if (type) return `data:${type};base64,${joined(data[type]).replace(/\s/g, "")}`;
  // As a picture, an SVG cannot reach into the page.
  const svg = joined(data["image/svg+xml"]);
  return svg ? `data:image/svg+xml,${encodeURIComponent(svg)}` : null;
}

/** The richest form of a result that can be shown without running anything. */
async function result(data: Bundle, closed: (html: string) => string): Promise<string> {
  const html = closed(joined(data["text/html"]));
  if (html) return html;
  const image = picture(data);
  if (image) return `<img src="${escape(image)}" alt="${escape(joined(data["text/plain"]))}">`;
  const markdown = joined(data["text/markdown"]);
  if (markdown) return closed(await markdownPage(markdown));
  if (data["application/json"] !== undefined) return codeBlock(JSON.stringify(data["application/json"], null, 2), "json");
  return pre(joined(data["text/plain"]) || joined(data["text/latex"]));
}

async function output(out: Output, closed: (html: string) => string): Promise<string> {
  if (out.output_type === "stream") return pre(joined(out.text), out.name === "stderr" ? "problem" : "");
  if (out.output_type === "error") return pre(out.traceback?.join("\n") || `${out.ename ?? ""}: ${out.evalue ?? ""}`, "problem");
  return result(out.data ?? {}, closed);
}

/** `closed` gives HTML back with every tag closed, and "" when there is nothing in it to see. */
export async function notebookPage(json: string, closed: (html: string) => string): Promise<string> {
  const { cells, metadata } = JSON.parse(json) as Notebook;
  if (!Array.isArray(cells)) throw new Error("not a notebook of format 4");
  const language = metadata?.language_info?.name ?? metadata?.kernelspec?.language ?? "python";
  const page: string[] = [];
  for (const cell of cells) {
    const source = joined(cell.source);
    if (cell.cell_type === "markdown") {
      const pictures = new Map(Object.entries(cell.attachments ?? {}).map(([name, data]) => [name, picture(data) ?? ""] as const));
      page.push(`<div class="cell"><div>${closed(await markdownPage(source, pictures))}</div></div>`);
    } else if (cell.cell_type === "code") {
      // A first line such as %%bash hands the cell to another language.
      const other = /^%%(bash|sh|html|javascript|js|sql|ruby|perl|latex|svg|R|julia)\b/.exec(source)?.[1];
      const outputs = await Promise.all((cell.outputs ?? []).map((o) => output(o, closed)));
      const count = `<div class="count">[${cell.execution_count ?? " "}]</div>`;
      page.push(`<div class="cell">${count}${await codeBlock(source, other ?? language)}${outputs.map((o) => `<div class="out">${o}</div>`).join("")}</div>`);
    } else {
      page.push(`<div class="cell"><div>${pre(source)}</div></div>`);
    }
  }
  return page.join("");
}
