// Markdown as HTML, its code blocks in colour. The HTML still has to be sealed (documents.ts).
import { codeBlock } from "./code";

/** `pictures`: those a notebook's cell has with it, by name, as data addresses. */
export async function markdownPage(text: string, pictures = new Map<string, string>()): Promise<string> {
  const { default: MarkdownIt } = await import("markdown-it");
  const md = new MarkdownIt({ html: true, linkify: false });
  const tokens = md.parse(text, {});
  const blocks = new Map<unknown, string>();
  for (const token of tokens) {
    if (token.type === "fence" || token.type === "code_block") {
      // "js", "rust,ignore", "{.python}", "ts title=x": the first word is the language.
      blocks.set(token, await codeBlock(token.content, /[\w+#-]+/.exec(token.info)?.[0]));
    }
    for (const part of token.children ?? []) {
      const src = part.type === "image" ? String(part.attrGet("src") ?? "") : "";
      const own = src.startsWith("attachment:") && pictures.get(decodeURIComponent(src.slice("attachment:".length)));
      if (own) part.attrSet("src", own);
    }
  }
  md.renderer.rules.fence = md.renderer.rules.code_block = (all, i) => blocks.get(all[i]) ?? "";
  return md.renderer.render(tokens, md.options, {});
}
