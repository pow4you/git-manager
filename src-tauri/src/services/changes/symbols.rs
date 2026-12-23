//! Named definitions in a source file (functions, methods, classes, Vue components, CSS rules,
//! data keys) with their line ranges, and the names each line refers to. Used to say which
//! symbols a diff touches: the enclosing definition of each changed line.
//!
//! A file is read at the best level of detail available for it, like the levels of detail of a
//! model in a game:
//!
//! 1. **Syntax tree and tags query.** The grammar's `tags.scm` (the queries GitHub's code
//!    navigation uses) marks definitions, so their extent and nesting are exact.
//! 2. **Syntax tree only.** Grammars share naming conventions: a declaration node has a `name`
//!    field, a data entry has a `key` and a `value`; failing both, each top-level statement is a
//!    block named by its head (a CSS rule).
//! 3. **Tokens.** No parser for the file yet: Pygments' lexers (compiled to Rust by rubricator,
//!    600 of them) say what each piece of text is. A name after a declaration keyword is a
//!    definition and reaches to its closing bracket, or to the end of its indented body.
//! 4. **Nothing.** No definitions; callers fall back to plain identifiers.
//!
//! Grammars and their queries come from tree-sitter-language-pack. The grammars this crate links
//! are always there; any other is downloaded once, in the background, the first time a file in
//! that language is read, and from then on the file is read at level 1 or 2 (see
//! [`tree_language`]). Nothing here is written for one grammar: the rules rely on conventions all
//! grammars and all of Pygments' lexers share. Vue single-file components are split into their
//! blocks first, as a container of other languages.

use std::collections::{BTreeSet, HashMap, HashSet};
use std::sync::{Arc, LazyLock, Mutex};

use rubricator::{Lexer, Options};
use tree_sitter::{Language, Node, Parser, Query, QueryCursor, StreamingIterator};
use tree_sitter_language_pack as pack;

use crate::services::changes::reading::is_identifier;

/// A definition found in a file: a function, class, CSS rule, key and so on.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Symbol {
    /// `function`, `method`, `class`, `struct`, `component`, `rule`, `key`, ...
    pub kind: &'static str,
    /// Qualified by the definitions around it: `Search.render`, `Repo.open`.
    pub name: String,
    /// 1-based, inclusive.
    pub start: u32,
    /// Last line, 1-based, inclusive.
    pub end: u32,
    /// Usable from other files (see [`visibility`]). Everything in a Vue component except the
    /// component itself is private to it.
    pub public: bool,
    /// Named by an identifier code can refer to; false for CSS rules, data keys, templates and
    /// other blocks named by their text.
    pub code: bool,
}

// ---------------------------------------------------------------------------------------------
// Languages and grammars

/// Languages whose tags query builds on another's, where the pack does not say so with an
/// `; inherits:` line (TypeScript's grammar extends JavaScript's, and so do its queries).
const INHERITS: &[(&str, &str)] = &[("typescript", "javascript"), ("tsx", "javascript")];

/// The language of a path by tree-sitter-language-pack's table of file names and extensions.
fn language(path: &str) -> Option<&'static str> {
    pack::detect_language(path)
}

/// Whether the path is a Vue single-file component.
fn is_vue(path: &str) -> bool {
    path.to_ascii_lowercase().ends_with(".vue")
}

/// The grammars built into the app, so the languages of this project and its tests never wait
/// for a download.
fn bundled(name: &str) -> Option<Language> {
    Some(match name {
        "typescript" => tree_sitter_typescript::LANGUAGE_TYPESCRIPT.into(),
        "tsx" => tree_sitter_typescript::LANGUAGE_TSX.into(),
        "javascript" => tree_sitter_javascript::LANGUAGE.into(),
        "rust" => tree_sitter_rust::LANGUAGE.into(),
        "python" => tree_sitter_python::LANGUAGE.into(),
        "css" => tree_sitter_css::LANGUAGE.into(),
        "json" => tree_sitter_json::LANGUAGE.into(),
        _ => return None,
    })
}

/// What reading files compiles once and keeps: the same for every app and repository, so it is
/// the one thing here that is not passed in.
struct Grammars {
    /// The language pack, which finds downloaded grammars and downloads new ones.
    pack: pack::Pack,
    /// Only the built-in grammars are used and none is downloaded (see [`only_built_in`]).
    built_in: std::sync::atomic::AtomicBool,
    /// Grammars whose download was started in this run.
    asked: Mutex<HashSet<String>>,
    /// Node kinds as static names (see [`intern`]).
    names: Mutex<HashSet<&'static str>>,
    /// Compiled queries by kind and language; None for one without.
    queries: Mutex<HashMap<String, Option<Arc<Query>>>>,
}

static GRAMMARS: LazyLock<Grammars> = LazyLock::new(|| Grammars {
    pack: pack::Pack::new(),
    built_in: Default::default(),
    asked: Mutex::default(),
    names: Mutex::default(),
    queries: Mutex::default(),
});

/// The grammar of a language if it is here now: built in, or downloaded before. A language with
/// a tags query that is not here yet is downloaded in the background, once per run, so the next
/// read of the file gets its syntax tree. Tests only see the built-in grammars.
fn tree_language(name: &str) -> Option<Language> {
    if let Some(l) = bundled(name) {
        return Some(l);
    }
    if cfg!(test) || GRAMMARS.built_in.load(std::sync::atomic::Ordering::Relaxed) {
        return None;
    }
    match GRAMMARS.pack.language_cache_only(name) {
        Ok(l) => Some(l),
        Err(_) => {
            if pack::get_tags_query(name).is_some() {
                fetch_later(name);
            }
            None
        }
    }
}

/// Read with the built-in grammars only from now on and download none, so that a measurement gives
/// the same result on every computer (`--split-eval`).
pub(crate) fn only_built_in() {
    GRAMMARS.built_in.store(true, std::sync::atomic::Ordering::Relaxed);
}

/// Download a grammar in the background, once per run.
fn fetch_later(name: &str) {
    if !GRAMMARS.asked.lock().map(|mut a| a.insert(name.to_string())).unwrap_or(false) {
        return;
    }
    let name = name.to_string();
    std::thread::spawn(move || match GRAMMARS.pack.download(vec![name.clone()]) {
        Ok(_) => log::info!("downloaded the {name} grammar"),
        Err(e) => log::warn!("could not download the {name} grammar: {e}"),
    });
}

/// The language a name in this file belongs to, for matching uses to definitions: a language
/// and the ones built on it (TypeScript on JavaScript, Vue scripts) share names.
pub fn family(path: &str) -> Option<&'static str> {
    if is_vue(path) {
        return Some("javascript");
    }
    match language(path) {
        Some(l) => Some(root_language(l)),
        None => Lexer::for_filename(path).map(Lexer::name),
    }
}

/// The language a language builds on, followed to the end.
fn root_language(mut name: &'static str) -> &'static str {
    while let Some((_, parent)) = INHERITS.iter().find(|(l, _)| *l == name) {
        name = parent;
    }
    name
}

/// Whether the file is code whose definitions other code uses: a language with a tags query, a
/// style sheet, a Vue component, or JSON (whose keys name scripts and dependencies).
pub fn supported(path: &str) -> bool {
    if is_vue(path) {
        return true;
    }
    language(path).is_some_and(|l| {
        pack::get_tags_query(l).is_some() || matches!(l, "css" | "scss" | "less" | "json")
    })
}

/// The file name without folders and extension: `src/SearchBox.vue` gives `SearchBox`.
pub fn stem(path: &str) -> &str {
    let name = path.rsplit(['/', '\\']).next().unwrap_or(path);
    name.split('.')
        .next()
        .filter(|s| !s.is_empty())
        .unwrap_or(name)
}

// ---------------------------------------------------------------------------------------------
// Symbols

/// All definitions in the file, outer ones before the ones nested in them.
pub fn symbols(path: &str, text: &str) -> Vec<Symbol> {
    if is_vue(path) {
        return vue_symbols(path, text);
    }
    let defs = match language(path).and_then(|l| tree_language(l).map(|g| (l, g))) {
        Some((name, grammar)) => tree_defs(name, &grammar, text),
        None => lexer_defs(path, text),
    };
    finish(defs, text, family(path), 0)
}

/// The innermost definition containing `line`.
#[cfg(test)]
pub fn enclosing(symbols: &[Symbol], line: u32) -> Option<&Symbol> {
    symbols
        .iter()
        .filter(|s| s.start <= line && line <= s.end)
        .min_by_key(|s| s.end - s.start)
}

/// A place in a file: 0-based row and column (bytes).
type Pos = (usize, usize);

/// A definition before it is qualified by the ones around it.
#[derive(Debug, Clone)]
struct Def {
    /// See [`Symbol::kind`].
    kind: &'static str,
    /// Its own name.
    name: String,
    /// Where the definition starts.
    start: Pos,
    /// Where it ends (inclusive).
    end: Pos,
    /// Where its name starts, for the words before it on its line.
    at: Pos,
    /// See [`Symbol::code`].
    code: bool,
}

/// Collapse runs of whitespace to single spaces.
fn collapse(s: &str) -> String {
    s.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// A node's start and end.
fn span(node: Node) -> (Pos, Pos) {
    let (s, e) = (node.start_position(), node.end_position());
    ((s.row, s.column), (e.row, e.column))
}

/// A name kept for the whole run: node kinds are few per grammar, and symbols carry their kind
/// as a static name.
fn intern(s: &str) -> &'static str {
    let Ok(mut names) = GRAMMARS.names.lock() else {
        return "definition";
    };
    if let Some(n) = names.get(s) {
        return n;
    }
    let n: &'static str = Box::leak(s.to_string().into_boxed_str());
    names.insert(n);
    n
}

/// A node kind without the suffix grammars give declarations: `function_item` → `function`,
/// `class_declaration` → `class`, `rule_set` → `rule`.
fn kind_stem(kind: &str) -> &'static str {
    intern(stem_of(kind))
}

/// See [`kind_stem`].
fn stem_of(kind: &str) -> &str {
    for suffix in [
        "_definition",
        "_declaration",
        "_declarator",
        "_item",
        "_statement",
        "_specifier",
        "_signature",
        "_set",
    ] {
        if let Some(s) = kind.strip_suffix(suffix) {
            return s;
        }
    }
    kind
}

/// A tags query's kind (`@definition.class` gives `class`) as a static name.
fn tags_kind(kind: &str) -> &'static str {
    match kind {
        "function" => "function",
        "method" => "method",
        "class" => "class",
        "interface" => "interface",
        "module" => "module",
        "macro" => "macro",
        "constant" => "const",
        "type" => "type",
        "enum" => "enum",
        "struct" => "struct",
        "trait" => "trait",
        "field" => "field",
        "property" => "property",
        "variable" => "variable",
        _ => "definition",
    }
}

/// The text of a query or tree node as one short line, if it is one.
fn short_text(node: Node, src: &[u8]) -> Option<String> {
    let t = collapse(node.utf8_text(src).ok()?);
    let t = t.trim_matches(['"', '\'', '`']).to_string();
    (!t.is_empty() && t.len() <= 200).then_some(t)
}

/// Parse a text with a grammar.
fn parse_tree(grammar: &Language, text: &str) -> Option<tree_sitter::Tree> {
    let mut parser = Parser::new();
    parser.set_language(grammar).ok()?;
    parser.parse(text, None)
}

/// Definitions from a syntax tree: by the tags query where the language has one, otherwise by
/// the conventions grammars share.
fn tree_defs(name: &str, grammar: &Language, text: &str) -> Vec<Def> {
    let Some(tree) = parse_tree(grammar, text) else {
        return Vec::new();
    };
    let (root, src) = (tree.root_node(), text.as_bytes());
    match tags_query(name, grammar) {
        Some(q) => {
            let mut defs = tagged_defs(&q, root, src);
            // Tags queries leave out constants and variables; take the declarations outside
            // everything they found (`export const LIMIT = 5`, `const MAX: u8 = 1`).
            let tagged: Vec<(Pos, Pos)> = defs.iter().map(|d| (d.start, d.end)).collect();
            let mut more = Vec::new();
            outer_declarations(root, src, &tagged, &mut more);
            defs.extend(more);
            defs
        }
        None => named_defs(root, src),
    }
}

/// The declaration a node makes by the conventions grammars share: a declaration kind with a
/// `name` field. Imports and exports name what is defined elsewhere.
fn declared(node: Node, src: &[u8]) -> Option<Def> {
    let kind = node.kind();
    if !node.is_named() || !declares(kind) || kind.contains("import") || kind.contains("export") {
        return None;
    }
    let n = node.child_by_field_name("name")?;
    let name = short_text(n, src)?;
    let (start, end) = span(node);
    Some(Def {
        kind: kind_stem(kind),
        name,
        start,
        end,
        at: span(n).0,
        code: true,
    })
}

/// Declarations not inside any of `found` (and not inside each other).
fn outer_declarations(node: Node, src: &[u8], found: &[(Pos, Pos)], out: &mut Vec<Def>) {
    let (start, end) = span(node);
    if found.iter().any(|&(s, e)| s <= start && end <= e) {
        return;
    }
    if let Some(d) = declared(node, src) {
        out.push(d);
        return;
    }
    let mut cursor = node.walk();
    for child in node.children(&mut cursor) {
        outer_declarations(child, src, found, out);
    }
}

/// The tags query of a language with the queries it builds on.
fn tags_query(name: &str, grammar: &Language) -> Option<Arc<Query>> {
    query("tags", pack::get_tags_query, name, grammar)
}

/// A query of a language with the queries it builds on, compiled once per language. `of` gives the
/// language pack's queries of this kind.
fn query(
    kind: &str,
    of: fn(&str) -> Option<&'static str>,
    name: &str,
    grammar: &Language,
) -> Option<Arc<Query>> {
    let cache = &GRAMMARS.queries;
    let key = format!("{kind} {name}");
    if let Some(q) = cache.lock().ok()?.get(&key) {
        return q.clone();
    }
    let own = of(name);
    let compiled = own.and_then(|own| {
        let mut parents: Vec<&str> = Vec::new();
        for line in own.lines() {
            if let Some(list) = line.trim().strip_prefix("; inherits:") {
                parents.extend(list.split(',').map(str::trim).filter(|p| !p.is_empty()));
            }
        }
        parents.extend(INHERITS.iter().filter(|(l, _)| *l == name).map(|(_, p)| *p));
        let mut full = String::new();
        for p in &parents {
            if let Some(q) = of(p) {
                full.push_str(q);
                full.push('\n');
            }
        }
        full.push_str(own);
        Query::new(grammar, &full)
            .or_else(|_| Query::new(grammar, own))
            .ok()
            .map(Arc::new)
    });
    if let Ok(mut c) = cache.lock() {
        c.insert(key, compiled.clone());
    }
    compiled
}

/// Definitions the tags query marks (`@definition.*` with its `@name`), and the scopes it marks
/// as implementations (`impl Repo`), which qualify what is in them.
fn tagged_defs(query: &Query, root: Node, src: &[u8]) -> Vec<Def> {
    let names = query.capture_names();
    let mut cursor = QueryCursor::new();
    let mut matches = cursor.matches(query, root, src);
    let mut out: Vec<Def> = Vec::new();
    let mut seen: HashSet<(usize, usize)> = HashSet::new();
    let mut scopes: Vec<(Def, (usize, usize))> = Vec::new();
    while let Some(m) = matches.next() {
        let (mut def, mut imp, mut name) = (None, None, None);
        for c in m.captures() {
            let cap = names[c.index as usize];
            if cap == "name" {
                name = Some(c.node);
            } else if let Some(k) = cap.strip_prefix("definition.") {
                def = Some((c.node, k));
            } else if cap == "reference.implementation" {
                imp = Some(c.node);
            }
        }
        let Some(name) = name else { continue };
        let Some(label) = short_text(name, src) else {
            continue;
        };
        let at = span(name).0;
        if let Some((node, k)) = def {
            if !seen.insert((node.start_byte(), node.end_byte())) {
                continue;
            }
            let broad = tags_kind(k);
            let stem = kind_stem(node.kind());
            // The node says more than a broad kind: a struct or trait rather than a class or an
            // interface.
            let kind = if matches!(broad, "class" | "interface" | "module")
                && !stem.contains('_')
                && stem != node.kind()
            {
                stem
            } else {
                broad
            };
            let (start, end) = span(node);
            out.push(Def {
                kind,
                name: label,
                start,
                end,
                at,
                code: true,
            });
        } else if let Some(node) = imp {
            let (start, end) = span(node);
            let bytes = (node.start_byte(), node.end_byte());
            scopes.push((Def {
                kind: "impl",
                name: label,
                start,
                end,
                at,
                code: true,
            }, bytes));
        }
    }
    // A class that implements an interface is not a scope of its own.
    for (s, bytes) in scopes {
        if seen.insert(bytes) {
            out.push(s);
        }
    }
    out
}

/// Whether a node kind names a declaration by the conventions grammars share.
fn declares(kind: &str) -> bool {
    matches!(kind, "class" | "function" | "method" | "module")
        || [
            "_definition",
            "_declaration",
            "_declarator",
            "_item",
            "_specifier",
            "_signature",
        ]
        .iter()
        .any(|s| kind.ends_with(s))
}

/// Definitions without a tags query: declarations with a `name` field and data entries with a
/// `key` and a `value` (two levels deep); failing both, the top-level statements as blocks.
fn named_defs(root: Node, src: &[u8]) -> Vec<Def> {
    fn walk(node: Node, src: &[u8], keys: usize, out: &mut Vec<Def>) {
        let mut keys_below = keys;
        if node.is_named() {
            let (start, end) = span(node);
            if let Some(d) = declared(node, src) {
                out.push(d);
            } else if let Some(k) = node.child_by_field_name("key")
                && node.child_by_field_name("value").is_some()
            {
                if keys >= 2 {
                    return;
                }
                if let Some(name) = short_text(k, src) {
                    out.push(Def {
                        kind: "key",
                        name,
                        start,
                        end,
                        at: span(k).0,
                        code: false,
                    });
                    keys_below = keys + 1;
                }
            }
        }
        let mut cursor = node.walk();
        for child in node.children(&mut cursor) {
            walk(child, src, keys_below, out);
        }
    }
    let mut out = Vec::new();
    walk(root, src, 0, &mut out);
    if !out.is_empty() {
        return out;
    }
    let mut cursor = root.walk();
    for node in root.named_children(&mut cursor) {
        if node.kind().contains("comment") {
            continue;
        }
        let Ok(t) = node.utf8_text(src) else { continue };
        // The text before the block, or the first line.
        let head = match t.split_once('{') {
            Some((h, _)) => collapse(h),
            None => collapse(t.lines().next().unwrap_or("")),
        };
        if head.is_empty() || head.len() > 200 {
            continue;
        }
        let (start, end) = span(node);
        out.push(Def {
            kind: kind_stem(node.kind()),
            name: head,
            start,
            end,
            at: start,
            code: false,
        });
    }
    out
}

// ---------------------------------------------------------------------------------------------
// Tokens (Pygments' lexers)

/// A token of a lexer: Pygments' type name (`Name.Function`) and its text, where it starts.
#[derive(Debug, Clone)]
pub(crate) struct Tok {
    /// Pygments' type name.
    pub(crate) kind: &'static str,
    /// The text.
    pub(crate) text: String,
    /// Where it starts: 0-based row and column.
    pub(crate) at: Pos,
}

impl Tok {
    /// A comment (not a preprocessor line) or a doc string.
    pub(crate) fn comment(&self) -> bool {
        (self.kind.starts_with("Comment") && !self.kind.starts_with("Comment.Preproc"))
            || self.kind.starts_with("Literal.String.Doc")
    }

    /// Only whitespace.
    pub(crate) fn blank(&self) -> bool {
        self.text.trim().is_empty()
    }

    /// A name (not a built-in one such as `self` or `print`).
    fn name(&self) -> bool {
        self.kind.starts_with("Name") && !self.kind.starts_with("Name.Builtin")
    }

    /// The rows it covers.
    fn rows(&self) -> std::ops::RangeInclusive<usize> {
        let extra = self.text.trim_end_matches('\n').matches('\n').count();
        self.at.0..=self.at.0 + extra
    }
}

/// The text split into tokens by Pygments' lexer for the file name, if there is one.
fn lex(path: &str, text: &str) -> Option<Vec<Tok>> {
    let lexer = Lexer::for_filename(path)?;
    let options = Options::new().stripnl(false);
    let mut out = Vec::new();
    let (mut row, mut col) = (0usize, 0usize);
    for (token, t) in lexer.tokens_with(text, &options).iter() {
        out.push(Tok {
            kind: token.name(),
            text: t.to_string(),
            at: (row, col),
        });
        match t.rfind('\n') {
            Some(i) => {
                row += t.matches('\n').count();
                col = t.len() - i - 1;
            }
            None => col += t.len(),
        }
    }
    Some(out)
}

/// The whole file's tokens; a Vue component's blocks each by the lexer of their language, at
/// their rows in the file.
pub(crate) fn tokens(path: &str, text: &str) -> Option<Vec<Tok>> {
    if !is_vue(path) {
        return lex(path, text);
    }
    let mut out = Vec::new();
    for b in vue_blocks(text) {
        let file = if b.tag == "template" {
            "x.html".to_string()
        } else {
            block_file(&b)
        };
        let off = b.off as usize;
        for mut t in lex(&file, b.body).unwrap_or_default() {
            t.at.0 += off;
            out.push(t);
        }
    }
    Some(out)
}

/// The kind of definition a declaration keyword makes (`def`, `fn`, `class`, ...).
pub(crate) fn declaration(word: &str) -> Option<&'static str> {
    Some(match word {
        "fn" | "func" | "function" | "def" | "fun" | "sub" | "proc" | "procedure" | "method" => {
            "function"
        }
        "class" => "class",
        "struct" => "struct",
        "enum" => "enum",
        "union" => "union",
        "interface" | "protocol" => "interface",
        "trait" => "trait",
        "type" | "typedef" => "type",
        "module" | "mod" | "namespace" | "package" => "module",
        "object" | "record" => "object",
        "impl" => "impl",
        "const" | "let" | "var" | "val" | "static" => "const",
        _ => return None,
    })
}

/// Whether a word looks like a name a definition could have.
fn nameable(s: &str) -> bool {
    s.chars()
        .next()
        .is_some_and(|c| c.is_alphabetic() || c == '_' || c == '$')
        && s.chars().all(|c| c.is_alphanumeric() || c == '_' || c == '$')
}

/// The index of the token before the parenthesised group that closes at `close`, when that group
/// starts on the same row and follows a declaration keyword directly.
fn receiver_keyword(sig: &[&Tok], close: usize) -> Option<usize> {
    let mut depth = 0i32;
    for j in (0..=close).rev() {
        let t = sig[j];
        if t.at.0 != sig[close].at.0 {
            return None;
        }
        depth += t.text.matches(')').count() as i32 - t.text.matches('(').count() as i32;
        if depth == 0 {
            let k = j.checked_sub(1)?;
            let p = sig[k];
            return (p.kind.starts_with("Keyword") && declaration(p.text.trim()).is_some())
                .then_some(k);
        }
    }
    None
}

/// Definitions from tokens: names the lexer marks as functions or classes, and names right
/// after a declaration keyword (constants only at the top level). A definition reaches to the
/// bracket closing the first `{` after its name, to its `;`, or to the end of its indented body
/// when its line ends with `:`.
fn lexer_defs(path: &str, text: &str) -> Vec<Def> {
    let Some(tokens) = lex(path, text) else {
        return Vec::new();
    };
    let sig: Vec<&Tok> = tokens
        .iter()
        .filter(|t| !t.blank() && !t.comment() && !t.kind.starts_with("Literal.String"))
        .collect();
    // Brace depth before each token, and where each `{` closes.
    let mut depth = vec![0usize; sig.len()];
    let mut close_of: HashMap<(usize, usize), usize> = HashMap::new();
    let mut open: Vec<(usize, usize)> = Vec::new();
    for (i, t) in sig.iter().enumerate() {
        depth[i] = open.len();
        if !(t.kind.starts_with("Punctuation") || t.kind.starts_with("Operator")) {
            continue;
        }
        for (ci, c) in t.text.char_indices() {
            match c {
                '{' => open.push((i, ci)),
                '}' => {
                    if let Some(o) = open.pop() {
                        close_of.insert(o, t.at.0);
                    }
                }
                _ => {}
            }
        }
    }
    let lines: Vec<&str> = text.lines().collect();
    let indent = |row: usize| -> Option<usize> {
        let l = lines.get(row)?;
        (!l.trim().is_empty()).then(|| l.len() - l.trim_start().len())
    };
    let mut out = Vec::new();
    for (i, t) in sig.iter().enumerate() {
        if !t.name() || !nameable(t.text.trim()) {
            continue;
        }
        let mut prev = i.checked_sub(1).map(|p| sig[p]);
        // A receiver between the keyword and the name (`func (s *Server) handle(`).
        if prev.is_some_and(|p| p.text.trim() == ")")
            && sig
                .get(i + 1)
                .is_some_and(|n| n.text.trim_start().starts_with('('))
            && let Some(k) = receiver_keyword(&sig, i - 1)
        {
            prev = Some(sig[k]);
        }
        let kind = if t.kind.starts_with("Name.Function") && !t.kind.contains("Magic") {
            "function"
        } else if t.kind.starts_with("Name.Class") {
            "class"
        } else if let Some(p) = prev
            && p.kind.starts_with("Keyword")
            && let Some(k) = declaration(p.text.trim())
            && (k != "const" || depth[i] == 0)
        {
            k
        } else {
            continue;
        };
        // A call or a member (`a.render`) is not a definition.
        if prev.is_some_and(|p| p.text.trim_end().ends_with('.')) {
            continue;
        }
        let row = t.at.0;
        let mut end = row;
        if lines.get(row).is_some_and(|l| l.trim_end().ends_with(':')) {
            let own = indent(row).unwrap_or(0);
            for r in row + 1..lines.len() {
                match indent(r) {
                    Some(n) if n > own => end = r,
                    Some(_) => break,
                    None => {}
                }
            }
        } else {
            let mut parens = 0i32;
            'scan: for (j, u) in sig.iter().enumerate().skip(i + 1) {
                // Past its line, only a parameter list still open or a body that opens on the
                // next line (`{` alone) belongs to it.
                if u.at.0 > row && parens <= 0 && !u.text.trim_start().starts_with('{') {
                    break;
                }
                if u.at.0 > row + 10 {
                    break;
                }
                if !(u.kind.starts_with("Punctuation") || u.kind.starts_with("Operator")) {
                    continue;
                }
                for (ci, c) in u.text.char_indices() {
                    match c {
                        '(' | '[' => parens += 1,
                        ')' | ']' => parens -= 1,
                        '{' if parens <= 0 => {
                            end = close_of.get(&(j, ci)).copied().unwrap_or(u.at.0);
                            break 'scan;
                        }
                        ';' if parens <= 0 => {
                            end = u.at.0;
                            break 'scan;
                        }
                        _ => {}
                    }
                }
            }
        }
        let start_tok = prev.filter(|p| p.at.0 == row && p.kind.starts_with("Keyword"));
        out.push(Def {
            kind,
            name: t.text.trim().to_string(),
            start: start_tok.map_or(t.at, |p| p.at),
            end: (end.max(row), usize::MAX),
            at: t.at,
            code: true,
        });
    }
    out
}

// ---------------------------------------------------------------------------------------------
// Nesting and visibility

/// Kinds whose functions are methods.
fn holds_methods(kind: &str) -> bool {
    matches!(
        kind,
        "class" | "struct" | "impl" | "interface" | "trait" | "object" | "enum" | "record"
    )
}

/// Words that make a definition usable from other files (`export`, `pub`, `public`, `open`),
/// and words that keep it private.
fn visibility(words: &str) -> Option<bool> {
    let mut shared = None;
    for w in words.split(|c: char| !c.is_alphanumeric() && c != '_') {
        match w {
            "private" | "fileprivate" | "protected" => return Some(false),
            "export" | "pub" | "public" | "open" => shared = Some(true),
            _ => {}
        }
    }
    shared
}

/// Whether a definition nothing marks is usable from other files. This is a fact about each
/// language, not its grammar: Rust items are private unless `pub`; ES modules share what they
/// export (CommonJS files and plain scripts share everything); Go shares capitalised names;
/// elsewhere a leading `_` marks a private name.
fn shared_by_default(family: Option<&str>, name: &str, text: &str) -> bool {
    match family {
        Some("rust") => false,
        Some("javascript") => {
            let module = text.contains("require(")
                || text.lines().any(|l| {
                    let t = l.trim_start();
                    t.starts_with("import ") || t.starts_with("import{") || t.starts_with("export ")
                });
            text.contains("module.exports") || text.contains("exports.") || !module
        }
        Some("go") => name.chars().next().is_some_and(char::is_uppercase),
        _ => !name.starts_with('_'),
    }
}

/// Qualify definitions by the ones around them, turn functions in classes into methods, and
/// decide what is usable from other files. `off` shifts lines for blocks of a larger file.
fn finish(mut defs: Vec<Def>, text: &str, family: Option<&str>, off: u32) -> Vec<Symbol> {
    defs.sort_by(|a, b| a.start.cmp(&b.start).then(b.end.cmp(&a.end)));
    let lines: Vec<&str> = text.lines().collect();
    // Names listed after `export` (`export { a, b }`, `export default a`).
    let listed: HashSet<&str> = lines
        .iter()
        .filter(|l| {
            let t = l.trim_start();
            t.starts_with("export {") || t.starts_with("export{") || t.starts_with("export default")
        })
        .flat_map(|l| l.split(|c: char| !c.is_alphanumeric() && c != '_' && c != '$'))
        .filter(|w| !w.is_empty())
        .collect();
    let mut out: Vec<Symbol> = Vec::new();
    // Indices into `out` of the definitions still open around the current one.
    let mut open: Vec<(usize, Pos)> = Vec::new();
    for d in defs {
        while open.last().is_some_and(|&(_, end)| end < d.end || end <= d.start) {
            open.pop();
        }
        let parent = open.last().map(|&(i, _)| i);
        let (parent_name, parent_kind, parent_public) = match parent {
            Some(p) => (Some(out[p].name.clone()), out[p].kind, out[p].public),
            None => (None, "", false),
        };
        let kind = if d.kind == "function" && holds_methods(parent_kind) {
            "method"
        } else {
            d.kind
        };
        let before = lines
            .get(d.at.0)
            .map(|l| &l[..d.at.1.min(l.len())])
            .unwrap_or("");
        let public = match visibility(before) {
            Some(v) => v,
            None if listed.contains(d.name.as_str()) => true,
            None if parent.is_some() => parent_public && family != Some("rust"),
            None => shared_by_default(family, &d.name, text),
        };
        let name = match parent_name {
            Some(p) => format!("{p}.{}", d.name),
            None => d.name.clone(),
        };
        out.push(Symbol {
            kind,
            name,
            start: d.start.0 as u32 + 1 + off,
            end: d.end.0 as u32 + 1 + off,
            public,
            code: d.code,
        });
        open.push((out.len() - 1, d.end));
    }
    out
}

// ---------------------------------------------------------------------------------------------
// Vue single-file components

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

/// A file name standing for a Vue block's language, from its `lang` attribute: `x.ts` for
/// `<script lang="ts">`, `x.scss` for `<style lang="scss">`.
fn block_file(b: &VueBlock) -> String {
    let lang = b
        .head
        .split("lang=")
        .nth(1)
        .and_then(|r| r.trim_start_matches(['"', '\'']).split(['"', '\'']).next())
        .filter(|l| !l.is_empty());
    match (b.tag, lang) {
        (_, Some(l)) => format!("x.{l}"),
        ("style", None) => "x.css".into(),
        _ => "x.js".into(),
    }
}

/// Definitions in a block of another file, read as a file of its own.
fn block_defs(file: &str, body: &str) -> Vec<Def> {
    match language(file).and_then(|l| tree_language(l).map(|g| (l, g))) {
        Some((name, grammar)) => tree_defs(name, &grammar, body),
        None => lexer_defs(file, body),
    }
}

/// A Vue single-file component: the component spans the file; script and style blocks are read
/// in their languages at their line offsets, the template is one block. Only the component is
/// usable from other files.
fn vue_symbols(path: &str, text: &str) -> Vec<Symbol> {
    let lines = text.lines().count().max(1) as u32;
    let mut out = vec![Symbol {
        kind: "component",
        name: stem(path).to_string(),
        start: 1,
        end: lines,
        public: true,
        code: true,
    }];
    for b in vue_blocks(text) {
        if b.tag == "template" {
            out.push(Symbol {
                kind: "template",
                name: "template".into(),
                start: b.start,
                end: b.end,
                public: false,
                code: false,
            });
            continue;
        }
        let file = block_file(&b);
        let defs = block_defs(&file, b.body);
        out.extend(
            finish(defs, b.body, family(&file), b.off)
                .into_iter()
                .map(|mut s| {
                    s.start = s.start.max(1);
                    s.public = false;
                    s
                }),
        );
    }
    out
}

// ---------------------------------------------------------------------------------------------
// References

/// Add the identifiers each line of a syntax tree refers to into `out`, by row (shifted by
/// `off`): leaves whose kind is an identifier of some sort (`identifier`, `type_identifier`,
/// `property_identifier`, ...), so strings, comments and keywords are left out.
fn tree_refs(node: Node, src: &[u8], off: usize, out: &mut [Vec<String>]) {
    if node.child_count() == 0 {
        if node.kind().contains("identifier")
            && let Ok(name) = node.utf8_text(src)
            && is_identifier(name)
            && let Some(line) = out.get_mut(node.start_position().row + off)
            && !line.iter().any(|n| n == name)
        {
            line.push(name.to_string());
        }
        return;
    }
    let mut cursor = node.walk();
    for child in node.children(&mut cursor) {
        tree_refs(child, src, off, out);
    }
}

/// Where a local variable or parameter is named, in a syntax tree: the first bytes of names that a
/// scope inside the file binds, by the language's locals query (`locals.scm`).
fn bound_names(name: &str, grammar: &Language, root: Node, src: &[u8]) -> HashSet<usize> {
    let Some(q) = query("locals", pack::get_locals_query, name, grammar) else {
        return HashSet::new();
    };
    let captures = q.capture_names();
    let mut scopes: Vec<(usize, usize)> = Vec::new();
    let mut defined: Vec<(usize, &str)> = Vec::new();
    let mut named: Vec<(usize, &str)> = Vec::new();
    let mut cursor = QueryCursor::new();
    let mut matches = cursor.matches(&q, root, src);
    while let Some(m) = matches.next() {
        for c in m.captures() {
            let what = captures[c.index as usize].trim_start_matches("local.");
            let text = || c.node.utf8_text(src).unwrap_or_default();
            if what.starts_with("scope") {
                // The whole file is no scope of its own: other files may see what is in it.
                if c.node.parent().is_some() {
                    scopes.push((c.node.start_byte(), c.node.end_byte()));
                }
            } else if what.starts_with("definition") {
                defined.push((c.node.start_byte(), text()));
            } else if what.starts_with("reference") {
                named.push((c.node.start_byte(), text()));
            }
        }
    }
    // The innermost scope around each definition binds its name.
    let mut bound: HashMap<&str, Vec<(usize, usize)>> = HashMap::new();
    for &(at, text) in &defined {
        let around = scopes.iter().filter(|(s, e)| *s <= at && at < *e);
        if let Some(&scope) = around.min_by_key(|(s, e)| e - s) {
            bound.entry(text).or_default().push(scope);
        }
    }
    named
        .into_iter()
        .chain(defined)
        .filter(|(at, text)| bound.get(text).is_some_and(|l| l.iter().any(|(s, e)| s <= at && at < e)))
        .map(|(at, _)| at)
        .collect()
}

/// Add the names on each line that are not bound inside the file into `out`, by row (shifted by
/// `off`).
fn free_refs(node: Node, src: &[u8], bound: &HashSet<usize>, off: usize, out: &mut [HashSet<String>]) {
    if node.child_count() == 0 {
        if node.kind().contains("identifier")
            && !bound.contains(&node.start_byte())
            && let Ok(name) = node.utf8_text(src)
            && let Some(line) = out.get_mut(node.start_position().row + off)
        {
            line.insert(name.to_string());
        }
        return;
    }
    let mut cursor = node.walk();
    for child in node.children(&mut cursor) {
        free_refs(child, src, bound, off, out);
    }
}

/// The names on each line (index 0 is line 1) that may come from another file: all but local
/// variables and parameters. None when the language has no rules for scopes.
pub fn free_names(path: &str, text: &str) -> Option<Vec<HashSet<String>>> {
    let n = text.lines().count().max(1);
    let mut out: Vec<HashSet<String>> = vec![HashSet::new(); n];
    let mut known = false;
    let mut read = |file: &str, body: &str, off: usize| {
        let Some((name, grammar)) = language(file).and_then(|l| tree_language(l).map(|g| (l, g))) else {
            return;
        };
        if query("locals", pack::get_locals_query, name, &grammar).is_none() {
            return;
        }
        if let Some(tree) = parse_tree(&grammar, body) {
            let (root, src) = (tree.root_node(), body.as_bytes());
            free_refs(root, src, &bound_names(name, &grammar, root, src), off, &mut out);
            known = true;
        }
    };
    if !is_vue(path) {
        read(path, text, 0);
        return known.then_some(out);
    }
    for b in vue_blocks(text).iter().filter(|b| b.tag == "script") {
        read(&block_file(b), b.body, b.off as usize);
    }
    if !known {
        return None;
    }
    // Anything in the template may be a component or a name of the script.
    for b in vue_blocks(text).iter().filter(|b| b.tag != "script") {
        for (i, line) in text.lines().enumerate().take(b.end as usize).skip(b.start as usize - 1) {
            let mut found = BTreeSet::new();
            crate::services::changes::reading::identifiers(line, &mut found);
            out[i].extend(found);
        }
    }
    Some(out)
}

/// What a file imports, read from its syntax tree; empty for a language without one here.
pub fn imports(path: &str, text: &str) -> Vec<super::imports::Import> {
    let mut out = Vec::new();
    let mut read = |file: &str, body: &str| {
        if let Some(tree) = language(file).and_then(tree_language).and_then(|g| parse_tree(&g, body)) {
            super::imports::of_tree(tree.root_node(), body.as_bytes(), &mut out);
        }
    };
    if is_vue(path) {
        for b in vue_blocks(text).iter().filter(|b| b.tag == "script") {
            read(&block_file(b), b.body);
        }
    } else {
        read(path, text);
    }
    out
}

/// Add the names in a list of tokens into `out`, by row (shifted by `off`).
fn token_refs(tokens: &[Tok], off: usize, out: &mut [Vec<String>]) {
    for t in tokens.iter().filter(|t| t.name()) {
        let Some(line) = out.get_mut(t.at.0 + off) else {
            continue;
        };
        for part in t.text.split(|c: char| !c.is_alphanumeric() && c != '_' && c != '$') {
            if is_identifier(part) && !line.iter().any(|n| n == part) {
                line.push(part.to_string());
            }
        }
    }
}

/// Add the names each line of `text` refers to into `out`, read as the file `path`. False when
/// nothing knows the language.
fn refs_into(path: &str, text: &str, off: usize, out: &mut [Vec<String>]) -> bool {
    if let Some(grammar) = language(path).and_then(tree_language) {
        if let Some(tree) = parse_tree(&grammar, text) {
            tree_refs(tree.root_node(), text.as_bytes(), off, out);
        }
        return true;
    }
    match lex(path, text) {
        Some(tokens) => {
            token_refs(&tokens, off, out);
            true
        }
        None => false,
    }
}

/// The names each line refers to (index 0 is line 1), so strings, comments and keywords are left
/// out. In a Vue component the template is read as plain text, since it refers to script names
/// in attributes and interpolations. None when nothing knows the language.
pub fn references(path: &str, text: &str) -> Option<Vec<Vec<String>>> {
    let n = text.lines().count().max(1);
    let mut out: Vec<Vec<String>> = vec![Vec::new(); n];
    if is_vue(path) {
        for b in vue_blocks(text) {
            match b.tag {
                "script" => {
                    refs_into(&block_file(&b), b.body, b.off as usize, &mut out);
                }
                "template" => {
                    for (i, line) in text.lines().enumerate() {
                        let no = i as u32 + 1;
                        if no > b.start && no < b.end {
                            let mut found = BTreeSet::new();
                            crate::services::changes::reading::identifiers(line, &mut found);
                            out[i].extend(found);
                        }
                    }
                }
                _ => {}
            }
        }
        return Some(out);
    }
    refs_into(path, text, 0, &mut out).then_some(out)
}

/// The names one line of a file refers to, read on its own by the file's lexer; plain
/// identifiers when there is none.
pub fn line_names(path: &str, line: &str) -> Vec<String> {
    let mut out = vec![Vec::new()];
    if let Some(tokens) = lex(path, line) {
        token_refs(&tokens, 0, &mut out);
        return out.pop().unwrap_or_default();
    }
    let mut found = BTreeSet::new();
    crate::services::changes::reading::identifiers(line, &mut found);
    found.into_iter().collect()
}

// ---------------------------------------------------------------------------------------------
// Comments

/// Which lines hold only comments (index 0 is line 1), by the file's lexer. None when there is
/// no lexer for the file.
pub fn comment_lines(path: &str, text: &str) -> Option<Vec<bool>> {
    let tokens = lex(path, text)?;
    let n = text.lines().count().max(1);
    let (mut comment, mut code) = (vec![false; n], vec![false; n]);
    for t in &tokens {
        if t.blank() {
            continue;
        }
        let rows = if t.comment() { &mut comment } else { &mut code };
        for r in t.rows() {
            if let Some(x) = rows.get_mut(r) {
                *x = true;
            }
        }
    }
    Some(comment.iter().zip(&code).map(|(c, k)| *c && !k).collect())
}

/// Whether one line, read on its own, holds only a comment.
pub fn is_comment_line(path: &str, line: &str) -> bool {
    !line.trim().is_empty()
        && comment_lines(path, line).is_some_and(|c| c.first().copied().unwrap_or(false))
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
    fn typescript_by_the_tags_query() {
        let src = "import x from 'y';\nexport const LIMIT = 5;\nexport function highlight(s: string) {\n  const local = 1;\n  return s;\n}\nconst open = () => {\n  return 1;\n};\nclass Search {\n  render() {\n    return 2;\n  }\n}\ninterface Hit { a: number }\n";
        assert_eq!(
            names("search.ts", src),
            [
                "variable LIMIT 2-2",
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
                "method Repo.open 3-3",
                "function main 5-5",
                "const MAX 6-6",
            ]
        );
        let py = "class A:\n    def run(self):\n        pass\n\ndef main():\n    pass\n";
        assert_eq!(
            names("a.py", py),
            ["class A 1-3", "method A.run 2-3", "function main 5-6"]
        );
        // No tags query: each rule is a block named by its head.
        let css =
            ".footer a,\n.footer b {\n  color: red;\n}\n@keyframes spin { from { opacity: 0; } }\n";
        assert_eq!(
            names("s.css", css),
            ["rule .footer a, .footer b 1-4", "keyframes @keyframes spin 5-5"]
        );
        assert!(symbols("s.css", css).iter().all(|s| !s.code));
        // Keys and values: two levels of keys.
        let json = "{\n  \"name\": \"x\",\n  \"scripts\": {\n    \"build\": \"vite\"\n  }\n}\n";
        assert_eq!(
            names("package.json", json),
            ["key name 2-2", "key scripts 3-5", "key scripts.build 4-4"]
        );
    }

    #[test]
    fn languages_without_a_grammar_here_by_their_tokens() {
        // Go has no built-in grammar (tests never download one): its tokens are read.
        let go = "package main\n\n// Render draws.\nfunc Render(x int) int {\n\treturn helper(x)\n}\n\ntype Repo struct {\n\tname string\n}\n\nfunc (r *Repo) Open(f func(x int) error) {\n}\n";
        assert_eq!(
            names("main.go", go),
            [
                "module main 1-1",
                "function Render 4-6",
                "type Repo 8-10",
                "function Open 12-13"
            ]
        );
        let kt = "class Box {\n    fun open() {\n        println(\"hi\")\n    }\n}\nfun greet(name: String) = println(name)\n";
        assert_eq!(
            names("Box.kt", kt),
            ["class Box 1-5", "method Box.open 2-4", "function greet 6-6"]
        );
        // Indented bodies end where the indentation does.
        let gd = "func greet(name):\n\tprint(name)\n\nfunc other():\n\tpass\n";
        assert_eq!(names("a.gd", gd), ["function greet 1-2", "function other 4-5"]);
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
const listed = () => 1;
const other = () => 2;
export class Box {
  open() {}
}
export { listed };
";
        assert_eq!(
            public("src/a.ts", ts),
            [
                "function shown",
                "function listed",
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
        assert_eq!(public("a.js", "function run() {}\n"), ["function run"]);
        assert_eq!(
            public(
                "a.js",
                "const fs = require('fs');
function run() {}
module.exports = { run };
"
            ),
            ["variable fs", "function run"]
        );
        // Rust: only what says `pub`.
        let rs = "pub fn open() {}
fn helper() {}
pub(crate) struct Repo;
impl Repo {
    pub fn name(&self) {}
    fn inner(&self) {}
}
";
        assert_eq!(
            public("src/a.rs", rs),
            ["function open", "struct Repo", "method Repo.name"]
        );
        let py = "def run():
    pass

def _helper():
    pass
";
        assert_eq!(public("a.py", py), ["function run"]);
        let java = "public class Box {\n    private void hide() {}\n    public void open() {}\n}\n";
        assert_eq!(public("Box.java", java), ["class Box", "method Box.open"]);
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
        assert!(n.contains(&"rule .row 13-15".to_string()), "{n:?}");
        assert_eq!(enclosing(&s, 4).unwrap().name, "pick");
        assert_eq!(enclosing(&s, 9).unwrap().kind, "template");
        assert_eq!(enclosing(&s, 7).unwrap().kind, "component");
    }

    #[test]
    fn references_leave_out_strings_comments_and_keywords() {
        let ts = "// helper is here\nconst value = helper(\"helper\");\n";
        let r = references("a.ts", ts).unwrap();
        assert!(r[0].is_empty(), "{r:?}");
        assert_eq!(r[1], ["value", "helper"]);
        // By tokens where there is no grammar here.
        let go = "// render it\nx := render(\"render\")\n";
        let r = references("a.go", go).unwrap();
        assert!(r[0].is_empty(), "{r:?}");
        assert!(r[1].contains(&"render".to_string()), "{r:?}");
        assert!(references("notes.unknownext", "anything").is_none());
    }

    #[test]
    fn comments_by_the_lexer() {
        assert!(is_comment_line("a.py", "  # note"));
        assert!(!is_comment_line("a.css", "#main {"));
        assert!(is_comment_line("a.rs", "/// docs"));
        assert!(is_comment_line("a.go", "// note"));
        assert!(!is_comment_line("a.c", "#include <stdio.h>"));
        let c = comment_lines("a.ts", "/**\n * Docs.\n */\nconst a = 1; // trailing\n").unwrap();
        assert_eq!(c, [true, true, true, false]);
    }

    #[test]
    fn families_and_support() {
        assert_eq!(family("a.ts"), Some("javascript"));
        assert_eq!(family("a.tsx"), Some("javascript"));
        assert_eq!(family("A.vue"), Some("javascript"));
        assert_eq!(family("a.rs"), Some("rust"));
        assert_eq!(family("a.go"), Some("go"));
        assert!(supported("a.go"));
        assert!(supported("a.css"));
        assert!(supported("package.json"));
        assert!(!supported("config.yaml"));
        assert!(!supported("Cargo.toml"));
    }
}
