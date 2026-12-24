# Browser login and a clearer Accounts page

Status: waiting for approval.

## Why

On a Mac without Git Credential Manager (GCM), signing in fails with "could not read Username …
terminal prompts disabled", and the Accounts page does not say what to do. Signing in should take
one obvious button per platform, with nothing extra to install.

This reverses "no OAuth app" (PLAN.md, 2026-12-09). "The app stores no token itself" stays: tokens go
to git's configured credential helper (`git credential approve`), so git in the terminal has them too.

## The page

```
Accounts

Connect an account
Choose where your code lives. Your browser opens to sign you in.

  [icon GitHub]        [icon GitLab]        [icon Bitbucket]
  [icon Azure DevOps]  [icon Codeberg]      [icon AWS CodeCommit]

  > Use another server            (closed: address, platform, login)

Connected accounts
  [picture] lea   GitHub          Commits as Lea <…>    [Sign out] [Edit]

Commit identity
Name and email shown on your commits.
  > Add an identity without an account    (closed)
```

While waiting: "Enter this code on GitHub: **ABCD-1234**", with Copy, Open browser again and Cancel.
Afterwards the name and email are filled in, and one Save finishes it.

## Platforms

New platforms get sign-in for clone, fetch and push. Pull requests, pipelines and releases stay
GitHub and GitLab only.

| Platform | How | To register | Step |
|---|---|---|---|
| GitHub | Code entered in the browser (device flow), no secret | OAuth app | 1 |
| GitLab | Browser login; tokens last 2 hours, so the app renews them | OAuth app | 1 |
| Codeberg, Gitea, Forgejo | Browser login with PKCE, no secret | One app per public server | 1 |
| Bitbucket Cloud | Browser login; its documented flow needs a secret; tokens last 2 hours | OAuth consumer | 2 |
| Azure DevOps | Microsoft Entra login; work and school accounts only | Entra app | 2 |
| AWS CodeCommit | No platform login of this kind: guided setup of the AWS CLI's git helper | Nothing | 2 |

A platform's button appears once its client ID is in the build. Self-hosted servers go under "Use
another server": GCM if installed, else an access token, with a link to the page that makes one.

## Errors

Each says what happened and what to do, with a button that does it, and git's own text under Details.

- No way to sign in: "Git Manager can't sign in to {host} yet." Install helper / Use an access token.
- Code expired: "The code ran out before you finished." Get a new code.
- Refused in the browser: "You declined the sign-in on {platform}." Try again.
- Offline: "Can't reach {host}. Check your connection." Try again.
- No credential helper: "Git has nowhere safe to keep your sign-in." How to set one up.

They are chosen from error codes, never from git's wording.

## Also fixed

Save profile does nothing, silently, when no repository is open (`run` in
`src/viewmodels/accounts.ts`). Saving and deleting profiles will work without one.

## Approaches

1. **Built-in login (chosen).** Nothing to install; needs registrations and token renewal.
2. GCM behind a better button. Less work, but every Mac user installs it first.
3. Access tokens only. Simplest to build, hardest to use.

## Limits and calls made here

- "GitBucket" is read as Bitbucket. GitBucket, the self-hosted server, goes under "Use another server".
- With 2-hour tokens, git in a terminal may ask again after they expire; the app renews its own.
- A secret shipped in a desktop app is not really secret. Bitbucket's would come from the build, never
  the repository. Whether it accepts a login without one is checked before step 2.
- No client ID borrowed from another tool.
- To confirm while building: renewal tokens survive in each system's credential helper.

## Done when

Tests cover each flow against a stub server: success, declined, expired, offline, renewal, and that no
token reaches a log. Each platform is then signed in to once for real by the owner of the account.
