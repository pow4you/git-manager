# Browser login: registering Git Manager

Each platform has to know the app once. Until then its button offers an access token instead. All
of these are free, take about two minutes each, and give a **client ID**, which is public. The app needs
no secret: if a platform shows you one, do not put it anywhere.

Put each ID in `PLATFORMS` in `src-tauri/src/services/accounts/platforms.rs` (`client_id: ""`) and
build. Codeberg and Gitea are separate registrations.

## GitHub (done 2026-12-24)

1. Open <https://github.com/settings/applications/new>.
2. Name: `Git Manager`. Homepage: the repository's page. Redirect URI: `http://127.0.0.1/`
   (signing in with a code does not use it), without wildcard matching.
3. Tick **Enable Device Flow** (without it, signing in fails).
4. Register, and copy the **Client ID**.

Organizations can block apps they have not approved; their owners approve it on GitHub.

## GitLab (done 2026-12-24)

1. Open <https://gitlab.com/-/user_settings/applications> and add a new application.
2. Name: `Git Manager`. Redirect URI: `http://127.0.0.1/`.
3. Untick **Confidential**.
4. Scopes: `api` and `write_repository`, nothing else. Leave the device authorization grant off.
5. Save, and copy the **Application ID**.

## Codeberg and Gitea (after 1.0.0)

Until they are registered they stand with the access-token logins on the Accounts page, and move up by
themselves once they have a client ID.

1. Open <https://codeberg.org/user/settings/applications> (or <https://gitea.com/user/settings/applications>).
2. Under OAuth2 applications: name `Git Manager`, redirect URI `http://127.0.0.1/`.
3. Untick **Confidential client**.
4. Create it, and copy the **Client ID**.

## Bitbucket and Azure DevOps: access tokens only

Nothing to register. Both could sign in in the browser, but not well (checked 2026-12-24):

- **Bitbucket** asks for the app's secret, which anyone could read out of the app.
- **Azure DevOps** goes through Microsoft Entra, which does not let personal Microsoft accounts in, and
  may stop people outside our own organization until Microsoft has verified us as a company.

An Azure DevOps account in the app is one organization, because access tokens there are made for one.

## Trying an ID without building

Start the app with `GIT_MANAGER_GITHUB_CLIENT_ID` (or `_GITLAB_`, `_CODEBERG_`, `_GITEA_`) set:

```bash
GIT_MANAGER_GITHUB_CLIENT_ID=your-id pnpm tauri dev
```

## How it works

- GitHub shows a code to enter (device flow). The others send the browser back to a port on
  `127.0.0.1` that the app listens on (authorization code with PKCE).
- The token goes to git's credential helper: the Keychain on a Mac. Git in a terminal uses it too.
- GitLab, Codeberg and Gitea sign-ins run out after an hour or two. The app renews them before it uses
  them; git in a terminal may ask again when the app has not run for a while.
