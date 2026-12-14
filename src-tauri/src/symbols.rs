//! Named definitions in a source file (functions, methods, classes, Vue components, constants,
//! CSS selectors, JSON keys) with their line ranges, from tree-sitter grammars. Used to say which
//! symbols a diff touches: the enclosing definition of each changed line.

use std::collections::HashSet;

use tree_sitter::{Language, Node, Parser};

/// A definition found in a file: a function, class, selector, key and so on.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Symbol {
    /// `function`, `method`, `class`, `component`, `const`, `type`, `selector`, `key`, ...
    pub kind: &'static str,
    /// Qualified for nested definitions: `Search.render`, `Repo::open`.
    pub name: String,
    /// 1-based, inclusive.
    pub start: u32,
    /// Last line, 1-based, inclusive.
    pub end: u32,
    /// Usable from other files: `export`ed in JS/TS, `pub` in Rust, no leading `_` in Python.
    /// Everything in a Vue component except the component itself is private to it.
    pub public: bool,
}

/// The languages symbols are read from, each with a tree-sitter grammar.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Lang {
    /// `.ts`, `.mts`, `.cts`.
    TypeScript,
    /// `.tsx`.
    Tsx,
    /// `.js`, `.mjs`, `.cjs`, `.jsx`.
    JavaScript,
    /// `.rs`.
    Rust,
    /// `.py`.
    Python,
    /// `.css` (also `<style>` blocks of Vue files).
    Css,
    /// `.json`.
    Json,
}

/// The language of a path by its extension; None for files without symbols.
fn lang_for(path: &str) -> Option<Lang> {
    let ext = path.rsplit('.').next()?.to_ascii_lowercase();
    Some(match ext.as_str() {
        "ts" | "mts" | "cts" => Lang::TypeScript,
        "tsx" => Lang::Tsx,
        "js" | "mjs" | "cjs" | "jsx" => Lang::JavaScript,
        "rs" => Lang::Rust,
        "py" => Lang::Python,
        "css" | "scss" => Lang::Css,
        "json" => Lang::Json,
        _ => return None,
    })
}

/// The tree-sitter grammar of a language.
fn grammar(l: Lang) -> Language {
    match l {
        Lang::TypeScript => tree_sitter_typescript::LANGUAGE_TYPESCRIPT.into(),
        Lang::Tsx => tree_sitter_typescript::LANGUAGE_TSX.into(),
        Lang::JavaScript => tree_sitter_javascript::LANGUAGE.into(),
        Lang::Rust => tree_sitter_rust::LANGUAGE.into(),
        Lang::Python => tree_sitter_python::LANGUAGE.into(),
        Lang::Css => tree_sitter_css::LANGUAGE.into(),
        Lang::Json => tree_sitter_json::LANGUAGE.into(),
    }
}

/// The language a name in this file belongs to, for matching uses to definitions: Vue and
/// TypeScript share JavaScript's names.
pub fn family(path: &str) -> Option<&'static str> {
    if path.to_ascii_lowercase().ends_with(".vue") {
        return Some("js");
    }
    Some(match lang_for(path)? {
        Lang::TypeScript | Lang::Tsx | Lang::JavaScript => "js",
        Lang::Rust => "rust",
        Lang::Python => "python",
        Lang::Css => "css",
        Lang::Json => "json",
    })
}

/// Whether symbols can be found in this file at all.
pub fn supported(path: &str) -> bool {
    path.to_ascii_lowercase().ends_with(".vue") || lang_for(path).is_some()
}

/// The file name without folders and extension: `src/SearchBox.vue` gives `SearchBox`.
pub fn stem(path: &str) -> &str {
    let name = path.rsplit(['/', '\\']).next().unwrap_or(path);
    name.split('.')
        .next()
        .filter(|s| !s.is_empty())
        .unwrap_or(name)
}

/// All definitions in the file, outer ones before the ones nested in them.
pub fn symbols(path: &str, text: &str) -> Vec<Symbol> {
    if path.to_ascii_lowercase().ends_with(".vue") {
        return vue_symbols(path, text);
    }
    match lang_for(path) {
        Some(l) => parse(l, text, 0, true),
        None => Vec::new(),
    }
}

/// The innermost definition containing `line`.
#[cfg(test)]
pub fn enclosing(symbols: &[Symbol], line: u32) -> Option<&Symbol> {
    symbols
        .iter()
        .filter(|s| s.start <= line && line <= s.end)
        .min_by_key(|s| s.end - s.start)
}

/// `standalone` is false for script and style blocks of a Vue component.
fn parse(l: Lang, text: &str, line_offset: u32, standalone: bool) -> Vec<Symbol> {
    let mut parser = Parser::new();
    if parser.set_language(&grammar(l)).is_err() {
        return Vec::new();
    }
    let Some(tree) = parser.parse(text, None) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    walk(
        l,
        tree.root_node(),
        text.as_bytes(),
        None,
        0,
        line_offset,
        &mut out,
    );
    if standalone && matches!(l, Lang::TypeScript | Lang::Tsx | Lang::JavaScript) {
        module_exports(tree.root_node(), text, &mut out);
    }
    out
}

/// Visibility rules that need the whole JS/TS file: `export { a, b as c }` and `export default a`
/// make `a` and `b` public; CommonJS files and plain scripts (no import, export or require) make
/// every definition public.
fn module_exports(root: Node, text: &str, out: &mut [Symbol]) {
    let src = text.as_bytes();
    let mut is_module = text.contains("require(");
    let mut named: HashSet<String> = HashSet::new();
    let mut cursor = root.walk();
    for child in root.children(&mut cursor) {
        match child.kind() {
            "import_statement" => is_module = true,
            "export_statement" => {
                is_module = true;
                collect_exported(child, src, &mut named);
            }
            _ => {}
        }
    }
    let everything = text.contains("module.exports") || text.contains("exports.") || !is_module;
    for s in out.iter_mut() {
        let first = s.name.split('.').next().unwrap_or(&s.name);
        if everything || named.contains(first) {
            s.public = true;
        }
    }
}

/// Collect the names a JS/TS module exports through `export { … }` lists.
fn collect_exported(node: Node, src: &[u8], named: &mut HashSet<String>) {
    let mut cursor = node.walk();
    for child in node.children(&mut cursor) {
        match child.kind() {
            "export_specifier" => {
                if let Some(n) = name_of(child, "name", src) {
                    named.insert(n.to_string());
                }
            }
            // `export default highlight;`
            "identifier" if node.kind() == "export_statement" => {
                if let Ok(n) = child.utf8_text(src) {
                    named.insert(n.to_string());
                }
            }
            "export_clause" => collect_exported(child, src, named),
            _ => {}
        }
    }
}

/// Whether a definition is usable from other files by its own declaration (see [`Symbol::public`]).
fn visible(l: Lang, node: Node, name: &str) -> bool {
    match l {
        Lang::TypeScript | Lang::Tsx | Lang::JavaScript => {
            let mut up = node.parent();
            while let Some(p) = up {
                if p.kind() == "export_statement" {
                    return true;
                }
                up = p.parent();
            }
            false
        }
        Lang::Rust => {
            if matches!(node.kind(), "impl_item" | "macro_definition") {
                return true;
            }
            let mut cursor = node.walk();
            if node
                .children(&mut cursor)
                .any(|c| c.kind() == "visibility_modifier")
            {
                return true;
            }
            // Methods of a trait or a trait impl are as visible as the trait.
            node.parent()
                .filter(|p| p.kind() == "declaration_list")
                .and_then(|p| p.parent())
                .is_some_and(|g| {
                    g.kind() == "trait_item"
                        || (g.kind() == "impl_item" && g.child_by_field_name("trait").is_some())
                })
        }
        Lang::Python => !name.split('.').next().unwrap_or(name).starts_with('_'),
        Lang::Css | Lang::Json => true,
    }
}

/// The text of a node's field, e.g. a declaration's `name`.
fn name_of<'a>(node: Node, field: &str, src: &'a [u8]) -> Option<&'a str> {
    node.child_by_field_name(field)?.utf8_text(src).ok()
}

/// Collapse runs of whitespace to single spaces.
fn collapse(s: &str) -> String {
    s.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Walk the syntax tree and collect definitions, qualifying nested ones by their parent;
/// `off` shifts line numbers for blocks embedded in a larger file (Vue).
fn walk(
    l: Lang,
    node: Node,
    src: &[u8],
    parent: Option<&str>,
    depth: usize,
    off: u32,
    out: &mut Vec<Symbol>,
) {
    let found = definition(l, node, src, parent, depth);
    let next_parent: Option<String> = match &found {
        Some((kind, name)) => {
            out.push(Symbol {
                kind,
                name: name.clone(),
                start: node.start_position().row as u32 + 1 + off,
                end: node.end_position().row as u32 + 1 + off,
                public: visible(l, node, name),
            });
            // Constants and keys do not qualify what is nested in them, except JSON keys.
            if *kind == "const" && l != Lang::Json {
                parent.map(str::to_string)
            } else {
                Some(name.clone())
            }
        }
        None => parent.map(str::to_string),
    };
    let mut cursor = node.walk();
    for child in node.children(&mut cursor) {
        walk(l, child, src, next_parent.as_deref(), depth + 1, off, out);
    }
}

/// `parent<sep>name`, or `name` at the top level.
fn qualify(parent: Option<&str>, sep: &str, name: &str) -> String {
    match parent {
        Some(p) => format!("{p}{sep}{name}"),
        None => name.to_string(),
    }
}

/// Whether a JS/TS declaration sits at the top of the module (possibly inside `export`).
fn top_level(node: Node) -> bool {
    match node.parent() {
        Some(p) if p.kind() == "program" => true,
        Some(p) if p.kind() == "export_statement" => {
            p.parent().is_some_and(|g| g.kind() == "program")
        }
        _ => false,
    }
}

/// The kind and name of the definition a node makes, if it makes one.
fn definition(
    l: Lang,
    node: Node,
    src: &[u8],
    parent: Option<&str>,
    depth: usize,
) -> Option<(&'static str, String)> {
    let k = node.kind();
    match l {
        Lang::TypeScript | Lang::Tsx | Lang::JavaScript => match k {
            "function_declaration" | "generator_function_declaration" => {
                Some(("function", name_of(node, "name", src)?.to_string()))
            }
            "class_declaration" | "abstract_class_declaration" | "class" => {
                Some(("class", name_of(node, "name", src)?.to_string()))
            }
            "method_definition" => {
                Some(("method", qualify(parent, ".", name_of(node, "name", src)?)))
            }
            "interface_declaration" => Some(("interface", name_of(node, "name", src)?.to_string())),
            "type_alias_declaration" => Some(("type", name_of(node, "name", src)?.to_string())),
            "enum_declaration" => Some(("enum", name_of(node, "name", src)?.to_string())),
            "variable_declarator" => {
                let decl = node.parent()?;
                let value = node.child_by_field_name("value").map(|v| v.kind());
                let is_fn = matches!(
                    value,
                    Some("arrow_function" | "function_expression" | "function")
                );
                let name = name_of(node, "name", src)?;
                if is_fn && (top_level(decl) || parent.is_some()) {
                    Some(("function", qualify(parent, ".", name)))
                } else if top_level(decl) {
                    Some(("const", name.to_string()))
                } else {
                    None
                }
            }
            // `methods: { open() {} }` style objects in Vue options components.
            "pair" if parent.is_some() => {
                let value = node.child_by_field_name("value")?.kind();
                if matches!(value, "arrow_function" | "function_expression" | "function") {
                    Some((
                        "method",
                        qualify(
                            parent,
                            ".",
                            name_of(node, "key", src)?.trim_matches(['"', '\'']),
                        ),
                    ))
                } else {
                    None
                }
            }
            _ => None,
        },
        Lang::Rust => match k {
            "function_item" | "function_signature_item" => {
                let name = name_of(node, "name", src)?;
                Some(if parent.is_some() {
                    ("method", qualify(parent, "::", name))
                } else {
                    ("function", name.to_string())
                })
            }
            "impl_item" => {
                let ty = node.child_by_field_name("type")?.utf8_text(src).ok()?;
                Some(("impl", collapse(ty)))
            }
            "struct_item" => Some(("struct", name_of(node, "name", src)?.to_string())),
            "enum_item" => Some(("enum", name_of(node, "name", src)?.to_string())),
            "trait_item" => Some(("trait", name_of(node, "name", src)?.to_string())),
            "mod_item" => Some(("module", name_of(node, "name", src)?.to_string())),
            "type_item" => Some(("type", name_of(node, "name", src)?.to_string())),
            "macro_definition" => Some(("macro", name_of(node, "name", src)?.to_string())),
            "const_item" | "static_item" if parent.is_none() => {
                Some(("const", name_of(node, "name", src)?.to_string()))
            }
            _ => None,
        },
        Lang::Python => match k {
            "function_definition" => {
                let name = name_of(node, "name", src)?;
                Some(if parent.is_some() {
                    ("method", qualify(parent, ".", name))
                } else {
                    ("function", name.to_string())
                })
            }
            "class_definition" => {
                Some(("class", qualify(parent, ".", name_of(node, "name", src)?)))
            }
            _ => None,
        },
        Lang::Css => match k {
            "rule_set" => {
                let sel = node.child(0)?;
                (sel.kind() == "selectors")
                    .then(|| ("selector", collapse(sel.utf8_text(src).unwrap_or(""))))
            }
            "keyframes_statement" => {
                let name = (0..node.child_count())
                    .filter_map(|i| node.child(i))
                    .find(|c| c.kind() == "keyframes_name")?;
                Some(("keyframes", name.utf8_text(src).ok()?.to_string()))
            }
            _ => None,
        },
        Lang::Json => match k {
            // Keys of the top object and one level below: `scripts.build`.
            "pair" if depth <= 6 => {
                let key = node
                    .child_by_field_name("key")?
                    .utf8_text(src)
                    .ok()?
                    .trim_matches('"');
                Some(("key", qualify(parent, ".", key)))
            }
            _ => None,
        },
    }
}

/// One `<script>`, `<style>` or `<template>` block of a Vue single-file component.
struct VueBlock<'a> {
    /// `script`, `style` or `template`.
    tag: &'static str,
    /// The opening tag, for `lang="ts"`.
    head: &'a str,
    /// The text between the tags.
    body: &'a str,
    /// Lines before the body, for symbols found in it.
    off: u32,
    /// The block's first and last line, tags included (1-based).
    start: u32,
    /// Last line, tags included (1-based).
    end: u32,
}

/// Split a Vue single-file component into its `<script>`, `<style>` and `<template>` blocks.
fn vue_blocks(text: &str) -> Vec<VueBlock<'_>> {
    let mut out = Vec::new();
    let mut rest = text;
    let mut consumed = 0usize;
    while let Some(open) = rest.find('<') {
        let tail = &rest[open..];
        let tag = if tail.starts_with("<script") {
            "script"
        } else if tail.starts_with("<style") {
            "style"
        } else if tail.starts_with("<template") {
            "template"
        } else {
            rest = &rest[open + 1..];
            consumed += open + 1;
            continue;
        };
        let Some(head_end) = tail.find('>') else {
            break;
        };
        let body_start = open + head_end + 1;
        let close = format!("</{tag}>");
        // Templates nest <template> tags; the block ends at the last closing tag.
        let found = if tag == "template" {
            rest.rfind(&close)
        } else {
            rest[body_start..].find(&close).map(|i| i + body_start)
        };
        let Some(body_end) = found.filter(|&e| e >= body_start) else {
            break;
        };
        out.push(VueBlock {
            tag,
            head: &tail[..head_end],
            body: &rest[body_start..body_end],
            off: text[..consumed + body_start].matches('\n').count() as u32,
            start: text[..consumed + open].matches('\n').count() as u32 + 1,
            end: text[..consumed + body_end].matches('\n').count() as u32 + 1,
        });
        let skip = body_end + close.len();
        rest = &rest[skip..];
        consumed += skip;
    }
    out
}

/// The language of a Vue `<script>` block from its `lang` attribute.
fn script_lang(head: &str) -> Lang {
    if head.contains("lang=\"tsx\"") {
        Lang::Tsx
    } else if head.contains("lang=\"ts\"") {
        Lang::TypeScript
    } else {
        Lang::JavaScript
    }
}

/// A Vue single-file component: the component spans the file; the script block is parsed as
/// TypeScript or JavaScript and style blocks as CSS, at their line offsets.
fn vue_symbols(path: &str, text: &str) -> Vec<Symbol> {
    let lines = text.lines().count().max(1) as u32;
    let mut out = vec![Symbol {
        kind: "component",
        name: stem(path).to_string(),
        start: 1,
        end: lines,
        public: true,
    }];
    for b in vue_blocks(text) {
        match b.tag {
            "script" => {
                out.extend(parse(script_lang(b.head), b.body, b.off, false).into_iter().map(
                    |mut s| {
                        s.start = s.start.max(1);
                        s.public = false;
                        s
                    },
                ));
            }
            "style" => out.extend(parse(Lang::Css, b.body, b.off, false).into_iter().map(
                |mut s| {
                    s.public = false;
                    s
                },
            )),
            _ => out.push(Symbol {
                kind: "template",
                name: "template".into(),
                start: b.start,
                end: b.end,
                public: false,
            }),
        }
    }
    out
}

// ---------------------------------------------------------------------------------------------
// References

/// Leaf node kinds that name something.
fn is_name_node(kind: &str) -> bool {
    matches!(
        kind,
        "identifier"
            | "property_identifier"
            | "type_identifier"
            | "field_identifier"
            | "shorthand_property_identifier"
            | "shorthand_property_identifier_pattern"
            | "private_property_identifier"
    )
}

/// Collect the identifiers each line refers to (`out` is indexed by row).
fn collect_refs(node: Node, src: &[u8], off: u32, out: &mut [Vec<String>]) {
    if node.child_count() == 0 {
        if is_name_node(node.kind())
            && let Ok(name) = node.utf8_text(src)
            && crate::suggest::is_identifier(name)
        {
            let row = (node.start_position().row as u32 + off) as usize;
            if let Some(line) = out.get_mut(row)
                && !line.iter().any(|n| n == name)
            {
                line.push(name.to_string());
            }
        }
        return;
    }
    let mut cursor = node.walk();
    for child in node.children(&mut cursor) {
        collect_refs(child, src, off, out);
    }
}

/// Add the names each line of `text` refers to into `out`, by row (shifted by `off`).
fn refs_into(l: Lang, text: &str, off: u32, out: &mut [Vec<String>]) {
    // CSS and JSON have no names that code elsewhere refers to.
    if matches!(l, Lang::Css | Lang::Json) {
        return;
    }
    let mut parser = Parser::new();
    if parser.set_language(&grammar(l)).is_err() {
        return;
    }
    if let Some(tree) = parser.parse(text, None) {
        collect_refs(tree.root_node(), text.as_bytes(), off, out);
    }
}

/// The names each line refers to (index 0 is line 1), read by the grammar, so strings,
/// comments and keywords are left out. In a Vue component the template is read as plain text,
/// since it refers to script names in attributes and interpolations. None when there is no
/// grammar for the file.
pub fn references(path: &str, text: &str) -> Option<Vec<Vec<String>>> {
    let n = text.lines().count().max(1);
    let mut out: Vec<Vec<String>> = vec![Vec::new(); n];
    if path.to_ascii_lowercase().ends_with(".vue") {
        for b in vue_blocks(text) {
            match b.tag {
                "script" => refs_into(script_lang(b.head), b.body, b.off, &mut out),
                "template" => {
                    for (i, line) in text.lines().enumerate() {
                        let no = i as u32 + 1;
                        if no > b.start && no < b.end {
                            let mut found = std::collections::BTreeSet::new();
                            crate::suggest::identifiers(line, &mut found);
                            out[i].extend(found);
                        }
                    }
                }
                _ => {}
            }
        }
        return Some(out);
    }
    refs_into(lang_for(path)?, text, 0, &mut out);
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn names(path: &str, text: &str) -> Vec<String> {
        symbols(path, text)
            .into_iter()
            .map(|s| format!("{} {} {}-{}", s.kind, s.name, s.start, s.end))
            .collect()
    }

    #[test]
    fn typescript_functions_classes_and_constants() {
        let src = "import x from 'y';\nexport const LIMIT = 5;\nexport function highlight(s: string) {\n  const local = 1;\n  return s;\n}\nconst open = () => {\n  return 1;\n};\nclass Search {\n  render() {\n    return 2;\n  }\n}\ninterface Hit { a: number }\n";
        assert_eq!(
            names("search.ts", src),
            [
                "const LIMIT 2-2",
                "function highlight 3-6",
                "function open 7-9",
                "class Search 10-14",
                "method Search.render 11-13",
                "interface Hit 15-15"
            ]
        );
        let s = symbols("search.ts", src);
        assert_eq!(enclosing(&s, 4).unwrap().name, "highlight");
        assert_eq!(enclosing(&s, 12).unwrap().name, "Search.render");
        assert!(enclosing(&s, 1).is_none());
    }

    #[test]
    fn rust_python_css_and_json() {
        let rs =
            "struct Repo;\nimpl Repo {\n    fn open() {}\n}\nfn main() {}\nconst MAX: u8 = 1;\n";
        assert_eq!(
            names("lib.rs", rs),
            [
                "struct Repo 1-1",
                "impl Repo 2-4",
                "method Repo::open 3-3",
                "function main 5-5",
                "const MAX 6-6"
            ]
        );
        let py = "class A:\n    def run(self):\n        pass\n\ndef main():\n    pass\n";
        assert_eq!(
            names("a.py", py),
            ["class A 1-3", "method A.run 2-3", "function main 5-6"]
        );
        let css =
            ".footer a,\n.footer b {\n  color: red;\n}\n@keyframes spin { from { opacity: 0; } }\n";
        assert_eq!(names("s.css", css)[0], "selector .footer a, .footer b 1-4");
        assert!(
            names("s.css", css)
                .iter()
                .any(|n| n.starts_with("keyframes spin"))
        );
        let json = "{\n  \"name\": \"x\",\n  \"scripts\": {\n    \"build\": \"vite\"\n  }\n}\n";
        assert_eq!(
            names("package.json", json),
            ["key name 2-2", "key scripts 3-5", "key scripts.build 4-4"]
        );
    }

    #[test]
    fn visibility_outside_the_file() {
        let public = |path: &str, text: &str| -> Vec<String> {
            symbols(path, text)
                .into_iter()
                .filter(|s| s.public)
                .map(|s| format!("{} {}", s.kind, s.name))
                .collect()
        };
        // ES modules share what they export, directly or in a list.
        let ts = "import x from 'y';
export function shown() {}
function hidden() {}
const listed = 1;
const other = 2;
export class Box {
  open() {}
}
export { listed };
";
        assert_eq!(
            public("src/a.ts", ts),
            [
                "function shown",
                "const listed",
                "class Box",
                "method Box.open"
            ]
        );
        let js = "import x from 'y';
function helper() {}
function other() {}
export default helper;
";
        assert_eq!(public("src/a.js", js), ["function helper"]);
        // A module with imports and no exports keeps its helpers; plain scripts and CommonJS
        // share everything.
        let script = "import { rmSync } from 'node:fs';
function load() {}
";
        assert!(public("scripts/shots.mjs", script).is_empty());
        assert_eq!(
            public(
                "a.js",
                "function run() {}
"
            ),
            ["function run"]
        );
        assert_eq!(
            public(
                "a.js",
                "const fs = require('fs');
function run() {}
module.exports = { run };
"
            ),
            ["const fs", "function run"]
        );
        let rs = "pub fn open() {}
fn helper() {}
pub(crate) struct Repo;
impl Repo {
    pub fn name(&self) {}
    fn inner(&self) {}
}
impl Display for Repo {
    fn fmt(&self) {}
}
";
        assert_eq!(
            public("src/a.rs", rs),
            [
                "function open",
                "struct Repo",
                "impl Repo",
                "method Repo::name",
                "impl Repo",
                "method Repo::fmt"
            ]
        );
        let py = "def run():
    pass

def _helper():
    pass
";
        assert_eq!(public("a.py", py), ["function run"]);
        let vue = "<script setup lang=\"ts\">
function pick() {}
</script>
<style>
.row {
  color: red;
}
</style>
";
        assert_eq!(public("src/Box.vue", vue), ["component Box"]);
    }

    #[test]
    fn vue_components_with_script_and_style() {
        let vue = "<script setup lang=\"ts\">\nimport { ref } from \"vue\";\nfunction pick(i: number) {\n  return i;\n}\n</script>\n\n<template>\n  <div><template v-if=\"a\">x</template></div>\n</template>\n\n<style scoped>\n.row {\n  color: red;\n}\n</style>\n";
        let s = symbols("src/SearchBox.vue", vue);
        let n: Vec<String> = s
            .iter()
            .map(|s| format!("{} {} {}-{}", s.kind, s.name, s.start, s.end))
            .collect();
        assert_eq!(n[0], "component SearchBox 1-16");
        assert!(n.contains(&"function pick 3-5".to_string()), "{n:?}");
        assert!(n.contains(&"template template 8-10".to_string()), "{n:?}");
        assert!(n.contains(&"selector .row 13-15".to_string()), "{n:?}");
        assert_eq!(enclosing(&s, 4).unwrap().name, "pick");
        assert_eq!(enclosing(&s, 9).unwrap().kind, "template");
        assert_eq!(enclosing(&s, 7).unwrap().kind, "component");
    }
}
