//! Which file an imported name comes from. A name a file imports from one place is not the
//! definition of the same name somewhere else, so this tells apart what matching names cannot.
//!
//! Imports are read from the syntax tree (JavaScript and TypeScript, Vue scripts, Python, Rust).
//! They are followed to files by path alone, without asking what a package or a bundler alias
//! stands for: a relative path has to lead to the file or to a folder around it (which may pass the
//! name on), any other one has to end in the file's name or one of its folders. Where nothing is
//! known, nothing is ruled out.

use tree_sitter::Node;

use super::reading::dir_of;
use super::symbols;

/// Names imported from one place.
#[derive(Debug, Clone, PartialEq)]
pub struct Import {
    /// The names, both the original and the new one of a renamed import.
    pub names: Vec<String>,
    /// The place as written, `/` between its parts: `./search`, `click/core`, `crate/core/git`.
    pub from: String,
    /// It hands what it gets on to whoever imports this file (`export … from`).
    pub passes_on: bool,
}

/// The path without its extension.
fn bare(path: &str) -> &str {
    let name = path.rfind('/').map_or(0, |i| i + 1);
    match path[name..].rfind('.') {
        Some(dot) if dot > 0 => &path[..name + dot],
        _ => path,
    }
}

/// Parts of a place that name no file or folder.
fn says_nothing(part: &str) -> bool {
    matches!(part, "" | "." | ".." | "@" | "~" | "#" | "crate" | "self" | "super" | "index" | "mod" | "__init__" | "src")
}

impl Import {
    /// Whether this import of the file `user` gets what `def` defines (see [`allow`]).
    fn ends_at(&self, files: &[&str], imports: &[Vec<Import>], user: usize, def: usize, steps: usize) -> bool {
        if self.leads_to(files[user], files[def]) {
            return true;
        }
        let file = |f: usize| symbols::stem(files[f]) == symbols::stem(&self.from) && self.leads_to(files[user], files[f]);
        let through: Vec<usize> = (0..files.len()).filter(|&f| f != user && file(f)).collect();
        if through.is_empty() {
            // Without an extension it may be a script that passes the name on.
            let script = matches!(symbols::family(files[user]), Some("javascript"));
            return script && self.own_code() && (self.from.ends_with('.') || bare(&self.from) == self.from);
        }
        steps > 0
            && through.iter().any(|&f| {
                imports[f].iter().any(|i| i.passes_on && i.ends_at(files, imports, f, def, steps - 1))
            })
    }

    /// Whether it is written as a path in this project rather than as a package.
    fn own_code(&self) -> bool {
        ["./", "../", "@/", "~/", "#"].iter().any(|p| self.from.starts_with(p)) || matches!(self.from.as_str(), "." | "..")
    }

    /// Whether this import, in the file `user`, can lead to the file `def`.
    fn leads_to(&self, user: &str, def: &str) -> bool {
        if self.from.starts_with("./") || self.from.starts_with("../") || self.from == "." || self.from == ".." {
            let mut at: Vec<&str> = dir_of(user).split('/').filter(|p| !p.is_empty()).collect();
            for part in self.from.split('/') {
                match part {
                    "" | "." | "index" => {}
                    ".." => {
                        if at.pop().is_none() {
                            return true;
                        }
                    }
                    p => at.push(p),
                }
            }
            let target = at.join("/");
            return target.is_empty()
                || def == target
                || bare(def) == target
                || bare(def) == bare(&target)
                || def.starts_with(&format!("{target}/"));
        }
        let Some(last) = self.from.split('/').rfind(|p| !says_nothing(p)) else {
            return true;
        };
        let same = |part: &str| part == last || part.replace('-', "_") == last || part == bare(last);
        dir_of(def).split('/').any(same) || same(symbols::stem(def))
    }
}

/// Whether some import statements of the file `user` import from the file `def` itself.
pub fn any_from(user: &str, statements: &str, def: &str) -> bool {
    // A Vue file's imports are in its script.
    let file = if user.ends_with(".vue") { "x.ts" } else { user };
    symbols::imports(file, statements)
        .iter()
        .any(|i| known_as(&i.from) == known_as(def) && i.leads_to(user, def))
}

/// The name a file is imported by: its own, or its folder's for `mod.rs`, `index.ts` and the like.
fn known_as(path: &str) -> &str {
    let own = symbols::stem(path);
    if says_nothing(own) { symbols::stem(dir_of(path)) } else { own }
}

/// How many files may pass a name on.
const STEPS: usize = 3;

/// Whether the name `name` in the changed file `user` can be the one the changed file `def`
/// defines: always when it is not imported. `files` are the paths of the changed files and
/// `imports` what each of them imports. A changed file that passes names on (`export … from`) is
/// followed; one that is not among the changes may pass on anything.
pub fn allow(files: &[&str], imports: &[Vec<Import>], user: usize, def: usize, name: &str) -> bool {
    let mine: Vec<&Import> = imports[user].iter().filter(|i| i.names.iter().any(|n| n == name)).collect();
    mine.is_empty() || user == def || mine.iter().any(|i| i.ends_at(files, imports, user, def, STEPS))
}

/// Every name in a part of the tree.
fn names_in(node: Node, src: &[u8], out: &mut Vec<String>) {
    if node.child_count() == 0 {
        if node.kind().contains("identifier")
            && let Ok(name) = node.utf8_text(src)
        {
            out.push(name.to_string());
        }
        return;
    }
    let mut cursor = node.walk();
    for child in node.children(&mut cursor) {
        names_in(child, src, out);
    }
}

/// The names of a Rust `use`, below the path `at`.
fn rust_use(node: Node, src: &[u8], at: &str, out: &mut Vec<Import>) {
    let text = |n: Node| n.utf8_text(src).unwrap_or_default().split_whitespace().collect::<String>().replace("::", "/");
    let below = |path: Option<Node>| match path {
        Some(p) if at.is_empty() => text(p),
        Some(p) => format!("{at}/{}", text(p)),
        None => at.to_string(),
    };
    let mut cursor = node.walk();
    match node.kind() {
        "scoped_use_list" => {
            let at = below(node.child_by_field_name("path"));
            if let Some(list) = node.child_by_field_name("list") {
                rust_use(list, src, &at, out);
            }
        }
        "use_list" => {
            for child in node.named_children(&mut cursor) {
                rust_use(child, src, at, out);
            }
        }
        "use_as_clause" => {
            let first = out.len();
            if let Some(path) = node.child_by_field_name("path") {
                rust_use(path, src, at, out);
            }
            if let (Some(i), Some(alias)) = (out.get_mut(first), node.child_by_field_name("alias")) {
                i.names.push(text(alias));
            }
        }
        "scoped_identifier" => {
            if let Some(name) = node.child_by_field_name("name") {
                let from = below(node.child_by_field_name("path"));
                out.push(Import { names: vec![text(name)], from, passes_on: false });
            }
        }
        "identifier" => out.push(Import { names: vec![text(node)], from: at.to_string(), passes_on: false }),
        _ => {}
    }
}

/// The imports in a syntax tree.
pub(super) fn of_tree(node: Node, src: &[u8], out: &mut Vec<Import>) {
    let field = |name: &str| node.child_by_field_name(name);
    match node.kind() {
        kind @ ("import_statement" | "export_statement") if field("source").is_some() => {
            let from = field("source").and_then(|s| s.utf8_text(src).ok()).unwrap_or_default();
            let mut names = Vec::new();
            names_in(node, src, &mut names);
            out.push(Import { names, from: from.trim_matches(['"', '\'', '`']).to_string(), passes_on: kind == "export_statement" });
        }
        "import_from_statement" => {
            let Some(module) = field("module_name") else { return };
            let text = module.utf8_text(src).unwrap_or_default();
            // `.core` is `./core`, `..core` is `../core`.
            let rest = text.trim_start_matches('.');
            let up = match text.len() - rest.len() {
                0 => String::new(),
                1 => "./".to_string(),
                dots => "../".repeat(dots - 1),
            };
            let mut names = Vec::new();
            let mut cursor = node.walk();
            for child in node.children_by_field_name("name", &mut cursor) {
                names_in(child, src, &mut names);
            }
            out.push(Import { names, from: format!("{up}{}", rest.replace('.', "/")), passes_on: false });
        }
        "use_declaration" => {
            if let Some(tree) = field("argument") {
                rust_use(tree, src, "", out);
            }
        }
        _ => {
            let mut cursor = node.walk();
            for child in node.named_children(&mut cursor) {
                of_tree(child, src, out);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The names a file imports, each with where from.
    fn found(path: &str, text: &str) -> Vec<(String, String)> {
        let imports = symbols::imports(path, text);
        imports.into_iter().map(|i| (i.names.join(" "), i.from)).collect()
    }

    /// The same, for writing down.
    fn pairs(list: &[(&str, &str)]) -> Vec<(String, String)> {
        list.iter().map(|(a, b)| (a.to_string(), b.to_string())).collect()
    }

    #[test]
    fn imports_are_read_in_each_language() {
        assert_eq!(
            found("a.ts", "import x, { load, save as store } from './data';\nimport type { T } from '@/types';\n"),
            pairs(&[("x load save store", "./data"), ("T", "@/types")])
        );
        assert_eq!(
            found("A.vue", "<template><p /></template>\n<script setup lang=\"ts\">\nimport { load } from './data';\n</script>\n"),
            pairs(&[("load", "./data")])
        );
        assert_eq!(
            found("a.py", "from .core import (Context, echo as say)\nfrom click.utils import echo\n"),
            pairs(&[("Context echo say", "./core"), ("echo", "click/utils")])
        );
        assert_eq!(
            found("a.rs", "use std::path::Path;\nuse crate::core::{git, repo_ctx::{self, RepoCtx as Ctx}};\n"),
            pairs(&[("Path", "std/path"), ("git", "crate/core"), ("RepoCtx Ctx", "crate/core/repo_ctx")])
        );
    }

    #[test]
    fn an_imported_name_only_comes_from_where_it_is_imported() {
        let user = "src/views/list.ts";
        let code = "import { load } from '../data/api';\nimport { save } from '@/data';\nimport { ref } from 'vue';\n";
        // With `extra` among the changes too, importing what `text` says.
        let ok = |name: &str, def: &str, extra: &str, text: &str| {
            let files = [user, def, extra];
            let imports = [symbols::imports(user, code), Vec::new(), symbols::imports(extra, text)];
            allow(&files, &imports, 0, 1, name)
        };
        assert!(ok("load", "src/data/api.ts", "x.ts", "") && ok("load", "src/data/api/index.ts", "x.ts", ""));
        // A folder may pass on what its files define.
        assert!(ok("save", "src/data/files.ts", "x.ts", ""));
        assert!(!ok("ref", "src/refs.ts", "x.ts", ""));
        // `mod.rs` and `index.ts` go by their folder's name.
        assert!(any_from("src/a.rs", "use crate::tags::list;", "src/services/tags/mod.rs"));
        assert!(!any_from("src/a.rs", "use crate::tags::list;", "src/services/mod.rs"));
        // Not imported: nothing is known.
        assert!(ok("other", "src/refs.ts", "x.ts", ""));
        // The file it is imported from passes it on, or does not. Unseen, it may.
        let api = "src/data/api.ts";
        assert!(!ok("load", "src/other/files.ts", api, "export const load = 1;\n"));
        assert!(ok("load", "src/other/files.ts", api, "export * from '../other/files';\n"));
        assert!(ok("load", "src/other/files.ts", "x.ts", ""));
    }
}
