// A block of code in a document's page: in the colours of the diffs (src/highlight.ts), with its
// language noted at the bottom.
import { languageLabel, languageNamed, tokenize } from "@/highlight";

/** Code longer than this, or with a longer line, stays plain: colouring it would hold everything up. */
const MOST = 200_000;
const LONGEST_LINE = 5_000;

export const escape = (s: string) => s.replace(/[&<>"]/g, (c) => `&#${c.charCodeAt(0)};`);

/** `named` is the language as its author wrote it; one without colours here is still noted. */
export async function codeBlock(source: string, named = ""): Promise<string> {
  const lines = source.replace(/\n$/, "").split("\n");
  const lang = languageNamed(named);
  const fits = source.length <= MOST && lines.every((l) => l.length <= LONGEST_LINE);
  // Colours are only for looks: without them the code stays plain.
  const found = lang && fits ? await tokenize(lines, lang).catch(() => null) : null;
  const code = found
    ? found.lines.map((line) => line.map((k) => `<span style="${escape(k.style)}">${escape(k.content)}</span>`).join("")).join("\n")
    : escape(lines.join("\n"));
  const label = lang ? await languageLabel(lang).catch(() => named) : named;
  return `<figure class="code"><pre><code>${code}</code></pre>${label ? `<figcaption>${escape(label)}</figcaption>` : ""}</figure>`;
}
