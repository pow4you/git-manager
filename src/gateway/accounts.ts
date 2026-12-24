// Gateway: Profiles and forge accounts.
import { invoke } from "@tauri-apps/api/core";

export interface Profile {
  id: string;
  label: string;
  name: string;
  email: string;
  login: string;
  /** The host the login is on, e.g. github.com or gitlab.com. */
  host: string;
}

export interface Setting {
  value: string | null;
  scope: string | null;
}

export interface Identity {
  name: Setting;
  email: Setting;
  login: Setting;
  /** The host whose login is read: the repository's forge, else github.com. */
  host: string;
  profile: string | null;
}

/** A platform with a button on the Accounts page. */
export interface Platform {
  id: "github" | "gitlab" | "codeberg" | "gitea";
  label: string;
  host: string;
  /** Signing in in the browser works in this build; else an access token does. */
  ready: boolean;
}

/** A sign-in that began: the page to open, and the code to enter there if there is one. */
export interface StartedLogin {
  id: number;
  url: string;
  code: string | null;
}

/** An account that was just signed in to, before it becomes a profile. */
export interface NewAccount {
  host: string;
  login: string;
  name: string;
  noreply: string;
  emails: string[];
}

export const accountsApi = {
  addForgeAccount: (host: string, login: string) => invoke<NewAccount>("add_forge_account", { host, login }),
  platforms: () => invoke<Platform[]>("login_platforms"),
  startLogin: (host: string) => invoke<StartedLogin>("start_login", { host }),
  finishLogin: (id: number) => invoke<NewAccount>("finish_login", { id }),
  cancelLogin: (id: number) => invoke<void>("cancel_login", { id }),
  tokenLogin: (host: string, software: string, token: string) => invoke<NewAccount>("token_login", { host, software, token }),
  signOut: (host: string, login: string) => invoke<void>("sign_out", { host, login }),
  listProfiles: () => invoke<Profile[]>("list_profiles"),
  saveProfile: (profile: Profile) => invoke<Profile[]>("save_profile", { profile }),
  deleteProfile: (id: string) => invoke<Profile[]>("delete_profile", { id }),
  repoIdentity: (repo: string) => invoke<Identity>("repo_identity", { repo }),
  useProfile: (repo: string, id: string) => invoke<Identity>("use_profile", { repo, id }),
};
