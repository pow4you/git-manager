//! Masks credentials in text before it is logged or shown in a log view.
//!
//! Everything that leaves the app through a log (git arguments, git output, HTTP URLs, error
//! messages) passes through [`secrets`] first. It masks:
//!
//! - the user info of a URL: `https://user:token@github.com/x` becomes
//!   `https://***@github.com/x`;
//! - GitHub and GitLab tokens by their prefix (`ghp_…`, `github_pat_…`, `glpat-…`), wherever
//!   they appear;
//! - the rest of a line after `Authorization:`, `Bearer ` or `Basic ` (as in
//!   `http.extraheader`);
//! - `password=…` lines, as `git credential fill` prints them;
//! - the value of URL query parameters whose name says credential (`?access_token=…`,
//!   `&private_token=…`, `?sig=…`).
//!
//! The masking is deliberately greedy: a false positive costs a few characters of log, a false
//! negative leaks a credential.

/// What a masked secret is replaced with.
pub const MASK: &str = "***";

/// Token prefixes that mark a credential on their own, wherever they appear.
const TOKEN_PREFIXES: &[&str] = &[
    "github_pat_",
    "ghp_",
    "gho_",
    "ghu_",
    "ghs_",
    "ghr_",
    "glpat-",
];

/// Header names after which the rest of the line is a credential (compared case-insensitively).
const HEADER_KEYS: &[&str] = &["authorization:", "proxy-authorization:"];

/// Auth schemes whose next word is a credential when it looks like one (8+ chars, no spaces).
const SCHEMES: &[&str] = &["bearer ", "basic ", "token "];

/// Return `text` with every credential masked (see the module docs for what counts).
pub fn secrets(text: &str) -> String {
    text.split_inclusive('\n')
        .map(mask_line)
        .collect::<Vec<_>>()
        .concat()
}

/// Join git arguments into one masked string, quoting arguments that contain spaces.
pub fn args(args: &[&str]) -> String {
    let joined = args
        .iter()
        .map(|a| {
            if a.is_empty() || a.contains(char::is_whitespace) {
                format!("\"{a}\"")
            } else {
                (*a).to_string()
            }
        })
        .collect::<Vec<_>>()
        .join(" ");
    secrets(&joined)
}

/// Shorten `text` to at most `max` bytes (on a char boundary), noting how much was cut.
pub fn truncate(text: &str, max: usize) -> String {
    if text.len() <= max {
        return text.to_string();
    }
    let mut end = max;
    while !text.is_char_boundary(end) {
        end -= 1;
    }
    format!("{}… [{} more bytes]", &text[..end], text.len() - end)
}

/// Mask one line (with its newline, if any).
fn mask_line(line: &str) -> String {
    let (body, newline) = match line.strip_suffix('\n') {
        Some(b) => (b, "\n"),
        None => (line, ""),
    };
    if body.trim_start().starts_with("password=") {
        let indent = &body[..body.len() - body.trim_start().len()];
        return format!("{indent}password={MASK}{newline}");
    }
    let mut out = mask_headers(body);
    out = mask_url_userinfo(&out);
    out = mask_token_prefixes(&out);
    out = mask_query_params(&out);
    out.push_str(newline);
    out
}

/// Mask the rest of the line after a header name, and the word after an auth scheme.
fn mask_headers(line: &str) -> String {
    let lower = line.to_ascii_lowercase();
    let header = HEADER_KEYS
        .iter()
        .filter_map(|k| lower.find(k).map(|i| i + k.len()))
        .min();
    if let Some(end) = header
        && !line[end..].trim().is_empty()
    {
        let space = if line[..end].ends_with(' ') { "" } else { " " };
        return format!("{}{space}{MASK}", &line[..end]);
    }
    let mut out = line.to_string();
    for scheme in SCHEMES {
        let mut from = 0;
        loop {
            let lower = out.to_ascii_lowercase();
            let Some(i) = lower[from..].find(scheme).map(|i| i + from + scheme.len()) else {
                break;
            };
            let len = out[i..].find(char::is_whitespace).unwrap_or(out.len() - i);
            if len >= 8 && &out[i..i + len] != MASK {
                out.replace_range(i..i + len, MASK);
                from = i + MASK.len();
            } else {
                from = i;
            }
        }
    }
    out
}

/// Mask `user:password@` in every `scheme://user:password@host` of the line.
fn mask_url_userinfo(line: &str) -> String {
    let mut out = String::with_capacity(line.len());
    let mut rest = line;
    while let Some(i) = rest.find("://") {
        let start = i + 3;
        out.push_str(&rest[..start]);
        rest = &rest[start..];
        // The authority ends at the first '/', whitespace, quote or end of line.
        let end = rest
            .find(|c: char| c == '/' || c.is_whitespace() || c == '"' || c == '\'')
            .unwrap_or(rest.len());
        let authority = &rest[..end];
        if let Some(at) = authority.rfind('@') {
            out.push_str(MASK);
            out.push_str(&authority[at..]);
        } else {
            out.push_str(authority);
        }
        rest = &rest[end..];
    }
    out.push_str(rest);
    out
}

/// Words that mark a URL query parameter as a credential when its name contains one.
const QUERY_KEYS: &[&str] = &[
    "token", "password", "passwd", "secret", "key", "sig", "auth",
];

/// Mask the value of every `?name=value` or `&name=value` whose name contains one of
/// [`QUERY_KEYS`] (case-insensitively).
fn mask_query_params(line: &str) -> String {
    let mut out = String::with_capacity(line.len());
    let mut rest = line;
    while let Some(i) = rest.find(['?', '&']) {
        out.push_str(&rest[..=i]);
        rest = &rest[i + 1..];
        let Some(eq) = rest.find('=') else { break };
        let name = &rest[..eq];
        let is_name = !name.is_empty()
            && name
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-' || c == '.');
        let lower = name.to_ascii_lowercase();
        if !is_name || !QUERY_KEYS.iter().any(|k| lower.contains(k)) {
            continue;
        }
        let value_len = rest[eq + 1..]
            .find(|c: char| c == '&' || c == '#' || c.is_whitespace() || c == '"' || c == '\'')
            .unwrap_or(rest.len() - eq - 1);
        out.push_str(&rest[..=eq]);
        if value_len > 0 {
            out.push_str(MASK);
        }
        rest = &rest[eq + 1 + value_len..];
    }
    out.push_str(rest);
    out
}

/// Mask the body of every token that starts with a known prefix, keeping the prefix.
fn mask_token_prefixes(line: &str) -> String {
    let mut out = line.to_string();
    for prefix in TOKEN_PREFIXES {
        let mut from = 0;
        while let Some(i) = out[from..].find(prefix).map(|i| i + from) {
            // Only at a word start: `xghp_` is not a token.
            let at_word_start = out[..i]
                .chars()
                .next_back()
                .is_none_or(|c| !c.is_ascii_alphanumeric() && c != '_');
            let body_start = i + prefix.len();
            let body_len = out[body_start..]
                .find(|c: char| !(c.is_ascii_alphanumeric() || c == '_'))
                .unwrap_or(out.len() - body_start);
            if at_word_start && body_len >= 8 {
                out.replace_range(body_start..body_start + body_len, MASK);
                from = body_start + MASK.len();
            } else {
                from = body_start;
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn masks_url_user_info() {
        assert_eq!(
            secrets("fetch https://me:ghsecret@github.com/a/b.git done"),
            "fetch https://***@github.com/a/b.git done"
        );
        assert_eq!(
            secrets("https://oauth2@gitlab.com/x"),
            "https://***@gitlab.com/x"
        );
        // No user info, nothing to mask; an @ in the path is not user info.
        assert_eq!(
            secrets("https://github.com/a/b@c"),
            "https://github.com/a/b@c"
        );
        assert_eq!(secrets("git@github.com:a/b.git"), "git@github.com:a/b.git");
    }

    #[test]
    fn masks_tokens_by_prefix() {
        assert_eq!(
            secrets("using ghp_abcdefghijklmnop1234 now"),
            "using ghp_*** now"
        );
        assert_eq!(
            secrets("github_pat_11ABCDEFG0123456789_abcdef"),
            "github_pat_***"
        );
        assert_eq!(secrets("glpat-abcdefghij12"), "glpat-***");
        // Too short, or inside a word: not a token.
        assert_eq!(secrets("ghp_x"), "ghp_x");
        assert_eq!(secrets("xghp_abcdefghijkl"), "xghp_abcdefghijkl");
    }

    #[test]
    fn masks_headers_and_passwords() {
        assert_eq!(
            secrets("-c http.extraheader=AUTHORIZATION: basic dXNlcjpwYXNz"),
            "-c http.extraheader=AUTHORIZATION: ***"
        );
        assert_eq!(secrets("Bearer abc.def.ghi"), "Bearer ***");
        // Ordinary words after a scheme name stay.
        assert_eq!(secrets("basic auth failed"), "basic auth failed");
        assert_eq!(
            secrets("protocol=https\nhost=github.com\nusername=me\npassword=hunter2\n"),
            "protocol=https\nhost=github.com\nusername=me\npassword=***\n"
        );
    }

    #[test]
    fn masks_credential_query_params() {
        assert_eq!(
            secrets("fetch https://host/r.git?access_token=abc123&ref=main done"),
            "fetch https://host/r.git?access_token=***&ref=main done"
        );
        assert_eq!(
            secrets("GET /api?page=2&private_token=xyz"),
            "GET /api?page=2&private_token=***"
        );
        // Other parameters, and a ? that starts no parameter, stay.
        assert_eq!(
            secrets("https://host/x?page=2&per_page=100"),
            "https://host/x?page=2&per_page=100"
        );
        assert_eq!(secrets("what? & why"), "what? & why");
    }

    #[test]
    fn joins_and_quotes_args() {
        assert_eq!(
            args(&["commit", "-m", "two words", ""]),
            "commit -m \"two words\" \"\""
        );
        assert_eq!(
            args(&["push", "https://u:p@host/r", "main"]),
            "push https://***@host/r main"
        );
    }

    #[test]
    fn truncates_on_char_boundaries() {
        assert_eq!(truncate("short", 10), "short");
        assert_eq!(truncate("ääää", 3), "ä… [6 more bytes]");
    }
}
