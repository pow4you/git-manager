//! Accounts: profiles, which one a repository uses, and signing in. See
//! [`crate::services::accounts`].

use tauri::State;

use crate::blocking;
use crate::services::AppServices;
use crate::services::accounts::platforms::{self, Offered};
use crate::services::accounts::{Identity, Profile, keep, oauth, sign_in};
use crate::services::forge::NewAccount;

/// Sign in to an account on `host` (empty: github.com) through Git Credential Manager and
/// return the account.
#[tauri::command]
pub async fn add_forge_account(
    services: State<'_, AppServices>,
    host: Option<String>,
    login: String,
) -> Result<NewAccount, String> {
    let ctx = services.anywhere();
    blocking(move || sign_in::add_account(&ctx, host.as_deref().unwrap_or(""), &login)).await
}

/// The platforms with a button on the Accounts page.
#[tauri::command]
pub fn login_platforms() -> Vec<Offered> {
    platforms::offered()
}

/// Begin signing in on `host` in the browser: the page to open, and the code to enter there.
#[tauri::command]
pub async fn start_login(services: State<'_, AppServices>, host: String) -> Result<oauth::Started, String> {
    let ctx = services.anywhere();
    blocking(move || Ok(oauth::start(&ctx, &host)?)).await
}

/// Wait until the sign-in `id` is done in the browser and return the account.
#[tauri::command]
pub async fn finish_login(services: State<'_, AppServices>, id: u64) -> Result<NewAccount, String> {
    let ctx = services.anywhere();
    blocking(move || Ok(oauth::finish(&ctx, id)?)).await
}

/// Stop waiting for the sign-in `id`.
#[tauri::command]
pub fn cancel_login(services: State<'_, AppServices>, id: u64) {
    oauth::cancel(&services.anywhere(), id);
}

/// Sign in with an access token on `host`, which runs `software` (github, gitlab, gitea,
/// bitbucket or azure); on Azure DevOps for one `organization`.
#[tauri::command]
pub async fn token_login(
    services: State<'_, AppServices>,
    host: String,
    software: String,
    token: String,
    organization: String,
) -> Result<NewAccount, String> {
    let ctx = services.anywhere();
    blocking(move || Ok(sign_in::with_token(&ctx, &host, &software, &token, &organization)?)).await
}

/// Forget the sign-in of an account, also in git's credential helper.
#[tauri::command]
pub async fn sign_out(services: State<'_, AppServices>, host: String, login: String) -> Result<(), String> {
    let ctx = services.anywhere();
    blocking(move || {
        keep::sign_out(&ctx, &host, &login);
        Ok(())
    })
    .await
}

/// The ids of the profiles whose account is signed in.
#[tauri::command]
pub async fn signed_in_profiles(services: State<'_, AppServices>) -> Result<Vec<String>, String> {
    let (ctx, accounts) = (services.anywhere(), services.accounts()?);
    blocking(move || accounts.signed_in(&ctx)).await
}

/// The saved profiles (name, email and a GitHub or GitLab login).
#[tauri::command]
pub async fn list_profiles(services: State<'_, AppServices>) -> Result<Vec<Profile>, String> {
    let accounts = services.accounts()?;
    blocking(move || accounts.list()).await
}

/// Add a profile (empty id) or replace the one with the same id; returns the list.
#[tauri::command]
pub async fn save_profile(
    services: State<'_, AppServices>,
    profile: Profile,
) -> Result<Vec<Profile>, String> {
    let accounts = services.accounts()?;
    blocking(move || accounts.save(profile)).await
}

/// Delete a profile; returns the list.
#[tauri::command]
pub async fn delete_profile(
    services: State<'_, AppServices>,
    id: String,
) -> Result<Vec<Profile>, String> {
    let accounts = services.accounts()?;
    blocking(move || accounts.delete(&id)).await
}

/// The identity the repository commits with, and the profile it matches.
#[tauri::command]
pub async fn repo_identity(
    services: State<'_, AppServices>,
    repo: String,
) -> Result<Identity, String> {
    let (accounts, ctx) = (services.accounts()?, services.repo(repo));
    blocking(move || accounts.identity(&ctx)).await
}

/// Make the repository use a profile, written to the repository's own config.
#[tauri::command]
pub async fn use_profile(
    services: State<'_, AppServices>,
    repo: String,
    id: String,
) -> Result<Identity, String> {
    let (accounts, ctx) = (services.accounts()?, services.repo(repo));
    blocking(move || accounts.use_profile(&ctx, &id)).await
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::commands::testing::{App, invoke};
    use crate::checks::test_git::sh;
    use serde_json::{Value, json};

    /// Saves, uses and deletes a profile. Signing in needs Git Credential Manager and a host,
    /// so only its refusals are checked: they come before either is asked.
    #[test]
    fn the_frontend_reaches_the_accounts_service() {
        let root =
            std::env::temp_dir().join(format!("git-manager-cmd-accounts-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let dir = root.join("repo");
        std::fs::create_dir_all(&dir).unwrap();
        sh(&dir, &["init", "-q", "-b", "main"]);
        let repo = dir.to_string_lossy().to_string();
        let app = App::with(
            AppServices::with_config_dir(root.join("config")),
            tauri::generate_handler![
                add_forge_account,
                list_profiles,
                save_profile,
                delete_profile,
                repo_identity,
                use_profile,
            ],
        );
        let profile = |label: &str| {
            json!({ "profile": {
                "id": "", "label": label, "name": "Demo Name",
                "email": "demo@example.invalid", "login": "demo-login", "host": "github.com",
            } })
        };

        assert_eq!(invoke(&app, "list_profiles", json!({})), Ok(json!([])));
        let list = invoke(&app, "save_profile", profile("Work")).unwrap();
        assert_eq!(list[0]["id"], json!("p1"));
        assert_eq!(
            invoke(&app, "save_profile", profile("")),
            Err(json!("Give the profile a label."))
        );

        let id = invoke(&app, "repo_identity", json!({ "repo": repo })).unwrap();
        assert_eq!(id["profile"], Value::Null);
        let id = invoke(&app, "use_profile", json!({ "repo": repo, "id": "p1" })).unwrap();
        assert_eq!(id["profile"], json!("p1"));
        assert_eq!(id["email"]["scope"], json!("local"));
        assert_eq!(
            sh(&dir, &["config", "--local", "user.email"]),
            "demo@example.invalid"
        );

        assert_eq!(
            invoke(&app, "delete_profile", json!({ "id": "p1" })),
            Ok(json!([]))
        );
        assert_eq!(
            invoke(&app, "use_profile", json!({ "repo": repo, "id": "p1" })),
            Err(json!("That profile no longer exists."))
        );
        assert_eq!(
            invoke(
                &app,
                "add_forge_account",
                json!({ "host": "", "login": "not a login" })
            ),
            Err(json!("\"not a login\" is not a login."))
        );
        drop(app);
        let _ = std::fs::remove_dir_all(&root);
    }
}
