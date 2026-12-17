import { defineStore } from "pinia";
import { computed, ref } from "vue";
import type { Identity, Profile } from "@/api";
import { api, errorText } from "@/api";
import { t } from "@/i18n";
import { useGithubStore } from "./github";
import { useReposStore } from "./repos";

/** Settings, Accounts: the profiles (commit name, email and GitHub or GitLab account) and the one edited. */
export const useProfilesStore = defineStore("profiles", () => {
  const github = useGithubStore();
  const repos = useReposStore();

  const profiles = ref<Profile[]>([]);
  const editing = ref<Profile | null>(null);
  /** The profile as it was when editing started; edits differ from it until saved or cancelled. */
  const original = ref("");
  const dirty = computed(() => !!editing.value && JSON.stringify(editing.value) !== original.value);
  const busy = ref(false);
  const error = ref<string | null>(null);
  const info = ref<string | null>(null);

  // Add GitHub or GitLab account
  const signingIn = ref(false);
  const showSignIn = ref(false);
  const loginHint = ref("");
  /** The host to sign in on; github.com when empty. */
  const hostHint = ref("github.com");
  /** Email addresses offered for the profile being made from a new account. */
  const emailChoices = ref<string[]>([]);

  /** Starts the panel afresh and loads the profiles; with none yet, a new one is open. */
  async function start() {
    edit(null);
    error.value = null;
    info.value = null;
    showSignIn.value = false;
    loginHint.value = "";
    hostHint.value = "github.com";
    emailChoices.value = [];
    try {
      profiles.value = await api.listProfiles();
      if (!profiles.value.length) startNew();
    } catch (e) {
      error.value = errorText(e);
    }
  }

  /** Loads the list only (the toolbar's account button, before Settings was opened). */
  async function load() {
    try {
      profiles.value = await api.listProfiles();
    } catch {
      // The button falls back to "Sign in"; Settings shows the error.
    }
  }

  function edit(p: Profile | null) {
    editing.value = p ? { ...p } : null;
    original.value = p ? JSON.stringify(p) : "";
  }

  /** A new profile, prefilled from what the repository uses now, so the first one is one click away. */
  function startNew() {
    const id = github.identity;
    edit({
      id: "",
      label: "",
      name: id?.name.value ?? "",
      email: id?.email.value ?? "",
      login: id?.login.value ?? "",
      host: id?.host ?? "github.com",
    });
  }

  /** The repository's identity changed: show it, and reload GitHub for the account it uses. */
  function identityChanged(id: Identity) {
    github.identity = id;
    void github.load();
  }

  async function run(action: (repo: string) => Promise<void>): Promise<boolean> {
    const repo = repos.current?.path;
    if (!repo) return false;
    busy.value = true;
    error.value = null;
    info.value = null;
    try {
      await action(repo);
      return true;
    } catch (e) {
      error.value = errorText(e);
      return false;
    } finally {
      busy.value = false;
    }
  }

  const save = () =>
    run(async (repo) => {
      profiles.value = await api.saveProfile(editing.value!);
      edit(null);
      identityChanged(await api.repoIdentity(repo));
    });

  const remove = (p: Profile) =>
    run(async (repo) => {
      profiles.value = await api.deleteProfile(p.id);
      identityChanged(await api.repoIdentity(repo));
    });

  const use = (p: Profile) =>
    run(async (repo) => {
      identityChanged(await api.useProfile(repo, p.id));
      const name = repos.current?.name ?? "";
      info.value = p.login
        ? t("settings.accounts.usedWithLogin", { repo: name, name: p.name, email: p.email, login: p.login, host: p.host })
        : t("settings.accounts.used", { repo: name, name: p.name, email: p.email });
    });

  const signIn = () =>
    run(async (repo) => {
      await api.githubSignIn(repo);
      info.value = t("settings.accounts.signedInAgain", { login: github.identity?.login.value ?? "" });
    });

  async function addAccount() {
    signingIn.value = true;
    error.value = null;
    info.value = null;
    try {
      const a = await api.addGithubAccount(hostHint.value.trim(), loginHint.value);
      showSignIn.value = false;
      loginHint.value = "";
      const existing = profiles.value.find(
        (p) => p.login.toLowerCase() === a.login.toLowerCase() && p.host.toLowerCase() === a.host.toLowerCase(),
      );
      if (existing) {
        info.value = t("settings.accounts.alreadyUsed", { login: a.login, label: existing.label });
        return;
      }
      edit(null);
      editing.value = { id: "", label: a.login, name: a.name, email: a.noreply, login: a.login, host: a.host };
      emailChoices.value = [a.noreply, ...a.emails];
      info.value = t("settings.accounts.signedIn", { login: a.login });
    } catch (e) {
      error.value = errorText(e);
    } finally {
      signingIn.value = false;
    }
  }

  /** Saves the profile being edited, if any; false when that failed. */
  const saveIfDirty = () => (dirty.value ? save() : Promise.resolve(true));

  return {
    profiles,
    editing,
    dirty,
    busy,
    error,
    info,
    signingIn,
    showSignIn,
    loginHint,
    hostHint,
    emailChoices,
    start,
    load,
    edit,
    startNew,
    save,
    remove,
    use,
    signIn,
    addAccount,
    saveIfDirty,
  };
});
