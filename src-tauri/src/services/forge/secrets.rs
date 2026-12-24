//! A local scan of added lines for credentials with a known shape (M42's push receipt). Nothing
//! is uploaded. A [`Finding`] carries only a value's first characters and a fingerprint to dismiss it
//! by; the whole value is shown only when the person asks to see that one ([`Scanner::find`]).
//!
//! It looks for tokens with a prefix of their own, private key headers and passwords in URLs.
//! Values without such a mark (a plain password, a random string) are not found.

use regex::Regex;
use serde::Serialize;
use sha2::{Digest, Sha256};

/// How many characters of a value a finding shows.
const SHOWN: usize = 6;

/// The credentials looked for: what it is, and its shape.
const RULES: &[(&str, &str)] = &[
    ("AWS access key", r"\b(?:AKIA|ASIA)[0-9A-Z]{16}\b"),
    ("GitHub token", r"\b(?:gh[pousr]_[A-Za-z0-9]{36,}|github_pat_[A-Za-z0-9_]{60,})\b"),
    ("GitLab token", r"\bglpat-[A-Za-z0-9_-]{20,}"),
    ("Slack token", r"\bxox[abeoprs]-[A-Za-z0-9-]{20,}"),
    ("Slack webhook", r"hooks\.slack\.com/services/T[A-Za-z0-9]+/B[A-Za-z0-9]+/[A-Za-z0-9]{20,}"),
    ("Google API key", r"\bAIza[0-9A-Za-z_-]{35}"),
    ("Stripe live key", r"\b[rs]k_live_[0-9A-Za-z]{20,}"),
    ("npm token", r"\bnpm_[A-Za-z0-9]{36}\b"),
    ("PyPI token", r"\bpypi-AgEI[A-Za-z0-9_-]{50,}"),
    ("SendGrid key", r"\bSG\.[A-Za-z0-9_-]{22}\.[A-Za-z0-9_-]{43}"),
    ("Anthropic key", r"\bsk-ant-[A-Za-z0-9_-]{30,}"),
    ("OpenAI key", r"\bsk-(?:proj|svcacct|admin)-[A-Za-z0-9_-]{30,}"),
    ("private key", r"-----BEGIN (?:[A-Z0-9]+ )*PRIVATE KEY(?: BLOCK)?-----"),
    ("password in a URL", r"\b[a-z][a-z0-9+.-]*://[^\s/:@'\x22<>${}]+:[^\s/@'\x22<>${}]{3,}@[A-Za-z0-9]"),
];

/// Something that looks like a credential.
#[derive(Serialize, Debug, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Finding {
    /// Tells it apart from others and stays the same when lines move: a hash of what it is, the
    /// file and the value. What dismissing one remembers.
    pub id: String,
    /// What it looks like ("GitHub token").
    pub kind: String,
    /// The file.
    pub path: String,
    /// The line in the file as the commit has it.
    pub line: usize,
    /// The commit that adds it.
    pub commit: String,
    /// The start of the value; the rest is masked.
    pub excerpt: String,
}

/// The rules, compiled.
pub struct Scanner(Vec<(&'static str, Regex)>);

impl Scanner {
    /// Compile every rule.
    pub fn new() -> Self {
        let rule = |(kind, shape): &(&'static str, &str)| (*kind, Regex::new(shape).expect("a valid rule"));
        Self(RULES.iter().map(rule).collect())
    }

    /// What `text`, line `line` of `path` in `commit`, holds.
    pub fn line(&self, text: &str, path: &str, line: usize, commit: &str) -> Vec<Finding> {
        self.0
            .iter()
            .flat_map(|(kind, shape)| shape.find_iter(text).map(move |m| (*kind, m.as_str())))
            .filter(|(_, value)| !is_placeholder(value))
            .map(|(kind, value)| Finding {
                id: fingerprint(kind, path, value),
                kind: kind.to_string(),
                path: path.to_string(),
                line,
                commit: commit.to_string(),
                excerpt: excerpt(kind, value),
            })
            .collect()
    }

    /// Where in `text`, a line of `path`, the finding with this id is.
    pub fn find(&self, text: &str, path: &str, id: &str) -> Option<std::ops::Range<usize>> {
        self.0
            .iter()
            .flat_map(|(kind, shape)| shape.find_iter(text).map(move |m| (*kind, m)))
            .find(|(kind, m)| fingerprint(kind, path, m.as_str()) == id)
            // That rule ends with the first character of the host, which is no part of the credential.
            .map(|(kind, m)| m.start()..m.end() - usize::from(kind == "password in a URL"))
    }
}

/// A made-up value as documentation uses them: it says so, or repeats one character.
fn is_placeholder(value: &str) -> bool {
    let upper = value.to_uppercase();
    let tail: Vec<char> = value.chars().rev().take(12).collect();
    upper.contains("EXAMPLE") || (tail.len() == 12 && tail.iter().all(|c| *c == tail[0] && *c != '-'))
}

fn excerpt(kind: &str, value: &str) -> String {
    match kind {
        "private key" => value.to_string(),
        "password in a URL" => format!("{}://***", value.split("://").next().unwrap_or_default()),
        _ => format!("{}***", value.chars().take(SHOWN).collect::<String>()),
    }
}

fn fingerprint(kind: &str, path: &str, value: &str) -> String {
    let hash = Sha256::digest(format!("{kind}\0{path}\0{value}").as_bytes());
    hash.iter().take(8).map(|b| format!("{b:02x}")).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Values are put together here, so that this file does not look like it leaks any.
    fn found(line: &str) -> Vec<(String, String)> {
        Scanner::new().line(line, "a.env", 1, "c").into_iter().map(|f| (f.kind, f.excerpt)).collect()
    }

    #[test]
    fn known_shapes_are_found_and_masked() {
        let body = "a1B2c3D4e5F6g7H8i9J0k1L2m3N4o5P6q7R8";
        let token = format!("TOKEN={}{body}", "ghp_");
        assert_eq!(found(&token), [("GitHub token".to_string(), "ghp_a1***".to_string())]);
        let url = format!("db = postgres://app:{}@db.internal/x", "hunter22");
        assert_eq!(found(&url), [("password in a URL".to_string(), "postgres://***".to_string())]);
        let key = format!("-----BEGIN {} KEY-----", "OPENSSH PRIVATE");
        assert_eq!(found(&key)[0].0, "private key");
        assert!(!format!("{:?}", Scanner::new().line(&token, "a", 1, "c")).contains(body));
    }

    #[test]
    fn ordinary_lines_and_placeholders_are_not() {
        for line in [
            "https://example.com/path?user=a@b.c",
            "http://localhost:1420/@vite/client",
            "postgres://$USER:${PASSWORD}@host/db",
            "const ghp_ = 'prefix';",
            &format!("{}IOSFODNN7EXAMPLE", "AKIA"),
            &format!("{}{}", "ghp_", "x".repeat(36)),
        ] {
            assert_eq!(found(line), [], "{line}");
        }
    }

    #[test]
    fn a_dismissed_value_stays_dismissed_when_its_line_moves() {
        let line = format!("{}{}", "glpat-", "a1B2c3D4e5F6g7H8i9J0");
        let s = Scanner::new();
        let id = |path: &str, at: usize| s.line(&line, path, at, "c")[0].id.clone();
        assert_eq!(id("a", 1), id("a", 90));
        assert_ne!(id("a", 1), id("b", 1));
    }
}
