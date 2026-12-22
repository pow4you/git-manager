//! Remotes: the list, the main one, choosing another and removing one. See `README.md`.

use serde::Serialize;

use crate::core::repo_ctx::RepoCtx;

/// The config key that names the main remote. It is git's own: `git switch <name>` also takes the
/// branch from this remote when several have one of that name.
const MAIN: &str = "checkout.defaultRemote";

/// One remote, for its menu.
#[derive(Serialize, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Remote {
    pub name: String,
    /// The address git fetches from (after `insteadOf`), without a password.
    pub url: String,
    /// The main remote (see [`main`]).
    pub main: bool,
    /// How many of its branches are known here.
    pub branches: usize,
    /// Local branches whose upstream is on it.
    pub tracked_by: Vec<String>,
}

/// The main remote: the one chosen, else `origin`, else the first by name.
pub fn main(ctx: &RepoCtx) -> Option<String> {
    let pattern = r"^(checkout\.defaultremote|remote\..+\.url)$";
    let out = ctx.try_run(&["config", "--get-regexp", pattern])?;
    pick_main(&out)
}

/// The remote chosen as the main one, if any. It may be gone.
pub fn chosen(ctx: &RepoCtx) -> Option<String> {
    ctx.try_run(&["config", "--get", MAIN])
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
}

/// [`main`] from `git config --get-regexp` output.
fn pick_main(config: &str) -> Option<String> {
    let mut chosen = None;
    let mut names = Vec::new();
    for line in config.lines() {
        let (key, value) = line.split_once(' ').unwrap_or((line, ""));
        if key == "checkout.defaultremote" {
            chosen = Some(value.trim());
        } else if let Some(name) = key
            .strip_prefix("remote.")
            .and_then(|k| k.strip_suffix(".url"))
        {
            names.push(name);
        }
    }
    names.sort();
    let named = |n: &str| names.iter().find(|x| **x == n);
    chosen
        .and_then(named)
        .or_else(|| named("origin"))
        .or(names.first())
        .map(|n| n.to_string())
}

/// The default branch of the main remote, as its `HEAD` says: `origin/main`.
pub fn head_of_main(ctx: &RepoCtx) -> Option<String> {
    let head = format!("refs/remotes/{}/HEAD", main(ctx)?);
    ctx.try_run(&["symbolic-ref", "--quiet", "--short", &head])
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
}

/// An address without the password in it, if there is one.
fn without_password(url: &str) -> String {
    let Some((scheme, rest)) = url.split_once("://") else {
        return url.to_string();
    };
    let end = rest.find('/').unwrap_or(rest.len());
    match rest[..end].rsplit_once('@') {
        Some((user, host)) if user.contains(':') => {
            let user = user.split(':').next().unwrap_or_default();
            let at = if user.is_empty() { "" } else { "@" };
            format!("{scheme}://{user}{at}{host}{}", &rest[end..])
        }
        _ => url.to_string(),
    }
}

/// The names and fetch addresses in `git remote -v` output.
fn parse(out: &str) -> Vec<(String, String)> {
    out.lines()
        .filter_map(|line| {
            let (name, rest) = line.split_once('\t')?;
            // "<url> (fetch)", in a partial clone followed by its filter: "[blob:none]".
            let (url, _) = rest.rsplit_once(" (fetch)")?;
            Some((name.to_string(), url.to_string()))
        })
        .collect()
}

/// Every remote, by name.
pub fn list(ctx: &RepoCtx) -> Result<Vec<Remote>, String> {
    let main = main(ctx);
    let tracking = ctx.run(&[
        "for-each-ref",
        "--format=%(refname:lstrip=2)%1f%(upstream:remotename)",
        "refs/heads",
    ])?;
    let tracking: Vec<(&str, &str)> = tracking
        .lines()
        .filter_map(|l| l.split_once('\x1f'))
        .collect();
    parse(&ctx.run(&["remote", "-v"])?)
        .into_iter()
        .map(|(name, url)| {
            let folder = format!("refs/remotes/{name}/");
            let known = ctx.run(&["for-each-ref", "--format=%(symref)", &folder])?;
            Ok(Remote {
                url: without_password(&url),
                main: main.as_deref() == Some(&name),
                // Its HEAD is no branch.
                branches: known.lines().filter(|symref| symref.is_empty()).count(),
                tracked_by: tracking
                    .iter()
                    .filter(|(_, remote)| *remote == name)
                    .map(|(branch, _)| branch.to_string())
                    .collect(),
                name,
            })
        })
        .collect()
}

/// Fails when there is no remote of this name.
fn check(ctx: &RepoCtx, name: &str) -> Result<(), String> {
    let known = ctx.run(&["remote"])?.lines().any(|r| r == name);
    known
        .then_some(())
        .ok_or_else(|| format!("There is no remote named {name}."))
}

/// Make `name` the main remote.
pub fn set_main(ctx: &RepoCtx, name: &str) -> Result<String, String> {
    let _lane = ctx.write_lane();
    check(ctx, name)?;
    ctx.run(&["config", "--local", MAIN, name])?;
    Ok(format!("{name} is the main remote now."))
}

/// Remove a remote: its address, its settings and what is known of its branches. Nothing changes
/// on the remote itself, and local branches stay, without an upstream.
pub fn remove(ctx: &RepoCtx, name: &str) -> Result<String, String> {
    let _lane = ctx.write_lane();
    check(ctx, name)?;
    ctx.run(&["remote", "remove", name])?;
    // Fetched heads of its requests (`forge::requests`), which git does not know belong to it.
    let requests = ctx.run(&[
        "for-each-ref",
        "--format=delete %(refname)",
        &format!("refs/pull/{name}/"),
    ])?;
    if !requests.is_empty() {
        ctx.run_with_input(&["update-ref", "--stdin"], requests.as_bytes())?;
    }
    let chosen = ctx.try_run(&["config", "--local", "--get", MAIN]);
    if chosen.is_some_and(|c| c.trim() == name) {
        ctx.run(&["config", "--local", "--unset-all", MAIN])?;
    }
    Ok(format!("Removed the remote {name}."))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_chosen_remote_is_the_main_one_while_it_exists() {
        let two = "remote.origin.url https://a.example/x.git\nremote.backup.url /srv/x.git\n";
        assert_eq!(pick_main(two).as_deref(), Some("origin"));
        let chosen = format!("{two}checkout.defaultremote backup\n");
        assert_eq!(pick_main(&chosen).as_deref(), Some("backup"));
        let gone = format!("{two}checkout.defaultremote gone\n");
        assert_eq!(pick_main(&gone).as_deref(), Some("origin"));
        // Neither chosen nor `origin`: the first by name. A name may have dots.
        let others = "remote.up.stream.url /b\nremote.fork.url /a\n";
        assert_eq!(pick_main(others).as_deref(), Some("fork"));
        assert_eq!(pick_main("remote.up.stream.url /b").as_deref(), Some("up.stream"));
        assert_eq!(pick_main(""), None);
    }

    #[test]
    fn addresses_come_without_a_password() {
        for (url, shown) in [
            ("https://lea:secret@a.example/x.git", "https://lea@a.example/x.git"),
            ("https://:secret@a.example/x.git", "https://a.example/x.git"),
            ("https://lea@a.example/x.git", "https://lea@a.example/x.git"),
            ("https://a.example:8080/x@y.git", "https://a.example:8080/x@y.git"),
            ("git@a.example:lea/x.git", "git@a.example:lea/x.git"),
            ("C:/repos/x.git", "C:/repos/x.git"),
        ] {
            assert_eq!(without_password(url), shown);
        }
    }

    #[test]
    fn fetch_addresses_are_read_from_the_list() {
        let out = "a\thttps://x/y.git (fetch) [blob:none]\na\thttps://x/push.git (push)\nb\tC:/my repo (fetch)\nb\tC:/my repo (push)\n";
        let pair = |a: &str, b: &str| (a.to_string(), b.to_string());
        assert_eq!(parse(out), [pair("a", "https://x/y.git"), pair("b", "C:/my repo")]);
    }
}
