// Syntax highlighting for code and diffs with Shiki. A grammar loads when a file needs it; only
// common languages are there, everything else is shown as plain text.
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
  go: () => import("shiki/langs/go.mjs"),
  java: () => import("shiki/langs/java.mjs"),
  c: () => import("shiki/langs/c.mjs"),
  cpp: () => import("shiki/langs/cpp.mjs"),
  csharp: () => import("shiki/langs/csharp.mjs"),
  kotlin: () => import("shiki/langs/kotlin.mjs"),
  swift: () => import("shiki/langs/swift.mjs"),
  php: () => import("shiki/langs/php.mjs"),
  ruby: () => import("shiki/langs/ruby.mjs"),
  sql: () => import("shiki/langs/sql.mjs"),
  xml: () => import("shiki/langs/xml.mjs"),
  lua: () => import("shiki/langs/lua.mjs"),
  dart: () => import("shiki/langs/dart.mjs"),
  svelte: () => import("shiki/langs/svelte.mjs"),
  astro: () => import("shiki/langs/astro.mjs"),
  less: () => import("shiki/langs/less.mjs"),
  docker: () => import("shiki/langs/docker.mjs"),
  ini: () => import("shiki/langs/ini.mjs"),
  powershell: () => import("shiki/langs/powershell.mjs"),
  graphql: () => import("shiki/langs/graphql.mjs"),
  make: () => import("shiki/langs/make.mjs"),
  jsonc: () => import("shiki/langs/jsonc.mjs"),
  elixir: () => import("shiki/langs/elixir.mjs"),
  hcl: () => import("shiki/langs/hcl.mjs"),
  proto: () => import("shiki/langs/proto.mjs"),
  bat: () => import("shiki/langs/bat.mjs"),
  julia: () => import("shiki/langs/julia.mjs"),
  r: () => import("shiki/langs/r.mjs"),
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
  go: "go",
  java: "java",
  c: "c",
  h: "cpp",
  cc: "cpp",
  cpp: "cpp",
  hpp: "cpp",
  cs: "csharp",
  kt: "kotlin",
  kts: "kotlin",
  swift: "swift",
  php: "php",
  rb: "ruby",
  sql: "sql",
  xml: "xml",
  svg: "xml",
  plist: "xml",
  csproj: "xml",
  lua: "lua",
  dart: "dart",
  svelte: "svelte",
  astro: "astro",
  less: "less",
  dockerfile: "docker",
  ini: "ini",
  cfg: "ini",
  conf: "ini",
  properties: "ini",
  editorconfig: "ini",
  gitconfig: "ini",
  gitmodules: "ini",
  ps1: "powershell",
  psm1: "powershell",
  graphql: "graphql",
  gql: "graphql",
  makefile: "make",
  mk: "make",
  jsonc: "jsonc",
  json5: "jsonc",
  webmanifest: "json",
  ex: "elixir",
  exs: "elixir",
  tf: "hcl",
  hcl: "hcl",
  proto: "proto",
  bat: "bat",
  cmd: "bat",
  zsh: "shellscript",
  bashrc: "shellscript",
  zshrc: "shellscript",
  env: "shellscript",
  markdown: "markdown",
  ipynb: "json",
  jl: "julia",
  r: "r",
};

/** Files known by their whole name. */
const NAMES: Record<string, string> = { "cargo.lock": "toml", "poetry.lock": "toml", "tsconfig.json": "jsonc", gemfile: "ruby", rakefile: "ruby" };

export function languageFor(path: string): string | null {
  const name = path.split("/").pop()?.toLowerCase() ?? "";
  return NAMES[name] ?? EXTENSIONS[name.split(".").pop() ?? ""] ?? null;
}

/** What people write for a language that is neither its name here nor an ending. */
const SPOKEN: Record<string, string> = { "c++": "cpp", "c#": "csharp", shell: "shellscript", golang: "go", python3: "python", ipython: "python", ipython3: "python" };

/** The language someone named, as after the ``` of a code block or in a notebook. */
export function languageNamed(name: string): string | null {
  const said = name.toLowerCase();
  if (Object.keys(LANGS).includes(said)) return said;
  return new Map(Object.entries({ ...EXTENSIONS, ...SPOKEN })).get(said) ?? null;
}

/** What a language is called: "C#" for `csharp`. */
export async function languageLabel(lang: string): Promise<string> {
  // A grammar comes with the ones it needs, itself last.
  const { default: grammars } = (await LANGS[lang]()) as { default: { displayName?: string }[] };
  return grammars[grammars.length - 1]?.displayName ?? lang;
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
      engine: createJavaScriptRegexEngine({ forgiving: true }),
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

/** Files of several languages, one per block (`<script>`, `<template>`, `<style>`). */
const BLOCKS = new Set(["vue", "svelte", "astro"]);
/** Languages whose long comments go over lines that start with "*". */
const STARRED = new Set(["typescript", "tsx", "javascript", "jsx", "java", "c", "cpp", "csharp", "kotlin", "swift", "php", "go", "dart", "css", "scss", "less"]);
const OPENS: Record<string, string> = { script: '<script lang="ts">', template: "<template>", style: "<style>" };

/** The line that opens what a piece from the middle of a file is in, as far as the piece shows it;
 * null when it needs none. Without it, a grammar takes the inside of a `<script>` for text. */
export function openingLine(lines: string[], lang: string): string | null {
  const first = lines.find((l) => l.trim()) ?? "";
  if (STARRED.has(lang) && /^\s*\*(\s|\/|$)/.test(first)) return "/**";
  if (lang === "php") return lines.some((l) => l.includes("<?")) ? null : "<?php";
  if (!BLOCKS.has(lang)) return null;
  for (const line of lines) {
    const tag = /^<(\/?)(script|template|style)\b/.exec(line);
    if (tag) return tag[1] ? OPENS[tag[2]] : null;
  }
  if (lines.some((l) => /^\s*(<\/?[A-Za-z]|<!--|\/?>|[:@#]?[\w.:-]+="|\{\{)/.test(l))) return OPENS.template;
  const css = lines.some((l) => /^\s*[\w-]+\s*:\s*[^={]+;\s*$/.test(l)) && !lines.some((l) => /\b(const|let|import|return|function)\b/.test(l));
  return css ? OPENS.style : OPENS.script;
}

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
  const opening = after ? null : openingLine(lines, lang);
  const source = opening === null ? lines : [opening, ...lines];
  const result = hl.codeToTokens(source.map((l) => l.replace(/\r$/, "")).join("\n"), {
    lang,
    themes: { light: "github-light", dark: "github-dark" },
    grammarState: after,
  });
  return { lines: result.tokens.slice(opening === null ? 0 : 1).map((line) => line.map(toToken)), state: result.grammarState };
}
