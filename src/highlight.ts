// Syntax highlighting for diff hunks with Shiki. Loaded lazily; only common languages are
// bundled, everything else is shown as plain text.
import type { HighlighterCore, ThemedToken } from "shiki/core";

const LANGS: Record<string, () => Promise<unknown>> = {
  typescript: () => import("shiki/langs/typescript.mjs"),
  tsx: () => import("shiki/langs/tsx.mjs"),
  javascript: () => import("shiki/langs/javascript.mjs"),
  jsx: () => import("shiki/langs/jsx.mjs"),
  vue: () => import("shiki/langs/vue.mjs"),
  json: () => import("shiki/langs/json.mjs"),
  css: () => import("shiki/langs/css.mjs"),
  scss: () => import("shiki/langs/scss.mjs"),
  html: () => import("shiki/langs/html.mjs"),
  markdown: () => import("shiki/langs/markdown.mjs"),
  rust: () => import("shiki/langs/rust.mjs"),
  toml: () => import("shiki/langs/toml.mjs"),
  yaml: () => import("shiki/langs/yaml.mjs"),
  shellscript: () => import("shiki/langs/shellscript.mjs"),
  python: () => import("shiki/langs/python.mjs"),
};

const EXTENSIONS: Record<string, string> = {
  ts: "typescript",
  mts: "typescript",
  cts: "typescript",
  tsx: "tsx",
  js: "javascript",
  mjs: "javascript",
  cjs: "javascript",
  jsx: "jsx",
  vue: "vue",
  json: "json",
  css: "css",
  scss: "scss",
  html: "html",
  htm: "html",
  md: "markdown",
  rs: "rust",
  toml: "toml",
  yml: "yaml",
  yaml: "yaml",
  sh: "shellscript",
  bash: "shellscript",
  py: "python",
};

export function languageFor(path: string): string | null {
  const ext = path.split(".").pop()?.toLowerCase() ?? "";
  return EXTENSIONS[ext] ?? null;
}

let highlighter: Promise<HighlighterCore> | null = null;
const loaded = new Set<string>();

async function getHighlighter(): Promise<HighlighterCore> {
  highlighter ??= (async () => {
    const [{ createHighlighterCore }, { createJavaScriptRegexEngine }] = await Promise.all([
      import("shiki/core"),
      import("shiki/engine/javascript"),
    ]);
    return createHighlighterCore({
      themes: [import("shiki/themes/github-light.mjs"), import("shiki/themes/github-dark.mjs")],
      langs: [],
      engine: createJavaScriptRegexEngine(),
    });
  })();
  return highlighter;
}

export interface Token {
  content: string;
  /** Inline style with the light colour and a `--dark` custom property for the dark theme. */
  style: string;
}

function toToken(t: ThemedToken): Token {
  const s = (t.htmlStyle ?? {}) as Record<string, string>;
  const light = s.color ?? "";
  const dark = s["--shiki-dark"] ?? "";
  return { content: t.content, style: `--light:${light};--dark:${dark}` };
}

/** Where the grammar was after some lines, to go on from there (inside a comment, say). */
export type GrammarState = ReturnType<HighlighterCore["codeToTokens"]>["grammarState"];

/**
 * Tokenize consecutive source lines (one side of a hunk), going on from `after` when lines before
 * them were tokenized already. Returns one token list per line and the state after them, or null
 * when the language is unknown.
 */
export async function tokenize(
  lines: string[],
  lang: string | null,
  after?: GrammarState,
): Promise<{ lines: Token[][]; state: GrammarState } | null> {
  if (!lang || !LANGS[lang] || lines.length === 0) return null;
  const hl = await getHighlighter();
  if (!loaded.has(lang)) {
    const mod = (await LANGS[lang]()) as { default: Parameters<HighlighterCore["loadLanguage"]>[0] };
    await hl.loadLanguage(mod.default);
    loaded.add(lang);
  }
  const result = hl.codeToTokens(lines.map((l) => l.replace(/\r$/, "")).join("\n"), {
    lang,
    themes: { light: "github-light", dark: "github-dark" },
    grammarState: after,
  });
  return { lines: result.tokens.map((line) => line.map(toToken)), state: result.grammarState };
}
