//! What changed inside a definition, below the level of whole functions: the calls it starts,
//! stops or changes making (with the condition a new call sits under), the branches it gains or
//! loses, values changed in place, and for data and style blocks the settings added or dropped.
//!
//! Read from Pygments' tokens (see `symbols::tokens`), so every language with a lexer gets the
//! same facts without rules per language. Facts describe what changed, never why. The
//! engine's `messages` words them into descriptions; they stay data so a language model can word them later.

use std::collections::HashSet;

use serde::Serialize;

use crate::services::changes::Hunk;
use crate::services::changes::symbols::{self, Symbol, Tok};

/// One thing that changed inside a definition.
#[derive(Serialize, Debug, Clone, PartialEq)]
#[serde(tag = "fact", rename_all = "camelCase")]
pub enum Fact {
    /// A call it makes now, and the new condition it sits under (`if health <= 0`).
    Calls { call: String, when: Option<String> },
    /// A call it no longer makes.
    StopsCalling { call: String },
    /// A call to the same function with other arguments.
    ChangesCall { old: String, new: String },
    /// A branch it gains (`if total > 100`), with no new call under it.
    Branches { condition: String },
    /// A branch it loses.
    StopsBranching { condition: String },
    /// A value changed in place; `key` names the setting it belongs to, if not the definition.
    Value {
        key: Option<String>,
        old: String,
        new: String,
    },
    /// A setting, property or element added to a data or style block.
    Sets { key: String },
    /// A setting, property or element dropped from one.
    Unsets { key: String },
}

/// Words that open a condition.
const CONDITIONS: &[&str] = &["if", "elif", "elsif", "unless", "while", "until", "guard"];

/// Longest call text shown in full; longer ones show their name only.
const CALL_MAX: usize = 60;

/// Longest value shown in full.
const VALUE_MAX: usize = 40;

/// One side of a file: its tokens and lines.
struct Side<'a> {
    toks: Vec<Tok>,
    lines: Vec<&'a str>,
    syms: &'a [Symbol],
}

impl<'a> Side<'a> {
    fn new(path: &str, text: &'a str, syms: &'a [Symbol]) -> Option<Self> {
        Some(Side {
            toks: symbols::tokens(path, text)?,
            lines: text.lines().collect(),
            syms,
        })
    }

    /// The 0-based rows of a definition that are its own, not those of definitions inside it.
    fn own_rows(&self, sym: &Symbol) -> HashSet<usize> {
        let mut rows: HashSet<usize> =
            (sym.start.saturating_sub(1) as usize..sym.end as usize).collect();
        for s in self.syms {
            let inside = s.start >= sym.start && s.end <= sym.end;
            if inside && (s.start, s.end) != (sym.start, sym.end) {
                for r in s.start.saturating_sub(1)..s.end {
                    rows.remove(&(r as usize));
                }
            }
        }
        rows
    }

    /// Indexes of the tokens on `rows` that are neither blank nor comments.
    fn sig(&self, rows: &HashSet<usize>) -> Vec<usize> {
        (0..self.toks.len())
            .filter(|&i| {
                let t = &self.toks[i];
                rows.contains(&t.at.0) && !t.blank() && !t.comment()
            })
            .collect()
    }

    /// The indentation of a row, in characters.
    fn indent(&self, row: usize) -> Option<usize> {
        let line = self.lines.get(row)?;
        (!line.trim().is_empty()).then(|| line.len() - line.trim_start().len())
    }

    /// The text of the tokens `from..=to`, with runs of white space made one space.
    fn text(&self, from: usize, to: usize) -> String {
        let raw: String = self.toks[from..=to]
            .iter()
            .map(|t| t.text.as_str())
            .collect();
        raw.split_whitespace().collect::<Vec<_>>().join(" ")
    }
}

/// A call found in a definition.
#[derive(Debug, Clone)]
struct Call {
    /// `s.mux.HandleFunc("/healthz", s.handleHealth)`.
    text: String,
    /// `s.mux.HandleFunc`.
    chain: String,
    /// Row and column where it starts.
    at: (usize, usize),
}

/// A condition found in a definition.
#[derive(Debug, Clone)]
struct Cond {
    /// `if health <= 0`.
    text: String,
    /// Row of the keyword.
    row: usize,
    /// Where the condition ends on its row; code after it on that row is under it.
    end_col: usize,
}

/// Whether a token joins the parts of a qualified name: `.`, `::`, `->`, `?.`.
fn is_link(t: &Tok) -> bool {
    matches!(t.text.trim(), "." | "::" | "->" | "?.")
}

/// Whether a token is a word that can stand in a qualified name (`this`, `self`, a name).
fn is_word(t: &Tok) -> bool {
    let s = t.text.trim();
    !s.is_empty()
        && s.chars()
            .all(|c| c.is_alphanumeric() || c == '_' || c == '$')
}

/// The calls on the given rows: a name followed by `(`, with the qualified name before it,
/// skipping the definition's own head (`func heal(`, `def run(`).
fn calls(side: &Side, sig: &[usize], head_row: usize) -> Vec<Call> {
    let mut out = Vec::new();
    for (k, &i) in sig.iter().enumerate() {
        let t = &side.toks[i];
        if !t.kind.starts_with("Name") || t.at.0 == head_row {
            continue;
        }
        let Some(&next) = sig.get(k + 1) else {
            continue;
        };
        if !side.toks[next].text.trim_start().starts_with('(') {
            continue;
        }
        if k > 0 && symbols::declaration(side.toks[sig[k - 1]].text.trim()).is_some() {
            continue;
        }
        // Walk back over `a.b.` to the start of the qualified name.
        let mut s = k;
        while s >= 2
            && is_link(&side.toks[sig[s - 1]])
            && is_word(&side.toks[sig[s - 2]])
            && side.toks[sig[s - 2]].at.0 == t.at.0
        {
            s -= 2;
        }
        // Walk forward to the closing parenthesis.
        let mut depth = 0i32;
        let mut end = None;
        for &j in &sig[k + 1..] {
            for c in side.toks[j].text.chars() {
                match c {
                    '(' => depth += 1,
                    ')' => depth -= 1,
                    _ => {}
                }
            }
            if depth <= 0 {
                end = Some(j);
                break;
            }
        }
        let Some(end) = end else { continue };
        let mut text = side.text(sig[s], end);
        // A token like `);` may carry text past the closing parenthesis.
        if let Some(cut) = closing(&text) {
            text.truncate(cut + 1);
        }
        let chain = side.text(sig[s], i);
        out.push(Call {
            text,
            chain,
            at: side.toks[sig[s]].at,
        });
    }
    out
}

/// Where the parenthesis opened first in `s` closes.
fn closing(s: &str) -> Option<usize> {
    let mut depth = 0i32;
    let mut opened = false;
    for (i, c) in s.char_indices() {
        match c {
            '(' => {
                depth += 1;
                opened = true;
            }
            ')' => {
                depth -= 1;
                if opened && depth == 0 {
                    return Some(i);
                }
            }
            _ => {}
        }
    }
    None
}

/// The conditions on the given rows: a condition keyword and what follows it up to its block
/// (`{`, a `:` ending the line, `then`, `do`) or the end of its line.
fn conditions(side: &Side, sig: &[usize]) -> Vec<Cond> {
    let mut out = Vec::new();
    for (k, &i) in sig.iter().enumerate() {
        let t = &side.toks[i];
        let word = t.text.trim().to_ascii_lowercase();
        if !t.kind.starts_with("Keyword") || !CONDITIONS.contains(&word.as_str()) {
            continue;
        }
        let row = t.at.0;
        let rest: Vec<usize> = sig[k + 1..]
            .iter()
            .copied()
            .take_while(|&j| side.toks[j].at.0 == row)
            .collect();
        let Some(&first) = rest.first() else { continue };
        let parens = side.toks[first].text.trim_start().starts_with('(');
        let mut depth = 0i32;
        let mut last = None;
        for (n, &j) in rest.iter().enumerate() {
            let s = side.toks[j].text.trim();
            if depth == 0 && (s.starts_with('{') || s == "then" || s == "do") {
                break;
            }
            if depth == 0 && s == ":" && n + 1 == rest.len() {
                break;
            }
            for c in s.chars() {
                match c {
                    '(' | '[' => depth += 1,
                    ')' | ']' => depth -= 1,
                    _ => {}
                }
            }
            last = Some(j);
            if parens && depth <= 0 {
                break;
            }
        }
        let Some(last) = last else { continue };
        let mut cond = side.text(first, last);
        if parens && cond.starts_with('(') && closing(&cond) == Some(cond.len() - 1) {
            cond = cond[1..cond.len() - 1].trim().to_string();
        }
        if cond.is_empty() {
            continue;
        }
        let lt = &side.toks[last];
        out.push(Cond {
            text: format!("{word} {cond}"),
            row,
            end_col: lt.at.1 + lt.text.len(),
        });
    }
    out
}

/// Whether a call sits under a condition: later on the condition's row, or on the rows after it
/// that are indented deeper.
fn under(side: &Side, c: &Cond, at: (usize, usize)) -> bool {
    if at.0 == c.row {
        return at.1 >= c.end_col;
    }
    if at.0 < c.row {
        return false;
    }
    let Some(base) = side.indent(c.row) else {
        return false;
    };
    for r in c.row + 1..=at.0 {
        if let Some(ind) = side.indent(r)
            && ind <= base
        {
            return false;
        }
    }
    true
}

/// Remove from `a` and `b` the items they share (by `key`), keeping the rest in order.
fn cancel<T, K: PartialEq>(a: &mut Vec<T>, b: &mut Vec<T>, key: impl Fn(&T) -> K) {
    let mut i = 0;
    while i < a.len() {
        if let Some(j) = b.iter().position(|x| key(x) == key(&a[i])) {
            a.remove(i);
            b.remove(j);
        } else {
            i += 1;
        }
    }
}

/// A call as shown: its text when short, otherwise its name.
fn shown(c: &Call) -> String {
    if c.text.len() <= CALL_MAX {
        c.text.clone()
    } else {
        format!("{}(…)", c.chain)
    }
}

/// A value as shown: without quotes, shortened when long.
fn value(s: &str) -> String {
    let s = s.trim().trim_end_matches([';', ',']).trim();
    let s = s
        .strip_prefix('"')
        .and_then(|x| x.strip_suffix('"'))
        .or_else(|| s.strip_prefix('\'').and_then(|x| x.strip_suffix('\'')))
        .unwrap_or(s);
    if s.chars().count() > VALUE_MAX {
        format!("{}…", s.chars().take(VALUE_MAX - 1).collect::<String>())
    } else {
        s.to_string()
    }
}

/// The setting a line of a data or style block names: the text before its `:` or `=`
/// (`background`, `version`), or the element it opens (`<input>`).
fn line_key(line: &str) -> Option<String> {
    let t = line.trim();
    if let Some(rest) = t.strip_prefix('<') {
        let tag: String = rest
            .chars()
            .take_while(|c| c.is_alphanumeric() || *c == '-')
            .collect();
        return (!tag.is_empty()).then(|| format!("<{tag}>"));
    }
    let end = t.find([':', '='])?;
    let key = t[..end].trim().trim_matches(['"', '\'']);
    let ok = !key.is_empty()
        && key
            .chars()
            .all(|c| c.is_alphanumeric() || matches!(c, '-' | '_' | '.' | '$' | '@'));
    ok.then(|| key.to_string())
}

/// The value part of a `key: value` line.
fn line_value(line: &str) -> String {
    let t = line.trim();
    value(t.find([':', '=']).map(|i| &t[i + 1..]).unwrap_or(t))
}

/// Significant tokens of one row, with neighbouring string pieces joined (`"`, `1.0`, `"`).
fn row_tokens(side: &Side, row: usize) -> Vec<(bool, String)> {
    let mut out: Vec<(bool, String)> = Vec::new();
    let mut last_string = false;
    for t in side.toks.iter().filter(|t| t.at.0 == row) {
        if t.blank() || t.comment() {
            last_string = false;
            continue;
        }
        let string = t.kind.starts_with("Literal.String");
        let literal = t.kind.starts_with("Literal") || t.kind.starts_with("Keyword.Constant");
        if string && last_string {
            if let Some(l) = out.last_mut() {
                l.1.push_str(&t.text);
            }
        } else {
            out.push((literal, t.text.clone()));
        }
        last_string = string;
    }
    out
}

/// The values changed between an old and a new line that differ only in literals.
fn changed_values(old: &Side, o: usize, new: &Side, n: usize) -> Option<Vec<(String, String)>> {
    let (a, b) = (row_tokens(old, o), row_tokens(new, n));
    if a.len() != b.len() || a.is_empty() {
        return None;
    }
    let mut out = Vec::new();
    for (x, y) in a.iter().zip(&b) {
        if x.1 == y.1 {
            continue;
        }
        if !(x.0 && y.0) {
            return None;
        }
        out.push((value(&x.1), value(&y.1)));
    }
    (!out.is_empty()).then_some(out)
}

/// The facts about one definition changed in place.
fn facts_of(old: &Side, new: &Side, o: &Symbol, n: &Symbol, hunks: &[Hunk]) -> Vec<Fact> {
    let (mut old_rows, mut new_rows) = (old.own_rows(o), new.own_rows(n));
    let plain = n.name.rsplit(['.', ':']).next().unwrap_or(&n.name);
    let mut values = Vec::new();
    let mut sets: Vec<(String, String)> = Vec::new();
    let mut unsets: Vec<(String, String)> = Vec::new();

    for h in hunks {
        let removed: Vec<usize> = h
            .lines
            .iter()
            .filter(|l| l.kind == '-')
            .filter_map(|l| l.old_no.map(|x| x as usize - 1))
            .filter(|r| old_rows.contains(r) && !old.lines[*r].trim().is_empty())
            .collect();
        let added: Vec<usize> = h
            .lines
            .iter()
            .filter(|l| l.kind == '+')
            .filter_map(|l| l.new_no.map(|x| x as usize - 1))
            .filter(|r| new_rows.contains(r) && !new.lines[*r].trim().is_empty())
            .collect();
        // Lines changed one for one that differ only in values.
        if removed.len() == added.len() {
            for (&r, &a) in removed.iter().zip(&added) {
                let Some(pairs) = changed_values(old, r, new, a) else {
                    continue;
                };
                let key = line_key(new.lines[a]).filter(|k| k != plain);
                for (x, y) in pairs {
                    values.push(Fact::Value {
                        key: key.clone(),
                        old: x,
                        new: y,
                    });
                }
                old_rows.remove(&r);
                new_rows.remove(&a);
            }
        }
        if !n.code {
            for &r in removed.iter().filter(|r| old_rows.contains(r)) {
                if let Some(k) = line_key(old.lines[r]) {
                    unsets.push((k, line_value(old.lines[r])));
                }
            }
            for &a in added.iter().filter(|r| new_rows.contains(r)) {
                if let Some(k) = line_key(new.lines[a]) {
                    sets.push((k, line_value(new.lines[a])));
                }
            }
        }
    }

    let mut out = values;
    if !n.code {
        // A setting dropped and added again changed its value.
        for (k, v) in &sets {
            if let Some((_, old_v)) = unsets.iter().find(|(u, _)| u == k) {
                if old_v != v {
                    out.push(Fact::Value {
                        key: Some(k.clone()),
                        old: old_v.clone(),
                        new: v.clone(),
                    });
                }
            } else {
                out.push(Fact::Sets { key: k.clone() });
            }
        }
        for (k, _) in &unsets {
            if !sets.iter().any(|(s, _)| s == k) {
                out.push(Fact::Unsets { key: k.clone() });
            }
        }
        return out;
    }

    let (old_sig, new_sig) = (old.sig(&old_rows), new.sig(&new_rows));
    let mut gone = calls(old, &old_sig, o.start as usize - 1);
    let mut came = calls(new, &new_sig, n.start as usize - 1);
    cancel(&mut gone, &mut came, |c| c.text.clone());
    let mut lost = conditions(old, &old_sig);
    let mut won = conditions(new, &new_sig);
    cancel(&mut lost, &mut won, |c| c.text.clone());

    // The same function called with other arguments.
    let mut changed = Vec::new();
    let mut i = 0;
    while i < came.len() {
        if let Some(j) = gone.iter().position(|g| g.chain == came[i].chain) {
            let g = gone.remove(j);
            let c = came.remove(i);
            changed.push(Fact::ChangesCall {
                old: shown(&g),
                new: shown(&c),
            });
        } else {
            i += 1;
        }
    }
    let mut used = vec![false; won.len()];
    for c in &came {
        let when = won.iter().position(|w| under(new, w, c.at));
        if let Some(w) = when {
            used[w] = true;
        }
        out.push(Fact::Calls {
            call: shown(c),
            when: when.map(|w| won[w].text.clone()),
        });
    }
    out.extend(changed);
    for (w, u) in won.iter().zip(&used) {
        if !u {
            out.push(Fact::Branches {
                condition: w.text.clone(),
            });
        }
    }
    for g in &gone {
        out.push(Fact::StopsCalling { call: shown(g) });
    }
    for l in &lost {
        out.push(Fact::StopsBranching {
            condition: l.text.clone(),
        });
    }
    out
}

/// Facts about the definitions in `names` that a change edits in place, in that order; those
/// with none are left out.
#[allow(clippy::too_many_arguments)]
pub fn changed(
    old_path: &str,
    old_text: &str,
    old_syms: &[Symbol],
    new_path: &str,
    new_text: &str,
    new_syms: &[Symbol],
    hunks: &[Hunk],
    names: &[String],
) -> Vec<(String, Vec<Fact>)> {
    if names.is_empty() {
        return Vec::new();
    }
    let (Some(old), Some(new)) = (
        Side::new(old_path, old_text, old_syms),
        Side::new(new_path, new_text, new_syms),
    ) else {
        return Vec::new();
    };
    names
        .iter()
        .filter_map(|name| {
            let o = old_syms.iter().find(|s| &s.name == name)?;
            let n = new_syms.iter().find(|s| &s.name == name)?;
            let facts = facts_of(&old, &new, o, n, hunks);
            (!facts.is_empty()).then(|| (name.clone(), facts))
        })
        .collect()
}

/// A fact in words, as it follows the definition's name in a description.
pub fn word(f: &Fact) -> String {
    match f {
        Fact::Calls { call, when: None } => format!("calls {call}"),
        Fact::Calls {
            call,
            when: Some(w),
        } => format!("calls {call} {w}"),
        Fact::StopsCalling { call } => format!("no longer calls {call}"),
        Fact::ChangesCall { old, new } => format!("{old} → {new}"),
        Fact::Branches { condition } => format!("adds {condition}"),
        Fact::StopsBranching { condition } => format!("drops {condition}"),
        Fact::Value {
            key: None,
            old,
            new,
        } => format!("{old} → {new}"),
        Fact::Value {
            key: Some(k),
            old,
            new,
        } => format!("{k} {old} → {new}"),
        Fact::Sets { key } if key.starts_with('<') => format!("adds {key}"),
        Fact::Sets { key } => format!("sets {key}"),
        Fact::Unsets { key } if key.starts_with('<') => format!("drops {key}"),
        Fact::Unsets { key } => format!("drops {key}"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::services::changes::parse_diff;

    /// A `-U0` patch between two texts, by the longest common run of lines.
    fn patch(path: &str, old: &str, new: &str) -> String {
        let (a, b): (Vec<&str>, Vec<&str>) = (old.lines().collect(), new.lines().collect());
        let mut lcs = vec![vec![0usize; b.len() + 1]; a.len() + 1];
        for i in (0..a.len()).rev() {
            for j in (0..b.len()).rev() {
                lcs[i][j] = if a[i] == b[j] {
                    lcs[i + 1][j + 1] + 1
                } else {
                    lcs[i + 1][j].max(lcs[i][j + 1])
                };
            }
        }
        let mut out = format!("diff --git a/{path} b/{path}\n--- a/{path}\n+++ b/{path}\n");
        let (mut i, mut j) = (0, 0);
        while i < a.len() || j < b.len() {
            if i < a.len() && j < b.len() && a[i] == b[j] {
                i += 1;
                j += 1;
                continue;
            }
            let (si, sj) = (i, j);
            while (i < a.len() || j < b.len()) && !(i < a.len() && j < b.len() && a[i] == b[j]) {
                if j < b.len() && (i == a.len() || lcs[i][j + 1] >= lcs[i + 1][j]) {
                    j += 1;
                } else {
                    i += 1;
                }
            }
            let old_at = if i == si { si } else { si + 1 };
            let new_at = if j == sj { sj } else { sj + 1 };
            out += &format!("@@ -{old_at},{} +{new_at},{} @@\n", i - si, j - sj);
            for l in &a[si..i] {
                out += &format!("-{l}\n");
            }
            for l in &b[sj..j] {
                out += &format!("+{l}\n");
            }
        }
        out
    }

    fn facts(path: &str, old: &str, new: &str) -> Vec<String> {
        let hunks = parse_diff(&patch(path, old, new)).hunks;
        let (os, ns) = (symbols::symbols(path, old), symbols::symbols(path, new));
        let names: Vec<String> = ns
            .iter()
            .filter(|s| os.iter().any(|o| o.name == s.name))
            .map(|s| s.name.clone())
            .collect();
        changed(path, old, &os, path, new, &ns, &hunks, &names)
            .into_iter()
            .map(|(n, f)| format!("{n}: {}", f.iter().map(word).collect::<Vec<_>>().join(", ")))
            .collect()
    }

    #[test]
    fn calls_under_a_new_condition() {
        let old = "func take_damage(amount):\n\thealth -= amount\n";
        let new =
            "func take_damage(amount):\n\thealth -= amount\n\tif health <= 0:\n\t\tqueue_free()\n";
        assert_eq!(
            facts("player.gd", old, new),
            ["take_damage: calls queue_free() if health <= 0"]
        );
    }

    #[test]
    fn calls_added_changed_and_dropped_in_braces() {
        let old = "function save(user) {\n  log('saving');\n  db.put(user);\n}\n";
        let new = "function save(user) {\n  if (!user.id) return;\n  db.put(user, { sync: true });\n  audit.write(user.id);\n}\n";
        assert_eq!(
            facts("s.ts", old, new),
            [
                "save: calls audit.write(user.id), db.put(user) → db.put(user, { sync: true }), adds if !user.id, no longer calls log('saving')"
            ]
        );
    }

    #[test]
    fn values_and_settings() {
        let old = "{\n  \"version\": \"1.0.0\",\n  \"private\": true\n}\n";
        let new = "{\n  \"version\": \"1.1.0\",\n  \"private\": true\n}\n";
        assert_eq!(facts("package.json", old, new), ["version: 1.0.0 → 1.1.0"]);
        let old = ".b:hover {\n  background: #1d4ed8;\n  opacity: 1;\n}\n";
        let new = ".b:hover {\n  background: #1e40af;\n  transform: translateY(-1px);\n}\n";
        assert_eq!(
            facts("b.css", old, new),
            [".b:hover: background #1d4ed8 → #1e40af, sets transform, drops opacity"]
        );
        let old = "const SPEED = 200.0\n";
        let new = "const SPEED = 250.0\n";
        assert_eq!(facts("p.gd", old, new), ["SPEED: 200.0 → 250.0"]);
    }
}
