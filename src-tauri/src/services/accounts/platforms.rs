//! The platforms the app signs in to in the browser, and the public client IDs it does that with.
//!
//! A client ID says which app is asking; it is no secret. An empty one means the app is not
//! registered there yet: the page then offers an access token instead. How to register is in
//! `docs/browser-login.md`.

use serde::Serialize;

use crate::core::repo_ctx::RepoCtx;
use crate::services::forge::{self, Host, Kind};

/// What runs on a host, as far as signing in goes. Pull requests and the rest of the forge layer
/// know only GitHub and GitLab ([`Kind`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Software {
    Github,
    Gitlab,
    /// Gitea and Forgejo.
    Gitea,
}

impl Software {
    /// Reads `github`, `gitlab` or `gitea`.
    pub fn parse(s: &str) -> Option<Self> {
        match s.trim().to_lowercase().as_str() {
            "github" => Some(Self::Github),
            "gitlab" => Some(Self::Gitlab),
            "gitea" => Some(Self::Gitea),
            _ => None,
        }
    }

    /// The forge layer's kind, when it knows this software.
    pub fn kind(self) -> Option<Kind> {
        match self {
            Self::Github => Some(Kind::Github),
            Self::Gitlab => Some(Kind::Gitlab),
            Self::Gitea => None,
        }
    }

    /// Whether its sign-ins run out after an hour or two and have to be renewed.
    pub fn renews(self) -> bool {
        self != Self::Github
    }
}

/// A platform with a button on the Accounts page.
#[derive(Clone, Debug)]
pub struct Platform {
    /// Names its icon and its variables for tests.
    pub id: &'static str,
    pub label: &'static str,
    pub host: &'static str,
    pub software: Software,
    client_id: &'static str,
}

const PLATFORMS: [Platform; 4] = [
    Platform { id: "github", label: "GitHub", host: "github.com", software: Software::Github, client_id: "Ov23lijEhyYoITfvGabI" },
    Platform { id: "gitlab", label: "GitLab", host: "gitlab.com", software: Software::Gitlab, client_id: "" },
    Platform { id: "codeberg", label: "Codeberg", host: "codeberg.org", software: Software::Gitea, client_id: "" },
    Platform { id: "gitea", label: "Gitea", host: "gitea.com", software: Software::Gitea, client_id: "" },
];

impl Platform {
    /// `GIT_MANAGER_<ID>_<what>`, for trying a registration or a stub without a build.
    fn set(&self, what: &str) -> Option<String> {
        let name = format!("GIT_MANAGER_{}_{what}", self.id.to_uppercase());
        std::env::var(name).ok().filter(|v| !v.is_empty())
    }

    /// The app's client ID there, once it is registered.
    pub fn client_id(&self) -> Option<String> {
        self.set("CLIENT_ID")
            .or_else(|| (!self.client_id.is_empty()).then(|| self.client_id.to_string()))
    }

    /// Where its sign-in pages are.
    pub fn web(&self) -> String {
        self.set("LOGIN").unwrap_or_else(|| format!("https://{}", self.host))
    }
}

/// The platform on this host.
pub fn of(host: &str) -> Option<Platform> {
    PLATFORMS.into_iter().find(|p| p.host.eq_ignore_ascii_case(host.trim()))
}

/// The platforms whose sign-ins have to be renewed.
pub fn renewing() -> impl Iterator<Item = Platform> {
    PLATFORMS.into_iter().filter(|p| p.software.renews())
}

/// What runs on `host`: a platform here, or a rule from Settings.
pub fn software(ctx: &RepoCtx, host: &str) -> Option<Software> {
    if let Some(p) = of(host) {
        return Some(p.software);
    }
    match forge::kind_of(ctx, host) {
        Some(Kind::Github) => Some(Software::Github),
        Some(Kind::Gitlab) => Some(Software::Gitlab),
        None => forge::is_gitea(ctx, host).then_some(Software::Gitea),
    }
}

/// The API of `host`.
pub fn api(host: &str, software: Software) -> String {
    match software.kind() {
        Some(kind) => Host { name: host.into(), kind }.api_base(),
        None => {
            let web = of(host).map_or_else(|| format!("https://{host}"), |p| p.web());
            format!("{web}/api/v1")
        }
    }
}

/// A platform as the page shows it.
#[derive(Serialize, Debug, Clone)]
#[serde(rename_all = "camelCase")]
pub struct Offered {
    pub id: &'static str,
    pub label: &'static str,
    pub host: &'static str,
    /// Signing in in the browser works in this build.
    pub ready: bool,
}

pub fn offered() -> Vec<Offered> {
    PLATFORMS
        .iter()
        .map(|p| Offered { id: p.id, label: p.label, host: p.host, ready: p.client_id().is_some() })
        .collect()
}
