//! The platforms the app signs in to in the browser, and the public client IDs it does that with.
//!
//! A client ID says which app is asking; it is no secret. An empty one means the app is not
//! registered there: the page then offers an access token instead. How to register is in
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
    /// Bitbucket Cloud: bitbucket.org only.
    Bitbucket,
    /// Azure DevOps: dev.azure.com only.
    Azure,
}

impl Software {
    /// Reads `github`, `gitlab`, `gitea`, `bitbucket` or `azure`.
    pub fn parse(s: &str) -> Option<Self> {
        match s.trim().to_lowercase().as_str() {
            "github" => Some(Self::Github),
            "gitlab" => Some(Self::Gitlab),
            "gitea" => Some(Self::Gitea),
            "bitbucket" => Some(Self::Bitbucket),
            "azure" => Some(Self::Azure),
            _ => None,
        }
    }

    /// The forge layer's kind, when it knows this software.
    pub fn kind(self) -> Option<Kind> {
        match self {
            Self::Github => Some(Kind::Github),
            Self::Gitlab => Some(Kind::Gitlab),
            Self::Gitea | Self::Bitbucket | Self::Azure => None,
        }
    }

    /// Whether its sign-ins run out after an hour or two and have to be renewed.
    pub fn renews(self) -> bool {
        matches!(self, Self::Gitlab | Self::Gitea)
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

const PLATFORMS: [Platform; 6] = [
    Platform { id: "github", label: "GitHub", host: "github.com", software: Software::Github, client_id: "Ov23lijEhyYoITfvGabI" },
    Platform { id: "gitlab", label: "GitLab", host: "gitlab.com", software: Software::Gitlab, client_id: "f894495341388f4638e3cd6fa36b46a9105a3f1d25fc40e35b7215db75aa9c94" },
    // These two sign in with an access token only: Bitbucket wants a secret that an app cannot keep,
    // and Azure DevOps shuts out personal accounts and, mostly, other organizations' users.
    Platform { id: "bitbucket", label: "Bitbucket", host: "bitbucket.org", software: Software::Bitbucket, client_id: "" },
    Platform { id: "azure", label: "Azure DevOps", host: "dev.azure.com", software: Software::Azure, client_id: "" },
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
    let api = of(host).and_then(|p| p.set("API"));
    let web = || of(host).map_or_else(|| format!("https://{host}"), |p| p.web());
    match (software, software.kind()) {
        (_, Some(kind)) => Host { name: host.into(), kind }.api_base(),
        (Software::Bitbucket, _) => api.unwrap_or_else(|| "https://api.bitbucket.org/2.0".into()),
        (Software::Azure, _) => api.unwrap_or_else(|| format!("https://{host}")),
        _ => format!("{}/api/v1", web()),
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
